//! Terminale integrato: sessioni pty, comandi singoli, vista a griglia.
//!
//! Spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;
use iced::widget::column;

pub(crate) const AUTO_FONT: &str = "Automatica";

/// Preset del terminale esterno (`ui/preferences.py`).
pub(crate) const TERMINALS: [(&str, &str); 10] = [
    ("Automatico (rileva il terminale installato)", ""),
    ("gnome-terminal", "gnome-terminal --working-directory={DIR}"),
    ("konsole", "konsole --workdir {DIR}"),
    ("xfce4-terminal", "xfce4-terminal --working-directory={DIR}"),
    ("tilix", "tilix --working-directory={DIR}"),
    ("alacritty", "alacritty --working-directory {DIR}"),
    ("kitty", "kitty --directory={DIR}"),
    ("lxterminal", "lxterminal --working-directory={DIR}"),
    ("mate-terminal", "mate-terminal --working-directory={DIR}"),
    ("xterm", "xterm -e 'cd {DIR}; exec bash'"),
];

/// Famiglie a spaziatura fissa installate, in ordine alfabetico.
pub(crate) fn monospace_families() -> Vec<String> {
    let mut fonts = fontdb::Database::new();
    fonts.load_system_fonts();
    let mut names: Vec<String> = fonts
        .faces()
        .filter(|face| face.monospaced)
        .filter_map(|face| face.families.first().map(|(name, _)| name.clone()))
        .collect();
    names.sort();
    names.dedup();
    names
}

/// Stato della sessione PTY del terminale (shell persistente).
pub(crate) struct TerminalSession {
    pub(crate) writer: Box<dyn std::io::Write + Send>,
    pub(crate) child: Box<dyn portable_pty::Child + Send>,
    /// Master della PTY: serve per `resize` quando il pannello cambia.
    pub(crate) master: Box<dyn portable_pty::MasterPty + Send>,
    /// Ultime dimensioni (colonne, righe) impostate sulla PTY.
    pub(crate) size: (u16, u16),
}

