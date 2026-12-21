//! Runtime WASM dei plugin: `wasmi`, memoria/fuel limitati, capability.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use wasmi::{
    Caller, Config, Engine, Extern, Linker, Module, Store, StoreLimits, StoreLimitsBuilder,
};

use crate::manifest::{Capability, Manifest};
use crate::{PluginBundle, PluginError};

/// Limiti di sicurezza di una chiamata.
#[derive(Debug, Clone, PartialEq)]
pub struct HostLimits {
    pub memory_bytes: usize,
    pub fuel: u64,
    /// Radice di confinamento per `fs_*` (ABI 2) e cwd di `spawn`.
    /// `None`: nessun filesystem accessibile ai plugin.
    pub sandbox_root: Option<PathBuf>,
    /// Consente `http_get`/`http_post` (ABI 2/3) solo con la capability `net` dichiarata.
    pub allow_network: bool,
    /// Template AI per `ai_chat` (ABI 3): provider/modello/chiave scelti
    /// dall'host. `None`: AI negata anche con capability dichiarata.
    /// La chiave vive solo qui, mai in memoria del guest.
    pub ai: Option<Arc<oxi_ai::ChatRequest>>,
}

impl Default for HostLimits {
    fn default() -> Self {
        Self {
            memory_bytes: 64 * 1024 * 1024,
            fuel: 20_000_000,
            sandbox_root: None,
            allow_network: false,
            ai: None,
        }
    }
}

/// Tetto dei contenuti letti/scritti via `fs_read`/`fs_write` (ABI 2).
const MAX_FS_BYTES: usize = 1024 * 1024;
/// Tetto del corpo restituito da `http_get` (ABI 2).
const MAX_HTTP_BYTES: usize = 512 * 1024;
/// Tetto dello stdout catturato da `spawn` (ABI 2).
const MAX_SPAWN_BYTES: usize = 512 * 1024;
/// Tetti dei log raccolti durante una chiamata guest: prima `log` senza
/// limiti poteva consumare la memoria dell'host a ogni chiamata.
const MAX_LOG_BYTES: usize = 1024 * 1024;
const MAX_LOG_MESSAGES: usize = 4096;
/// Tetto del testo restituito da `ai_chat` (ABI 3).
const MAX_AI_BYTES: usize = 2 * 1024 * 1024;
/// Tetto dei messaggi e dei singoli contenuti accettati da `ai_chat`.
const MAX_AI_MESSAGES: usize = 64;
const MAX_AI_CONTENT: usize = 256 * 1024;
/// Tetto della richiesta JSON degli import ABI 2 (il contenuto di
/// `fs_write` è poi limitato a `MAX_FS_BYTES`).
const MAX_HOST_REQUEST: i32 = 8 * 1024 * 1024;
/// Timeout di `spawn` (ABI 2): il processo è terminato allo scadere.
const SPAWN_TIMEOUT: Duration = Duration::from_secs(30);

/// Risultato di una chiamata: JSON del plugin e log raccolti.
#[derive(Debug, Clone, PartialEq)]
pub struct PluginCall {
    pub result: Value,
    pub logs: Vec<String>,
}

/// Sessione di streaming AI aperta da `ai_stream_begin` (ABI 3):
/// il thread produttore invia gli eventi `oxi_ai::StreamEvent` su
/// `rx`; `cancel` ne ferma la lettura.
struct AiStreamSession {
    cancel: Arc<AtomicBool>,
    rx: std::sync::mpsc::Receiver<oxi_ai::StreamEvent>,
}

impl Drop for AiStreamSession {
    fn drop(&mut self) {
        // La sessione può sparire senza `ai_stream_cancel` (fine chiamata
        // o timeout): ferma il thread produttore invece di lasciarlo
        // scrivere nel canale fino alla fine della risposta.
        self.cancel.store(true, Ordering::SeqCst);
    }
}

struct HostState {
    capabilities: HashSet<Capability>,
    logs: Vec<String>,
    log_bytes: usize,
    /// Scadenza a orologio reale della chiamata guest (gli import host
    /// bloccanti non consumano fuel).
    deadline: Instant,
    limits: StoreLimits,
    sandbox_root: Option<PathBuf>,
    allow_network: bool,
    ai: Option<Arc<oxi_ai::ChatRequest>>,
    /// Sessioni AI aperte durante UNA invocazione guest (lo stato
    /// degli handler è preso in prestito immutabile, quindi la mappa
    /// sta dietro `Mutex`).
    ai_sessions: Arc<Mutex<HashMap<u64, AiStreamSession>>>,
    /// Prossimo id di sessione AI (il primo id assegnato è 1).
    ai_next_session: Arc<AtomicU64>,
}

/// Plugin compilato, pronto per chiamate isolate.
#[derive(Clone)]
pub struct PluginRuntime {
    engine: Engine,
    module: Module,
    manifest: Manifest,
    limits: HostLimits,
}

impl PluginRuntime {
    pub fn new(bundle: &PluginBundle) -> Result<Self, PluginError> {
        Self::from_parts(bundle.manifest.clone(), &bundle.wasm)
    }

    pub fn from_parts(manifest: Manifest, wasm: &[u8]) -> Result<Self, PluginError> {
        manifest.validate()?;
        Self::compile(manifest, wasm, HostLimits::default())
    }

    pub fn with_limits(
        manifest: Manifest,
        wasm: &[u8],
        limits: HostLimits,
    ) -> Result<Self, PluginError> {
        manifest.validate()?;
        Self::compile(manifest, wasm, limits)
    }

    fn compile(manifest: Manifest, wasm: &[u8], limits: HostLimits) -> Result<Self, PluginError> {
        let mut config = Config::default();
        config.consume_fuel(true);
        // Senza multi-memory: il limite di memoria per-memoria di wasmi
        // sarebbe aggirabile con più memorie lineari nello stesso modulo.
        config.wasm_multi_memory(false);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, wasm)?;
        Ok(Self {
            engine,
            module,
            manifest,
            limits,
        })
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    pub fn call(&self, command: &str, args: Value) -> Result<PluginCall, PluginError> {
        let request = json!({"command": command, "args": args});
        self.call_json(&request)
    }

