//! Macro registrate per azioni, non per tasti.
//!
//! Un passo è uno di:
//! - `{"command": "Modifica › Duplica riga"}`: una voce di menu (o comando
//!   nascosto), col percorso **non tradotto**, la stessa chiave delle
//!   scorciatoie personalizzate: leggibile e modificabile a mano;
//! - `{"find": {"op": "next", "query": "…", …}}`: Trova/Sostituisci con
//!   tutti i suoi parametri, indipendente dallo stato del pannello;
//! - `{"key": "text:a", "shift": false, "ctrl": false}`: un tasto dato
//!   all'editor (scrittura, frecce, Invio…), il formato storico.
//!
//! I file salvati prima (array nudo di tasti, `{"name", "actions"}`) si
//! caricano invariati.

use crate::*;

/// Operazione di ricerca registrata.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum FindOp {
    Next,
    Previous,
    Replace,
    ReplaceAll,
}

fn yes() -> bool {
    true
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// Ricerca con i parametri in vigore quando è stata eseguita.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct FindStep {
    pub op: FindOp,
    pub query: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub replace: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub regex: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub case: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub whole: bool,
    #[serde(default = "yes")]
    pub wrap: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub in_selection: bool,
}

/// Passo di una macro (vedi la documentazione del modulo).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub(crate) enum MacroStep {
    Command {
        command: String,
    },
    Find {
        find: FindStep,
    },
    Key {
        key: String,
        #[serde(default)]
        shift: bool,
        #[serde(default)]
        ctrl: bool,
    },
}

impl MacroStep {
    /// Tasto testuale (scorciatoia per i test e gli script).
    #[cfg(test)]
    pub(crate) fn text(value: &str) -> Self {
        Self::Key {
            key: format!("text:{value}"),
            shift: false,
            ctrl: false,
        }
    }
}

/// Formato del file: `{"name": ..., "actions": [...]}` come l'oracle;
/// il caricamento accetta anche il vecchio array nudo di `macro.json`.
#[derive(serde::Deserialize, serde::Serialize)]
pub(crate) struct MacroFile {
    pub name: String,
    pub actions: Vec<MacroStep>,
}

/// Legge un file di macro (formato attuale o array nudo).
pub(crate) fn parse_macro_file(json: &str) -> Result<Vec<MacroStep>, String> {
    serde_json::from_str::<MacroFile>(json)
        .map(|file| file.actions)
        .or_else(|_| serde_json::from_str::<Vec<MacroStep>>(json))
        .map_err(|error| error.to_string())
}

pub(crate) fn key_step(input: &oxi_editor::KeyInput) -> MacroStep {
    use oxi_editor::Key;
    let key = match &input.key {
        Key::Text(value) => format!("text:{value}"),
        Key::Enter => "enter".to_string(),
        Key::Tab => "tab".to_string(),
        Key::Backspace => "backspace".to_string(),
        Key::Delete => "delete".to_string(),
        Key::Left => "left".to_string(),
        Key::Right => "right".to_string(),
        Key::Up => "up".to_string(),
        Key::Down => "down".to_string(),
        Key::Home => "home".to_string(),
        Key::End => "end".to_string(),
        Key::PageUp => "pageup".to_string(),
        Key::PageDown => "pagedown".to_string(),
        Key::Insert => "insert".to_string(),
        Key::Escape => "escape".to_string(),
    };
    MacroStep::Key {
        key,
        shift: input.shift,
        ctrl: input.ctrl,
    }
}

pub(crate) fn key_input(key: &str, shift: bool, ctrl: bool) -> Option<oxi_editor::KeyInput> {
    use oxi_editor::Key;
    let key = if let Some(text) = key.strip_prefix("text:") {
        Key::Text(text.to_string())
    } else {
        match key {
            "enter" => Key::Enter,
            "tab" => Key::Tab,
            "backspace" => Key::Backspace,
            "delete" => Key::Delete,
            "left" => Key::Left,
            "right" => Key::Right,
            "up" => Key::Up,
            "down" => Key::Down,
            "home" => Key::Home,
            "end" => Key::End,
            "pageup" => Key::PageUp,
            "pagedown" => Key::PageDown,
            "insert" => Key::Insert,
            "escape" => Key::Escape,
            _ => return None,
        }
    };
    Some(oxi_editor::KeyInput { key, shift, ctrl })
}