/// Directory del terminale: cartella scelta, poi documento, poi cwd.
pub(crate) fn terminal_dir_of(state: &State) -> PathBuf {
    state
        .terminal_dir
        .clone()
        .filter(|dir| !dir.as_os_str().is_empty())
        .or_else(|| {
            active_path(state).and_then(|path| {
                path.parent()
                    .filter(|parent| !parent.as_os_str().is_empty())
                    .map(Path::to_path_buf)
            })
        })
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Scrive byte grezzi nella PTY del terminale integrato (spawn se serve).
pub(crate) fn terminal_write_bytes(state: &mut State, bytes: &[u8]) -> Task<Msg> {
    use std::io::Write as _;
    if let Some(session) = state.terminal_session.as_mut() {
        let _ = session.writer.write_all(bytes);
        let _ = session.writer.flush();
        state.terminal_running = true;
        return Task::none();
    }
    match spawn_terminal_pty(state) {
        Ok(task) => {
            if let Some(session) = state.terminal_session.as_mut() {
                let _ = session.writer.write_all(bytes);
                let _ = session.writer.flush();
                state.terminal_running = true;
            }
            task
        }
        Err(error) => {
            state.status = format!("PTY non disponibile: {error}");
            Task::none()
        }
    }
}

/// Traduce un tasto nel byte stream della PTY (terminale integrato):
/// caratteri, Invio=CR, Backspace=DEL, frecce/control come escape.
/// Avvia (o riusa) la shell persistente su PTY e scrive la riga corrente.
/// In caso di errore di spawn ripiega sul comando one-shot precedente.
pub(crate) fn start_terminal(state: &mut State) -> Task<Msg> {
    use std::io::Write as _;
    let line = std::mem::take(&mut state.terminal_input);
    if let Some(session) = state.terminal_session.as_mut() {
        if !line.is_empty() {
            let _ = writeln!(session.writer, "{line}");
            let _ = session.writer.flush();
            state.terminal_running = true;
        }
        return Task::none();
    }
    match spawn_terminal_pty(state) {
        Ok(task) => {
            if !line.is_empty()
                && let Some(session) = state.terminal_session.as_mut()
            {
                let _ = writeln!(session.writer, "{line}");
                let _ = session.writer.flush();
                state.terminal_running = true;
            }
            task
        }
        Err(error) => {
            state.status = format!("PTY non disponibile ({error}), uso comandi singoli");
            state.terminal_input = line;
            start_terminal_oneshot(state)
        }
    }
}

/// Dimensioni PTY (colonne, righe) derivate dalla geometria del pannello:
/// larghezza finestra meno pannelli laterali aperti; altezza dal pannello
/// inferiore meno header/pulsanti. Font terminale 11px: cella ≈6,6×15 px.
pub(crate) fn terminal_pty_size(state: &State) -> (u16, u16) {
    // Area misurata dal widget: righe e colonne esatte.
    if let Some((width, height)) = state.terminal_area {
        let cols = ((width - 16.0) / TERMINAL_CELL_WIDTH) as u16;
        let rows = ((height - 4.0) / TERMINAL_LINE_HEIGHT) as u16;
        return (cols.clamp(20, 400), rows.clamp(2, 200));
    }
    let hidden = |open: bool, width: u16| {
        if open && !state.focus_mode {
            f32::from(width)
        } else {
            0.0
        }
    };
    let left_w = hidden(docks_on(state, false), state.panels.left_width)
        + hidden(docks_on(state, true), state.panels.docks_right_width);
    let vertical_preview = matches!(
        menu::PreviewPosition::from_key(&state.settings.preview_position()),
        menu::PreviewPosition::Bottom
    );
    let right_w = if vertical_preview {
        0.0
    } else {
        hidden(state.panels.right_open, state.panels.right_width)
    };
    let avail_w = (state.window_size.0 - left_w - right_w - 16.0).max(160.0);
    let cols = (avail_w / 6.6) as u16;
    // Linguette in alto, barra Build, barra del terminale, schede in basso.
    let avail_h = (f32::from(state.panels.bottom_height.max(120)) - 124.0).max(45.0);
    let rows = (avail_h / TERMINAL_LINE_HEIGHT) as u16;
    (cols.clamp(20, 400), rows.clamp(4, 200))
}

/// Ridimensiona la PTY viva se la geometria del pannello è cambiata.
pub(crate) fn resize_terminal_pty(state: &mut State) {
    let Some(session) = state.terminal_session.as_ref() else {
        return;
    };
    let size = terminal_pty_size(state);
    if let Some(emulator) = state.terminal_emu.as_mut() {
        emulator.resize(size.0, size.1);
    }
    if session.size == size {
        return;
    }
    let _ = session.master.resize(portable_pty::PtySize {
        rows: size.1,
        cols: size.0,
        pixel_width: 0,
        pixel_height: 0,
    });
    if let Some(session) = state.terminal_session.as_mut() {
        session.size = size;
    }
}

/// Contesto di sostituzione per le attività `tasks.json` dal documento
/// attivo: file, cursore, selezione, simbolo dell'outline al cursore.
pub(crate) fn task_context_for(
    state: &State,
    worktree_root: &Path,
) -> oxi_build::zed_tasks::TaskContext {
    let mut ctx = match active_path(state) {
        Some(path) => {
            oxi_build::zed_tasks::TaskContext::from_file(path, worktree_root.to_path_buf())
        }
        None => oxi_build::zed_tasks::TaskContext {
            worktree_root: Some(worktree_root.to_path_buf()),
            ..Default::default()
        },
    };
    if let Some(editor) = state.active_editor() {
        let (line, column) = editor.cursor_position();
        ctx.row = Some((line + 1) as usize);
        ctx.column = Some((column + 1) as usize);
        let selected = editor.selected_text();
        if !selected.is_empty() {
            ctx.selected_text = Some(selected.to_string());
        }
        ctx.language = Some(menu::language_label(editor.highlight_mode()).to_string());
        if let Some(tab) = state.active()
            && let Some(cache) = state.outline_cache.get(&tab)
        {
            ctx.symbol = cache
                .items
                .iter()
                .rev()
                .find(|item| item.line <= line)
                .map(|item| item.name.clone());
        }
    }
    ctx
}

/// Riga eseguibile per un'attività risolta: `cd` ed `export` codificati
/// nella riga stessa, così girano nel pannello build esistente.
pub(crate) fn task_shell_command(task: &oxi_build::zed_tasks::ResolvedTask) -> String {
    let mut line = String::new();
    if let Some(cwd) = &task.cwd {
        line.push_str(&format!(
            "cd {} && ",
            oxi_build::quote_shell_value(&cwd.to_string_lossy(), false)
        ));
    }
    for (key, value) in &task.env {
        let valid_key = !key.is_empty()
            && key
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !valid_key {
            continue;
        }
        line.push_str(&format!(
            "export {}={}; ",
            key,
            oxi_build::quote_shell_value(value, false)
        ));
    }
    line.push_str(&task.shell_line());
    line
}

pub(crate) fn spawn_terminal_pty(state: &mut State) -> Result<Task<Msg>, String> {
    use std::io::Read as _;
    let dir = terminal_dir_of(state);
    let shell = std::env::var("SHELL")
        .ok()
        .filter(|candidate| {
            Path::new(candidate).is_absolute()
                && std::fs::metadata(candidate).is_ok_and(|meta| {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        meta.permissions().mode() & 0o111 != 0
                    }
                    #[cfg(not(unix))]
                    {
                        true
                    }
                })
        })
        .unwrap_or_else(|| {
            if cfg!(windows) {
                "cmd.exe".to_string()
            } else {
                "/bin/sh".to_string()
            }
        });
    let system = portable_pty::native_pty_system();
    let (cols, rows) = terminal_pty_size(state);
    let pair = system
        .openpty(portable_pty::PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|error| error.to_string())?;
    let mut command = portable_pty::CommandBuilder::new(&shell);
    command.cwd(&dir);
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    let child = pair
        .slave
        .spawn_command(command)
        .map_err(|error| error.to_string())?;
    drop(pair.slave);
    let mut reader = pair
        .master
        .try_clone_reader()
        .map_err(|error| error.to_string())?;
    let writer = pair
        .master
        .take_writer()
        .map_err(|error| error.to_string())?;
    state.terminal_session = Some(TerminalSession {
        writer,
        child,
        master: pair.master,
        size: (cols, rows),
    });
    state.terminal_pty_active = true;
    let mut emulator = terminal_emu::Emulator::new(cols, rows);
    // Come upstream: il log di compilazione resta leggibile sopra il prompt.
    if state.build_terminal && !state.build_output.trim().is_empty() {
        let replay = state.build_output.trim_end().replace('\n', "\r\n");
        emulator.feed(replay.as_bytes());
        emulator.feed(b"\r\n");
    }
    state.terminal_emu = Some(emulator);
    use futures::StreamExt as _;
    let (sender, receiver) = futures::channel::mpsc::unbounded::<BuildEvent>();
    std::thread::spawn(move || {
        let mut buffer = [0u8; 8192];
        // Un carattere UTF-8 può arrivare spezzato fra due letture: la
        // coda incompleta aspetta la lettura successiva.
        let mut pending: Vec<u8> = Vec::new();
        loop {
            match reader.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(read) => {
                    pending.extend_from_slice(&buffer[..read]);
                    let valid = match std::str::from_utf8(&pending) {
                        Ok(_) => pending.len(),
                        Err(error) if error.error_len().is_none() => error.valid_up_to(),
                        Err(_) => pending.len(),
                    };
                    let rest = pending.split_off(valid);
                    let chunk = String::from_utf8_lossy(&pending).into_owned();
                    pending = rest;
                    if chunk.is_empty() {
                        continue;
                    }
                    if sender.unbounded_send(BuildEvent::Partial(chunk)).is_err() {
                        break;
                    }
                }
            }
        }
        let _ = sender.unbounded_send(BuildEvent::Done(Err("pty-eof".to_string())));
    });
    Ok(Task::stream(receiver.map(Msg::TerminalStream)))
}

