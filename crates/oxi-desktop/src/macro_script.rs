//! Script di macro in Rhai (sul modello degli script di UltraEdit).
//!
//! Lo script gira su un thread suo, con un `Engine` suo; ogni funzione
//! esposta manda una richiesta al thread dell'interfaccia, che la esegue
//! sullo stato e risponde. Niente `unsafe`, nessun accesso diretto allo
//! stato dallo script, niente file né rete (Rhai non li offre). Mentre lo
//! script gira l'interfaccia aspetta: un limite di operazioni e di tempo
//! lo ferma se non termina.
//!
//! Funzioni (righe da 1):
//! `text()`, `selected_text()`, `insert(s)`, `set_text(s)`,
//! `line_count()`, `line(n)`, `current_line()`, `goto_line(n)`,
//! `select_all()`, `eof()`, `path()`, `command("Modifica › Duplica riga")`,
//! `key("ctrl+shift+end")`, `find(q)`, `find_regex(q)`,
//! `replace_all(q, r)`, `replace_all_regex(q, r)`, `status(s)`; `print`
//! scrive nella barra di stato.

use crate::*;
use std::sync::mpsc;

/// Tempo massimo di uno script: oltre, viene interrotto. L'interfaccia
/// aspetta lo script; un ciclo che chiama l'editor senza fine arriva qui
/// (un ciclo puro si ferma prima, al limite di operazioni: ~3 s sull'N97).
const SCRIPT_TIME: Duration = Duration::from_secs(10);
/// Operazioni massime dell'interprete (cicli infiniti senza chiamate).
const SCRIPT_OPERATIONS: u64 = 50_000_000;

/// Richiesta dallo script all'interfaccia.
#[derive(Debug)]
enum Call {
    Text,
    SelectedText,
    Insert(String),
    SetText(String),
    LineCount,
    Line(i64),
    CurrentLine,
    GotoLine(i64),
    SelectAll,
    Eof,
    Path,
    Command(String),
    Key(String),
    Find {
        query: String,
        regex: bool,
    },
    ReplaceAll {
        query: String,
        replace: String,
        regex: bool,
    },
    Status(String),
}

#[derive(Debug)]
enum Reply {
    Unit,
    Str(String),
    Int(i64),
    Bool(bool),
    Err(String),
}

type Request = (Call, mpsc::Sender<Reply>);

/// Lato script: manda la richiesta e attende la risposta.
#[derive(Clone)]
struct Bridge(mpsc::Sender<Request>);

type RhaiResult<T> = Result<T, Box<rhai::EvalAltResult>>;

impl Bridge {
    fn call(&self, call: Call) -> RhaiResult<Reply> {
        let (sender, receiver) = mpsc::channel();
        self.0
            .send((call, sender))
            .map_err(|_| "interfaccia non disponibile".to_string())?;
        match receiver.recv() {
            Ok(Reply::Err(error)) => Err(error.into()),
            Ok(reply) => Ok(reply),
            Err(_) => Err("interfaccia non disponibile".into()),
        }
    }

    fn unit(&self, call: Call) -> RhaiResult<()> {
        self.call(call).map(|_| ())
    }

    fn string(&self, call: Call) -> RhaiResult<String> {
        match self.call(call)? {
            Reply::Str(value) => Ok(value),
            other => Err(format!("risposta inattesa {other:?}").into()),
        }
    }

    fn int(&self, call: Call) -> RhaiResult<i64> {
        match self.call(call)? {
            Reply::Int(value) => Ok(value),
            other => Err(format!("risposta inattesa {other:?}").into()),
        }
    }

    fn boolean(&self, call: Call) -> RhaiResult<bool> {
        match self.call(call)? {
            Reply::Bool(value) => Ok(value),
            other => Err(format!("risposta inattesa {other:?}").into()),
        }
    }
}

