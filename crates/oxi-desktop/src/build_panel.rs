//! Pannello Build come `ui/build_panel.py` dell'upstream 2.3: barra con
//! Profilo/Override, Compila/Esegui/Build/Stop/Pulisci, errore ▲▼,
//! «Analizza log con AI» e «Terminale» (la shell prende il posto del log),
//! riga di stato e schede in basso Log / Errori (N) / Diagnostica / Task.
//! La scheda Task esegue un comando libero o un task del progetto, con
//! Stop e modalità PTY che abilita l'input al processo.

use std::io::Write as _;

use futures::StreamExt as _;
use iced::widget::{column, row};

use super::*;

/// Stato mostrato sotto il log (`_status_bar` upstream).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Ready,
    Running(String),
    Done(bool, String),
}

/// Processo della scheda Task.
pub enum TaskRun {
    /// Output su pipe, senza input.
    Pipes(process::CancelHandle),
    /// Terminale virtuale: l'input del campo va al processo.
    Pty {
        killer: Box<dyn portable_pty::ChildKiller + Send + Sync>,
        writer: Box<dyn std::io::Write + Send>,
        _master: Box<dyn portable_pty::MasterPty + Send>,
    },
}

#[derive(Default)]
pub struct Tasks {
    pub command: String,
    pub pty: bool,
    pub input: String,
    pub output: String,
    pub running: bool,
    pub done: Option<bool>,
    pub run: Option<TaskRun>,
    /// Distingue gli eventi di un'esecuzione precedente.
    pub generation: u64,
}

/// Dialogo «Analizza log con AI».
#[derive(Debug, Clone, Default)]
pub struct AiAnalyze {
    pub model: String,
    pub instruction: String,
    pub log: String,
    pub busy: bool,
    pub answer: Option<Result<String, String>>,
}

#[derive(Debug, Clone)]
pub enum TaskEvent {
    Output(String),
    Done(Result<Option<i32>, String>),
}

#[derive(Debug, Clone)]
pub enum Edit {
    Override(String),
    Filter(String),
    Clear,
    Terminal,
    Ai,
    AiField(u8, String),
    AiSend,
    AiAnswer(Result<String, String>),
    AiCopy,
    AiClose,
    TaskCommand(String),
    TaskPick(usize),
    TaskRunPicked(usize),
    TaskRun,
    TaskStop,
    TaskPty,
    TaskInput(String),
    TaskSend,
    TaskRefresh,
    TaskEvent(u64, TaskEvent),
}