/// `"ctrl+shift+end"` → tasto (nomi del formato macro, `+` come
/// separatore; un solo carattere è un tasto testuale).
pub(crate) fn parse_key_chord(chord: &str) -> Option<oxi_editor::KeyInput> {
    let mut shift = false;
    let mut ctrl = false;
    let mut parts: Vec<&str> = chord.split('+').collect();
    // `ctrl++`: l'ultimo `+` è il tasto stesso.
    if chord.ends_with("++") {
        parts.truncate(parts.len().saturating_sub(2));
        parts.push("+");
    }
    let (last, modifiers) = parts.split_last()?;
    for modifier in modifiers {
        match modifier.trim().to_ascii_lowercase().as_str() {
            "ctrl" | "control" => ctrl = true,
            "shift" => shift = true,
            _ => return None,
        }
    }
    let name = last.trim();
    if name.chars().count() == 1 {
        return key_input(&format!("text:{name}"), shift, ctrl);
    }
    key_input(&name.to_ascii_lowercase(), shift, ctrl)
}

/// Menu non tradotti con il contesto corrente: la fonte dei percorsi.
fn italian_commands(state: &State) -> Vec<menu::Menu> {
    menu::commands(&state.menu_context_cached())
}

/// Percorso non tradotto della prima voce che esegue `action`.
pub(crate) fn command_path(state: &State, action: &Action) -> Option<String> {
    let menus = italian_commands(state);
    menu::leaves(&menus)
        .into_iter()
        .find_map(|(path, entry)| match entry {
            menu::Entry::Item { action: item, .. } if item == action => Some(path),
            _ => None,
        })
}

/// Azione della voce `path` (percorso italiano o della lingua corrente),
/// con lo stato abilitato della voce.
pub(crate) fn command_action(state: &State, path: &str) -> Option<(Action, bool)> {
    let wanted = path.trim();
    let lookup = |menus: &[menu::Menu]| {
        menu::leaves(menus)
            .into_iter()
            .find_map(|(leaf, entry)| match entry {
                menu::Entry::Item {
                    action, enabled, ..
                } if leaf == wanted => Some((action.clone(), *enabled)),
                _ => None,
            })
    };
    lookup(&italian_commands(state)).or_else(|| lookup(&state.commands()))
}

/// Azioni che non diventano passi: i comandi delle macro stessi e i
/// dialoghi che aprono soltanto un pannello (la ricerca vera è un passo
/// `find`).
fn never_recorded(action: &Action) -> bool {
    matches!(
        action,
        Action::ToolsMacroRecord
            | Action::ToolsMacroStop
            | Action::ToolsMacroPlay
            | Action::ToolsMacroPlayN
            | Action::ToolsMacroPlayToEnd
            | Action::ToolsMacroSave
            | Action::ToolsMacroLoad
            | Action::ToolsMacroScript
            | Action::ToolsMacroRun(_)
            | Action::Find
            | Action::Replace
            | Action::Quit
    )
}

/// Registra l'azione lanciata dall'utente (solo il livello esterno di
/// `run_action`: le azioni che ne chiamano altre valgono una volta).
pub(crate) fn record_action(state: &mut State, action: &Action) {
    if !state.macro_recording || never_recorded(action) {
        return;
    }
    if let Action::Context(context_menu::Cmd::Run(inner)) = action {
        record_action(state, inner);
        return;
    }
    let step = match action {
        Action::FindNext | Action::FindPrevious if !state.find_query.is_empty() => {
            Some(find_step_now(
                state,
                if *action == Action::FindNext {
                    FindOp::Next
                } else {
                    FindOp::Previous
                },
            ))
        }
        Action::FindNext | Action::FindPrevious => None,
        _ => command_path(state, action).map(|command| MacroStep::Command { command }),
    };
    match step {
        Some(step) => state.macro_steps.push(step),
        None => state.macro_unrecorded += 1,
    }
}