fn engine(bridge: &Bridge, started: Instant) -> rhai::Engine {
    let mut engine = rhai::Engine::new();
    engine.set_max_operations(SCRIPT_OPERATIONS);
    engine.on_progress(move |_| {
        (started.elapsed() > SCRIPT_TIME).then(|| rhai::Dynamic::from("tempo scaduto"))
    });
    let b = bridge.clone();
    engine.register_fn("text", move || b.string(Call::Text));
    let b = bridge.clone();
    engine.register_fn("selected_text", move || b.string(Call::SelectedText));
    let b = bridge.clone();
    engine.register_fn("insert", move |s: &str| b.unit(Call::Insert(s.to_string())));
    let b = bridge.clone();
    engine.register_fn("set_text", move |s: &str| {
        b.unit(Call::SetText(s.to_string()))
    });
    let b = bridge.clone();
    engine.register_fn("line_count", move || b.int(Call::LineCount));
    let b = bridge.clone();
    engine.register_fn("line", move |n: i64| b.string(Call::Line(n)));
    let b = bridge.clone();
    engine.register_fn("current_line", move || b.int(Call::CurrentLine));
    let b = bridge.clone();
    engine.register_fn("goto_line", move |n: i64| b.unit(Call::GotoLine(n)));
    let b = bridge.clone();
    engine.register_fn("select_all", move || b.unit(Call::SelectAll));
    let b = bridge.clone();
    engine.register_fn("eof", move || b.boolean(Call::Eof));
    let b = bridge.clone();
    engine.register_fn("path", move || b.string(Call::Path));
    let b = bridge.clone();
    engine.register_fn("command", move |p: &str| {
        b.unit(Call::Command(p.to_string()))
    });
    let b = bridge.clone();
    engine.register_fn("key", move |k: &str| b.unit(Call::Key(k.to_string())));
    let b = bridge.clone();
    engine.register_fn("status", move |s: &str| b.unit(Call::Status(s.to_string())));
    for (name, regex) in [("find", false), ("find_regex", true)] {
        let b = bridge.clone();
        engine.register_fn(name, move |q: &str| {
            b.boolean(Call::Find {
                query: q.to_string(),
                regex,
            })
        });
    }
    for (name, regex) in [("replace_all", false), ("replace_all_regex", true)] {
        let b = bridge.clone();
        engine.register_fn(name, move |q: &str, r: &str| {
            b.int(Call::ReplaceAll {
                query: q.to_string(),
                replace: r.to_string(),
                regex,
            })
        });
    }
    let printer = bridge.clone();
    engine.on_print(move |text| {
        let _ = printer.unit(Call::Status(text.to_string()));
    });
    engine
}

/// Esegue `source` sullo stato; ritorna gli effetti asincroni dei comandi.
pub(crate) fn run(state: &mut State, name: &str, source: String) -> Task<Msg> {
    let (sender, receiver) = mpsc::channel::<Request>();
    let started = Instant::now();
    let worker = std::thread::spawn(move || {
        let bridge = Bridge(sender);
        let engine = engine(&bridge, started);
        let result = engine.run(&source).map_err(|error| error.to_string());
        drop(engine);
        result
    });
    let was_recording = state.macro_recording;
    state.macro_recording = false;
    state.macro_clipboard = None;
    state.set_editor_keyboard(true);
    let mut tasks = Vec::new();
    let mut status: Option<String> = None;
    // Finisce quando il thread chiude il canale (Engine rilasciato).
    while let Ok((call, reply)) = receiver.recv() {
        if let Call::Status(text) = &call {
            status = Some(text.clone());
            let _ = reply.send(Reply::Unit);
            continue;
        }
        let _ = reply.send(execute(state, call, &mut tasks));
    }
    state.macro_recording = was_recording;
    let outcome = worker
        .join()
        .unwrap_or_else(|_| Err("lo script si è interrotto".to_string()));
    state.status = match (outcome, status) {
        (Ok(()), Some(status)) => status,
        (Ok(()), None) => format!("Script «{name}» eseguito"),
        (Err(_), _) if started.elapsed() >= SCRIPT_TIME => {
            format!(
                "Script «{name}»: tempo scaduto ({} s)",
                SCRIPT_TIME.as_secs()
            )
        }
        (Err(error), _) => format!("Script «{name}»: {error}"),
    };
    Task::batch(tasks)
}

/// Carica ed esegue un file `.rhai`.
pub(crate) fn run_file(state: &mut State, path: &Path) -> Task<Msg> {
    let name = macros::library_label(path);
    match fs::read_to_string(path) {
        Ok(source) => run(state, &name, source),
        Err(error) => {
            state.status = format!("Script non caricato: {error}");
            Task::none()
        }
    }
}

fn line_index(editor: &Editor, n: i64) -> Result<u64, String> {
    let count = editor.line_count();
    u64::try_from(n)
        .ok()
        .filter(|n| (1..=count).contains(n))
        .map(|n| n - 1)
        .ok_or_else(|| format!("riga {n} fuori dal documento (1–{count})"))
}