/// Voce «automatico» dell'Override.
pub const AUTO: &str = "(automatico)";
const TASK_INPUT_ID: &str = "build-task-input";
const TASK_OUTPUT_LIMIT: usize = 400_000;
/// Caratteri del log mostrati nel dialogo AI (`_MAX_PREVIEW` upstream).
const AI_PREVIEW: usize = 3_000;

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Filter(value) => state.build_filter = value,
        Edit::Override(name) => {
            let action = if name == AUTO {
                Action::BuildProfileAuto
            } else {
                Action::BuildProfile(name)
            };
            *state.build_profile_cache.borrow_mut() = None;
            return run_action(state, action);
        }
        Edit::Clear => {
            state.build_output.clear();
            state.build_output_lines = 0;
            state.build_status = Status::Ready;
            state.build_diagnostics.clear();
            state.build_task.output.clear();
        }
        Edit::Terminal => {
            state.build_terminal = !state.build_terminal;
            state.build_tab = 0;
            if state.build_terminal {
                return super::update(state, Msg::TerminalFocus);
            }
            state.terminal_focused = false;
            state.set_editor_keyboard(true);
        }
        Edit::Ai => {
            let log = state.build_output.trim().to_string();
            if log.is_empty() {
                return Task::none();
            }
            state.build_ai = Some(AiAnalyze {
                model: state.settings.ai_model(),
                instruction: "Analizza questo log di compilazione, spiega gli errori e \
                              suggerisci come correggerli."
                    .to_string(),
                log,
                busy: false,
                answer: None,
            });
            state.set_editor_keyboard(false);
        }
        Edit::AiField(field, value) => {
            if let Some(ai) = &mut state.build_ai {
                if field == 0 {
                    ai.model = value;
                } else {
                    ai.instruction = value;
                }
            }
        }
        Edit::AiSend => {
            let Some(ai) = &mut state.build_ai else {
                return Task::none();
            };
            if ai.busy {
                return Task::none();
            }
            ai.busy = true;
            ai.answer = None;
            let prompt = ai_prompt(ai);
            let mut args = serde_json::json!({
                "prompt": prompt,
                "ai_endpoint": state.settings.ai_endpoint(),
                "ai_model": ai.model.trim(),
                "ai_api_key": state.settings.ai_api_key(),
            });
            // Stessa configurazione del pannello AI del builtin
            // (provider in ai_panel::plugin_ai_args); il modello
            // scritto nel dialogo resta prioritario se non vuoto.
            if let Some(extra) = ai_panel::plugin_ai_args(&state.settings).as_object()
                && let Some(map) = args.as_object_mut()
            {
                for (key, value) in extra {
                    if key == "ai_model" && !ai.model.trim().is_empty() {
                        continue;
                    }
                    map.insert(key.clone(), value.clone());
                }
            }
            let (sender, receiver) = futures::channel::oneshot::channel();
            std::thread::spawn(move || {
                use oxi_plugin::BuiltinPlugin as _;
                let answer = oxi_plugin::AiPlugin::new()
                    .call("chat", &args)
                    .map_err(|error| error.to_string())
                    .and_then(|value| {
                        value
                            .get("output")
                            .and_then(serde_json::Value::as_str)
                            .map(str::to_string)
                            .ok_or_else(|| "risposta AI vuota".to_string())
                    });
                let _ = sender.send(answer);
            });
            return Task::perform(
                async move {
                    receiver
                        .await
                        .unwrap_or_else(|_| Err("richiesta AI interrotta".to_string()))
                },
                |answer| Msg::BuildPanel(Edit::AiAnswer(answer)),
            );
        }
        Edit::AiAnswer(answer) => {
            if let Some(ai) = &mut state.build_ai {
                ai.busy = false;
                ai.answer = Some(answer);
            }
        }
        Edit::AiCopy => {
            if let Some(Some(Ok(answer))) = state.build_ai.as_ref().map(|ai| ai.answer.clone()) {
                state.status = "Risposta copiata".to_string();
                return iced::clipboard::write(answer);
            }
        }
        Edit::AiClose => {
            state.build_ai = None;
            state.set_editor_keyboard(true);
        }
        Edit::TaskCommand(command) => state.build_task.command = command,
        Edit::TaskPick(index) => {
            if let Some((_, command)) = state.build_tasks.get(index) {
                state.build_task.command = command.clone();
            }
        }
        Edit::TaskRunPicked(index) => {
            if let Some((_, command)) = state.build_tasks.get(index) {
                state.build_task.command = command.clone();
                return run_task(state);
            }
        }
        Edit::TaskRun => return run_task(state),
        Edit::TaskStop => stop_task(state),
        Edit::TaskPty => {
            if !state.build_task.running {
                state.build_task.pty = !state.build_task.pty;
            }
        }
        Edit::TaskInput(value) => state.build_task.input = value,
        Edit::TaskSend => {
            let line = std::mem::take(&mut state.build_task.input);
            if let Some(TaskRun::Pty { writer, .. }) = &mut state.build_task.run {
                let _ = writer.write_all(format!("{line}\r").as_bytes());
                let _ = writer.flush();
            }
            return operation::focus(TASK_INPUT_ID);
        }
        Edit::TaskRefresh => {
            state.build_tasks = collect_project_tasks(state);
        }
        Edit::TaskEvent(generation, event) => {
            if generation != state.build_task.generation {
                return Task::none();
            }
            match event {
                TaskEvent::Output(chunk) => {
                    let output = &mut state.build_task.output;
                    output.push_str(&chunk);
                    if output.len() > TASK_OUTPUT_LIMIT {
                        let mut cut = output.len() - TASK_OUTPUT_LIMIT;
                        while !output.is_char_boundary(cut) {
                            cut += 1;
                        }
                        output.drain(..cut);
                    }
                }
                TaskEvent::Done(result) => {
                    let ok = matches!(result, Ok(Some(0)));
                    let detail = match &result {
                        Ok(Some(code)) => format!("uscita {code}"),
                        Ok(None) => "interrotto".to_string(),
                        Err(error) => error.clone(),
                    };
                    let task = &mut state.build_task;
                    task.running = false;
                    task.done = Some(ok);
                    task.run = None;
                    if !task.output.ends_with('\n') {
                        task.output.push('\n');
                    }
                    task.output.push_str(&format!(
                        "{} {} ({detail})\n",
                        if ok { "✓" } else { "✗" },
                        if ok { "OK" } else { "Fallito" }
                    ));
                    let command = state.build_task.command.clone();
                    let output = state.build_task.output.clone();
                    test_runner::task_finished(state, &command, &output, ok);
                }
            }
        }
    }
    Task::none()
}

/// Testo inviato all'AI: istruzione e log **intero** (l'anteprima del
/// dialogo mostra solo la coda).
pub fn ai_prompt(ai: &AiAnalyze) -> String {
    format!("{}\n\n```\n{}\n```", ai.instruction.trim(), ai.log)
}

fn task_dir(state: &State) -> PathBuf {
    active_path(state)
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| state.file_browser_root.clone())
}

fn run_task(state: &mut State) -> Task<Msg> {
    let command = state.build_task.command.trim().to_string();
    if command.is_empty() || state.build_task.running {
        return Task::none();
    }
    let (line, column) = state
        .active_editor()
        .map_or((0, 0), oxi_editor::Editor::cursor_position);
    let context = oxi_build::BuildContext {
        path: active_path(state),
        line: line as usize + 1,
        column: column as usize + 1,
        quote_paths: true,
        windows: cfg!(windows),
        ..Default::default()
    };
    let expanded = oxi_build::expand_vars(&command, &context);
    let dir = task_dir(state);
    let task = &mut state.build_task;
    task.generation += 1;
    task.output = format!("$ {command}\n");
    task.done = None;
    let generation = task.generation;
    let (sender, receiver) = futures::channel::mpsc::unbounded::<TaskEvent>();
    let spawned = if task.pty {
        spawn_pty(&expanded, &dir, sender)
    } else {
        Ok(spawn_pipes(expanded, dir, sender))
    };
    match spawned {
        Ok(run) => {
            task.run = Some(run);
            task.running = true;
            let stream = Task::stream(
                receiver.map(move |event| Msg::BuildPanel(Edit::TaskEvent(generation, event))),
            );
            if task.pty {
                Task::batch([stream, operation::focus(TASK_INPUT_ID)])
            } else {
                stream
            }
        }
        Err(error) => {
            task.output.push_str(&format!("✗ {error}\n"));
            task.done = Some(false);
            Task::none()
        }
    }
}

fn shell() -> (&'static str, &'static str) {
    if cfg!(windows) {
        ("cmd", "/C")
    } else {
        ("sh", "-c")
    }
}