pub(crate) fn stop_terminal_session(state: &mut State) {
    if let Some(mut session) = state.terminal_session.take() {
        let _ = session.child.kill();
        let _ = session.child.wait();
    }
    state.terminal_pty_active = false;
    state.terminal_running = false;
    state.terminal_emu = None;
}

/// Rendering minimale del testo PTY: rimuove le sequenze ANSI e applica
/// `\r` (sovrascrittura riga) e backspace come un terminale semplice.
pub(crate) fn terminal_display_text(raw: &str) -> String {
    let mut lines: Vec<Vec<char>> = vec![Vec::new()];
    let mut col = 0usize;
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\x1b' => match chars.next() {
                Some('[') => {
                    for next in chars.by_ref() {
                        if ('@'..='~').contains(&next) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    for next in chars.by_ref() {
                        if next == '\x07' {
                            break;
                        }
                        if next == '\x1b' {
                            let _ = chars.next();
                            break;
                        }
                    }
                }
                Some('(') | Some(')') => {
                    let _ = chars.next();
                }
                _ => {}
            },
            '\n' => {
                lines.push(Vec::new());
                col = 0;
            }
            '\r' => {
                col = 0;
            }
            '\x08' | '\x7f' => {
                col = col.saturating_sub(1);
            }
            '\t' => {
                let next_stop = (col / 8 + 1) * 8;
                while col < next_stop {
                    let line = lines.last_mut().expect("riga");
                    if col < line.len() {
                        line[col] = ' ';
                    } else {
                        line.push(' ');
                    }
                    col += 1;
                }
            }
            ch if ch.is_control() => {}
            ch => {
                let line = lines.last_mut().expect("riga");
                if col < line.len() {
                    line[col] = ch;
                } else {
                    while line.len() < col {
                        line.push(' ');
                    }
                    line.push(ch);
                }
                col += 1;
            }
        }
    }
    lines
        .iter()
        .map(|line| line.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn start_terminal_oneshot(state: &mut State) -> Task<Msg> {
    let command = state.terminal_input.trim().to_string();
    if command.is_empty() || state.terminal_running {
        return Task::none();
    }
    let dir = state
        .terminal_dir
        .clone()
        .filter(|dir| !dir.as_os_str().is_empty())
        .or_else(|| {
            active_path(state).and_then(|path| {
                path.parent()
                    .filter(|parent| !parent.as_os_str().is_empty())
                    .map(Path::to_path_buf)
            })
        })
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));
    state.terminal_running = true;
    state.terminal_output.push_str(&format!("$ {command}\n"));
    state.terminal_output_revision = state.terminal_output_revision.wrapping_add(1);
    use futures::StreamExt as _;
    let (sender, receiver) = futures::channel::mpsc::unbounded::<BuildEvent>();
    std::thread::spawn(move || {
        #[cfg(windows)]
        let (program, args) = ("cmd", vec!["/C".to_string(), command]);
        #[cfg(not(windows))]
        let (program, args) = ("sh", vec!["-lc".to_string(), command]);
        let result = process::run_streaming_with_env(
            program,
            &args,
            Some(&dir),
            Duration::from_secs(120),
            &process::CancelHandle::new(),
            &[],
            &mut |line: &str| {
                let _ = sender.unbounded_send(BuildEvent::Partial(line.to_string()));
            },
        )
        .map_err(|error| error.to_string());
        let _ = sender.unbounded_send(BuildEvent::Done(result));
    });
    Task::stream(receiver.map(Msg::TerminalStream))
}