/// Passo di ricerca con i parametri correnti del pannello.
pub(crate) fn find_step_now(state: &State, op: FindOp) -> MacroStep {
    MacroStep::Find {
        find: FindStep {
            op,
            query: state.find_query.clone(),
            replace: if matches!(op, FindOp::Replace | FindOp::ReplaceAll) {
                state.replace_text.clone()
            } else {
                String::new()
            },
            regex: state.find_regex,
            case: state.find_case_sensitive,
            whole: state.find_whole_word,
            wrap: state.find_wrap,
            in_selection: state.find_in_selection,
        },
    }
}

/// Ricerche lanciate dal pannello (Invio, ▲▼, Sostituisci, Tutti).
pub(crate) fn record_find_msg(state: &mut State, msg: &Msg) {
    if !state.macro_recording || state.find_query.is_empty() {
        return;
    }
    let op = match msg {
        Msg::FindStep(true) => FindOp::Next,
        Msg::FindStep(false) => FindOp::Previous,
        Msg::ReplaceOne => FindOp::Replace,
        Msg::ReplaceAll => FindOp::ReplaceAll,
        _ => return,
    };
    let step = find_step_now(state, op);
    state.macro_steps.push(step);
}

/// Tasto dato all'editor durante la registrazione. Ctrl+C/X/V/S sono
/// comandi (Copia, Taglia, Incolla, Salva), non tasti: rieseguiti come
/// tasti leggevano gli appunti in modo asincrono e non incollavano.
pub(crate) fn record_key(state: &mut State, input: &oxi_editor::KeyInput) {
    if !state.macro_recording {
        return;
    }
    if let Some(action) = ctrl_key_action(input) {
        // Ctrl+S passa da `run_action(Save)`, che lo registra già.
        if action == Action::Save {
            return;
        }
        if let Some(command) = command_path(state, &action) {
            state.macro_steps.push(MacroStep::Command { command });
        }
        return;
    }
    state.macro_steps.push(key_step(input));
}

fn ctrl_key_action(input: &oxi_editor::KeyInput) -> Option<Action> {
    let oxi_editor::Key::Text(text) = &input.key else {
        return None;
    };
    if !input.ctrl || input.shift {
        return None;
    }
    match text.to_lowercase().as_str() {
        "c" => Some(Action::Copy),
        "x" => Some(Action::Cut),
        "v" => Some(Action::Paste),
        "s" => Some(Action::Save),
        _ => None,
    }
}

/// Come rieseguire la macro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Repeat {
    Times(usize),
    /// Finché il cursore avanza e non è a fine file (come Notepad++).
    ToEnd,
}

/// Tetto delle ripetizioni «fino a fine file»: un passo che non avanza
/// il cursore ferma prima, questo protegge dai cicli lunghissimi.
const TO_END_MAX: usize = 100_000;
const TO_END_TIME: Duration = Duration::from_secs(20);

/// Riesegue `steps`; non registra durante il replay. Gli effetti
/// asincroni (scrittura negli appunti, dialoghi) tornano come `Task`.
pub(crate) fn replay(state: &mut State, steps: &[MacroStep], repeat: Repeat) -> Task<Msg> {
    if steps.is_empty() {
        state.status = "Nessuna macro registrata o caricata".to_string();
        return Task::none();
    }
    let was_recording = state.macro_recording;
    state.macro_recording = false;
    state.macro_clipboard = None;
    state.set_editor_keyboard(true);
    let started = Instant::now();
    let mut tasks = Vec::new();
    let mut runs = 0usize;
    let mut failure = None;
    let limit = match repeat {
        Repeat::Times(times) => times.max(1),
        Repeat::ToEnd => TO_END_MAX,
    };
    'runs: while runs < limit {
        let before = caret(state);
        for (index, step) in steps.iter().enumerate() {
            if let Err(error) = run_step(state, step, &mut tasks) {
                failure = Some((index + 1, error));
                break 'runs;
            }
        }
        runs += 1;
        if repeat == Repeat::ToEnd {
            let after = caret(state);
            let end = state
                .active_editor()
                .map_or(0, |editor| editor.buffer().len_bytes());
            if after <= before || after >= end || started.elapsed() > TO_END_TIME {
                break;
            }
        }
    }
    state.macro_recording = was_recording;
    state.status = match failure {
        // Fino a fine file, «non trovato» è il modo normale di finire.
        Some((_, StepError::NotFound(_))) if repeat == Repeat::ToEnd => {
            format!("Macro eseguita {runs} volte, fino all'ultima occorrenza")
        }
        Some((step, error)) => {
            format!(
                "Macro interrotta al passo {step} (ripetizione {}): {}",
                runs + 1,
                error.message()
            )
        }
        None => format!(
            "Macro eseguita {times} volte ({} passi)",
            steps.len(),
            times = runs
        ),
    };
    Task::batch(tasks)
}