fn spawn_pipes(
    line: String,
    dir: PathBuf,
    sender: futures::channel::mpsc::UnboundedSender<TaskEvent>,
) -> TaskRun {
    let cancel = process::CancelHandle::new();
    let handle = cancel.clone();
    std::thread::spawn(move || {
        let (program, flag) = shell();
        let result = process::run_streaming_with_env(
            program,
            &[flag.to_string(), line],
            Some(&dir),
            Duration::MAX,
            &handle,
            &[],
            &mut |chunk: &str| {
                let _ = sender.unbounded_send(TaskEvent::Output(chunk.to_string()));
            },
        );
        let done = match result {
            Ok(output) if output.cancelled => Ok(None),
            Ok(output) => Ok(output.status),
            Err(error) => Err(error.to_string()),
        };
        let _ = sender.unbounded_send(TaskEvent::Done(done));
    });
    TaskRun::Pipes(cancel)
}

fn spawn_pty(
    line: &str,
    dir: &Path,
    sender: futures::channel::mpsc::UnboundedSender<TaskEvent>,
) -> Result<TaskRun, String> {
    use std::io::Read as _;
    let pair = portable_pty::native_pty_system()
        .openpty(portable_pty::PtySize {
            rows: 40,
            cols: 160,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|error| error.to_string())?;
    let (program, flag) = shell();
    let mut command = portable_pty::CommandBuilder::new(program);
    command.args([flag, line]);
    command.cwd(dir);
    command.env("TERM", "dumb");
    let mut child = pair
        .slave
        .spawn_command(command)
        .map_err(|error| error.to_string())?;
    drop(pair.slave);
    let killer = child.clone_killer();
    let mut reader = pair
        .master
        .try_clone_reader()
        .map_err(|error| error.to_string())?;
    let writer = pair
        .master
        .take_writer()
        .map_err(|error| error.to_string())?;
    let output = sender.clone();
    let reader_thread = std::thread::spawn(move || {
        let mut buffer = [0u8; 8192];
        while let Ok(read) = reader.read(&mut buffer) {
            if read == 0 {
                break;
            }
            let chunk = String::from_utf8_lossy(&buffer[..read]).replace("\r\n", "\n");
            if output.unbounded_send(TaskEvent::Output(chunk)).is_err() {
                break;
            }
        }
    });
    std::thread::spawn(move || {
        let status = child.wait();
        // L'output resta nel buffer del terminale dopo l'uscita: lo si
        // legge prima di segnalare la fine (il lettore termina da solo
        // quando il master non ha più processi).
        let _ = reader_thread.join();
        let done = match status {
            Ok(status) if status.signal().is_some() => Ok(None),
            Ok(status) => Ok(Some(status.exit_code() as i32)),
            Err(error) => Err(error.to_string()),
        };
        let _ = sender.unbounded_send(TaskEvent::Done(done));
    });
    Ok(TaskRun::Pty {
        killer,
        writer,
        _master: pair.master,
    })
}

fn stop_task(state: &mut State) {
    match state.build_task.run.take() {
        Some(TaskRun::Pipes(cancel)) => {
            cancel.cancel();
        }
        Some(TaskRun::Pty {
            mut killer,
            writer,
            _master,
        }) => {
            let _ = killer.kill();
            drop(writer);
            drop(_master);
        }
        None => {}
    }
}

/// Colore di una riga di output come upstream (`error` rosso, `warning`
/// giallo).
fn line_color(line: &str, c: Chrome) -> Color {
    let lower = line.to_lowercase();
    if lower.contains("error") || lower.contains("errore") || line.starts_with('✗') {
        Color::from_rgb8(0xf4, 0x47, 0x47)
    } else if lower.contains("warning") || lower.contains("avviso") {
        Color::from_rgb8(0xff, 0xcc, 0x00)
    } else if line.starts_with('✓') {
        Color::from_rgb8(0x4c, 0xaf, 0x50)
    } else {
        c.text
    }
}

/// Linguetta con etichetta dinamica (per «Errori (N)»), come `panel_tab`.
fn tab(label: String, active: bool, message: Msg, c: Chrome) -> Element<'static, Msg> {
    iced::widget::button(
        container(text(label).size(12).color(c.text)).padding(Padding::from([4.0, 10.0])),
    )
    .on_press(message)
    .padding(0)
    .style(move |_, status| {
        let background = if active {
            c.tab_active
        } else if matches!(status, iced::widget::button::Status::Hovered) {
            c.panel_alt
        } else {
            c.bar
        };
        iced::widget::button::Style {
            background: Some(Background::Color(background)),
            text_color: c.text,
            border: Border {
                color: if active { c.border } else { Color::TRANSPARENT },
                width: 1.0,
                radius: iced::border::Radius {
                    top_left: 0.0,
                    top_right: 0.0,
                    bottom_right: 6.0,
                    bottom_left: 6.0,
                },
            },
            ..Default::default()
        }
    })
    .into()
}

fn small_button<'a>(
    c: Chrome,
    label: &str,
    message: Option<Msg>,
    color: Color,
) -> Element<'a, Msg> {
    let button = iced::widget::button(
        text(label.to_string())
            .size(12)
            .color(if message.is_some() { color } else { c.text_dim }),
    )
    .padding(Padding::from([4.0, 9.0]))
    .style(chrome_button_style(c, 4.0));
    match message {
        Some(message) => button.on_press(message).into(),
        None => button.into(),
    }
}

