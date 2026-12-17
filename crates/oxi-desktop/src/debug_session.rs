//! Debugger integrato basato su DAP (Debug Adapter Protocol).
//!
//! Avvia un adattatore esterno (`debugpy`, `dlv dap`, `lldb-dap` oppure un
//! comando scelto con `OXIPAD_DAP_COMMAND`), gestisce breakpoint, call
//! stack, scope/variabili e i comandi di esecuzione. L'interfaccia vive nella
//! scheda Debug del pannello Build.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use crate::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DebugFrame {
    pub id: u64,
    pub name: String,
    pub path: Option<PathBuf>,
    pub line: u64,
    pub column: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DebugVariable {
    pub name: String,
    pub value: String,
    pub type_name: String,
    pub reference: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DebugScope {
    pub name: String,
    pub variables: Vec<DebugVariable>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DebugThread {
    pub id: u64,
    pub name: String,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct DebugSnapshot {
    pub thread_id: u64,
    pub threads: Vec<DebugThread>,
    pub frames: Vec<DebugFrame>,
    pub scopes: Vec<DebugScope>,
}

pub(crate) struct DebugSessionState {
    pub client: Arc<Mutex<oxi_dap::DapClient>>,
    pub adapter: String,
    pub stop: Arc<AtomicBool>,
    pub output: String,
    pub running: bool,
    pub terminated: bool,
    pub stopped_thread: Option<u64>,
    pub frames: Vec<DebugFrame>,
    pub selected_frame: Option<usize>,
    pub scopes: Vec<DebugScope>,
    pub expanded_variables: std::collections::HashMap<u64, Vec<DebugVariable>>,
    pub threads: Vec<DebugThread>,
    pub selected_thread: Option<u64>,
    pub watches: Vec<(String, String)>,
    pub status: String,
}

#[derive(Debug)]
struct DebugLaunch {
    program: String,
    args: Vec<String>,
    cwd: PathBuf,
    arguments: Value,
    label: String,
}

fn find_in_path(program: &str) -> bool {
    if program.contains('/') || program.contains('\\') {
        return Path::new(program).is_file();
    }
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(program).is_file()))
}

fn first_adapter(candidates: &[&'static str]) -> Option<&'static str> {
    candidates
        .iter()
        .copied()
        .find(|program| find_in_path(program))
}

fn cargo_package_name(root: &Path) -> Option<String> {
    let text = fs::read_to_string(root.join("Cargo.toml")).ok()?;
    let mut in_package = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_package = trimmed == "[package]";
            continue;
        }
        if in_package
            && let Some(rest) = trimmed.strip_prefix("name")
            && let Some((_, value)) = rest.split_once('=')
        {
            let name = value.trim().trim_matches('"').trim_matches('\'');
            if !name.is_empty() {
                return Some(name.to_string());
            }
        }
    }
    None
}

fn executable_candidates(directory: &Path, stem: &str) -> Vec<PathBuf> {
    let names = if cfg!(windows) {
        vec![format!("{stem}.exe"), stem.to_string()]
    } else {
        vec![stem.to_string()]
    };
    let mut out = Vec::new();
    for name in names {
        out.push(directory.join(&name));
        out.push(directory.join("build").join(&name));
        out.push(directory.join("bin").join(&name));
    }
    out
}

fn debug_program_for(path: &Path, extension: &str) -> Result<PathBuf, String> {
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if extension == "rs" {
        let mut package = None;
        for ancestor in directory.ancestors() {
            if ancestor.join("Cargo.toml").is_file()
                && let Some(name) = cargo_package_name(ancestor)
            {
                package = Some((ancestor.to_path_buf(), name));
                break;
            }
        }
        let Some((package_root, name)) = package else {
            return Err("Cargo.toml con [package] non trovato per il progetto Rust".to_string());
        };
        // In un workspace il target dir è alla radice del workspace, non
        // necessariamente accanto al Cargo.toml del membro.
        for ancestor in package_root.ancestors() {
            let candidates = executable_candidates(&ancestor.join("target").join("debug"), &name);
            if let Some(found) = candidates.into_iter().find(|candidate| candidate.is_file()) {
                return Ok(found);
            }
        }
        return Err(format!(
            "binario non trovato in target/debug: esegui prima Build (F7) per {name}"
        ));
    }
    let stem = path.file_stem().and_then(OsStr::to_str).unwrap_or_default();
    let candidates = executable_candidates(directory, stem);
    if let Some(found) = candidates.iter().find(|candidate| candidate.is_file()) {
        return Ok(found.clone());
    }
    Err(format!(
        "binario debug non trovato per {stem}: compila prima il progetto (F7)"
    ))
}

fn python_has_debugpy() -> bool {
    std::process::Command::new("python3")
        .args(["-c", "import debugpy"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn debug_config(path: &Path) -> Option<Value> {
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    for ancestor in directory.ancestors() {
        let file = ancestor.join(".oxipad").join("debug.json");
        if !file.is_file() {
            continue;
        }
        let Ok(text) = fs::read_to_string(&file) else {
            return None;
        };
        return serde_json::from_str::<Value>(&text).ok();
    }
    None
}

fn merge_launch_config(launch: &mut DebugLaunch, config: Option<&Value>) {
    let Some(Value::Object(object)) = config else {
        return;
    };
    let Some(arguments) = launch.arguments.as_object_mut() else {
        return;
    };
    if let Some(Value::Object(overrides)) = object.get("launch") {
        for (key, value) in overrides {
            arguments.insert(key.clone(), value.clone());
        }
    }
    for (key, value) in object {
        if key == "adapter" || key == "launch" {
            continue;
        }
        arguments.insert(key.clone(), value.clone());
    }
}

fn adapter_command(command: &str) -> Option<(String, Vec<String>)> {
    let mut parts = command.split_whitespace();
    let program = parts.next()?.to_string();
    Some((program, parts.map(str::to_string).collect()))
}

fn launch_for(path: &Path, config: Option<&Value>) -> Result<DebugLaunch, String> {
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    let path_text = path.display().to_string();
    let directory_text = directory.display().to_string();
    if let Ok(command) = std::env::var("OXIPAD_DAP_COMMAND") {
        let mut parts = command.split_whitespace();
        let Some(program) = parts.next() else {
            return Err("OXIPAD_DAP_COMMAND è vuoto".to_string());
        };
        let args: Vec<String> = parts.map(str::to_string).collect();
        let arguments = std::env::var("OXIPAD_DAP_LAUNCH")
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .unwrap_or_else(|| json!({"program": path_text, "cwd": directory_text}));
        let mut launch = DebugLaunch {
            program: program.to_string(),
            args,
            cwd: directory,
            arguments,
            label: format!("DAP personalizzato ({program})"),
        };
        merge_launch_config(&mut launch, config);
        return Ok(launch);
    }
    if let Some(adapter) = config
        .and_then(|config| config.get("adapter"))
        .and_then(Value::as_str)
        && let Some((program, args)) = adapter_command(adapter)
    {
        let mut launch = DebugLaunch {
            program: program.clone(),
            args,
            cwd: directory,
            arguments: json!({"program": path_text, "cwd": directory_text}),
            label: format!("DAP configurato ({program})"),
        };
        merge_launch_config(&mut launch, config);
        return Ok(launch);
    }
    let extension = path
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let mut launch = match extension.as_str() {
        "py" | "pyw" => {
            if !python_has_debugpy() {
                return Err(
                    "debugpy non installato: esegui `pip install debugpy` (o imposta OXIPAD_DAP_COMMAND)"
                        .to_string(),
                );
            }
            DebugLaunch {
                program: "python3".to_string(),
                args: vec!["-m".to_string(), "debugpy.adapter".to_string()],
                cwd: directory,
                arguments: json!({
                    "program": path_text,
                    "cwd": directory_text,
                    "console": "internalConsole",
                    "justMyCode": true
                }),
                label: "debugpy (Python)".to_string(),
            }
        }
        "go" => {
            if !find_in_path("dlv") {
                return Err(
                    "dlv non installato: esegui `go install github.com/go-delve/delve/cmd/dlv@latest`"
                        .to_string(),
                );
            }
            DebugLaunch {
                program: "dlv".to_string(),
                args: vec!["dap".to_string()],
                cwd: directory,
                arguments: json!({
                    "mode": "debug",
                    "program": directory_text,
                    "cwd": directory_text,
                    "stopOnEntry": false
                }),
                label: "delve (Go)".to_string(),
            }
        }
        "c" | "cc" | "cp" | "cpp" | "cxx" | "c++" | "h" | "hh" | "hpp" | "hxx" | "h++" | "rs" => {
            let adapter = first_adapter(&["lldb-dap", "lldb-vscode"]).ok_or_else(|| {
                "lldb-dap non trovato: installa lldb/LLVM (pacchetto lldb)".to_string()
            })?;
            let program = debug_program_for(path, &extension)?;
            DebugLaunch {
                program: adapter.to_string(),
                args: Vec::new(),
                cwd: directory,
                arguments: json!({
                    "program": program.display().to_string(),
                    "cwd": directory_text,
                    "args": []
                }),
                label: format!("{adapter} ({extension})"),
            }
        }
        _ => {
            return Err(format!(
                "nessun adattatore DAP configurato per .{extension}; imposta OXIPAD_DAP_COMMAND e OXIPAD_DAP_LAUNCH (o .oxipad/debug.json con adapter)"
            ));
        }
    };
    merge_launch_config(&mut launch, config);
    Ok(launch)
}

fn breakpoints_file(root: &Path) -> PathBuf {
    root.join(".oxipad").join("breakpoints.json")
}

/// Carica i breakpoint del progetto attivo una volta per radice.
pub(crate) fn load_breakpoints(state: &mut State) {
    let Some(path) = active_path(state) else {
        return;
    };
    let root = project_directory(&path);
    if state.debug_breakpoints_root.as_deref() == Some(root.as_path()) {
        return;
    }
    state.debug_breakpoints_root = Some(root.clone());
    state.debug_breakpoints.clear();
    state.debug_breakpoint_conditions.clear();
    state.debug_breakpoint_logs.clear();
    let Ok(text) = fs::read_to_string(breakpoints_file(&root)) else {
        return;
    };
    let Ok(Value::Object(object)) = serde_json::from_str::<Value>(&text) else {
        return;
    };
    for (path_text, value) in object {
        let path = PathBuf::from(&path_text);
        let key = path.canonicalize().unwrap_or(path);
        let Some(items) = value.as_array() else {
            continue;
        };
        for item in items {
            if let Some(line) = item.as_u64() {
                state
                    .debug_breakpoints
                    .entry(key.clone())
                    .or_default()
                    .insert(line);
            } else if let Value::Object(object) = item {
                let Some(line) = object.get("line").and_then(Value::as_u64) else {
                    continue;
                };
                state
                    .debug_breakpoints
                    .entry(key.clone())
                    .or_default()
                    .insert(line);
                if let Some(condition) = object
                    .get("condition")
                    .and_then(Value::as_str)
                    .filter(|value| !value.is_empty())
                {
                    state
                        .debug_breakpoint_conditions
                        .insert((key.clone(), line), condition.to_string());
                }
                if let Some(log_message) = object
                    .get("logMessage")
                    .and_then(Value::as_str)
                    .filter(|value| !value.is_empty())
                {
                    state
                        .debug_breakpoint_logs
                        .insert((key.clone(), line), log_message.to_string());
                }
            }
        }
    }
}

/// Salva i breakpoint del progetto in `.oxipad/breakpoints.json`.
pub(crate) fn save_breakpoints(state: &State) {
    let Some(root) = state
        .debug_breakpoints_root
        .clone()
        .or_else(|| active_path(state).map(|path| project_directory(&path)))
    else {
        return;
    };
    let mut map = serde_json::Map::new();
    for path in state.debug_breakpoints.keys() {
        let payload = breakpoint_payload(state, path);
        if !payload.is_empty() {
            map.insert(path.display().to_string(), Value::Array(payload));
        }
    }
    let file = breakpoints_file(&root);
    if let Some(parent) = file.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(bytes) = serde_json::to_vec_pretty(&Value::Object(map)) {
        let _ = crate::write_atomic(&file, &bytes);
    }
}

fn breakpoint_payload(state: &State, path: &Path) -> Vec<Value> {
    state
        .debug_breakpoints
        .get(path)
        .map(|lines| {
            lines
                .iter()
                .map(|&line| {
                    let mut object = serde_json::Map::new();
                    object.insert("line".to_string(), json!(line + 1));
                    if let Some(condition) = state
                        .debug_breakpoint_conditions
                        .get(&(path.to_path_buf(), line))
                        .filter(|value| !value.is_empty())
                    {
                        object.insert("condition".to_string(), json!(condition));
                    }
                    if let Some(log_message) = state
                        .debug_breakpoint_logs
                        .get(&(path.to_path_buf(), line))
                        .filter(|value| !value.is_empty())
                    {
                        object.insert("logMessage".to_string(), json!(log_message));
                    }
                    Value::Object(object)
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn sync_editor_breakpoints(state: &mut State) {
    load_breakpoints(state);
    let Some(tab) = state.active() else {
        return;
    };
    let Some(path) = active_path(state) else {
        return;
    };
    let key = path.canonicalize().unwrap_or(path);
    let lines = state
        .debug_breakpoints
        .get(&key)
        .cloned()
        .unwrap_or_default();
    if let Some(editor) = state.documents.get_mut(&tab)
        && editor.breakpoints() != &lines
    {
        editor.set_breakpoints(lines);
    }
}

/// Invia al server i breakpoint correnti di un file (condizioni e logpoint
/// inclusi).
pub(crate) fn notify_breakpoints_changed(state: &mut State, key: &Path) -> Task<Msg> {
    let Some(session) = state.debug_session.as_ref() else {
        return Task::none();
    };
    if session.terminated {
        return Task::none();
    }
    let client = Arc::clone(&session.client);
    let path_text = key.display().to_string();
    let payload = breakpoint_payload(state, key);
    Task::perform(
        async move {
            let result = tokio::task::spawn_blocking(move || {
                let mut guard = client
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                guard
                    .request(
                        "setBreakpoints",
                        json!({
                            "source": {"path": path_text},
                            "breakpoints": payload
                        }),
                        Duration::from_secs(5),
                    )
                    .map(|_| ())
            })
            .await
            .unwrap_or_else(|error| Err(oxi_dap::DapError::Protocol(error.to_string())));
            result.map_err(|error| error.to_string())
        },
        Msg::DapActionDone,
    )
}

pub(crate) fn start(state: &mut State) -> Task<Msg> {
    if state
        .debug_session
        .as_ref()
        .is_some_and(|session| !session.terminated)
    {
        state.status = "Debug già in corso".to_string();
        return ensure_build_panel(state);
    }
    let Some(path) = active_path(state) else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    let config = debug_config(&path);
    let launch = match launch_for(&path, config.as_ref()) {
        Ok(launch) => launch,
        Err(error) => {
            if error.contains("binario non trovato") || error.contains("binario debug non trovato")
            {
                state.debug_after_build = true;
                state.status = format!("Debug: {error} — avvio Build, poi debug");
                return start_build_mode(state, BuildMode::Build);
            }
            state.status = format!("Debug: {error}");
            return Task::none();
        }
    };
    let client = match oxi_dap::DapClient::spawn(&launch.program, &launch.args, Some(&launch.cwd)) {
        Ok(client) => client,
        Err(error) => {
            state.status = format!("Debug: {error}");
            return Task::none();
        }
    };
    let client = Arc::new(Mutex::new(client));
    let stop = Arc::new(AtomicBool::new(false));
    state.debug_session = Some(DebugSessionState {
        client: Arc::clone(&client),
        adapter: launch.label.clone(),
        stop: Arc::clone(&stop),
        output: format!("$ debug {} — {}\n", path.display(), launch.label),
        running: false,
        terminated: false,
        stopped_thread: None,
        frames: Vec::new(),
        selected_frame: None,
        scopes: Vec::new(),
        expanded_variables: std::collections::HashMap::new(),
        threads: Vec::new(),
        selected_thread: None,
        watches: Vec::new(),
        status: "Avvio debugger…".to_string(),
    });
    state.build_tab = 4;
    state.status = format!("Debug: avvio {}", launch.label);
    let breakpoints: Vec<(PathBuf, Vec<Value>)> = state
        .debug_breakpoints
        .keys()
        .map(|path| (path.clone(), breakpoint_payload(state, path)))
        .collect();
    let (sender, receiver) = futures::channel::mpsc::unbounded::<Msg>();
    let thread_client = Arc::clone(&client);
    let thread_stop = Arc::clone(&stop);
    let label = launch.label.clone();
    let launch_arguments = launch.arguments.clone();
    std::thread::spawn(move || {
        let init = {
            let mut guard = thread_client
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.request(
                "initialize",
                json!({
                    "clientID": "oxipad",
                    "clientName": "OxiPad",
                    "adapterID": "oxipad",
                    "linesStartAt1": true,
                    "columnsStartAt1": true,
                    "pathFormat": "path",
                    "supportsRunInTerminalRequest": false
                }),
                Duration::from_secs(10),
            )
        };
        let setup = match init {
            Ok(_) => {
                let mut guard = thread_client
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if let Err(error) = guard.send("launch", launch_arguments) {
                    Err(error)
                } else {
                    for (path, breakpoint_list) in &breakpoints {
                        let _ = guard.send(
                            "setBreakpoints",
                            json!({
                                "source": {"path": path.display().to_string()},
                                "breakpoints": breakpoint_list
                            }),
                        );
                    }
                    let _ = guard.send("configurationDone", json!({}));
                    Ok(())
                }
            }
            Err(error) => Err(error),
        };
        let failed = setup.is_err();
        let _ = sender.unbounded_send(Msg::DapLaunched(
            label,
            setup.map_err(|error| error.to_string()),
        ));
        if failed {
            thread_stop.store(true, Ordering::Relaxed);
            return;
        }
        while !thread_stop.load(Ordering::Relaxed) {
            let messages = {
                let mut guard = thread_client
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                guard.take_messages(Duration::from_millis(100))
            };
            let mut terminated = false;
            for message in messages {
                if message.get("type").and_then(Value::as_str) == Some("event")
                    && matches!(
                        message.get("event").and_then(Value::as_str),
                        Some("terminated" | "exited")
                    )
                {
                    terminated = true;
                }
                if sender.unbounded_send(Msg::DapEvent(message)).is_err() {
                    thread_stop.store(true, Ordering::Relaxed);
                    break;
                }
            }
            if terminated {
                break;
            }
            let closed = thread_client
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .is_closed();
            if closed {
                break;
            }
        }
    });
    let panel = ensure_build_panel(state);
    state.build_tab = 4;
    Task::batch([panel, Task::stream(receiver)])
}

pub(crate) fn stop(state: &mut State) -> Task<Msg> {
    let Some(session) = state.debug_session.take() else {
        state.status = "Nessun debug in esecuzione".to_string();
        return Task::none();
    };
    session.stop.store(true, Ordering::Relaxed);
    if let Ok(mut client) = session.client.lock() {
        client.shutdown();
    }
    state.status = format!("Debug: terminato ({})", session.adapter);
    Task::none()
}

fn run_command(state: &mut State, command: &'static str) -> Task<Msg> {
    let Some(session) = state.debug_session.as_mut() else {
        state.status = "Nessun debug in esecuzione".to_string();
        return Task::none();
    };
    if session.terminated {
        state.status = "Debug terminato".to_string();
        return Task::none();
    }
    let Some(thread_id) = session.stopped_thread else {
        state.status = "Debug: il programma non è fermo".to_string();
        return Task::none();
    };
    session.running = true;
    session.frames.clear();
    session.scopes.clear();
    session.selected_frame = None;
    session.status = "In esecuzione".to_string();
    let client = Arc::clone(&session.client);
    Task::perform(
        async move {
            let result = tokio::task::spawn_blocking(move || {
                let mut guard = client
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                guard
                    .request(
                        command,
                        json!({"threadId": thread_id}),
                        Duration::from_secs(5),
                    )
                    .map(|_| ())
            })
            .await
            .unwrap_or_else(|error| Err(oxi_dap::DapError::Protocol(error.to_string())));
            result.map_err(|error| error.to_string())
        },
        Msg::DapActionDone,
    )
}

pub(crate) fn continue_(state: &mut State) -> Task<Msg> {
    run_command(state, "continue")
}

pub(crate) fn step(state: &mut State, command: &'static str) -> Task<Msg> {
    run_command(state, command)
}

fn parse_frame(frame: &Value) -> Option<DebugFrame> {
    let id = frame.get("id")?.as_u64()?;
    Some(DebugFrame {
        id,
        name: frame
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("?")
            .to_string(),
        path: frame
            .get("source")
            .and_then(|source| source.get("path"))
            .and_then(Value::as_str)
            .map(PathBuf::from),
        line: frame.get("line").and_then(Value::as_u64).unwrap_or(1),
        column: frame.get("column").and_then(Value::as_u64).unwrap_or(1),
    })
}

fn parse_variables(body: &Value) -> Vec<DebugVariable> {
    body.get("variables")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .take(200)
                .map(|variable| DebugVariable {
                    name: variable
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    value: variable
                        .get("value")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    type_name: variable
                        .get("type")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    reference: variable
                        .get("variablesReference")
                        .and_then(Value::as_u64)
                        .unwrap_or(0),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn fetch_scopes(client: &Arc<Mutex<oxi_dap::DapClient>>, frame_id: u64) -> Vec<DebugScope> {
    let mut guard = client
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Ok(body) = guard.request(
        "scopes",
        json!({"frameId": frame_id}),
        Duration::from_secs(5),
    ) else {
        return Vec::new();
    };
    let mut scopes = Vec::new();
    if let Some(items) = body.get("scopes").and_then(Value::as_array) {
        for scope in items {
            let name = scope
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("scope")
                .to_string();
            let reference = scope
                .get("variablesReference")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let variables = if reference > 0 {
                guard
                    .request(
                        "variables",
                        json!({"variablesReference": reference}),
                        Duration::from_secs(5),
                    )
                    .map(|body| parse_variables(&body))
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            scopes.push(DebugScope { name, variables });
        }
    }
    scopes
}

fn fetch_variables(
    client: &Arc<Mutex<oxi_dap::DapClient>>,
    reference: u64,
) -> Result<Vec<DebugVariable>, String> {
    let mut guard = client
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard
        .request(
            "variables",
            json!({"variablesReference": reference}),
            Duration::from_secs(5),
        )
        .map(|body| parse_variables(&body))
        .map_err(|error| error.to_string())
}

fn fetch_snapshot(
    client: &Arc<Mutex<oxi_dap::DapClient>>,
    preferred_thread: Option<u64>,
    fallback_thread: u64,
    selected_frame: usize,
) -> Result<DebugSnapshot, oxi_dap::DapError> {
    let (thread_id, threads, frames) = {
        let mut guard = client
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let threads_body = guard
            .request("threads", json!({}), Duration::from_secs(5))
            .unwrap_or(Value::Null);
        let threads: Vec<DebugThread> = threads_body
            .get("threads")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|thread| {
                        Some(DebugThread {
                            id: thread.get("id")?.as_u64()?,
                            name: thread
                                .get("name")
                                .and_then(Value::as_str)
                                .unwrap_or("thread")
                                .to_string(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let thread_id = preferred_thread
            .filter(|wanted| threads.iter().any(|thread| thread.id == *wanted))
            .or_else(|| threads.first().map(|thread| thread.id))
            .unwrap_or(fallback_thread);
        let stack = guard.request(
            "stackTrace",
            json!({"threadId": thread_id, "startFrame": 0, "levels": 20}),
            Duration::from_secs(5),
        )?;
        let frames = stack
            .get("stackFrames")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(parse_frame).collect::<Vec<_>>())
            .unwrap_or_default();
        (thread_id, threads, frames)
    };
    let frame = frames
        .get(selected_frame.min(frames.len().saturating_sub(1)))
        .or_else(|| frames.first());
    let scopes = frame
        .map(|frame| fetch_scopes(client, frame.id))
        .unwrap_or_default();
    Ok(DebugSnapshot {
        thread_id,
        threads,
        frames,
        scopes,
    })
}

pub(crate) fn select_frame(state: &mut State, index: usize) -> Task<Msg> {
    let Some(session) = state.debug_session.as_mut() else {
        return Task::none();
    };
    let Some(frame) = session.frames.get(index).cloned() else {
        return Task::none();
    };
    session.selected_frame = Some(index);
    let client = Arc::clone(&session.client);
    Task::perform(
        async move {
            let scopes = tokio::task::spawn_blocking(move || fetch_scopes(&client, frame.id))
                .await
                .unwrap_or_default();
            Ok(scopes)
        },
        Msg::DapScopes,
    )
}

fn request_snapshot(state: &mut State) -> Task<Msg> {
    let Some(session) = state.debug_session.as_ref() else {
        return Task::none();
    };
    let client = Arc::clone(&session.client);
    let fallback_thread = session.stopped_thread.unwrap_or(1);
    let preferred = session.selected_thread;
    let selected = session.selected_frame.unwrap_or(0);
    Task::perform(
        async move {
            let result = tokio::task::spawn_blocking(move || {
                fetch_snapshot(&client, preferred, fallback_thread, selected)
            })
            .await
            .unwrap_or_else(|error| Err(oxi_dap::DapError::Protocol(error.to_string())));
            result.map_err(|error| error.to_string())
        },
        Msg::DapSnapshot,
    )
}

/// Cambia thread selezionato e ricarica stack/variabili.
pub(crate) fn select_thread(state: &mut State, thread_id: u64) -> Task<Msg> {
    let Some(session) = state.debug_session.as_mut() else {
        return Task::none();
    };
    if session.terminated || session.running {
        return Task::none();
    }
    session.selected_thread = Some(thread_id);
    session.stopped_thread = Some(thread_id);
    session.selected_frame = Some(0);
    session.expanded_variables.clear();
    request_snapshot(state)
}

/// Espande o comprime una variabile strutturata (`variablesReference`).
pub(crate) fn toggle_variable(state: &mut State, reference: u64) -> Task<Msg> {
    let Some(session) = state.debug_session.as_mut() else {
        return Task::none();
    };
    if session.expanded_variables.remove(&reference).is_some() {
        return Task::none();
    }
    if session.terminated || session.running {
        return Task::none();
    }
    let client = Arc::clone(&session.client);
    Task::perform(
        async move {
            let result = tokio::task::spawn_blocking(move || fetch_variables(&client, reference))
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            (reference, result)
        },
        |(reference, result)| Msg::DapVariables(reference, result),
    )
}

pub(crate) fn handle_variables(
    state: &mut State,
    reference: u64,
    result: Result<Vec<DebugVariable>, String>,
) {
    if let Some(session) = state.debug_session.as_mut() {
        match result {
            Ok(children) => {
                session.expanded_variables.insert(reference, children);
            }
            Err(error) => {
                append_output(session, &format!("✗ variabili: {error}\n"));
            }
        }
    }
}

fn append_output(session: &mut DebugSessionState, text: &str) {
    session.output.push_str(text);
    if session.output.len() > 400_000 {
        let keep_from = session.output.len() - 300_000;
        let cut = session
            .output
            .char_indices()
            .find(|(index, _)| *index >= keep_from)
            .map_or(session.output.len(), |(index, _)| index);
        session.output.drain(..cut);
    }
}

pub(crate) fn handle_event(state: &mut State, message: Value) -> Task<Msg> {
    let kind = message
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match kind {
        "event" => {
            let event = message
                .get("event")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let body = message.get("body").cloned().unwrap_or(Value::Null);
            match event.as_str() {
                "output" => {
                    if let Some(session) = state.debug_session.as_mut() {
                        let text = body.get("output").and_then(Value::as_str).unwrap_or("");
                        append_output(session, text);
                    }
                    Task::none()
                }
                "stopped" => {
                    let thread = body.get("threadId").and_then(Value::as_u64);
                    let reason = body
                        .get("reason")
                        .and_then(Value::as_str)
                        .unwrap_or("breakpoint");
                    if let Some(session) = state.debug_session.as_mut() {
                        session.running = false;
                        session.stopped_thread = thread;
                        if let Some(thread) = thread {
                            session.selected_thread = Some(thread);
                        }
                        session.selected_frame = Some(0);
                        session.status = format!("Fermo: {reason}");
                        state.status = format!("Debug: fermo ({reason})");
                    }
                    request_snapshot(state)
                }
                "continued" => {
                    if let Some(session) = state.debug_session.as_mut() {
                        session.running = true;
                        session.status = "In esecuzione".to_string();
                    }
                    Task::none()
                }
                "terminated" | "exited" => {
                    if let Some(session) = state.debug_session.as_mut() {
                        session.terminated = true;
                        session.running = false;
                        session.status = "Terminato".to_string();
                        session.stop.store(true, Ordering::Relaxed);
                    }
                    state.status = "Debug: terminato".to_string();
                    Task::none()
                }
                _ => Task::none(),
            }
        }
        "response" => {
            if message.get("success").and_then(Value::as_bool) == Some(false) {
                let command = message
                    .get("command")
                    .and_then(Value::as_str)
                    .unwrap_or("?");
                let text = message
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("comando rifiutato");
                if let Some(session) = state.debug_session.as_mut() {
                    append_output(session, &format!("✗ {command}: {text}\n"));
                    session.status = format!("Errore {command}: {text}");
                    if matches!(command, "launch" | "initialize") {
                        session.terminated = true;
                        session.running = false;
                    }
                }
                state.status = format!("Debug: {command}: {text}");
            }
            Task::none()
        }
        _ => Task::none(),
    }
}

pub(crate) fn handle_launched(state: &mut State, label: String, result: Result<(), String>) {
    let Some(session) = state.debug_session.as_mut() else {
        return;
    };
    session.adapter = label;
    match result {
        Ok(()) => {
            session.status = "Avviato".to_string();
        }
        Err(error) => {
            session.status = format!("Errore: {error}");
            append_output(session, &format!("✗ {error}\n"));
            if let Some(real) = state.debug_session.as_mut() {
                real.terminated = true;
                real.running = false;
            }
            let status = format!("Debug: {error}");
            state.status = status;
        }
    }
}

pub(crate) fn handle_snapshot(state: &mut State, result: Result<DebugSnapshot, String>) {
    match result {
        Ok(snapshot) => {
            if let Some(session) = state.debug_session.as_mut() {
                session.stopped_thread = Some(snapshot.thread_id);
                session.selected_thread = Some(snapshot.thread_id);
                session.threads = snapshot.threads;
                session.expanded_variables.clear();
                session.frames = snapshot.frames;
                if session
                    .selected_frame
                    .is_some_and(|selected| selected >= session.frames.len())
                {
                    session.selected_frame = if session.frames.is_empty() {
                        None
                    } else {
                        Some(0)
                    };
                }
                session.scopes = snapshot.scopes;
            }
        }
        Err(error) => {
            if let Some(session) = state.debug_session.as_mut() {
                append_output(session, &format!("✗ stack trace: {error}\n"));
            }
        }
    }
}

pub(crate) fn handle_scopes(state: &mut State, result: Result<Vec<DebugScope>, String>) {
    match result {
        Ok(scopes) => {
            if let Some(session) = state.debug_session.as_mut() {
                session.scopes = scopes;
            }
        }
        Err(error) => {
            if let Some(session) = state.debug_session.as_mut() {
                append_output(session, &format!("✗ variabili: {error}\n"));
            }
        }
    }
}

/// Valuta l'espressione watch corrente sul frame selezionato (`evaluate`).
pub(crate) fn evaluate_watch(state: &mut State) -> Task<Msg> {
    let expression = state.debug_watch.trim().to_string();
    if expression.is_empty() {
        state.status = "Espressione watch vuota".to_string();
        return Task::none();
    }
    let Some(session) = state.debug_session.as_ref() else {
        state.status = "Nessun debug in esecuzione".to_string();
        return Task::none();
    };
    if session.terminated || session.running {
        state.status = "Debug: il programma non è fermo".to_string();
        return Task::none();
    }
    let Some(frame) = session
        .frames
        .get(session.selected_frame.unwrap_or(0))
        .or_else(|| session.frames.first())
        .cloned()
    else {
        state.status = "Debug: nessun frame selezionato".to_string();
        return Task::none();
    };
    let client = Arc::clone(&session.client);
    let expression_for_request = expression.clone();
    Task::perform(
        async move {
            let result = tokio::task::spawn_blocking(move || {
                let mut guard = client
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                guard
                    .request(
                        "evaluate",
                        json!({
                            "expression": expression_for_request,
                            "frameId": frame.id,
                            "context": "watch"
                        }),
                        Duration::from_secs(5),
                    )
                    .map(|body| {
                        body.get("result")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string()
                    })
                    .map_err(|error| error.to_string())
            })
            .await
            .unwrap_or_else(|error| Err(error.to_string()));
            (expression, result)
        },
        |(expression, result)| Msg::DapWatchDone(expression, result),
    )
}

pub(crate) fn handle_watch_done(
    state: &mut State,
    expression: String,
    result: Result<String, String>,
) {
    let Some(session) = state.debug_session.as_mut() else {
        return;
    };
    let value = match result {
        Ok(value) if value.trim().is_empty() => "(vuoto)".to_string(),
        Ok(value) => value,
        Err(error) => format!("errore: {error}"),
    };
    if let Some(entry) = session
        .watches
        .iter_mut()
        .find(|(name, _)| *name == expression)
    {
        entry.1 = value.clone();
    } else {
        session.watches.push((expression.clone(), value.clone()));
    }
    state.status = format!("Watch: {expression} = {value}");
}

/// Valuta un'espressione nella console REPL del debugger (`context: repl`).
pub(crate) fn evaluate_repl(state: &mut State) -> Task<Msg> {
    let expression = state.debug_repl.trim().to_string();
    if expression.is_empty() {
        return Task::none();
    }
    let Some(session) = state.debug_session.as_ref() else {
        state.status = "Nessun debug in esecuzione".to_string();
        return Task::none();
    };
    if session.terminated {
        state.status = "Debug terminato".to_string();
        return Task::none();
    }
    let frame_id = if session.running {
        None
    } else {
        session
            .frames
            .get(session.selected_frame.unwrap_or(0))
            .or_else(|| session.frames.first())
            .map(|frame| frame.id)
    };
    let client = Arc::clone(&session.client);
    let expression_for_request = expression.clone();
    state.debug_repl.clear();
    Task::perform(
        async move {
            let result = tokio::task::spawn_blocking(move || {
                let mut guard = client
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let mut arguments = json!({
                    "expression": expression_for_request,
                    "context": "repl"
                });
                if let Some(frame_id) = frame_id {
                    arguments["frameId"] = json!(frame_id);
                }
                guard
                    .request("evaluate", arguments, Duration::from_secs(5))
                    .map(|body| {
                        body.get("result")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string()
                    })
                    .map_err(|error| error.to_string())
            })
            .await
            .unwrap_or_else(|error| Err(error.to_string()));
            (expression, result)
        },
        |(expression, result)| Msg::DapReplDone(expression, result),
    )
}

pub(crate) fn handle_repl_done(
    state: &mut State,
    expression: String,
    result: Result<String, String>,
) {
    let Some(session) = state.debug_session.as_mut() else {
        return;
    };
    append_output(session, &format!("> {expression}\n"));
    match result {
        Ok(value) => {
            let value = value.trim();
            if !value.is_empty() {
                append_output(session, &format!("{value}\n"));
            }
        }
        Err(error) => append_output(session, &format!("✗ {error}\n")),
    }
}

pub(crate) fn handle_action_done(state: &mut State, result: Result<(), String>) {
    if let Err(error) = result {
        state.status = format!("Debug: {error}");
        if let Some(session) = state.debug_session.as_mut() {
            append_output(session, &format!("✗ {error}\n"));
        }
    }
}

pub(crate) fn toggle_breakpoint(state: &mut State) -> Task<Msg> {
    let Some(line) = state
        .active_editor()
        .map(|editor| editor.cursor_position().0)
    else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    toggle_breakpoint_at(state, line)
}

/// Attiva/disattiva il breakpoint alla riga indicata (0-based), usato dal
/// clic nel gutter e dalla scorciatoia sul cursore.
pub(crate) fn toggle_breakpoint_at(state: &mut State, line: u64) -> Task<Msg> {
    load_breakpoints(state);
    let Some(path) = active_path(state) else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    let key = path.canonicalize().unwrap_or(path);
    let lines = state.debug_breakpoints.entry(key.clone()).or_default();
    let added = if lines.remove(&line) {
        state
            .debug_breakpoint_conditions
            .remove(&(key.clone(), line));
        state.debug_breakpoint_logs.remove(&(key.clone(), line));
        false
    } else {
        lines.insert(line);
        true
    };
    state.status = format!(
        "Breakpoint {} alla riga {}",
        if added { "aggiunto" } else { "rimosso" },
        line + 1
    );
    save_breakpoints(state);
    sync_editor_breakpoints(state);
    notify_breakpoints_changed(state, &key)
}

/// Apre il prompt per condizione o logpoint sul breakpoint della riga del
/// cursore (lo crea se manca).
pub(crate) fn edit_breakpoint_condition(state: &mut State, log_message: bool) -> Task<Msg> {
    load_breakpoints(state);
    let Some(path) = active_path(state) else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    let Some(line) = state
        .active_editor()
        .map(|editor| editor.cursor_position().0)
    else {
        return Task::none();
    };
    let key = path.canonicalize().unwrap_or(path);
    state
        .debug_breakpoints
        .entry(key.clone())
        .or_default()
        .insert(line);
    let value = if log_message {
        state
            .debug_breakpoint_logs
            .get(&(key.clone(), line))
            .cloned()
            .unwrap_or_default()
    } else {
        state
            .debug_breakpoint_conditions
            .get(&(key.clone(), line))
            .cloned()
            .unwrap_or_default()
    };
    state.debug_breakpoint_prompt = Some((key, line));
    state.prompt = Some(Prompt {
        title: if log_message {
            "Messaggio logpoint".to_string()
        } else {
            "Condizione breakpoint".to_string()
        },
        hint: if log_message {
            format!(
                "Testo registrato quando si raggiunge la riga {} (vuoto = rimuovi)",
                line + 1
            )
        } else {
            format!(
                "Espressione booleana per la riga {} (vuoto = rimuovi)",
                line + 1
            )
        },
        value,
        kind: if log_message {
            PromptKind::DebugBreakpointLog
        } else {
            PromptKind::DebugBreakpointCondition
        },
    });
    state.set_editor_keyboard(false);
    operation::focus(PROMPT_INPUT)
}

/// Applica il valore del prompt a condizione o logpoint e aggiorna il server.
pub(crate) fn apply_breakpoint_prompt(
    state: &mut State,
    value: &str,
    log_message: bool,
) -> Task<Msg> {
    let Some((key, line)) = state.debug_breakpoint_prompt.take() else {
        return Task::none();
    };
    let value = value.trim().to_string();
    let map = if log_message {
        &mut state.debug_breakpoint_logs
    } else {
        &mut state.debug_breakpoint_conditions
    };
    if value.is_empty() {
        map.remove(&(key.clone(), line));
        state.status = format!(
            "{} rimossa alla riga {}",
            if log_message {
                "Logpoint"
            } else {
                "Condizione"
            },
            line + 1
        );
    } else {
        map.insert((key.clone(), line), value);
        state.status = format!(
            "{} impostata alla riga {}",
            if log_message {
                "Logpoint"
            } else {
                "Condizione"
            },
            line + 1
        );
    }
    save_breakpoints(state);
    sync_editor_breakpoints(state);
    notify_breakpoints_changed(state, &key)
}

pub(crate) fn clear_breakpoints(state: &mut State) -> Task<Msg> {
    load_breakpoints(state);
    let cleared: Vec<PathBuf> = state.debug_breakpoints.keys().cloned().collect();
    state.debug_breakpoints.clear();
    state.debug_breakpoint_conditions.clear();
    state.debug_breakpoint_logs.clear();
    state.status = format!("Breakpoint rimossi ({})", cleared.len());
    save_breakpoints(state);
    sync_editor_breakpoints(state);
    if let Some(session) = state.debug_session.as_ref()
        && !session.terminated
        && !cleared.is_empty()
    {
        let client = Arc::clone(&session.client);
        return Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let mut guard = client
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    for path in cleared {
                        guard
                            .request(
                                "setBreakpoints",
                                json!({
                                    "source": {"path": path.display().to_string()},
                                    "breakpoints": []
                                }),
                                Duration::from_secs(5),
                            )
                            .map_err(|error| error.to_string())?;
                    }
                    Ok(())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()))
            },
            Msg::DapActionDone,
        );
    }
    Task::none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_frames_and_variables() {
        let frame = parse_frame(&json!({
            "id": 7,
            "name": "main",
            "source": {"path": "/tmp/main.go"},
            "line": 12,
            "column": 3
        }))
        .unwrap();
        assert_eq!(frame.id, 7);
        assert_eq!(frame.name, "main");
        assert_eq!(frame.path, Some(PathBuf::from("/tmp/main.go")));
        assert_eq!((frame.line, frame.column), (12, 3));
        assert!(parse_frame(&json!({"name": "senza id"})).is_none());

        let variables = parse_variables(&json!({
            "variables": [
                {"name": "x", "value": "42", "type": "int", "variablesReference": 0},
                {"name": "s", "value": "Struct", "type": "Struct", "variablesReference": 9}
            ]
        }));
        assert_eq!(variables.len(), 2);
        assert_eq!(variables[1].name, "s");
        assert_eq!(variables[1].reference, 9);
    }

    #[test]
    fn launch_selection_explains_missing_support() {
        // Un'estensione senza adattatore non deve tentare di avviare nulla.
        let error = launch_for(Path::new("/tmp/documento.tex"), None).unwrap_err();
        assert!(error.contains("nessun adattatore DAP"));
    }
}