/// Righe visualizzate del terminale: ultime `TERMINAL_VISIBLE_LINES` dopo
/// il filtraggio ANSI. Restituisce `(indice prima riga, righe)`.
pub(crate) fn terminal_display_lines(state: &State) -> (usize, Vec<String>) {
    const WINDOW: usize = 400;
    if state.terminal_output.is_empty() {
        return (
            0,
            vec![
                "Shell pronta: clicca qui dentro e digita (Invio esegue, Ctrl+C interrompe)"
                    .to_string(),
            ],
        );
    }
    if let Ok(cache) = state.terminal_plain_cache.lock()
        && cache.0 == state.terminal_output_revision
    {
        return (cache.1, cache.2.clone());
    }
    let text = terminal_display_text(&state.terminal_output);
    let all: Vec<String> = text.lines().map(str::to_string).collect();
    let start = all.len().saturating_sub(WINDOW);
    let rows = all[start..].to_vec();
    if let Ok(mut cache) = state.terminal_plain_cache.lock() {
        *cache = (state.terminal_output_revision, start, rows.clone());
    }
    (start, rows)
}

/// Primo riferimento `percorso:riga[:colonna]` in una riga di terminale.
pub(crate) fn terminal_line_link(line: &str) -> Option<(String, u64, u64)> {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b':' {
            let num_start = i + 1;
            let mut j = num_start;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > num_start
                && let Ok(line_no) = line[num_start..j].parse::<u64>()
                && line_no > 0
            {
                {
                    let mut col = 0u64;
                    let mut end = j;
                    if bytes.get(j) == Some(&b':') {
                        let col_start = j + 1;
                        let mut k = col_start;
                        while k < bytes.len() && bytes[k].is_ascii_digit() {
                            k += 1;
                        }
                        if k > col_start
                            && let Ok(parsed) = line[col_start..k].parse::<u64>()
                        {
                            col = parsed;
                            end = k;
                        }
                    }
                    let mut start = i;
                    while start > 0 {
                        let b = bytes[start - 1];
                        if b.is_ascii_alphanumeric()
                            || matches!(b, b'/' | b'.' | b'_' | b'-' | b'+' | b'~')
                        {
                            start -= 1;
                        } else {
                            break;
                        }
                    }
                    let path = &line[start..i];
                    if (path.contains('.') || path.contains('/'))
                        && !path.contains("://")
                        && !path.starts_with("//")
                    {
                        let _ = end;
                        return Some((path.to_string(), line_no, col));
                    }
                }
            }
        }
        i += 1;
    }
    None
}