    pub fn call_json(&self, request: &Value) -> Result<PluginCall, PluginError> {
        let mut store = Store::new(
            &self.engine,
            HostState {
                capabilities: self.manifest.capabilities.iter().copied().collect(),
                logs: Vec::new(),
                log_bytes: 0,
                deadline: Instant::now() + Duration::from_secs(30),
                limits: StoreLimitsBuilder::new()
                    .memory_size(self.limits.memory_bytes)
                    .table_elements(100_000)
                    .tables(4)
                    .memories(1)
                    .instances(1)
                    .build(),
                sandbox_root: self.limits.sandbox_root.clone(),
                allow_network: self.limits.allow_network,
                ai: self.limits.ai.clone(),
                ai_sessions: Arc::new(Mutex::new(HashMap::new())),
                ai_next_session: Arc::new(AtomicU64::new(1)),
            },
        );
        store.limiter(|state| &mut state.limits);
        store
            .set_fuel(self.limits.fuel)
            .map_err(|error| PluginError::Runtime(error.to_string()))?;

        let mut linker = Linker::new(&self.engine);
        // Gli import ABI 2 sono collegati solo per i manifest api>=2 e
        // quelli ABI 3 per api>=3: un modulo api=1 (o 2) che importa
        // oltre il suo livello non si istanzia.
        add_host_functions(&mut linker, self.manifest.api)?;
        let instance = linker
            .instantiate_and_start(&mut store, &self.module)
            .map_err(|error| PluginError::Runtime(error.to_string()))?;

        let abi = instance
            .get_typed_func::<(), i32>(&store, "oxipad_abi")
            .map_err(|_| PluginError::Protocol("manca oxipad_abi".into()))?
            .call(&mut store, ())
            .map_err(|error| PluginError::Runtime(error.to_string()))?;
        if abi != self.manifest.api as i32 {
            return Err(PluginError::Protocol(format!(
                "ABI {abi} non supportata (dichiarata {})",
                self.manifest.api
            )));
        }

        let memory = instance
            .get_memory(&store, "memory")
            .ok_or_else(|| PluginError::Protocol("manca la memoria esportata".into()))?;
        let alloc = instance
            .get_typed_func::<i32, i32>(&store, "oxipad_alloc")
            .map_err(|_| PluginError::Protocol("manca oxipad_alloc".into()))?;
        let call = instance
            .get_typed_func::<(i32, i32), i64>(&store, "oxipad_call")
            .map_err(|_| PluginError::Protocol("manca oxipad_call".into()))?;

        let bytes = request.to_string().into_bytes();
        let length = i32::try_from(bytes.len())
            .map_err(|_| PluginError::Protocol("richiesta troppo grande".into()))?;
        let pointer = alloc
            .call(&mut store, length)
            .map_err(|error| PluginError::Runtime(error.to_string()))?;
        if pointer < 0 {
            return Err(PluginError::Protocol(
                "alloc ha restituito un offset negativo".into(),
            ));
        }
        memory
            .write(&mut store, pointer as usize, &bytes)
            .map_err(|error| PluginError::Protocol(error.to_string()))?;

        let packed = call
            .call(&mut store, (pointer, length))
            .map_err(|error| PluginError::Runtime(error.to_string()))?;
        let packed = packed as u64;
        let response_pointer = (packed >> 32) as usize;
        let response_length = (packed & 0xffff_ffff) as usize;
        if response_length > 16 * 1024 * 1024 {
            return Err(PluginError::Protocol("risposta troppo grande".into()));
        }
        let mut response = vec![0u8; response_length];
        memory
            .read(&store, response_pointer, &mut response)
            .map_err(|error| PluginError::Protocol(error.to_string()))?;
        let response: Value = serde_json::from_slice(&response)?;
        let result = match response.get("ok") {
            Some(Value::Bool(true)) => response.get("result").cloned().unwrap_or(Value::Null),
            Some(Value::Bool(false)) => {
                return Err(PluginError::Protocol(
                    response
                        .get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("il plugin ha restituito ok=false")
                        .to_string(),
                ));
            }
            _ => response,
        };
        let logs = store.data().logs.clone();
        Ok(PluginCall { result, logs })
    }
}

fn add_host_functions(linker: &mut Linker<HostState>, api: u32) -> Result<(), PluginError> {
    linker
        .func_wrap(
            "oxipad",
            "log",
            |mut caller: Caller<'_, HostState>, pointer: i32, length: i32| {
                if Instant::now() > caller.data().deadline {
                    return Err(wasmi::Error::new(
                        "tempo massimo della chiamata plugin superato",
                    ));
                }
                if caller.data().logs.len() >= MAX_LOG_MESSAGES
                    || caller.data().log_bytes >= MAX_LOG_BYTES
                {
                    return Ok(());
                }
                let remaining = MAX_LOG_BYTES - caller.data().log_bytes;
                let message = read_guest_limited(
                    &caller,
                    pointer,
                    length,
                    remaining.min(1024 * 1024) as i32,
                )?;
                let state = caller.data_mut();
                if state.logs.len() < MAX_LOG_MESSAGES
                    && state.log_bytes + message.len() <= MAX_LOG_BYTES
                {
                    state.log_bytes += message.len();
                    state.logs.push(message);
                }
                Ok::<(), wasmi::Error>(())
            },
        )
        .map_err(|error| PluginError::Runtime(error.to_string()))?;
    linker
        .func_wrap(
            "oxipad",
            "has_capability",
            |caller: Caller<'_, HostState>,
             pointer: i32,
             length: i32|
             -> Result<i32, wasmi::Error> {
                if Instant::now() > caller.data().deadline {
                    return Err(wasmi::Error::new(
                        "tempo massimo della chiamata plugin superato",
                    ));
                }
                let name = read_guest_limited(&caller, pointer, length, 64)?;
                let granted = caller
                    .data()
                    .capabilities
                    .iter()
                    .any(|cap| cap.as_str() == name);
                Ok(i32::from(granted))
            },
        )
        .map_err(|error| PluginError::Runtime(error.to_string()))?;
    if api >= crate::manifest::API_VERSION_2 {
        for (name, handler) in [
            (
                "fs_read",
                op_fs_read as fn(&HostState, &Value) -> Result<Value, String>,
            ),
            ("fs_write", op_fs_write),
            ("http_get", op_http_get),
            ("spawn", op_spawn),
        ] {
            linker
                .func_wrap(
                    "oxipad",
                    name,
                    move |mut caller: Caller<'_, HostState>, pointer: i32, length: i32| {
                        respond(&mut caller, pointer, length, handler)
                    },
                )
                .map_err(|error| PluginError::Runtime(error.to_string()))?;
        }
    }
    if api >= crate::manifest::API_VERSION_3 {
        for (name, handler) in [
            (
                "http_post",
                op_http_post as fn(&HostState, &Value) -> Result<Value, String>,
            ),
            ("ai_chat", op_ai_chat),
            ("ai_stream_begin", op_ai_stream_begin),
            ("ai_stream_next", op_ai_stream_next),
            ("ai_stream_cancel", op_ai_stream_cancel),
        ] {
            linker
                .func_wrap(
                    "oxipad",
                    name,
                    move |mut caller: Caller<'_, HostState>, pointer: i32, length: i32| {
                        respond(&mut caller, pointer, length, handler)
                    },
                )
                .map_err(|error| PluginError::Runtime(error.to_string()))?;
        }
    }
    Ok(())
}

fn read_guest_limited(
    caller: &Caller<'_, HostState>,
    pointer: i32,
    length: i32,
    max_length: i32,
) -> Result<String, wasmi::Error> {
    if pointer < 0 || !(0..=max_length).contains(&length) {
        return Err(wasmi::Error::new("lettura guest fuori dai limiti"));
    }
    let Some(Extern::Memory(memory)) = caller.get_export("memory") else {
        return Err(wasmi::Error::new("manca la memoria esportata"));
    };
    let mut bytes = vec![0u8; length as usize];
    memory
        .read(caller, pointer as usize, &mut bytes)
        .map_err(|error| wasmi::Error::new(error.to_string()))?;
    String::from_utf8(bytes).map_err(|_| wasmi::Error::new("testo guest non UTF-8"))
}

/// Esegue un import ABI 2 e scrive la risposta JSON nella memoria guest
/// (allocata con `oxipad_alloc`, come per `oxipad_call`), restituendo
/// `(ptr << 32) | len`. Gli errori operativi diventano
/// `{"ok":false,"error":"..."}`; solo i guasti del protocollo (memoria o
/// alloc assenti) intrappolano.
fn respond(
    caller: &mut Caller<'_, HostState>,
    pointer: i32,
    length: i32,
    handler: fn(&HostState, &Value) -> Result<Value, String>,
) -> Result<i64, wasmi::Error> {
    if Instant::now() > caller.data().deadline {
        return Err(wasmi::Error::new(
            "tempo massimo della chiamata plugin superato",
        ));
    }
    let payload = match read_guest_limited(caller, pointer, length, MAX_HOST_REQUEST) {
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(request) => match handler(caller.data(), &request) {
                Ok(result) => json!({"ok": true, "result": result}),
                Err(error) => json!({"ok": false, "error": error}),
            },
            Err(error) => {
                json!({"ok": false, "error": format!("richiesta JSON non valida: {error}")})
            }
        },
        Err(error) => json!({"ok": false, "error": error.to_string()}),
    };
    if Instant::now() > caller.data().deadline {
        return Err(wasmi::Error::new(
            "tempo massimo della chiamata plugin superato",
        ));
    }
    write_guest_response(caller, &payload)
}