/// Nome del profilo e azioni disponibili per il documento attivo, in cache
/// per (scheda, revisione, mtime).
fn profile_info(state: &State) -> (String, bool, bool, bool) {
    let path = active_path(state);
    let tab = state.active();
    let revision = state
        .active_editor()
        .map_or(0, oxi_editor::Editor::revision);
    let stamp = path.as_deref().map_or(0, mtime_nanos);
    let cached = tab.and_then(|tab| {
        state
            .build_profile_cache
            .borrow()
            .as_ref()
            .and_then(|cache| {
                (cache.0 == tab && cache.1 == revision && cache.2 == stamp)
                    .then(|| (cache.3.clone(), cache.4, cache.5, cache.6))
            })
    });
    if let Some(cached) = cached {
        return cached;
    }
    let document = path
        .as_deref()
        .map(|path| document_text(state, path))
        .unwrap_or_default();
    let resolved = path.as_deref().and_then(|path| {
        resolve_document_profile(&state.profile_store, &state.settings, path, &document)
    });
    let has = |action: BuildAction| {
        resolved
            .as_ref()
            .is_some_and(|(_, profile, _)| profile.has_action(action))
    };
    let computed = (
        resolved
            .as_ref()
            .map(|(name, _, _)| name.clone())
            .unwrap_or_else(|| "nessuno".to_string()),
        has(BuildAction::Run),
        has(BuildAction::Compile),
        has(BuildAction::Build),
    );
    if let Some(tab) = tab {
        *state.build_profile_cache.borrow_mut() = Some((
            tab,
            revision,
            stamp,
            computed.0.clone(),
            computed.1,
            computed.2,
            computed.3,
        ));
    }
    computed
}

/// Voci dell'Override: «automatico» e i profili noti per il documento.
fn override_choices(state: &State) -> (Vec<String>, String) {
    let mut names = vec![AUTO.to_string()];
    names.extend(state.profile_store.names());
    let mut current = AUTO.to_string();
    if let Some(path) = active_path(state) {
        for name in project_profiles(&path).into_keys() {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        if let Some(name) = state
            .profile_store
            .overrides()
            .get(&profile_extension(&path))
        {
            current = name.clone();
        }
    }
    (names, current)
}

pub fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let (profile, has_run, has_compile, has_build) = profile_info(state);
    let running = state.build_running;
    let red = Color::from_rgb8(0xf4, 0x47, 0x47);
    let enabled = |ok: bool, message: Msg| (ok && !running).then_some(message);
    let (choices, current) = override_choices(state);
    let has_errors = !state.build_diagnostics.is_empty();
    let has_log = !state.build_output.trim().is_empty();
    let badge = container(
        text(profile)
            .size(11)
            .color(Color::from_rgb8(0x9c, 0xdc, 0xfe)),
    )
    .padding(Padding::from([2.0, 6.0]))
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb8(0x26, 0x4f, 0x78))),
        border: Border {
            radius: 3.0.into(),
            ..Default::default()
        },
        ..Default::default()
    });
    let toolbar = row![
        text("Profilo:").size(11).color(c.text_dim),
        badge,
        text("Override:").size(11).color(c.text_dim),
        iced::widget::pick_list(
            choices.into_iter().map(crate::i18n::Tr).collect::<Vec<_>>(),
            Some(crate::i18n::Tr(current)),
            |crate::i18n::Tr(name)| { Msg::BuildPanel(Edit::Override(name)) }
        )
        .text_size(11)
        .padding(Padding::from([2.0, 6.0])),
        small_button(c, "Compila", enabled(has_compile, Msg::BuildStart), c.text),
        small_button(
            c,
            "Esegui",
            enabled(has_run, Msg::Activate(Action::Run)),
            c.text
        ),
        small_button(
            c,
            "Build",
            enabled(has_build, Msg::Activate(Action::BuildAndView)),
            c.text
        ),
        small_button(
            c,
            "Stop",
            running.then_some(Msg::Activate(Action::StopBuild)),
            red
        ),
        small_button(c, "Pulisci", Some(Msg::BuildPanel(Edit::Clear)), c.text),
        small_button(
            c,
            "▲",
            has_errors.then_some(Msg::Activate(Action::PreviousError)),
            c.text
        ),
        small_button(
            c,
            "▼",
            has_errors.then_some(Msg::Activate(Action::NextError)),
            c.text
        ),
        small_button(
            c,
            "Analizza log con AI",
            (has_log && !running).then_some(Msg::BuildPanel(Edit::Ai)),
            c.text
        ),
        small_button(
            c,
            if state.build_terminal {
                "☑ Terminale"
            } else {
                "☐ Terminale"
            },
            Some(Msg::BuildPanel(Edit::Terminal)),
            c.text
        ),
        small_button(c, "⋯", Some(Msg::BuildMoreMenu), c.text),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center)
    .padding(Padding::from([4.0, 6.0]))
    .wrap()
    .vertical_spacing(4.0);
    let errors = state.build_diagnostics.len();
    let tabs = row![
        tab("Log".to_string(), state.build_tab == 0, Msg::BuildTab(0), c),
        tab(
            if errors > 0 {
                format!("Errori ({errors})")
            } else {
                "Errori".to_string()
            },
            state.build_tab == 1,
            Msg::BuildTab(1),
            c
        ),
        tab(
            "Diagnostica".to_string(),
            state.build_tab == 2,
            Msg::BuildTab(2),
            c
        ),
        tab(
            "Task".to_string(),
            state.build_tab == 3,
            Msg::BuildTab(3),
            c
        ),
        tab(
            "Debug".to_string(),
            state.build_tab == 4,
            Msg::BuildTab(4),
            c
        ),
        tab(
            "Test".to_string(),
            state.build_tab == 5,
            Msg::BuildTab(5),
            c
        ),
    ]
    .spacing(1)
    .padding(Padding::from([0.0, 6.0]));
    let body: Element<'_, Msg> = match state.build_tab {
        1 => errors_view(state),
        2 => build_diagnostics_panel(state),
        3 => task_view(state),
        4 => debug_view(state),
        5 => test_view(state),
        _ => log_view(state),
    };
    column![toolbar, container(body).height(Length::Fill), tabs]
        .height(Length::Fill)
        .into()
}