pub(crate) fn terminal_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let red = Color::from_rgb8(0xf4, 0x47, 0x47);
    let tool = |label: &str, message: Msg, color: Color| -> Element<'_, Msg> {
        iced::widget::button(text(label.to_string()).size(11).color(color))
            .on_press(message)
            .padding(Padding::from([2.0, 8.0]))
            .style(chrome_button_style(c, 4.0))
            .into()
    };
    // Barra come `TerminalPanel` upstream: cartella a sinistra, azioni a destra.
    let bar = row![
        text(terminal_dir_of(state).display().to_string())
            .size(11)
            .color(Color::from_rgb8(0x7e, 0xc8, 0xe3)),
        Space::new().width(Length::Fill),
        tool("Ctrl+C", Msg::TerminalCtrl('\x03'), c.text),
        tool("Copia", Msg::TerminalCopy, c.text),
        tool("Pulisci", Msg::TerminalClear, c.text),
        tool("Riavvia", Msg::TerminalRestart, c.text),
        tool("Stop", Msg::TerminalStop, red),
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center)
    .padding(Padding::from([3.0, 8.0]));
    let output: Element<'_, Msg> = match &state.terminal_emu {
        Some(emulator) => terminal_grid(state, emulator, c),
        None => terminal_plain(state, c),
    };
    column![bar, output].height(Length::Fill).into()
}

/// Altezza di una riga del terminale (11 px di carattere): deve
/// corrispondere a `terminal_pty_size`.
pub(crate) const TERMINAL_LINE_HEIGHT: f32 = 15.0;

/// Larghezza di una cella con il carattere monospaziato a 11 px.
pub(crate) const TERMINAL_CELL_WIDTH: f32 = 6.62;