fn write_guest_response(
    caller: &mut Caller<'_, HostState>,
    payload: &Value,
) -> Result<i64, wasmi::Error> {
    let bytes = payload.to_string().into_bytes();
    let length =
        i32::try_from(bytes.len()).map_err(|_| wasmi::Error::new("risposta host troppo grande"))?;
    let Some(Extern::Func(func)) = caller.get_export("oxipad_alloc") else {
        return Err(wasmi::Error::new("manca oxipad_alloc"));
    };
    let alloc = func
        .typed::<i32, i32>(&*caller)
        .map_err(|error| wasmi::Error::new(error.to_string()))?;
    let pointer = alloc
        .call(&mut *caller, length)
        .map_err(|error| wasmi::Error::new(error.to_string()))?;
    if pointer < 0 {
        return Err(wasmi::Error::new("alloc ha restituito un offset negativo"));
    }
    let Some(Extern::Memory(memory)) = caller.get_export("memory") else {
        return Err(wasmi::Error::new("manca la memoria esportata"));
    };
    memory
        .write(&mut *caller, pointer as usize, &bytes)
        .map_err(|error| wasmi::Error::new(error.to_string()))?;
    Ok(((pointer as u64) << 32 | length as u64) as i64)
}

fn string_field<'a>(request: &'a Value, field: &str) -> Result<&'a str, String> {
    request
        .get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("campo '{field}' mancante o non stringa"))
}

fn require_capability(state: &HostState, capability: Capability) -> Result<(), String> {
    if state.capabilities.contains(&capability) {
        Ok(())
    } else {
        Err(format!(
            "capability {} non dichiarata nel manifest",
            capability.as_str()
        ))
    }
}

fn lossy_capped(bytes: &[u8], cap: usize) -> String {
    String::from_utf8_lossy(&bytes[..bytes.len().min(cap)]).into_owned()
}

/// Risolve `relative` sotto la sandbox: rifiuta percorsi assoluti e
/// componenti `..`. Restituisce il percorso lessicale (i link
/// simbolici sono verificati da chi legge/scrive).
fn sandbox_path(state: &HostState, relative: &str) -> Result<PathBuf, String> {
    let root = state
        .sandbox_root
        .as_deref()
        .ok_or_else(|| "nessuna sandbox configurata dall'host".to_string())?;
    if relative.trim().is_empty() {
        return Err("percorso vuoto".into());
    }
    let requested = Path::new(relative);
    if requested.is_absolute() {
        return Err(format!(
            "percorso assoluto rifiutato (fuori dalla sandbox): {relative}"
        ));
    }
    for component in requested.components() {
        match component {
            Component::ParentDir => {
                return Err(format!("percorso fuori dalla sandbox: {relative}"));
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(format!(
                    "percorso assoluto rifiutato (fuori dalla sandbox): {relative}"
                ));
            }
            Component::Normal(_) | Component::CurDir => {}
        }
    }
    Ok(root.join(requested))
}

/// Radice canonica della sandbox, creandola se manca (solo in scrittura).
fn sandbox_root_canonical(state: &HostState, create: bool) -> Result<PathBuf, String> {
    let root = state
        .sandbox_root
        .as_deref()
        .ok_or_else(|| "nessuna sandbox configurata dall'host".to_string())?;
    if create {
        std::fs::create_dir_all(root)
            .map_err(|error| format!("creazione sandbox fallita: {error}"))?;
    }
    std::fs::canonicalize(root).map_err(|error| format!("sandbox non accessibile: {error}"))
}

/// Apertura/creazione confinata alla radice con `openat2` su Linux:
/// niente TOCTOU tra canonicalizzazione e open, né fughe tramite link
/// simbolici (`RESOLVE_BENEATH`). Su Unix non Linux si conserva il
/// controllo canonico con `O_NOFOLLOW` sul file finale.
#[cfg(target_os = "linux")]
mod sandbox_fs {
    use rustix::fs::{Mode, OFlags, ResolveFlags, mkdirat, open, openat, openat2};
    use rustix::io::Errno;
    use std::fs::File;
    use std::io;
    use std::os::unix::fs::MetadataExt;
    use std::path::Path;

    fn root_fd(root: &Path) -> io::Result<rustix::fd::OwnedFd> {
        open(
            root,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(io::Error::from)
    }

    pub fn read_beneath(root: &Path, relative: &str) -> io::Result<File> {
        let root = root_fd(root)?;
        let fd = openat2(
            &root,
            relative,
            OFlags::RDONLY | OFlags::CLOEXEC,
            Mode::empty(),
            ResolveFlags::BENEATH | ResolveFlags::NO_MAGICLINKS,
        )
        .map_err(io::Error::from)?;
        let file: File = fd.into();
        let meta = file.metadata()?;
        if !meta.is_file() || meta.nlink() > 1 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("file non regolare o collegato: {relative}"),
            ));
        }
        Ok(file)
    }

    pub fn write_beneath(root: &Path, relative: &str, contents: &[u8]) -> io::Result<()> {
        use std::io::Write as _;
        let path = Path::new(relative);
        let mut names = Vec::new();
        for component in path.components() {
            match component {
                std::path::Component::Normal(name) => names.push(name.to_os_string()),
                std::path::Component::CurDir => {}
                _ => {
                    return Err(io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        format!("percorso fuori dalla sandbox: {relative}"),
                    ));
                }
            }
        }
        let Some(file_name) = names.pop() else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "percorso vuoto",
            ));
        };
        let mut current = root_fd(root)?;
        for parent in names {
            let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
            let mut fd = openat(&current, &parent, flags, Mode::empty());
            if matches!(fd, Err(Errno::NOENT)) {
                let _ = mkdirat(&current, &parent, Mode::from_raw_mode(0o755));
                fd = openat(&current, &parent, flags, Mode::empty());
            }
            current = fd.map_err(io::Error::from)?;
        }
        let fd = openat(
            &current,
            &file_name,
            OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_raw_mode(0o644),
        )
        .map_err(io::Error::from)?;
        let mut file: File = fd.into();
        let meta = file.metadata()?;
        if meta.nlink() > 1 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("file collegato (hard link) rifiutato: {relative}"),
            ));
        }
        file.write_all(contents)
    }
}

#[cfg(not(target_os = "linux"))]
mod sandbox_fs {
    use std::fs::File;
    use std::io;
    use std::path::Path;

    pub fn read_beneath(root: &Path, relative: &str) -> io::Result<File> {
        let root = std::fs::canonicalize(root)?;
        let target = root.join(relative);
        let canonical = std::fs::canonicalize(&target)?;
        if !canonical.starts_with(&root) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("percorso fuori dalla sandbox: {relative}"),
            ));
        }
        File::open(canonical)
    }

    pub fn write_beneath(root: &Path, relative: &str, contents: &[u8]) -> io::Result<()> {
        let root = std::fs::canonicalize(root)?;
        let target = root.join(relative);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let parent = target
            .parent()
            .map(std::fs::canonicalize)
            .transpose()?
            .unwrap_or_else(|| root.clone());
        if !parent.starts_with(&root) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("percorso fuori dalla sandbox: {relative}"),
            ));
        }
        let canonical = parent.join(
            target
                .file_name()
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "percorso vuoto"))?,
        );
        std::fs::write(canonical, contents)
    }
}