fn status_line(state: &State, c: Chrome) -> Element<'_, Msg> {
    let (label, color, background) = match &state.build_status {
        Status::Ready => ("Pronto.".to_string(), c.text_dim, c.panel_alt),
        Status::Running(label) => (
            label.clone(),
            Color::from_rgb8(0x4c, 0xaf, 0x50),
            Color::from_rgb8(0x1e, 0x3a, 0x1e),
        ),
        Status::Done(true, label) => (
            format!("✓ {label}"),
            Color::from_rgb8(0x4c, 0xaf, 0x50),
            c.panel_alt,
        ),
        Status::Done(false, label) => (
            format!("✗ {label}"),
            Color::from_rgb8(0xf4, 0x47, 0x47),
            c.panel_alt,
        ),
    };
    container(text(label).size(11).color(color))
        .padding(Padding::from([2.0, 8.0]))
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(background)),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn log_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let body: Element<'_, Msg> = if state.build_terminal {
        terminal_view(state)
    } else {
        let needle = state.build_filter.trim().to_lowercase();
        let output: String = if state.build_output.is_empty() {
            "Premi Compila (F6) per compilare il documento attivo.".to_string()
        } else if needle.is_empty() {
            state.build_output.clone()
        } else {
            state
                .build_output
                .lines()
                .filter(|line| line.to_lowercase().contains(&needle))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let filter_bar = row![
            text("Filtra log:").size(11).color(c.text_dim),
            text_input("Filtra log…", &state.build_filter)
                .on_input(|value| Msg::BuildPanel(Edit::Filter(value)))
                .size(11)
                .padding(Padding::from([2.0, 4.0]))
                .width(Length::Fixed(240.0)),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center)
        .padding(Padding::from([2.0, 8.0]));
        let log = scrollable(
            container(text(output).size(11).font(Font::MONOSPACE))
                .padding(Padding::from([2.0, 8.0]))
                .width(Length::Fill),
        )
        .id(BUILD_LOG_ID)
        .on_scroll(|viewport| {
            Msg::BuildLogScrolled(
                viewport.absolute_offset().y + viewport.bounds().height
                    >= viewport.content_bounds().height - 1.0,
            )
        })
        .height(Length::Fill)
        .width(Length::Fill);
        column![filter_bar, log].height(Length::Fill).into()
    };
    column![container(body).height(Length::Fill), status_line(state, c)].into()
}

fn errors_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    if state.build_diagnostics.is_empty() {
        return container(
            text("Nessun errore di compilazione")
                .size(11)
                .color(c.text_dim),
        )
        .padding(Padding::from([8.0, 12.0]))
        .into();
    }
    let header = row![
        text("File")
            .size(11)
            .color(c.text_dim)
            .width(Length::Fixed(200.0)),
        text("Riga")
            .size(11)
            .color(c.text_dim)
            .width(Length::Fixed(50.0)),
        text("Messaggio")
            .size(11)
            .color(c.text_dim)
            .width(Length::Fill),
        text("Origine")
            .size(11)
            .color(c.text_dim)
            .width(Length::Fixed(80.0)),
    ]
    .padding(Padding::from([2.0, 8.0]));
    let mut list = column![].spacing(0);
    for (index, diagnostic) in state.build_diagnostics.iter().enumerate() {
        let file = diagnostic.file.clone().unwrap_or_else(|| "log".to_string());
        let line = diagnostic.line.unwrap_or(1) as u64;
        let column_no = diagnostic.column.unwrap_or(1) as u64;
        let stripe = index % 2 == 1;
        let content = row![
            text(file)
                .size(11)
                .font(Font::MONOSPACE)
                .width(Length::Fixed(200.0)),
            text(line.to_string()).size(11).width(Length::Fixed(50.0)),
            text(diagnostic.message.clone())
                .size(11)
                .width(Length::Fill),
            text(diagnostic.source.clone())
                .size(11)
                .color(c.text_dim)
                .width(Length::Fixed(80.0)),
        ]
        .spacing(4)
        .padding(Padding::from([2.0, 8.0]));
        let fix: Element<'_, Msg> = if diagnostic_fixable(state, diagnostic) {
            setting_button("Correggi", Msg::DiagnosticFix(index))
        } else {
            Space::new().into()
        };
        let line_view = container(row![content, fix].align_y(iced::Alignment::Center))
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: stripe.then_some(Background::Color(c.panel_alt)),
                ..Default::default()
            });
        list = list.push(match diagnostic_path(state, diagnostic) {
            Some(path) => Element::from(
                mouse_area(line_view)
                    .on_press(Msg::DiagnosticOpen(path, line, column_no))
                    .interaction(iced::mouse::Interaction::Pointer),
            ),
            None => line_view.into(),
        });
    }
    column![header, scrollable(list).height(Length::Fill)].into()
}