fn caret(state: &State) -> u64 {
    state.active_editor().map_or(0, |editor| editor.cursor().0)
}

/// Motivo per cui un passo non è andato a buon fine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StepError {
    NotFound(String),
    Other(String),
}

impl StepError {
    pub(crate) fn message(&self) -> String {
        match self {
            Self::NotFound(query) => format!("«{query}» non trovato"),
            Self::Other(message) => message.clone(),
        }
    }
}

pub(crate) fn run_step(
    state: &mut State,
    step: &MacroStep,
    tasks: &mut Vec<Task<Msg>>,
) -> Result<(), StepError> {
    match step {
        MacroStep::Key { key, shift, ctrl } => {
            let input = key_input(key, *shift, *ctrl)
                .ok_or_else(|| StepError::Other(format!("tasto sconosciuto «{key}»")))?;
            // Macro vecchie: Ctrl+C/X/V come tasti diventano i comandi.
            if let Some(action) = ctrl_key_action(&input) {
                return run_command_action(state, action, tasks);
            }
            tasks.push(update(state, Msg::Editor(EditorMsg::Key(input))));
            Ok(())
        }
        MacroStep::Command { command } => {
            let Some((action, enabled)) = command_action(state, command) else {
                return Err(StepError::Other(format!("comando sconosciuto «{command}»")));
            };
            if !enabled {
                return Err(StepError::Other(format!(
                    "comando non disponibile ora «{command}»"
                )));
            }
            run_command_action(state, action, tasks)
        }
        MacroStep::Find { find } => run_find(state, find),
    }
}

/// Esegue un comando; Copia/Taglia/Incolla passano per gli appunti
/// della macro, perché quelli di sistema sono asincroni in iced.
pub(crate) fn run_command_action(
    state: &mut State,
    action: Action,
    tasks: &mut Vec<Task<Msg>>,
) -> Result<(), StepError> {
    match action {
        Action::Paste => {
            let text = state
                .macro_clipboard
                .clone()
                .or_else(system_clipboard_text)
                .or_else(|| state.clipboard_history.first().cloned())
                .ok_or_else(|| StepError::Other("appunti vuoti".to_string()))?;
            state.paste_clipboard(&text);
            Ok(())
        }
        Action::Copy | Action::Cut => {
            let selected = state
                .active_editor()
                .map(|editor| editor.selected_text().to_string())
                .unwrap_or_default();
            if !selected.is_empty() {
                state.macro_clipboard = Some(selected);
            }
            tasks.push(run_action(state, action));
            Ok(())
        }
        action => {
            tasks.push(run_action(state, action));
            Ok(())
        }
    }
}

/// Testo degli appunti di sistema, letto in modo sincrono (arboard). Mai
/// nei test (`OXIPAD_NO_CLIPBOARD_IMAGE`): dipenderebbero dall'utente.
fn system_clipboard_text() -> Option<String> {
    if std::env::var_os("OXIPAD_NO_CLIPBOARD_IMAGE").is_some() {
        return None;
    }
    arboard::Clipboard::new()
        .ok()
        .and_then(|mut clipboard| clipboard.get_text().ok())
        .filter(|text| !text.is_empty())
}