fn op_fs_read(state: &HostState, request: &Value) -> Result<Value, String> {
    require_capability(state, Capability::Fs)?;
    let relative = string_field(request, "path")?;
    let _ = sandbox_path(state, relative)?;
    let root = sandbox_root_canonical(state, false)?;
    // Legge al massimo cap+1 byte: un file enorme dentro la sandbox non
    // deve essere caricato per intero solo per troncarlo dopo.
    let file = sandbox_fs::read_beneath(&root, relative)
        .map_err(|error| format!("lettura file {relative} fallita: {error}"))?;
    let mut bytes = Vec::new();
    file.take(MAX_FS_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("lettura file {relative} fallita: {error}"))?;
    Ok(json!({"content": lossy_capped(&bytes, MAX_FS_BYTES)}))
}

fn op_fs_write(state: &HostState, request: &Value) -> Result<Value, String> {
    require_capability(state, Capability::Fs)?;
    let relative = string_field(request, "path")?;
    let content = string_field(request, "content")?;
    if content.len() > MAX_FS_BYTES {
        return Err(format!(
            "contenuto troppo grande ({} byte, massimo {MAX_FS_BYTES})",
            content.len()
        ));
    }
    let _ = sandbox_path(state, relative)?;
    let root = sandbox_root_canonical(state, true)?;
    sandbox_fs::write_beneath(&root, relative, content.as_bytes())
        .map_err(|error| format!("scrittura file {relative} fallita: {error}"))?;
    Ok(json!({"written": content.len()}))
}

fn op_http_get(state: &HostState, request: &Value) -> Result<Value, String> {
    require_capability(state, Capability::Net)?;
    if !state.allow_network {
        return Err("rete disabilitata dall'host (allow_network=false)".into());
    }
    let url = string_field(request, "url")?;
    match oxi_http::get(url, Duration::from_secs(20)) {
        Ok(response) => Ok(json!({
            "status": response.status,
            "body": lossy_capped(response.body.as_bytes(), MAX_HTTP_BYTES),
        })),
        // oxi-http segnala gli status non-2xx come errore: il plugin
        // riceve comunque status e corpo (troncato da oxi-http).
        Err(oxi_http::HttpError::Status(status, body)) => Ok(json!({
            "status": status,
            "body": lossy_capped(body.as_bytes(), MAX_HTTP_BYTES),
        })),
        Err(error) => Err(error.to_string()),
    }
}

fn op_http_post(state: &HostState, request: &Value) -> Result<Value, String> {
    require_capability(state, Capability::Net)?;
    if !state.allow_network {
        return Err("rete disabilitata dall'host (allow_network=false)".into());
    }
    let url = string_field(request, "url")?;
    let body = request.get("body").and_then(Value::as_str).unwrap_or("");
    let mut headers: Vec<(String, String)> = Vec::new();
    if let Some(map) = request.get("headers").and_then(Value::as_object) {
        for (name, value) in map {
            if let Some(value) = value.as_str() {
                headers.push((name.clone(), value.to_string()));
            }
        }
    }
    let header_refs: Vec<(&str, &str)> = headers
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    match oxi_http::post_json(url, &header_refs, body, Duration::from_secs(20)) {
        Ok(response) => Ok(json!({
            "status": response.status,
            "content_type": response.content_type,
            "body": lossy_capped(response.body.as_bytes(), MAX_HTTP_BYTES),
        })),
        Err(oxi_http::HttpError::Status(status, body)) => Ok(json!({
            "status": status,
            "body": lossy_capped(body.as_bytes(), MAX_HTTP_BYTES),
        })),
        Err(error) => Err(error.to_string()),
    }
}

/// Costruisce la `ChatRequest` per `ai_chat`/`ai_stream_begin`
/// (ABI 3) dal template dell'host più gli override del guest
/// (prompt/messaggi, system e modello opzionali): chiave e base URL
/// non attraversano mai il confine (il template sta in `HostState`).
/// Il controllo di capability resta in ogni op chiamante.
fn ai_request_from(state: &HostState, request: &Value) -> Result<oxi_ai::ChatRequest, String> {
    let template = state
        .ai
        .as_ref()
        .ok_or_else(|| "AI non configurata dall'host".to_string())?;
    let mut outgoing = (**template).clone();
    if let Some(system) = request.get("system").and_then(Value::as_str) {
        if system.len() > MAX_AI_CONTENT {
            return Err("system prompt troppo lungo".into());
        }
        outgoing.system = system.to_string();
    }
    if let Some(model) = request.get("model").and_then(Value::as_str) {
        let valid = !model.trim().is_empty()
            && model.len() <= 200
            && !model.contains("..")
            && model
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '/' | '-'));
        if !valid {
            return Err("modello non valido".into());
        }
        outgoing.model = model.to_string();
    }
    if let Some(list) = request.get("messages").and_then(Value::as_array) {
        if list.is_empty() || list.len() > MAX_AI_MESSAGES {
            return Err(format!(
                "messages: attesi da 1 a {MAX_AI_MESSAGES} messaggi"
            ));
        }
        let mut messages = Vec::new();
        let mut systems: Vec<String> = Vec::new();
        for entry in list {
            let content = entry
                .get("content")
                .and_then(Value::as_str)
                .ok_or_else(|| "messages[].content mancante o non stringa".to_string())?;
            if content.len() > MAX_AI_CONTENT {
                return Err("messaggio troppo lungo".into());
            }
            match entry.get("role").and_then(Value::as_str).unwrap_or("user") {
                "user" => messages.push(oxi_ai::ChatMessage::user(content)),
                "assistant" => messages.push(oxi_ai::ChatMessage {
                    role: oxi_ai::Role::Assistant,
                    content: content.to_string(),
                    images: Vec::new(),
                }),
                "system" => systems.push(content.to_string()),
                other => return Err(format!("messages[].role non valido: {other}")),
            }
        }
        if !systems.is_empty() {
            let joined = systems.join("\n\n");
            outgoing.system = if outgoing.system.is_empty() {
                joined
            } else {
                format!("{}\n\n{joined}", outgoing.system)
            };
        }
        outgoing.messages = messages;
    } else {
        let prompt = string_field(request, "prompt")?;
        if prompt.trim().is_empty() {
            return Err("prompt vuoto".into());
        }
        if prompt.len() > MAX_AI_CONTENT {
            return Err("prompt troppo lungo".into());
        }
        outgoing.messages = vec![oxi_ai::ChatMessage::user(prompt)];
    }
    if outgoing.messages.is_empty() {
        return Err("nessun messaggio da inviare".into());
    }
    Ok(outgoing)
}

/// `ai_chat` (ABI 3): chat non-streaming col provider configurato
/// dall'host.
fn op_ai_chat(state: &HostState, request: &Value) -> Result<Value, String> {
    require_capability(state, Capability::Ai)?;
    let outgoing = ai_request_from(state, request)?;
    let output = oxi_ai::chat(&outgoing)?;
    Ok(json!({"output": lossy_capped(output.as_bytes(), MAX_AI_BYTES)}))
}