fn execute(state: &mut State, call: Call, tasks: &mut Vec<Task<Msg>>) -> Reply {
    let Some(editor) = state.active_editor() else {
        return Reply::Err("nessun documento attivo".to_string());
    };
    match call {
        Call::Text => Reply::Str(editor.text().to_string()),
        Call::SelectedText => Reply::Str(editor.selected_text().to_string()),
        Call::LineCount => Reply::Int(editor.line_count() as i64),
        Call::CurrentLine => Reply::Int(editor.cursor_position().0 as i64 + 1),
        Call::Eof => Reply::Bool(editor.cursor().0 >= editor.buffer().len_bytes()),
        Call::Line(n) => match line_index(editor, n) {
            Ok(line) => Reply::Str(editor.line_text(line).to_string()),
            Err(error) => Reply::Err(error),
        },
        Call::Path => Reply::Str(
            active_path(state)
                .map(|path| path.display().to_string())
                .unwrap_or_default(),
        ),
        Call::GotoLine(n) => match line_index(editor, n) {
            Ok(line) => {
                let at = editor.offset_for(line, 0);
                if let Some(editor) = state.active_editor_mut() {
                    editor.set_selection(Selection::caret(at));
                }
                Reply::Unit
            }
            Err(error) => Reply::Err(error),
        },
        Call::SelectAll => {
            if let Some(editor) = state.active_editor_mut() {
                let len = editor.buffer().len_bytes();
                editor.set_selection(Selection {
                    anchor: ByteOffset(0),
                    head: ByteOffset(len),
                });
            }
            Reply::Unit
        }
        Call::Insert(text) => edit(state, |_, (a, b)| {
            let (start, end) = (a.min(b), a.max(b));
            let caret = start + text.len();
            textops::Edit {
                start,
                end,
                text,
                selection: (caret, caret),
            }
        }),
        Call::SetText(text) => edit(state, |current, _| textops::Edit {
            start: 0,
            end: current.len(),
            text,
            selection: (0, 0),
        }),
        Call::Command(path) => step(state, &macros::MacroStep::Command { command: path }, tasks),
        Call::Key(chord) => match macros::parse_key_chord(&chord) {
            Some(input) => {
                let step = macros::key_step(&input);
                step_reply(macros::run_step(state, &step, tasks))
            }
            None => Reply::Err(format!("tasto sconosciuto «{chord}»")),
        },
        Call::Find { query, regex } => {
            let find = macros::FindStep {
                op: macros::FindOp::Next,
                query,
                replace: String::new(),
                regex,
                case: state.find_case_sensitive,
                whole: false,
                wrap: false,
                in_selection: false,
            };
            match macros::run_find(state, &find) {
                Ok(()) => Reply::Bool(true),
                Err(macros::StepError::NotFound(_)) => Reply::Bool(false),
                Err(error) => Reply::Err(error.message()),
            }
        }
        Call::ReplaceAll {
            query,
            replace,
            regex,
        } => {
            let find = macros::FindStep {
                op: macros::FindOp::ReplaceAll,
                query,
                replace,
                regex,
                case: state.find_case_sensitive,
                whole: false,
                wrap: true,
                in_selection: false,
            };
            // Conteggio prima di sostituire: dopo, le occorrenze non ci
            // sono più.
            state.find_query = find.query.clone();
            state.find_regex = regex;
            state.find_whole_word = false;
            state.find_in_selection = false;
            state.find_matches.clear();
            refresh_find(state);
            let count = state.find_matches.len() as i64;
            if let Some(error) = state.find_error.clone() {
                return Reply::Err(error);
            }
            if count == 0 {
                return Reply::Int(0);
            }
            match macros::run_find(state, &find) {
                Ok(()) => Reply::Int(count),
                Err(error) => Reply::Err(error.message()),
            }
        }
        Call::Status(_) => Reply::Unit,
    }
}

fn step(state: &mut State, step: &macros::MacroStep, tasks: &mut Vec<Task<Msg>>) -> Reply {
    step_reply(macros::run_step(state, step, tasks))
}

fn step_reply(result: Result<(), macros::StepError>) -> Reply {
    match result {
        Ok(()) => Reply::Unit,
        Err(error) => Reply::Err(error.message()),
    }
}

/// Modifica il documento attivo come un'unica operazione annullabile.
fn edit(state: &mut State, op: impl FnOnce(&str, (usize, usize)) -> textops::Edit) -> Reply {
    if state.active_editor().is_some_and(Editor::is_read_only) {
        return Reply::Err("Documento in sola lettura".to_string());
    }
    state.edit_with(|text, selection| Some(op(text, selection)));
    Reply::Unit
}