/// Schermo dell'emulatore: una riga di segmenti colorati per riga VT.
pub(crate) fn terminal_grid<'a>(
    state: &'a State,
    emulator: &terminal_emu::Emulator,
    c: Chrome,
) -> Element<'a, Msg> {
    let palette = terminal_emu::Palette {
        foreground: c.text,
        background: c.panel,
        dark: state.settings.is_dark(),
    };
    let mut lines = column![].spacing(0).width(Length::Fill);
    for (index, runs) in emulator
        .rows(palette, state.terminal_focused)
        .into_iter()
        .enumerate()
    {
        let spans: Vec<iced::widget::text::Span<'static, (), Font>> = runs
            .into_iter()
            .map(|run| {
                let font = Font {
                    weight: if run.bold {
                        iced::font::Weight::Bold
                    } else {
                        iced::font::Weight::Normal
                    },
                    style: if run.italic {
                        iced::font::Style::Italic
                    } else {
                        iced::font::Style::Normal
                    },
                    ..Font::MONOSPACE
                };
                iced::widget::text::Span::new(run.text)
                    .font(font)
                    .color(run.fg)
                    .background_maybe(run.bg.map(Background::Color))
                    .underline(run.underline)
                    .strikethrough(run.strikethrough)
            })
            .collect();
        let line = iced::widget::rich_text(spans)
            .size(11)
            .line_height(iced::widget::text::LineHeight::Absolute(
                TERMINAL_LINE_HEIGHT.into(),
            ))
            .wrapping(iced::widget::text::Wrapping::None)
            .width(Length::Fill)
            .height(Length::Fixed(TERMINAL_LINE_HEIGHT));
        lines = lines.push(
            mouse_area(line)
                .on_press(Msg::TerminalFocus)
                .on_double_click(Msg::TerminalLineOpen(index)),
        );
    }
    let history = emulator.display_offset();
    let mut body = column![].height(Length::Fill);
    if history > 0 {
        body = body.push(
            text(format!(
                "↑ cronologia: {history} righe sopra la fine (rotella per tornare giù)"
            ))
            .size(10)
            .color(c.text_dim),
        );
    }
    body = body.push(lines);
    let area = iced::widget::sensor(
        container(body)
            .padding(Padding::from([2.0, 8.0]))
            .width(Length::Fill)
            .height(Length::Fill)
            // Se l'area è più bassa dello schermo VT si perde la riga in
            // alto, mai quella del prompt.
            .align_y(iced::alignment::Vertical::Bottom)
            .clip(true),
    )
    .on_show(Msg::TerminalArea)
    .on_resize(Msg::TerminalArea);
    mouse_area(area)
        .on_press(Msg::TerminalFocus)
        .on_scroll(|delta| {
            let lines = match delta {
                iced::mouse::ScrollDelta::Lines { y, .. } => y * 3.0,
                iced::mouse::ScrollDelta::Pixels { y, .. } => y / TERMINAL_LINE_HEIGHT,
            };
            Msg::TerminalScroll(lines.round() as i32)
        })
        .into()
}

/// Senza PTY (comandi singoli): output come testo semplice.
pub(crate) fn terminal_plain(state: &State, c: Chrome) -> Element<'_, Msg> {
    let (start, lines) = terminal_display_lines(state);
    let mut rows = column![].spacing(0).width(Length::Fill);
    if start > 0 {
        rows = rows.push(
            text(format!("… {start} righe precedenti omesse"))
                .size(11)
                .font(Font::MONOSPACE)
                .color(c.text_dim),
        );
    }
    for (index, line) in lines.iter().enumerate() {
        let label = if line.is_empty() {
            " ".to_string()
        } else {
            line.clone()
        };
        rows = rows.push(
            mouse_area(text(label).size(11).font(Font::MONOSPACE).color(c.text))
                .on_press(Msg::TerminalFocus)
                .on_double_click(Msg::TerminalLineOpen(start + index)),
        );
    }
    scrollable(
        container(rows)
            .padding(Padding::from([4.0, 8.0]))
            .width(Length::Fill),
    )
    .id(TERMINAL_SCROLL_ID)
    .height(Length::Fill)
    .width(Length::Fill)
    .into()
}