/// Tetto delle sessioni AI di streaming aperte per invocazione (ABI 3).
const MAX_AI_STREAM_SESSIONS: usize = 4;
/// Attesa massima del primo evento in `ai_stream_next` (ABI 3).
const AI_STREAM_FIRST_EVENT_TIMEOUT: Duration = Duration::from_secs(300);

fn ai_session_id(request: &Value) -> Result<u64, String> {
    request
        .get("session")
        .and_then(Value::as_u64)
        .ok_or_else(|| "campo 'session' mancante o non valido: attesa una sessione AI".to_string())
}

fn ai_sessions_lock(
    state: &HostState,
) -> Result<std::sync::MutexGuard<'_, HashMap<u64, AiStreamSession>>, String> {
    state
        .ai_sessions
        .lock()
        .map_err(|error| format!("sessioni AI non disponibili: {error}"))
}

/// `ai_stream_begin` (ABI 3): avvia uno stream AI in un thread e
/// restituisce `{"session": id}`. Gli eventi arrivano poi a pezzi
/// con `ai_stream_next`.
fn op_ai_stream_begin(state: &HostState, request: &Value) -> Result<Value, String> {
    require_capability(state, Capability::Ai)?;
    if state.ai.is_none() {
        return Err("AI non configurata dall'host".into());
    }
    {
        let sessions = ai_sessions_lock(state)?;
        if sessions.len() >= MAX_AI_STREAM_SESSIONS {
            return Err("troppe sessioni AI aperte (max 4)".into());
        }
    }
    let outgoing = ai_request_from(state, request)?;
    let cancel = Arc::new(AtomicBool::new(false));
    let (tx, rx) = std::sync::mpsc::sync_channel(64);
    let cancel_thread = cancel.clone();
    std::thread::spawn(move || {
        let _ = oxi_ai::stream(&outgoing, &cancel_thread, |event| {
            let _ = tx.send(event);
        });
    });
    let id = state.ai_next_session.fetch_add(1, Ordering::SeqCst);
    ai_sessions_lock(state)?.insert(id, AiStreamSession { cancel, rx });
    Ok(json!({"session": id}))
}

/// Accumula un evento di stream nei buffer della chiamata: solo
/// testo e pensieri contano, uso/velocità/note sono ignorati qui.
fn accumulate_ai_event(event: oxi_ai::StreamEvent, text: &mut String, think: &mut String) {
    match event {
        oxi_ai::StreamEvent::Text(piece) => {
            if text.len() < MAX_AI_BYTES {
                text.push_str(&piece);
            }
        }
        oxi_ai::StreamEvent::Think(piece) => {
            if think.len() < MAX_AI_BYTES {
                think.push_str(&piece);
            }
        }
        oxi_ai::StreamEvent::Usage(..)
        | oxi_ai::StreamEvent::Speed(_)
        | oxi_ai::StreamEvent::Note(_) => {}
    }
}

/// `ai_stream_next` (ABI 3): attende il prossimo evento della
/// sessione e drena quelli già accodati, restituendo
/// `{"text": "...", "think": "...", "done": bool}`. La sessione è
/// tolta dalla mappa durante la ricezione (niente lock tenuto su
/// `recv_timeout`) e reinserita se lo stream non è finito.
fn op_ai_stream_next(state: &HostState, request: &Value) -> Result<Value, String> {
    require_capability(state, Capability::Ai)?;
    let id = ai_session_id(request)?;
    let session = ai_sessions_lock(state)?
        .remove(&id)
        .ok_or_else(|| format!("sessione AI sconosciuta: {id}"))?;
    let mut text = String::new();
    let mut think = String::new();
    match session.rx.recv_timeout(AI_STREAM_FIRST_EVENT_TIMEOUT) {
        Ok(event) => accumulate_ai_event(event, &mut text, &mut think),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            // Lo stream è ancora vivo: la sessione torna nella mappa.
            ai_sessions_lock(state)?.insert(id, session);
            return Err("timeout in attesa dello stream AI".into());
        }
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            return Ok(json!({"text": "", "think": "", "done": true}));
        }
    }
    let mut done = false;
    loop {
        match session.rx.try_recv() {
            Ok(event) => accumulate_ai_event(event, &mut text, &mut think),
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                // Grace-wait breve: il produttore ha appena flushato
                // l'ultimo evento e sta per chiudere il canale; senza,
                // un `done:false` spurio a fine stream. Costa 100 ms
                // solo quando il canale è momentaneamente vuoto.
                match session.rx.recv_timeout(Duration::from_millis(100)) {
                    Ok(event) => accumulate_ai_event(event, &mut text, &mut think),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                        done = true;
                        break;
                    }
                }
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                done = true;
                break;
            }
        }
    }
    if !done && !session.cancel.load(Ordering::SeqCst) {
        ai_sessions_lock(state)?.insert(id, session);
    } else {
        done = true;
    }
    Ok(json!({"text": text, "think": think, "done": done}))
}

/// `ai_stream_cancel` (ABI 3): ferma lo stream e chiude la sessione.
fn op_ai_stream_cancel(state: &HostState, request: &Value) -> Result<Value, String> {
    require_capability(state, Capability::Ai)?;
    let id = ai_session_id(request)?;
    let session = ai_sessions_lock(state)?
        .remove(&id)
        .ok_or_else(|| format!("sessione AI sconosciuta: {id}"))?;
    session.cancel.store(true, Ordering::SeqCst);
    Ok(json!({"cancelled": true}))
}