fn task_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let task = &state.build_task;
    let red = Color::from_rgb8(0xf4, 0x47, 0x47);
    let command = text_input(
        "Comando da eseguire (es. make test, npm run build, pytest)",
        &task.command,
    )
    .style(qt_line_edit_style(c))
    .on_input(|value| Msg::BuildPanel(Edit::TaskCommand(value)))
    .on_submit(Msg::BuildPanel(Edit::TaskRun))
    .size(12)
    .padding(Padding::from([4.0, 6.0]))
    .width(Length::Fill);
    let controls = row![
        command,
        small_button(
            c,
            "▶ Esegui",
            (!task.running && !task.command.trim().is_empty())
                .then_some(Msg::BuildPanel(Edit::TaskRun)),
            c.text
        ),
        small_button(
            c,
            "■ Stop",
            task.running.then_some(Msg::BuildPanel(Edit::TaskStop)),
            red
        ),
        small_button(
            c,
            if task.pty { "☑ PTY" } else { "☐ PTY" },
            (!task.running).then_some(Msg::BuildPanel(Edit::TaskPty)),
            c.text
        ),
        small_button(c, "↺", Some(Msg::BuildPanel(Edit::TaskRefresh)), c.text),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center);
    let mut list = column![].spacing(0);
    if state.build_tasks.is_empty() {
        list = list.push(
            text(if active_path(state).is_some() {
                "(nessun task trovato nella cartella del documento)"
            } else {
                "(apri un file per scoprire i task del progetto)"
            })
            .size(11)
            .color(c.text_dim),
        );
    }
    for (index, (name, command)) in state.build_tasks.iter().enumerate() {
        let chosen = task.command == *command;
        list = list.push(list_row_button_double(
            c,
            container(
                text(name.clone())
                    .size(11)
                    .font(Font::MONOSPACE)
                    .color(c.text),
            )
            .padding(Padding::from([1.0, 6.0]))
            .width(Length::Fill),
            chosen,
            Some(c.tab_active),
            Msg::BuildPanel(Edit::TaskPick(index)),
            Msg::BuildPanel(Edit::TaskRunPicked(index)),
        ));
    }
    let shown = terminal_display_text(&task.output);
    let lines: Vec<&str> = shown.lines().collect();
    let skip = lines.len().saturating_sub(2_000);
    let output = column(lines[skip..].iter().map(|line| {
        text((*line).to_string())
            .size(11)
            .font(Font::MONOSPACE)
            .color(line_color(line, c))
            .into()
    }));
    let mut body = column![
        controls,
        container(scrollable(list)).max_height(130.0),
        scrollable(container(output).width(Length::Fill))
            .anchor_bottom()
            .height(Length::Fill),
    ]
    .spacing(4)
    .padding(Padding::from([6.0, 6.0]));
    if task.running && task.pty {
        body = body.push(
            text_input("Scrivi input per il processo...", &task.input)
                .id(TASK_INPUT_ID)
                .style(qt_line_edit_style(c))
                .on_input(|value| Msg::BuildPanel(Edit::TaskInput(value)))
                .on_submit(Msg::BuildPanel(Edit::TaskSend))
                .size(12)
                .padding(Padding::from([4.0, 6.0])),
        );
    }
    body.height(Length::Fill).into()
}

/// Righe ricorsive per le variabili del frame: clic su una variabile con
/// `variablesReference` la espande/comprime.
fn debug_variable_rows<'a>(
    variables: &'a [debug_session::DebugVariable],
    expanded: &'a std::collections::HashMap<u64, Vec<debug_session::DebugVariable>>,
    depth: usize,
    c: Chrome,
) -> Vec<Element<'a, Msg>> {
    let mut rows = Vec::new();
    for variable in variables {
        let marker = if variable.reference > 0 {
            if expanded.contains_key(&variable.reference) {
                "▾"
            } else {
                "▸"
            }
        } else {
            " "
        };
        let type_name = if variable.type_name.is_empty() {
            String::new()
        } else {
            format!("  [{}]", variable.type_name)
        };
        let label = format!(
            "{}{} {} = {}{type_name}",
            "  ".repeat(depth),
            marker,
            variable.name,
            variable.value
        );
        let content = container(text(label).size(11).font(Font::MONOSPACE).color(c.text))
            .padding(Padding::from([1.0, 4.0]))
            .width(Length::Fill);
        let element: Element<'a, Msg> = if variable.reference > 0 {
            list_row_button(
                c,
                content,
                false,
                None,
                Msg::DapToggleVariable(variable.reference),
            )
        } else {
            content.into()
        };
        rows.push(element);
        if variable.reference > 0
            && depth < 4
            && let Some(children) = expanded.get(&variable.reference)
        {
            rows.extend(debug_variable_rows(children, expanded, depth + 1, c));
        }
    }
    rows
}

/// Scheda Test: Test Explorer con scoperta nel progetto, stato per test e
/// avvio singolo/tutti/falliti.
fn test_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let green = Color::from_rgb8(0x4c, 0xaf, 0x50);
    let red = Color::from_rgb8(0xf4, 0x47, 0x47);
    let amber = Color::from_rgb8(0xe0, 0x8a, 0x1e);
    let items = &state.test_explorer.items;
    let total = items.len();
    let passed = state
        .test_explorer
        .results
        .values()
        .filter(|status| **status == crate::test_runner::TestStatus::Passed)
        .count();
    let failed = state
        .test_explorer
        .results
        .values()
        .filter(|status| **status == crate::test_runner::TestStatus::Failed)
        .count();
    let running = state.build_task.running;
    let controls = row![
        small_button(c, "↻ Rileva test", Some(Msg::TestDiscover), c.text),
        small_button(
            c,
            "▶ Esegui tutti",
            (!items.is_empty() && !running).then_some(Msg::TestRunAll),
            c.text
        ),
        small_button(
            c,
            "↻ Riesegui falliti",
            (failed > 0 && !running).then_some(Msg::TestRunFailed),
            c.text
        ),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center)
    .wrap()
    .vertical_spacing(4.0);
    let summary = format!("{passed} passati · {failed} falliti · {total} test");
    let mut list = column![].spacing(0);
    if items.is_empty() {
        list = list.push(
            container(
                text("Nessun test trovato nel progetto. Apri un file di codice e premi «Rileva test».")
                    .size(11)
                    .color(c.text_dim),
            )
            .padding(Padding::from([8.0, 10.0])),
        );
    }
    let mut last_file: Option<&std::path::Path> = None;
    for (index, item) in items.iter().enumerate() {
        if last_file != Some(item.file.as_path()) {
            last_file = Some(item.file.as_path());
            list = list.push(
                container(
                    text(item.file.display().to_string())
                        .size(11)
                        .color(c.text_dim)
                        .width(Length::Fill),
                )
                .padding(Padding::from([4.0, 8.0]))
                .width(Length::Fill),
            );
        }
        let status = state.test_explorer.results.get(&item.key()).copied();
        let (icon, color) = match status {
            Some(crate::test_runner::TestStatus::Passed) => ("✓", green),
            Some(crate::test_runner::TestStatus::Failed) => ("✗", red),
            Some(crate::test_runner::TestStatus::Running) => ("…", amber),
            None => ("○", c.text_dim),
        };
        let row_content = container(
            row![
                text(icon).size(11).color(color).width(Length::Fixed(18.0)),
                text(item.name.clone())
                    .size(11)
                    .font(Font::MONOSPACE)
                    .color(c.text),
            ]
            .spacing(4)
            .align_y(iced::Alignment::Center),
        )
        .padding(Padding::from([2.0, 8.0]))
        .width(Length::Fill);
        list = list.push(list_row_button(
            c,
            row_content,
            false,
            None,
            Msg::TestRunItem(index),
        ));
    }
    column![
        controls,
        container(text(summary).size(11).color(c.text_dim)).padding(Padding::from([2.0, 8.0])),
        scrollable(list).height(Length::Fill),
    ]
    .spacing(4)
    .padding(Padding::from([6.0, 6.0]))
    .height(Length::Fill)
    .into()
}

