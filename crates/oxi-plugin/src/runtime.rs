//! Runtime WASM dei plugin: `wasmi`, memoria/fuel limitati, capability.

use std::collections::HashSet;

use serde_json::{Value, json};
use wasmi::{
    Caller, Config, Engine, Extern, Linker, Module, Store, StoreLimits, StoreLimitsBuilder,
};

use crate::manifest::{Capability, Manifest};
use crate::{PluginBundle, PluginError};

/// Limiti di sicurezza di una chiamata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostLimits {
    pub memory_bytes: usize,
    pub fuel: u64,
}

impl Default for HostLimits {
    fn default() -> Self {
        Self {
            memory_bytes: 64 * 1024 * 1024,
            fuel: 20_000_000,
        }
    }
}

/// Risultato di una chiamata: JSON del plugin e log raccolti.
#[derive(Debug, Clone, PartialEq)]
pub struct PluginCall {
    pub result: Value,
    pub logs: Vec<String>,
}

struct HostState {
    capabilities: HashSet<Capability>,
    logs: Vec<String>,
    limits: StoreLimits,
}

/// Plugin compilato, pronto per chiamate isolate.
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
                limits: StoreLimitsBuilder::new()
                    .memory_size(self.limits.memory_bytes)
                    .build(),
            },
        );
        store.limiter(|state| &mut state.limits);
        store
            .set_fuel(self.limits.fuel)
            .map_err(|error| PluginError::Runtime(error.to_string()))?;

        let mut linker = Linker::new(&self.engine);
        add_host_functions(&mut linker)?;
        let instance = linker
            .instantiate_and_start(&mut store, &self.module)
            .map_err(|error| PluginError::Runtime(error.to_string()))?;

        let abi = instance
            .get_typed_func::<(), i32>(&store, "oxipad_abi")
            .map_err(|_| PluginError::Protocol("manca oxipad_abi".into()))?
            .call(&mut store, ())
            .map_err(|error| PluginError::Runtime(error.to_string()))?;
        if abi != crate::manifest::API_VERSION as i32 {
            return Err(PluginError::Protocol(format!(
                "ABI {abi} non supportata (attesa {})",
                crate::manifest::API_VERSION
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

fn add_host_functions(linker: &mut Linker<HostState>) -> Result<(), PluginError> {
    linker
        .func_wrap(
            "oxipad",
            "log",
            |mut caller: Caller<'_, HostState>, pointer: i32, length: i32| {
                let message = read_guest(&caller, pointer, length)?;
                caller.data_mut().logs.push(message);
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
                let name = read_guest(&caller, pointer, length)?;
                let granted = caller
                    .data()
                    .capabilities
                    .iter()
                    .any(|cap| cap.as_str() == name);
                Ok(i32::from(granted))
            },
        )
        .map_err(|error| PluginError::Runtime(error.to_string()))?;
    Ok(())
}

fn read_guest(
    caller: &Caller<'_, HostState>,
    pointer: i32,
    length: i32,
) -> Result<String, wasmi::Error> {
    if pointer < 0 || !(0..=1024 * 1024).contains(&length) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{Manifest, PluginCommand};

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
            },
        )
        .unwrap();
        assert!(runtime.call("echo", json!({})).is_err());
    }
}