fn op_spawn(state: &HostState, request: &Value) -> Result<Value, String> {
    require_capability(state, Capability::Process)?;
    let program = string_field(request, "program")?;
    // Solo nomi di programma nudi, risolti tramite PATH: nessun
    // separatore, così il plugin non sceglie un eseguibile per percorso.
    if program.is_empty()
        || program == "."
        || program == ".."
        || program.contains('/')
        || program.contains('\\')
    {
        return Err(format!(
            "programma non ammesso (atteso un nome senza separatori): {program}"
        ));
    }
    let mut args = Vec::new();
    if let Some(value) = request.get("args") {
        let list = value
            .as_array()
            .ok_or_else(|| "campo 'args' non è un array".to_string())?;
        for arg in list {
            args.push(
                arg.as_str()
                    .ok_or_else(|| "argomenti 'args' non stringa".to_string())?
                    .to_string(),
            );
        }
    }
    // Runner condiviso: gruppo di processi, timeout, stdout limitato e
    // pipe chiuse in modo limitato (prima un discendente che teneva
    // aperta stdout bloccava per sempre `reader.join()`).
    let output =
        oxi_build::process::run(program, &args, state.sandbox_root.as_deref(), SPAWN_TIMEOUT)
            .map_err(|error| format!("avvio programma {program} fallito: {error}"))?;
    if output.timed_out {
        return Err(format!(
            "programma {program} terminato per timeout ({} s)",
            SPAWN_TIMEOUT.as_secs()
        ));
    }
    Ok(json!({
        "status": output.status,
        "stdout": lossy_capped(output.stdout.as_bytes(), MAX_SPAWN_BYTES),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{Manifest, PluginCommand};

    /// Legge tutta la richiesta HTTP (header + `Content-Length` byte di
    /// corpo) prima che il server finto risponda e chiuda: con una sola
    /// `read`, sotto carico il corpo poteva arrivare dopo, restare non
    /// letto e far mandare al kernel un RST alla chiusura (il client
    /// vedeva «connection reset» invece della risposta).
    fn read_full_request(stream: &mut std::net::TcpStream) {
        use std::io::Read;
        let mut data = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            if let Some(end) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&data[..end]).to_ascii_lowercase();
                let length = head
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length:"))
                    .and_then(|value| value.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                if data.len() >= end + 4 + length {
                    return;
                }
            }
            match stream.read(&mut chunk) {
                Ok(0) | Err(_) => return,
                Ok(read) => data.extend_from_slice(&chunk[..read]),
            }
        }
    }

    fn manifest() -> Manifest {
        Manifest::builtin(
            "test.echo",
            "Echo",
            vec![PluginCommand {
                id: "echo".into(),
                title: "Echo".into(),
                description: String::new(),
                takes_selection: false,
            }],
            vec![],
        )
    }

    fn echo_wat(log_text: &str) -> String {
        let response = r#"{"ok":true,"result":42}"#;
        let data = response.replace('"', "\\\"");
        let log = log_text.replace('"', "\\\"");
        format!(
            r#"(module
                (import "oxipad" "log" (func $log (param i32 i32)))
                (memory (export "memory") 1)
                (data (i32.const 0) "{data}")
                (data (i32.const 100) "{log}")
                (func (export "oxipad_abi") (result i32) i32.const 1)
                (func (export "oxipad_alloc") (param i32) (result i32) i32.const 4096)
                (func (export "oxipad_call") (param i32 i32) (result i64)
                    i32.const 100
                    i32.const {log_len}
                    call $log
                    i64.const {len})
            )"#,
            len = response.len(),
            log_len = log_text.len(),
        )
    }

    #[test]
    fn calls_a_wasm_plugin_and_collects_logs() {
        let runtime = PluginRuntime::from_parts(manifest(), echo_wat("ciao").as_bytes()).unwrap();
        let call = runtime.call("echo", json!({"text": "x"})).unwrap();
        assert_eq!(call.result, json!(42));
        assert_eq!(call.logs, vec!["ciao"]);
    }

    /// Carica il plugin di prova firmato (`samples/hello-plugin`)
    /// con verifica Ed25519 e chiama entrambi i comandi. Gated:
    /// richiede `OXIPAD_SAMPLE_PLUGIN_DIR` + `OXIPAD_PLUGIN_PUBKEY`,
    /// altrimenti si salta (CI ermetica).
    #[test]
    fn sample_plugin_wasm_loads_when_present() {
        let Ok(dir) = std::env::var("OXIPAD_SAMPLE_PLUGIN_DIR") else {
            eprintln!("SKIP: OXIPAD_SAMPLE_PLUGIN_DIR non impostata");
            return;
        };
        let Ok(pubkey) = std::env::var("OXIPAD_PLUGIN_PUBKEY") else {
            eprintln!("SKIP: OXIPAD_PLUGIN_PUBKEY non impostata");
            return;
        };
        let verifier = crate::Verifier::from_hex(&pubkey).unwrap();
        let bundle = crate::PluginBundle::load(&dir, &verifier).unwrap();
        assert_eq!(bundle.manifest.id, "example.hello");
        let runtime = PluginRuntime::new(&bundle).unwrap();
        let hello = runtime.call("hello", json!({"text": ""})).unwrap();
        assert_eq!(
            hello.result.get("output").and_then(|v| v.as_str()),
            Some("Ciao da Hello!")
        );
        let echo = runtime
            .call("echo", json!({"text": "roundtrip-check"}))
            .unwrap();
        assert_eq!(
            echo.result.get("replacement").and_then(|v| v.as_str()),
            Some("roundtrip-check")
        );
    }

    fn capability_wat() -> String {
        let no = r#"{"ok":true,"result":false}"#.replace('"', "\\\"");
        let yes = r#"{"ok":true,"result":true}"#.replace('"', "\\\"");
        let no_len = r#"{"ok":true,"result":false}"#.len();
        let yes_len = r#"{"ok":true,"result":true}"#.len();
        let yes_packed = ((64u64 << 32) | yes_len as u64) as i64;
        format!(
            r#"(module
                (import "oxipad" "has_capability" (func $cap (param i32 i32) (result i32)))
                (memory (export "memory") 1)
                (data (i32.const 0) "{no}")
                (data (i32.const 64) "{yes}")
                (data (i32.const 128) "net")
                (func (export "oxipad_abi") (result i32) i32.const 1)
                (func (export "oxipad_alloc") (param i32) (result i32) i32.const 4096)
                (func (export "oxipad_call") (param i32 i32) (result i64)
                    i32.const 128
                    i32.const 3
                    call $cap
                    i32.const 0
                    i32.ne
                    (if (result i64)
                        (then i64.const {yes_packed})
                        (else i64.const {no_len}))))
            "#
        )
    }

    #[test]
    fn capability_is_visible_only_when_declared() {
        let mut with_net = manifest();
        with_net.capabilities.push(crate::manifest::Capability::Net);
        let without = PluginRuntime::from_parts(manifest(), capability_wat().as_bytes()).unwrap();
        assert_eq!(
            without.call("echo", json!({})).unwrap().result,
            json!(false)
        );
        let with = PluginRuntime::from_parts(with_net, capability_wat().as_bytes()).unwrap();
        assert_eq!(with.call("echo", json!({})).unwrap().result, json!(true));
    }

    #[test]
    fn network_import_cannot_be_instantiated() {
        let wat = r#"(module
            (import "oxipad" "net_fetch" (func (param i32 i32) (result i32)))
            (memory (export "memory") 1)
            (func (export "oxipad_abi") (result i32) i32.const 1)
            (func (export "oxipad_alloc") (param i32) (result i32) i32.const 4096)
            (func (export "oxipad_call") (param i32 i32) (result i64) i64.const 0)
        )"#;
        let runtime = PluginRuntime::from_parts(manifest(), wat.as_bytes()).unwrap();
        assert!(runtime.call("echo", json!({})).is_err());
    }

    #[test]
    fn infinite_loop_is_stopped_by_fuel() {
        let wat = r#"(module
            (memory (export "memory") 1)
            (func (export "oxipad_abi") (result i32) i32.const 1)
            (func (export "oxipad_alloc") (param i32) (result i32) i32.const 4096)
            (func (export "oxipad_call") (param i32 i32) (result i64)
                (loop $loop br $loop)
                i64.const 0)
        )"#;
        let runtime = PluginRuntime::with_limits(
            manifest(),
            wat.as_bytes(),
            HostLimits {
                memory_bytes: 1024 * 1024,
                fuel: 10_000,
                ..HostLimits::default()
            },
        )
        .unwrap();
        assert!(runtime.call("echo", json!({})).is_err());
    }

    // --- ABI 2 -----------------------------------------------------------

    fn manifest_api2(capabilities: Vec<crate::manifest::Capability>) -> Manifest {
        let mut manifest = manifest();
        manifest.api = crate::manifest::API_VERSION_2;
        manifest.capabilities = capabilities;
        manifest
    }

    fn manifest_api3(capabilities: Vec<crate::manifest::Capability>) -> Manifest {
        let mut manifest = manifest();
        manifest.api = crate::manifest::API_VERSION_3;
        manifest.capabilities = capabilities;
        manifest
    }

    /// Come `abi2_wat` ma con `oxipad_abi` che dichiara il livello dato.
    fn abi_wat(api: u32, import: &str, request: &str) -> String {
        let escaped = request.replace('\\', "\\\\").replace('"', "\\\"");
        format!(
            r#"(module
                (import "oxipad" "{import}" (func $imp (param i32 i32) (result i64)))
                (memory (export "memory") 1)
                (data (i32.const 128) "{escaped}")
                (func (export "oxipad_abi") (result i32) i32.const {api})
                (func (export "oxipad_alloc") (param i32) (result i32) i32.const 4096)
                (func (export "oxipad_call") (param i32 i32) (result i64)
                    i32.const 128
                    i32.const {len}
                    call $imp)
            )"#,
            len = request.len(),
        )
    }

    fn run_abi(
        manifest: Manifest,
        limits: HostLimits,
        api: u32,
        import: &str,
        request: Value,
    ) -> Result<PluginCall, PluginError> {
        let wat = abi_wat(api, import, &request.to_string());
        let runtime = PluginRuntime::with_limits(manifest, wat.as_bytes(), limits).unwrap();
        runtime.call("echo", json!({}))
    }

    fn temp_sandbox(name: &str) -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("oxi-plugin-{name}-{}-{stamp}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn abi2_limits(root: &Path) -> HostLimits {
        HostLimits {
            sandbox_root: Some(root.to_path_buf()),
            allow_network: true,
            ..HostLimits::default()
        }
    }

    /// Modulo ABI 2 minimo: importa `import`, gli passa `request` e
    /// restituisce la risposta dell'host come risposta di `oxipad_call`.
    fn abi2_wat(import: &str, request: &str) -> String {
        let escaped = request.replace('\\', "\\\\").replace('"', "\\\"");
        format!(
            r#"(module
                (import "oxipad" "{import}" (func $imp (param i32 i32) (result i64)))
                (memory (export "memory") 1)
                (data (i32.const 128) "{escaped}")
                (func (export "oxipad_abi") (result i32) i32.const 2)
                (func (export "oxipad_alloc") (param i32) (result i32) i32.const 4096)
                (func (export "oxipad_call") (param i32 i32) (result i64)
                    i32.const 128
                    i32.const {len}
                    call $imp)
            )"#,
            len = request.len(),
        )
    }

    fn run_abi2(
        manifest: Manifest,
        limits: HostLimits,
        import: &str,
        request: Value,
    ) -> Result<PluginCall, PluginError> {
        let wat = abi2_wat(import, &request.to_string());
        let runtime = PluginRuntime::with_limits(manifest, wat.as_bytes(), limits).unwrap();
        runtime.call("echo", json!({}))
    }

    fn error_text(result: &Result<PluginCall, PluginError>) -> String {
        result.as_ref().unwrap_err().to_string()
    }

    #[test]
    fn abi2_fs_write_then_read_roundtrips_inside_sandbox() {
        let dir = temp_sandbox("fs-roundtrip");
        let manifest = manifest_api2(vec![crate::manifest::Capability::Fs]);
        let written = run_abi2(
            manifest.clone(),
            abi2_limits(&dir),
            "fs_write",
            json!({"path": "sub/nota.txt", "content": "ciao sandbox"}),
        )
        .unwrap()
        .result;
        assert_eq!(written.get("written").and_then(Value::as_u64), Some(12));
        assert_eq!(
            std::fs::read_to_string(dir.join("sub/nota.txt")).unwrap(),
            "ciao sandbox"
        );
        let read = run_abi2(
            manifest,
            abi2_limits(&dir),
            "fs_read",
            json!({"path": "sub/nota.txt"}),
        )
        .unwrap()
        .result;
        assert_eq!(
            read.get("content").and_then(Value::as_str),
            Some("ciao sandbox")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn abi2_fs_read_is_capped() {
        let dir = temp_sandbox("fs-cap");
        std::fs::write(dir.join("grande.txt"), "a".repeat(MAX_FS_BYTES + 4096)).unwrap();
        let manifest = manifest_api2(vec![crate::manifest::Capability::Fs]);
        let request = json!({"path": "grande.txt"}).to_string();
        let wat = abi2_wat("fs_read", &request).replace(
            "(memory (export \"memory\") 1)",
            "(memory (export \"memory\") 64)",
        );
        let runtime =
            PluginRuntime::with_limits(manifest, wat.as_bytes(), abi2_limits(&dir)).unwrap();
        let read = runtime.call("echo", json!({})).unwrap().result;
        let content = read.get("content").and_then(Value::as_str).unwrap();
        assert_eq!(content.len(), MAX_FS_BYTES);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn abi2_fs_rejects_symlink_escape_and_hardlinks() {
        let dir = temp_sandbox("fs-symlink");
        let outside = dir.parent().unwrap().join(format!(
            "oxipad-outside-{}-{}.txt",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(&outside, "segreto").unwrap();
        std::os::unix::fs::symlink(&outside, dir.join("link.txt")).unwrap();
        let manifest = manifest_api2(vec![crate::manifest::Capability::Fs]);
        let read = run_abi2(
            manifest.clone(),
            abi2_limits(&dir),
            "fs_read",
            json!({"path": "link.txt"}),
        );
        assert!(read.is_err(), "{read:?}");
        let write = run_abi2(
            manifest,
            abi2_limits(&dir),
            "fs_write",
            json!({"path": "link.txt", "content": "x"}),
        );
        assert!(write.is_err(), "{write:?}");
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), "segreto");
        let _ = std::fs::remove_file(&outside);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn abi2_fs_rejects_traversal_absolute_paths_and_missing_capability() {
        let dir = temp_sandbox("fs-traversal");
        let manifest = manifest_api2(vec![crate::manifest::Capability::Fs]);
        for request in [
            json!({"path": "../evil.txt", "content": "x"}),
            json!({"path": "/tmp/evil.txt", "content": "x"}),
            json!({"path": "sub/../../evil.txt", "content": "x"}),
        ] {
            let result = run_abi2(manifest.clone(), abi2_limits(&dir), "fs_write", request);
            assert!(error_text(&result).contains("sandbox"), "{result:?}");
        }
        assert!(!dir.parent().unwrap().join("evil.txt").exists());
        // Senza capability fs anche un percorso lecito è rifiutato.
        let denied = run_abi2(
            manifest_api2(vec![]),
            abi2_limits(&dir),
            "fs_read",
            json!({"path": "nota.txt"}),
        );
        assert!(error_text(&denied).contains("capability fs"), "{denied:?}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn abi2_http_get_requires_net_capability_and_allow_network() {
        use std::io::Write;
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            read_full_request(&mut stream);
            let body = "ciao http";
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
        });
        let url = format!("http://{address}/");
        let dir = temp_sandbox("http");

        let no_network = run_abi2(
            manifest_api2(vec![crate::manifest::Capability::Net]),
            HostLimits {
                sandbox_root: Some(dir.clone()),
                allow_network: false,
                ..HostLimits::default()
            },
            "http_get",
            json!({"url": url}),
        );
        assert!(error_text(&no_network).contains("rete"), "{no_network:?}");

        let no_capability = run_abi2(
            manifest_api2(vec![]),
            abi2_limits(&dir),
            "http_get",
            json!({"url": url}),
        );
        assert!(
            error_text(&no_capability).contains("capability net"),
            "{no_capability:?}"
        );

        let fetched = run_abi2(
            manifest_api2(vec![crate::manifest::Capability::Net]),
            abi2_limits(&dir),
            "http_get",
            json!({"url": url}),
        )
        .unwrap()
        .result;
        assert_eq!(fetched.get("status").and_then(Value::as_u64), Some(200));
        assert_eq!(
            fetched.get("body").and_then(Value::as_str),
            Some("ciao http")
        );
        server.join().unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn abi3_ai_chat_uses_host_template_and_requires_capability() {
        use std::io::Write;
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            read_full_request(&mut stream);
            let body = r#"{"message":{"role":"assistant","content":"risposta ai"}}"#;
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
        });
        let template = std::sync::Arc::new(oxi_ai::ChatRequest {
            provider: "ollama".to_string(),
            base_url: format!("http://{address}"),
            model: "llama3.2".to_string(),
            api_key: String::new(),
            system: String::new(),
            max_tokens: 4096,
            thinking: false,
            insecure_tls: false,
            messages: Vec::new(),
        });
        let limits = HostLimits {
            ai: Some(template),
            ..HostLimits::default()
        };
        // Senza capability `ai` dichiarata: rifiuto prima della rete.
        let denied = run_abi(
            manifest_api3(vec![]),
            limits.clone(),
            3,
            "ai_chat",
            json!({"prompt": "ciao"}),
        );
        assert!(error_text(&denied).contains("capability ai"), "{denied:?}");
        // Con capability ma senza template host: rifiuto esplicito.
        let unconfigured = run_abi(
            manifest_api3(vec![crate::manifest::Capability::Ai]),
            HostLimits::default(),
            3,
            "ai_chat",
            json!({"prompt": "ciao"}),
        );
        assert!(
            error_text(&unconfigured).contains("AI non configurata"),
            "{unconfigured:?}"
        );
        // Felice: il guest non vede mai chiave/base, solo il prompt.
        let answered = run_abi(
            manifest_api3(vec![crate::manifest::Capability::Ai]),
            limits,
            3,
            "ai_chat",
            json!({"prompt": "ciao"}),
        )
        .unwrap()
        .result;
        assert_eq!(
            answered.get("output").and_then(Value::as_str),
            Some("risposta ai")
        );
        server.join().unwrap();
    }

    #[test]
    fn abi3_ai_stream_begin_next_and_unknown_session() {
        use std::io::Write;
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            read_full_request(&mut stream);
            // Due righe NDJSON ollama, poi chiusura della connessione.
            let body = "{\"message\":{\"role\":\"assistant\",\"content\":\"ciao \"}}\n{\"message\":{\"role\":\"assistant\",\"content\":\"mondo\"},\"done\":true}\n";
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nConnection: close\r\n\r\n{}",
                body
            )
            .unwrap();
        });
        let template = std::sync::Arc::new(oxi_ai::ChatRequest {
            provider: "ollama".to_string(),
            base_url: format!("http://{address}"),
            model: "llama3.2".to_string(),
            api_key: String::new(),
            system: String::new(),
            max_tokens: 4096,
            thinking: false,
            insecure_tls: false,
            messages: Vec::new(),
        });
        let limits = HostLimits {
            ai: Some(template),
            ..HostLimits::default()
        };
        // Senza capability `ai`: rifiuto prima della rete.
        let denied = run_abi(
            manifest_api3(vec![]),
            limits.clone(),
            3,
            "ai_stream_begin",
            json!({"prompt": "ciao"}),
        );
        assert!(error_text(&denied).contains("capability ai"), "{denied:?}");
        // Sessione inesistente: errore esplicito, nessuna rete.
        let unknown = run_abi(
            manifest_api3(vec![crate::manifest::Capability::Ai]),
            limits.clone(),
            3,
            "ai_stream_next",
            json!({"session": 99}),
        );
        assert!(error_text(&unknown).contains("sessione"), "{unknown:?}");
        // Guest su misura: begin (risultato ignorato, il primo id di
        // una sessione fresca è 1), poi next con {"session":1} e
        // restituzione del risultato impacchettato di next.
        let begin_request = r#"{"prompt":"ciao"}"#;
        let next_request = r#"{"session":1}"#;
        let begin_escaped = begin_request.replace('\\', "\\\\").replace('"', "\\\"");
        let next_escaped = next_request.replace('\\', "\\\\").replace('"', "\\\"");
        let wat = format!(
            r#"(module
                (import "oxipad" "ai_stream_begin" (func $begin (param i32 i32) (result i64)))
                (import "oxipad" "ai_stream_next" (func $next (param i32 i32) (result i64)))
                (memory (export "memory") 1)
                (data (i32.const 128) "{begin_escaped}")
                (data (i32.const 256) "{next_escaped}")
                (func (export "oxipad_abi") (result i32) i32.const 3)
                (func (export "oxipad_alloc") (param i32) (result i32) i32.const 4096)
                (func (export "oxipad_call") (param i32 i32) (result i64)
                    i32.const 128
                    i32.const {begin_len}
                    call $begin
                    drop
                    i32.const 256
                    i32.const {next_len}
                    call $next)
            )"#,
            begin_len = begin_request.len(),
            next_len = next_request.len(),
        );
        let runtime = PluginRuntime::with_limits(
            manifest_api3(vec![crate::manifest::Capability::Ai]),
            wat.as_bytes(),
            limits,
        )
        .unwrap();
        let streamed = runtime.call("echo", json!({})).unwrap().result;
        let text = streamed
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or_default();
        assert!(text.contains("ciao"), "{streamed:?}");
        assert_eq!(
            streamed.get("done").and_then(Value::as_bool),
            Some(true),
            "{streamed:?}"
        );
        server.join().unwrap();
    }

    #[test]
    fn abi2_module_importing_ai_chat_is_refused() {
        let refused = run_abi(
            manifest_api2(vec![crate::manifest::Capability::Ai]),
            HostLimits::default(),
            2,
            "ai_chat",
            json!({"prompt": "ciao"}),
        );
        assert!(refused.is_err(), "{refused:?}");
    }

    #[test]
    fn abi2_spawn_echo_works_and_requires_process_capability() {
        let dir = temp_sandbox("spawn");
        let ran = run_abi2(
            manifest_api2(vec![crate::manifest::Capability::Process]),
            abi2_limits(&dir),
            "spawn",
            json!({"program": "echo", "args": ["ciao processo"]}),
        )
        .unwrap()
        .result;
        assert_eq!(ran.get("status").and_then(Value::as_i64), Some(0));
        assert!(
            ran.get("stdout")
                .and_then(Value::as_str)
                .unwrap()
                .contains("ciao processo"),
            "{ran:?}"
        );

        let denied = run_abi2(
            manifest_api2(vec![]),
            abi2_limits(&dir),
            "spawn",
            json!({"program": "echo", "args": ["ciao"]}),
        );
        assert!(
            error_text(&denied).contains("capability process"),
            "{denied:?}"
        );

        let with_path = run_abi2(
            manifest_api2(vec![crate::manifest::Capability::Process]),
            abi2_limits(&dir),
            "spawn",
            json!({"program": "/bin/echo", "args": ["ciao"]}),
        );
        assert!(
            error_text(&with_path).contains("senza separatori"),
            "{with_path:?}"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn abi1_module_importing_abi2_functions_is_refused() {
        let dir = temp_sandbox("abi1-refused");
        let wat =
            abi2_wat("fs_read", r#"{"path":"nota.txt"}"#).replace("i32.const 2)", "i32.const 1)");
        // Manifest api=1: gli import ABI 2 non sono collegati, il
        // modulo non si istanzia (comportamento ABI 1 invariato).
        let runtime =
            PluginRuntime::with_limits(manifest(), wat.as_bytes(), abi2_limits(&dir)).unwrap();
        assert!(runtime.call("echo", json!({})).is_err());
        // Manifest api=2 ma guest che dichiara ABI 1: rifiutato dal
        // controllo di versione.
        let runtime = PluginRuntime::with_limits(
            manifest_api2(vec![crate::manifest::Capability::Fs]),
            wat.as_bytes(),
            abi2_limits(&dir),
        )
        .unwrap();
        assert!(runtime.call("echo", json!({})).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