/// Scheda Debug: controlli di esecuzione, thread, call stack, scope/variabili
/// e output dell'adattatore DAP.
fn debug_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let red = Color::from_rgb8(0xf4, 0x47, 0x47);
    let session = state.debug_session.as_ref();
    let live = session.is_some_and(|session| !session.terminated);
    let paused = session.is_some_and(|session| {
        !session.terminated && !session.running && session.stopped_thread.is_some()
    });
    let breakpoints: usize = state.debug_breakpoints.values().map(BTreeSet::len).sum();
    let controls = row![
        small_button(
            c,
            "▶ Avvia",
            (!live).then_some(Msg::Activate(Action::DebugStart)),
            c.text
        ),
        small_button(
            c,
            "Continua",
            paused.then_some(Msg::Activate(Action::DebugContinue)),
            c.text
        ),
        small_button(
            c,
            "Passo",
            paused.then_some(Msg::Activate(Action::DebugStepOver)),
            c.text
        ),
        small_button(
            c,
            "Entra",
            paused.then_some(Msg::Activate(Action::DebugStepInto)),
            c.text
        ),
        small_button(
            c,
            "Fuori",
            paused.then_some(Msg::Activate(Action::DebugStepOut)),
            c.text
        ),
        small_button(
            c,
            "■ Stop",
            live.then_some(Msg::Activate(Action::DebugStop)),
            red
        ),
        small_button(
            c,
            "◆ Breakpoint",
            Some(Msg::Activate(Action::DebugToggleBreakpoint)),
            c.text
        ),
        small_button(
            c,
            "Pulisci BP",
            (breakpoints > 0).then_some(Msg::Activate(Action::DebugClearBreakpoints)),
            c.text
        ),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center)
    .wrap()
    .vertical_spacing(4.0);

    let status = match session {
        Some(session) => format!(
            "{} · {} · {} · breakpoint: {}",
            session.adapter,
            session.status,
            if session.terminated {
                "terminato"
            } else if session.running {
                "in esecuzione"
            } else {
                "in pausa"
            },
            breakpoints
        ),
        None => format!(
            "Nessuna sessione di debug. Avvia con Build&Run → Avvia debug (breakpoint: {breakpoints})."
        ),
    };
    let mut frames = column![].spacing(0);
    if let Some(session) = session {
        if session.frames.is_empty() {
            frames = frames.push(
                text("Nessun frame (programma in esecuzione o terminato)")
                    .size(11)
                    .color(c.text_dim),
            );
        }
        for (index, frame) in session.frames.iter().enumerate() {
            let location = frame.path.as_ref().map_or_else(
                || format!("riga {}", frame.line),
                |path| format!("{}:{}", path.display(), frame.line),
            );
            let selected = session.selected_frame == Some(index);
            frames = frames.push(list_row_button(
                c,
                container(
                    text(format!("{}  —  {location}", frame.name))
                        .size(11)
                        .font(Font::MONOSPACE)
                        .color(c.text),
                )
                .padding(Padding::from([2.0, 8.0]))
                .width(Length::Fill),
                selected,
                Some(c.tab_active),
                Msg::DapSelectFrame(index),
            ));
        }
    }
    let mut variables = column![].spacing(0);
    if let Some(session) = session {
        if !session.watches.is_empty() {
            variables = variables.push(
                text("Watch")
                    .size(11)
                    .font(Font {
                        weight: iced::font::Weight::Bold,
                        ..Font::DEFAULT
                    })
                    .color(c.text),
            );
            for (expression, value) in &session.watches {
                variables = variables.push(
                    container(
                        text(format!("  {expression} = {value}"))
                            .size(11)
                            .font(Font::MONOSPACE)
                            .color(c.text),
                    )
                    .padding(Padding::from([1.0, 4.0])),
                );
            }
        }
        for scope in &session.scopes {
            variables = variables.push(text(scope.name.clone()).size(11).color(c.text_dim));
            for row_element in
                debug_variable_rows(&scope.variables, &session.expanded_variables, 0, c)
            {
                variables = variables.push(row_element);
            }
        }
        if session.scopes.is_empty() && paused {
            variables = variables.push(
                text("(nessuna variabile visibile per il frame)")
                    .size(11)
                    .color(c.text_dim),
            );
        }
    }
    let output_text = session.map_or_else(String::new, |session| {
        let lines: Vec<&str> = session.output.lines().collect();
        let skip = lines.len().saturating_sub(2_000);
        lines[skip..].join("\n")
    });
    let output = scrollable(
        container(
            text(output_text)
                .size(11)
                .font(Font::MONOSPACE)
                .color(c.text),
        )
        .width(Length::Fill),
    )
    .anchor_bottom()
    .height(Length::Fill);
    let mut threads_row = row![].spacing(4).align_y(iced::Alignment::Center);
    if let Some(session) = session
        && !session.threads.is_empty()
    {
        threads_row = threads_row.push(text("Thread:").size(11).color(c.text_dim));
        for thread in &session.threads {
            let selected = session.selected_thread == Some(thread.id);
            let label = format!("{}{}", if selected { "● " } else { "○ " }, thread.name);
            threads_row = threads_row.push(small_button(
                c,
                &label,
                Some(Msg::DapSelectThread(thread.id)),
                c.text,
            ));
        }
    }
    let watch_input = row![
        text_input("Watch: espressione da valutare…", &state.debug_watch)
            .style(qt_line_edit_style(c))
            .on_input(Msg::DebugWatchInput)
            .on_submit(Msg::DebugWatchSubmit)
            .size(11)
            .padding(Padding::from([3.0, 6.0]))
            .width(Length::Fill),
        small_button(c, "Valuta", paused.then_some(Msg::DebugWatchSubmit), c.text),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center);
    let repl_input = row![
        text_input("Console debug: espressione REPL…", &state.debug_repl)
            .style(qt_line_edit_style(c))
            .on_input(Msg::DebugReplInput)
            .on_submit(Msg::DebugReplSubmit)
            .size(11)
            .padding(Padding::from([3.0, 6.0]))
            .width(Length::Fill),
        small_button(c, "Esegui", live.then_some(Msg::DebugReplSubmit), c.text),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center);
    column![
        controls,
        threads_row,
        watch_input,
        repl_input,
        container(text(status).size(11).color(c.text_dim)).padding(Padding::from([2.0, 8.0])),
        container(scrollable(frames).height(Length::Fixed(140.0))).height(Length::Fixed(140.0)),
        container(scrollable(variables).height(Length::Fixed(180.0))).height(Length::Fixed(180.0)),
        container(output).height(Length::Fill),
    ]
    .spacing(2)
    .padding(Padding::from([4.0, 6.0]))
    .height(Length::Fill)
    .into()
}

