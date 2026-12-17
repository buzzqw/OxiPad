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

#[derive(Debug, Clone, Default)]
pub(crate) struct DebugSnapshot {
    pub thread_id: u64,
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
        let mut root = None;
        for ancestor in directory.ancestors() {
            if ancestor.join("Cargo.toml").is_file() {
                root = Some(ancestor.to_path_buf());
                break;
            }
        }
        let Some(root) = root else {
            return Err("Cargo.toml non trovato per il progetto Rust".to_string());
        };
        let name = cargo_package_name(&root)
            .ok_or_else(|| "nome pacchetto non trovato in Cargo.toml".to_string())?;
        let candidates = executable_candidates(&root.join("target").join("debug"), &name);
        if let Some(found) = candidates.into_iter().find(|candidate| candidate.is_file()) {
            return Ok(found);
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

fn launch_for(path: &Path) -> Result<DebugLaunch, String> {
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
        return Ok(DebugLaunch {
            program: program.to_string(),
            args,
            cwd: directory,
            arguments,
            label: format!("DAP personalizzato ({program})"),
        });
    }
    let extension = path
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "py" | "pyw" => {
            if !python_has_debugpy() {
                return Err(
                    "debugpy non installato: esegui `pip install debugpy` (o imposta OXIPAD_DAP_COMMAND)"
                        .to_string(),
                );
            }
            Ok(DebugLaunch {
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
            })
        }
        "go" => {
            if !find_in_path("dlv") {
                return Err(
                    "dlv non installato: esegui `go install github.com/go-delve/delve/cmd/dlv@latest`"
                        .to_string(),
                );
            }
            Ok(DebugLaunch {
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
            })
        }
        "c" | "cc" | "cp" | "cpp" | "cxx" | "c++" | "h" | "hh" | "hpp" | "hxx" | "h++" | "rs" => {
            let adapter = first_adapter(&["lldb-dap", "lldb-vscode"]).ok_or_else(|| {
                "lldb-dap non trovato: installa lldb/LLVM (pacchetto lldb)".to_string()
            })?;
            let program = debug_program_for(path, &extension)?;
            Ok(DebugLaunch {
                program: adapter.to_string(),
                args: Vec::new(),
                cwd: directory,
                arguments: json!({
                    "program": program.display().to_string(),
                    "cwd": directory_text,
                    "args": []
                }),
                label: format!("{adapter} ({extension})"),
            })
        }
        _ => Err(format!(
            "nessun adattatore DAP configurato per .{extension}; imposta OXIPAD_DAP_COMMAND e OXIPAD_DAP_LAUNCH"
        )),
    }
}

pub(crate) fn sync_editor_breakpoints(state: &mut State) {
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
    let launch = match launch_for(&path) {
        Ok(launch) => launch,
        Err(error) => {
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
        watches: Vec::new(),
        status: "Avvio debugger…".to_string(),
    });
    state.build_tab = 4;
    state.status = format!("Debug: avvio {}", launch.label);
    let breakpoints: Vec<(PathBuf, Vec<u64>)> = state
        .debug_breakpoints
        .iter()
        .map(|(path, lines)| (path.clone(), lines.iter().copied().collect()))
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
                    for (path, lines) in &breakpoints {
                        let breakpoint_list = lines
                            .iter()
                            .map(|line| json!({"line": line + 1}))
                            .collect::<Vec<_>>();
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

fn fetch_snapshot(
    client: &Arc<Mutex<oxi_dap::DapClient>>,
    fallback_thread: u64,
    selected_frame: usize,
) -> Result<DebugSnapshot, oxi_dap::DapError> {
    let (thread_id, frames) = {
        let mut guard = client
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let threads = guard
            .request("threads", json!({}), Duration::from_secs(5))
            .unwrap_or(Value::Null);
        let thread_id = threads
            .get("threads")
            .and_then(Value::as_array)
            .and_then(|items| items.first())
            .and_then(|thread| thread.get("id"))
            .and_then(Value::as_u64)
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
        (thread_id, frames)
    };
    let frame = frames
        .get(selected_frame.min(frames.len().saturating_sub(1)))
        .or_else(|| frames.first());
    let scopes = frame
        .map(|frame| fetch_scopes(client, frame.id))
        .unwrap_or_default();
    Ok(DebugSnapshot {
        thread_id,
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
    let selected = session.selected_frame.unwrap_or(0);
    Task::perform(
        async move {
            let result = tokio::task::spawn_blocking(move || {
                fetch_snapshot(&client, fallback_thread, selected)
            })
            .await
            .unwrap_or_else(|error| Err(oxi_dap::DapError::Protocol(error.to_string())));
            result.map_err(|error| error.to_string())
        },
        Msg::DapSnapshot,
    )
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

pub(crate) fn handle_action_done(state: &mut State, result: Result<(), String>) {
    if let Err(error) = result {
        state.status = format!("Debug: {error}");
        if let Some(session) = state.debug_session.as_mut() {
            append_output(session, &format!("✗ {error}\n"));
        }
    }
}

pub(crate) fn toggle_breakpoint(state: &mut State) -> Task<Msg> {
    let Some(path) = active_path(state) else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    let Some(editor) = state.active_editor() else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    let line = editor.cursor_position().0;
    let key = path.canonicalize().unwrap_or(path);
    let lines = state.debug_breakpoints.entry(key.clone()).or_default();
    let added = if lines.remove(&line) {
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
    sync_editor_breakpoints(state);
    if let Some(session) = state.debug_session.as_ref()
        && !session.terminated
    {
        let client = Arc::clone(&session.client);
        let path_text = key.display().to_string();
        let breakpoint_list: Vec<Value> = state
            .debug_breakpoints
            .get(&key)
            .map(|set| set.iter().map(|line| json!({"line": line + 1})).collect())
            .unwrap_or_default();
        return Task::perform(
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
                                "breakpoints": breakpoint_list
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
        );
    }
    Task::none()
}

pub(crate) fn clear_breakpoints(state: &mut State) -> Task<Msg> {
    let cleared: Vec<PathBuf> = state.debug_breakpoints.keys().cloned().collect();
    state.debug_breakpoints.clear();
    state.status = format!("Breakpoint rimossi ({})", cleared.len());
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
        let error = launch_for(Path::new("/tmp/documento.tex")).unwrap_err();
        assert!(error.contains("nessun adattatore DAP"));
    }
}