/// Applica i parametri registrati e cerca dal cursore.
pub(crate) fn run_find(state: &mut State, find: &FindStep) -> Result<(), StepError> {
    if find.query.is_empty() {
        return Err(StepError::Other("ricerca vuota".to_string()));
    }
    state.find_query = find.query.clone();
    state.replace_text = find.replace.clone();
    state.find_regex = find.regex;
    state.find_case_sensitive = find.case;
    state.find_whole_word = find.whole;
    state.find_wrap = find.wrap;
    state.find_in_selection = find.in_selection;
    state.find_matches.clear();
    state.find_error = None;
    match find.op {
        FindOp::Next | FindOp::Previous => {
            select_match_from_cursor(state, find, find.op == FindOp::Next)
        }
        FindOp::Replace => {
            // Come il pulsante: sostituisce l'occorrenza dal cursore in
            // avanti (quella selezionata, se lo è).
            select_match_from_cursor(state, find, true)?;
            replace_current(state);
            Ok(())
        }
        FindOp::ReplaceAll => {
            replace_all(state);
            Ok(())
        }
    }
}

/// Seleziona l'occorrenza successiva (o precedente) rispetto alla
/// selezione. Non passa da `find_step`: senza «a capo» il suo indice di
/// partenza (pensato per l'a capo) restava sull'ultima occorrenza.
fn select_match_from_cursor(
    state: &mut State,
    find: &FindStep,
    forward: bool,
) -> Result<(), StepError> {
    refresh_find_from_cursor(state, forward);
    if let Some(error) = state.find_error.clone() {
        return Err(StepError::Other(error));
    }
    let (low, high) = state.active_editor().map_or((0, 0), |editor| {
        let selection = editor.selection();
        (
            selection.anchor.0.min(selection.head.0),
            selection.anchor.0.max(selection.head.0),
        )
    });
    let matches = &state.find_matches;
    let found = if forward {
        matches
            .iter()
            .position(|(start, _)| *start >= high)
            .or_else(|| (find.wrap && !matches.is_empty()).then_some(0))
    } else {
        matches
            .iter()
            .rposition(|(_, end)| *end <= low)
            .or_else(|| (find.wrap && !matches.is_empty()).then(|| matches.len() - 1))
    };
    let Some(index) = found else {
        return Err(StepError::NotFound(find.query.clone()));
    };
    let (start, end) = matches[index];
    state.find_index = index;
    if let Some(editor) = state.active_editor_mut() {
        editor.set_selection(Selection {
            anchor: ByteOffset(start),
            head: ByteOffset(end),
        });
    }
    Ok(())
}

/// Cartella delle macro nominate, come `macros/` dell'oracle.
pub(crate) fn macros_dir() -> PathBuf {
    paths::config_dir().join("macros")
}

/// Macro (`.json`) e script (`.rhai`) salvati, in ordine di nome.
pub(crate) fn library() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(macros_dir())
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext == "json" || ext == "rhai")
        })
        .collect();
    files.sort();
    files
}

/// Etichetta di menu di una macro salvata.
pub(crate) fn library_label(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    if path.extension().is_some_and(|ext| ext == "rhai") {
        format!("{stem} (Rhai)")
    } else {
        stem
    }
}