/// Dialogo «Analizza log con AI» (`_AIAnalyzeDialog` upstream): modello,
/// istruzione, anteprima del log (il log va intero) e risposta.
pub fn ai_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(ai) = &state.build_ai else {
        return Space::new().into();
    };
    let preview_start = {
        let mut start = ai.log.len().saturating_sub(AI_PREVIEW);
        while !ai.log.is_char_boundary(start) {
            start += 1;
        }
        start
    };
    let preview = container(
        scrollable(
            text(ai.log[preview_start..].to_string())
                .size(10)
                .font(Font::MONOSPACE)
                .color(c.text),
        )
        .anchor_bottom()
        .height(Length::Fixed(150.0)),
    )
    .padding(6)
    .style(move |_| container::Style {
        background: Some(Background::Color(c.panel_alt)),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: 3.0.into(),
        },
        ..Default::default()
    });
    let mut content = column![
        text("Analizza log con AI").size(20).color(c.text),
        row![
            text("Modello:")
                .size(12)
                .color(c.text)
                .width(Length::Fixed(90.0)),
            text_input("predefinito delle impostazioni AI", &ai.model)
                .style(qt_line_edit_style(c))
                .on_input(|value| Msg::BuildPanel(Edit::AiField(0, value)))
                .padding(Padding::from([4.0, 8.0])),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center),
        text("Istruzione:").size(12).color(c.text_dim),
        text_input("", &ai.instruction)
            .style(qt_line_edit_style(c))
            .on_input(|value| Msg::BuildPanel(Edit::AiField(1, value)))
            .on_submit(Msg::BuildPanel(Edit::AiSend))
            .padding(Padding::from([4.0, 8.0])),
        text("Anteprima log:").size(12).color(c.text_dim),
        preview,
    ]
    .spacing(8);
    if ai.log.len() > AI_PREVIEW {
        content = content.push(
            text("Log troncato per la visualizzazione — verrà inviato intero all'AI")
                .size(11)
                .color(c.text_dim),
        );
    }
    match &ai.answer {
        Some(Ok(answer)) => {
            content = content.push(text("Risposta:").size(12).color(c.text_dim));
            content = content.push(
                scrollable(text(answer.clone()).size(12).color(c.text))
                    .height(Length::Fixed(200.0)),
            );
        }
        Some(Err(error)) => {
            content = content.push(
                text(format!("Errore: {error}"))
                    .size(12)
                    .color(Color::from_rgb8(0xf4, 0x47, 0x47)),
            );
        }
        None if ai.busy => {
            content = content.push(text("Richiesta in corso…").size(12).color(c.text_dim));
        }
        None => {}
    }
    let send: Element<'_, Msg> = if ai.busy {
        text("Invia all'AI").size(13).color(c.text_dim).into()
    } else {
        settings_button(c, "Invia all'AI", Msg::BuildPanel(Edit::AiSend))
    };
    let mut buttons = row![Space::new().width(Length::Fill)].spacing(8);
    if matches!(ai.answer, Some(Ok(_))) {
        buttons = buttons.push(settings_button(
            c,
            "Copia risposta",
            Msg::BuildPanel(Edit::AiCopy),
        ));
    }
    buttons = buttons
        .push(send)
        .push(settings_button(c, "Chiudi", Msg::BuildPanel(Edit::AiClose)));
    let panel = container(content.push(buttons.align_y(iced::Alignment::Center)))
        .width(Length::Fixed(620.0))
        .padding(Padding::from(20))
        .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::BuildPanel(Edit::AiClose))
    .into()
}