/// Voce «Macro salvate › …»: carica ed esegue una macro, o lancia uno
/// script.
pub(crate) fn run_saved(state: &mut State, path: &Path) -> Task<Msg> {
    if path.extension().is_some_and(|ext| ext == "rhai") {
        return macro_script::run_file(state, path);
    }
    match fs::read_to_string(path)
        .map_err(|error| error.to_string())
        .and_then(|json| parse_macro_file(&json))
    {
        Ok(steps) => {
            state.macro_steps = steps.clone();
            replay(state, &steps, Repeat::Times(1))
        }
        Err(error) => {
            state.status = format!("Macro non valida: {error}");
            Task::none()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu_audit::{Doc, Env, fresh, isolate_network, select, set_text, text};

    fn command(state: &State, action: Action) -> MacroStep {
        MacroStep::Command {
            command: command_path(state, &action).expect("voce di menu"),
        }
    }

    fn find(op: FindOp, query: &str, replace: &str) -> MacroStep {
        MacroStep::Find {
            find: FindStep {
                op,
                query: query.to_string(),
                replace: replace.to_string(),
                regex: false,
                case: true,
                whole: false,
                wrap: false,
                in_selection: false,
            },
        }
    }

    #[test]
    fn recording_keeps_commands_searches_and_keys_once() {
        isolate_network();
        let env = Env::new("macro-registra");
        let (mut state, _rt) = fresh(&env, 1, Doc::Rs);
        set_text(&mut state, "uno\ndue\n");
        select(&mut state, 0, 0);
        let _ = run_action(&mut state, Action::ToolsMacroRecord);
        // Un comando che ne lancia altri vale un passo solo.
        let _ = run_action(&mut state, Action::SelectAll);
        // F3 senza testo apre soltanto il pannello: nessun passo.
        state.find_query.clear();
        let _ = run_action(&mut state, Action::FindNext);
        state.find_query = "due".to_string();
        let _ = update(&mut state, Msg::FindStep(true));
        let input = oxi_editor::KeyInput::new(oxi_editor::Key::End);
        let _ = update(&mut state, Msg::Editor(EditorMsg::Key(input)));
        // Ctrl+V è il comando Incolla, non un tasto.
        let mut paste = oxi_editor::KeyInput::text("v".to_string());
        paste.ctrl = true;
        let _ = update(&mut state, Msg::Editor(EditorMsg::Key(paste)));
        let _ = run_action(&mut state, Action::ToolsMacroStop);
        let expected = vec![
            command(&state, Action::SelectAll),
            MacroStep::Find {
                find: FindStep {
                    op: FindOp::Next,
                    query: "due".to_string(),
                    replace: String::new(),
                    regex: state.find_regex,
                    case: state.find_case_sensitive,
                    whole: state.find_whole_word,
                    wrap: state.find_wrap,
                    in_selection: state.find_in_selection,
                },
            },
            MacroStep::Key {
                key: "end".to_string(),
                shift: false,
                ctrl: false,
            },
            command(&state, Action::Paste),
        ];
        assert_eq!(state.macro_steps, expected);
        let _ = fs::remove_dir_all(&env.root);
    }

    #[test]
    fn files_round_trip_and_old_formats_load() {
        let steps = vec![
            MacroStep::Command {
                command: "Modifica › Duplica riga".to_string(),
            },
            find(FindOp::ReplaceAll, "a", "b"),
            MacroStep::text("x"),
        ];
        let json = serde_json::to_string(&MacroFile {
            name: "prova".to_string(),
            actions: steps.clone(),
        })
        .unwrap();
        assert!(
            json.contains(r#""command":"Modifica › Duplica riga""#),
            "{json}"
        );
        assert_eq!(parse_macro_file(&json).unwrap(), steps);
        // Array nudo di tasti, senza `shift`/`ctrl`: il formato storico.
        assert_eq!(
            parse_macro_file(r#"[{"key":"text:y"}]"#).unwrap(),
            vec![MacroStep::text("y")]
        );
        // `wrap` assente vale vero, come nel pannello.
        let parsed = parse_macro_file(r#"[{"find":{"op":"next","query":"q"}}]"#).unwrap();
        assert!(matches!(&parsed[0], MacroStep::Find { find } if find.wrap));
        assert!(parse_macro_file(r#"[{"boh":1}]"#).is_err());
    }

    #[test]
    fn replay_runs_commands_searches_and_the_macro_clipboard() {
        isolate_network();
        let env = Env::new("macro-esegui");
        let (mut state, _rt) = fresh(&env, 2, Doc::Rs);
        set_text(&mut state, "uno due\n");
        select(&mut state, 0, 3);
        let steps = vec![
            command(&state, Action::Copy),
            find(FindOp::Next, "due", ""),
            command(&state, Action::Paste),
            find(FindOp::ReplaceAll, "uno", "UNO"),
        ];
        let _ = replay(&mut state, &steps, Repeat::Times(1));
        assert_eq!(text(&state), "UNO UNO\n", "{}", state.status);
        assert!(
            state.status.contains("eseguita 1 volte"),
            "{}",
            state.status
        );
        let _ = fs::remove_dir_all(&env.root);
    }

    #[test]
    fn replay_stops_at_the_failing_step() {
        isolate_network();
        let env = Env::new("macro-errore");
        let (mut state, _rt) = fresh(&env, 3, Doc::Rs);
        set_text(&mut state, "abc\n");
        select(&mut state, 0, 0);
        let steps = vec![
            MacroStep::text("x"),
            MacroStep::Command {
                command: "Menu › Inesistente".to_string(),
            },
            MacroStep::text("y"),
        ];
        let _ = replay(&mut state, &steps, Repeat::Times(3));
        assert_eq!(text(&state), "xabc\n");
        assert!(
            state.status.contains("passo 2") && state.status.contains("Inesistente"),
            "{}",
            state.status
        );
        let _ = fs::remove_dir_all(&env.root);
    }

    #[test]
    fn to_end_stops_when_the_caret_does_not_advance() {
        isolate_network();
        let env = Env::new("macro-fine");
        let (mut state, _rt) = fresh(&env, 4, Doc::Rs);
        set_text(&mut state, "a\nb\nc\n");
        select(&mut state, 0, 0);
        // Inizio riga, «- », riga sotto: fino in fondo, una volta per riga.
        let steps = vec![
            MacroStep::Key {
                key: "home".to_string(),
                shift: false,
                ctrl: false,
            },
            MacroStep::text("-"),
            MacroStep::Key {
                key: "down".to_string(),
                shift: false,
                ctrl: false,
            },
        ];
        let _ = replay(&mut state, &steps, Repeat::ToEnd);
        // Come Notepad++: si ferma quando il cursore arriva a fine file
        // (l'ultima riga vuota è la fine).
        assert_eq!(text(&state), "-a\n-b\n-c\n", "{}", state.status);
        // Un passo che non sposta il cursore non gira all'infinito.
        set_text(&mut state, "abc");
        select(&mut state, 1, 1);
        let still = vec![MacroStep::Key {
            key: "left".to_string(),
            shift: false,
            ctrl: false,
        }];
        let _ = replay(&mut state, &still, Repeat::ToEnd);
        assert!(
            state.status.contains("eseguita 1 volte"),
            "{}",
            state.status
        );
        let _ = fs::remove_dir_all(&env.root);
    }

    #[test]
    fn saved_macros_are_menu_items() {
        isolate_network();
        let env = Env::new("macro-salvate");
        let (mut state, _rt) = fresh(&env, 5, Doc::Rs);
        let _ = fs::create_dir_all(macros_dir());
        let json = macros_dir().join("prefisso.json");
        fs::write(&json, r#"{"name":"prefisso","actions":[{"key":"text:#"}]}"#).unwrap();
        let script = macros_dir().join("doppio.rhai");
        fs::write(&script, r#"insert(selected_text() + selected_text());"#).unwrap();
        state.macro_library = library();
        state.menus_generation = state.menus_generation.wrapping_add(1);
        let leaves: Vec<String> = menu::leaves(&state.commands())
            .into_iter()
            .map(|(path, _)| path)
            .filter(|path| path.contains("Macro salvate"))
            .collect();
        assert!(
            leaves.iter().any(|p| p.ends_with("› prefisso")),
            "{leaves:?}"
        );
        assert!(
            leaves.iter().any(|p| p.ends_with("› doppio (Rhai)")),
            "{leaves:?}"
        );
        set_text(&mut state, "ab");
        select(&mut state, 0, 0);
        let _ = run_action(&mut state, Action::ToolsMacroRun(json.clone()));
        assert_eq!(text(&state), "#ab");
        select(&mut state, 1, 3);
        let _ = run_action(&mut state, Action::ToolsMacroRun(script.clone()));
        assert_eq!(text(&state), "#abab", "{}", state.status);
        let _ = fs::remove_file(json);
        let _ = fs::remove_file(script);
        let _ = fs::remove_dir_all(&env.root);
    }

    /// I percorsi citati nel manuale e nei commenti esistono davvero.
    #[test]
    fn documented_command_paths_resolve() {
        isolate_network();
        let env = Env::new("macro-percorsi");
        let (mut state, _rt) = fresh(&env, 8, Doc::Rs);
        for path in ["Modifica › Seleziona tutto", "Modifica › Duplica riga"] {
            assert!(
                command_action(&state, path).is_some_and(|(_, enabled)| enabled),
                "{path}"
            );
        }
        let manual = include_str!("../../../docs/manuali/MANUAL_EN.md");
        let start = manual
            .find(r#"{"name": "close-todos""#)
            .expect("esempio nel manuale");
        let end = start + manual[start..].find("\n```").expect("fine esempio");
        let steps = parse_macro_file(&manual[start..end]).expect("esempio valido");
        set_text(&mut state, "TODO uno\nTODO due\n");
        select(&mut state, 0, 0);
        let _ = replay(&mut state, &steps, Repeat::Times(1));
        assert_eq!(text(&state), "DONE uno\nDONE due\nfine", "{}", state.status);
        let _ = fs::remove_dir_all(&env.root);
    }

    #[test]
    fn new_macro_items_are_translated() {
        isolate_network();
        let env = Env::new("macro-lingue");
        let (state, _rt) = fresh(&env, 7, Doc::Rs);
        for (lang, wanted) in [
            (
                "en",
                [
                    "Run Macro to End of File",
                    "Run Rhai Script...",
                    "Saved Macros",
                ],
            ),
            (
                "ru",
                [
                    "Выполнить макрос до конца файла",
                    "Выполнить скрипт Rhai...",
                    "Сохранённые макросы",
                ],
            ),
            (
                "zh",
                ["运行宏直到文件末尾", "运行 Rhai 脚本...", "已保存的宏"],
            ),
        ] {
            let mut menus = menu::commands(&state.menu_context_cached());
            i18n::translate_menus(&mut menus, lang);
            let paths: Vec<String> = menu::leaves(&menus).into_iter().map(|(p, _)| p).collect();
            let notes = format!("{menus:?}");
            for label in wanted {
                assert!(
                    paths.iter().any(|p| p.contains(label)) || notes.contains(label),
                    "{lang}: manca «{label}»"
                );
            }
        }
        let _ = fs::remove_dir_all(&env.root);
    }

    #[test]
    fn rhai_scripts_edit_lines_and_report_errors() {
        isolate_network();
        let env = Env::new("macro-rhai");
        let (mut state, _rt) = fresh(&env, 6, Doc::Rs);
        set_text(&mut state, "alfa\nbeta");
        select(&mut state, 0, 0);
        let script = r#"
            for i in 1..=line_count() {
                goto_line(i);
                insert("> ");
            }
            let here = current_line();
            let n = replace_all("a", "A");
            status(`${n} sostituzioni, riga ${here}: ${line(2)}`);
        "#;
        let _ = macro_script::run(&mut state, "prova", script.to_string());
        assert_eq!(text(&state), "> AlfA\n> betA");
        assert_eq!(state.status, "3 sostituzioni, riga 2: > betA");
        // Errori: comando inesistente, riga fuori dal documento, sintassi.
        let _ = macro_script::run(&mut state, "e1", r#"command("Menu › Inesistente");"#.into());
        assert!(
            state.status.contains("comando sconosciuto"),
            "{}",
            state.status
        );
        let _ = macro_script::run(&mut state, "e2", "line(99);".into());
        assert!(
            state.status.contains("fuori dal documento"),
            "{}",
            state.status
        );
        let _ = macro_script::run(&mut state, "e3", "let = ;".into());
        assert!(state.status.starts_with("Script «e3»:"), "{}", state.status);
        // `find` dice se ha trovato, senza interrompere lo script.
        let _ = macro_script::run(
            &mut state,
            "e4",
            r#"goto_line(1); status(`${find("zeta")} ${find("betA")} ${selected_text()}`);"#.into(),
        );
        assert_eq!(state.status, "false true betA");
        let _ = fs::remove_dir_all(&env.root);
    }
}
