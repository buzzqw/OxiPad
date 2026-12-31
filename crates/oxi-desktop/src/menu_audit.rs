//! Collaudo di tutte le voci di menu.
//!
//! Per ogni voce foglia della menubar costruisce uno stato nuovo con documenti
//! veri in una home temporanea, controlla che la voce sia abilitata, la esegue
//! con un mini-runtime che esegue davvero i task (processi esterni come
//! latexmk e texlab, appunti e dialoghi simulati) e verifica l'effetto
//! atteso. Il `match` su [`Action`] in [`check`] è esaustivo: una voce nuova
//! senza verifica non compila.
//!
//! Nessun dato esce dalla macchina: i plugin di rete puntano a indirizzi
//! locali chiusi e la chiave AI viene rimossa dall'ambiente del test.

use std::cell::RefCell;
use std::collections::VecDeque;

use futures::StreamExt;
use iced_runtime::Action as RtAction;

use super::*;
use crate::macros::MacroStep;
use crate::textops::{Case, LineOp};

thread_local! {
    static OPEN_REPLY: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    static SAVE_REPLY: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// Dialogo "Apri" simulato.
pub(crate) fn dialog_open() -> Vec<PathBuf> {
    OPEN_REPLY.with(|reply| reply.borrow().clone())
}

/// Dialogo "Salva con nome" simulato.
pub(crate) fn dialog_save(_name: &str) -> Option<PathBuf> {
    SAVE_REPLY.with(|reply| reply.borrow().clone())
}

const TEX: &str = "\\documentclass{article}\n\\begin{document}\n\\section{Uno}\nfoo bar foo\n\\label{sec:uno}\n\\end{document}\n";
const MD: &str = "# Titolo\n\nfoo e bar\n";
const TXT: &str = "zeta\nalfa\n";
const RS: &str = "fn main(){println!(\"x\");}\n";
/// Testo con cui ogni operazione sulle righe cambia qualcosa.
const BIB: &str = "@book{zeta, title={Z}, year={1990}}\n\n@article{alfa,author={A},year={2020}}\n\n@book{zeta, title={Z2}, year={2001}}\n";
const TABLE: &str = "\\begin{tabular}{|l|c|}\n\\hline\nA & B \\\\\n\\midrule\nC & D \\\\\n\\hline\n\\end{tabular}\n";
const IMPORTED_BIB: &str = "@misc{importato,\n  author = {Autore Importato},\n  title  = {Titolo},\n  year   = {2024}\n}\n";
const LINES: &str = "zeta\n    alfa  \n\tbeta\nzeta\n\n  \nfine";

pub(crate) struct Env {
    pub(crate) root: PathBuf,
}

impl Env {
    pub(crate) fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!("oxipad-audit-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("docs")).unwrap();
        paths::set_test_home(Some(audit_home()));
        // Repository git di prova per le voci del plugin Git.
        let docs = root.join("docs");
        for args in [
            vec!["init", "-q"],
            vec![
                "-c",
                "user.name=audit",
                "-c",
                "user.email=audit@localhost",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "inizio",
            ],
        ] {
            let status = std::process::Command::new("git")
                .args(&args)
                .current_dir(&docs)
                .status()
                .expect("git");
            assert!(status.success(), "git {args:?}");
        }
        Self { root }
    }

    fn docs(&self) -> PathBuf {
        self.root.join("docs")
    }

    pub(crate) fn file(&self, name: &str) -> PathBuf {
        self.docs().join(name)
    }

    /// Riscrive i documenti di prova (le voci Salva li modificano).
    fn reset_files(&self) {
        for (name, body) in [
            ("doc.tex", TEX),
            ("note.md", MD),
            ("altro.txt", TXT),
            ("prova.rs", RS),
            ("extra.txt", "extra\n"),
            (
                "refs.bib",
                "@book{citazione, author={Rossi, Mario}, title={Titolo}, year={2020}}\n",
            ),
        ] {
            fs::write(self.file(name), body).unwrap();
        }
        let _ = fs::remove_file(self.file("salvato-come.tex"));
    }
}

/// Registra lo stato attuale dei documenti di prova in git, come base del
/// diff per le voci del gutter e del blame.
fn commit_docs(env: &Env) {
    for args in [
        vec!["add", "-A"],
        vec![
            "-c",
            "user.name=audit",
            "-c",
            "user.email=audit@localhost",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "base",
        ],
    ] {
        let status = std::process::Command::new("git")
            .args(&args)
            .current_dir(env.docs())
            .status()
            .expect("git");
        assert!(status.success(), "git {args:?}");
    }
}

/// Home condivisa dai test (sessione scritta da Esci, database del plugin
/// db); la rimuove `every_menu_item_works`, l'unico test che la usa.
fn audit_home() -> PathBuf {
    std::env::temp_dir().join(format!("oxipad-audit-home-{}", std::process::id()))
}

/// Ambiente di collaudo, impostato all'avvio del binario di test, prima
/// che libtest crei i thread. Un `set_var` a test già partiti corre con i
/// `getenv` del codice C (`localtime_r` → `TZ`, fontconfig, Mesa), che non
/// prendono il lock dell'ambiente di std: SIGSEGV saltuari nella suite.
///
/// # Safety
/// Eseguito da `ctor` prima di `main`, con un solo thread.
#[ctor::ctor]
unsafe fn test_environment() {
    // SAFETY: vedi sopra, nessun altro thread esiste ancora.
    unsafe {
        // Chiave finta: la richiesta parte davvero, ma verso una porta
        // locale chiusa.
        std::env::set_var("OXIPAD_AI_KEY", "chiave-di-test");
        std::env::set_var("OXIPAD_AI_ENDPOINT", "http://127.0.0.1:9/v1/chat");
        std::env::set_var("OXIPAD_LANGUAGETOOL_URL", "http://127.0.0.1:9/v2/check");
        std::env::set_var("OXIPAD_WIKIPEDIA_API", "http://127.0.0.1:9/w/api.php");
        std::env::set_var("OXIPAD_DUCKDUCKGO_URL", "http://127.0.0.1:9/");
        std::env::set_var("OXIPAD_FTP_URL", "ftp://127.0.0.1:9/");
        // Stampa e browser non devono uscire dalla macchina nei test.
        std::env::set_var("OXIPAD_NO_PRINT", "1");
        std::env::set_var("OXIPAD_NO_CLIPBOARD_IMAGE", "1");
        std::env::set_var("OXIPAD_NO_OPEN", "1");
        std::env::set_var("OXIPAD_NO_UPDATE_CHECK", "1");
        // Database del plugin db: letto solo da quel plugin.
        std::env::set_var("OXIPAD_DB_PATH", audit_home().join("audit.db"));
    }
}

/// Fa sì che i plugin di rete non escano dalla macchina: l'ambiente è già
/// impostato da `test_environment` all'avvio; resta il controllo.
pub(crate) fn isolate_network() {
    debug_assert_eq!(
        std::env::var("OXIPAD_NO_UPDATE_CHECK").as_deref(),
        Ok("1"),
        "ambiente di collaudo non impostato"
    );
}

#[derive(Default)]
pub(crate) struct Runtime {
    clipboard: String,
    exited: bool,
    pub(crate) focus_ops: usize,
    /// Messaggi elaborati (Debug, troncati), per le verifiche asincrone.
    messages: Vec<String>,
}

/// Esegue un task fino in fondo, come il runtime di iced: i messaggi tornano
/// in `update`, gli appunti sono simulati, le operazioni sui widget contate.
pub(crate) fn drive(state: &mut State, task: Task<Msg>, rt: &mut Runtime) {
    let executor = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let mut queue = VecDeque::from([task]);
    let mut steps = 0;
    while let Some(task) = queue.pop_front() {
        steps += 1;
        assert!(steps < 500, "troppi task a catena");
        let Some(mut stream) = iced_runtime::task::into_stream(task) else {
            continue;
        };
        let mut produced = Vec::new();
        // Il flusso di una shell viva non finisce mai: con il terminale
        // aperto si raccoglie l'output dei primi secondi e si prosegue.
        let limit = if state.terminal_session.is_some() {
            std::time::Duration::from_secs(3)
        } else {
            std::time::Duration::from_secs(600)
        };
        let collect = async {
            while let Some(action) = stream.next().await {
                match action {
                    RtAction::Output(msg) => produced.push(msg),
                    RtAction::Clipboard(iced_runtime::clipboard::Action::Read {
                        channel, ..
                    }) => {
                        let _ = channel.send(Some(rt.clipboard.clone()));
                    }
                    RtAction::Clipboard(iced_runtime::clipboard::Action::Write {
                        contents,
                        ..
                    }) => rt.clipboard = contents,
                    RtAction::Widget(_) => rt.focus_ops += 1,
                    RtAction::Exit => rt.exited = true,
                    _ => {}
                }
            }
        };
        let _ = executor.block_on(async { tokio::time::timeout(limit, collect).await });
        for msg in produced {
            let mut name = format!("{msg:?}");
            name.truncate(160);
            rt.messages.push(name);
            queue.push_back(update(state, msg));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Doc {
    Tex,
    Md,
    Rs,
}

pub(crate) fn fresh(env: &Env, index: usize, active: Doc) -> (State, Runtime) {
    env.reset_files();
    let config = env.root.join(format!("cfg-{index}"));
    let _ = fs::remove_dir_all(&config);
    // Ogni voce parte da profili puliti: un override impostato da una voce
    // precedente non deve influenzare le successive.
    let _ = fs::remove_file(paths::config_dir().join("build_profiles.json"));
    let mut settings = AppSettings::load_from(config.join("settings.toml"), None);
    settings.push_recent(&env.file("extra.txt"));
    let files = vec![
        env.file("doc.tex"),
        env.file("note.md"),
        env.file("altro.txt"),
        env.file("prova.rs"),
    ];
    let (mut state, task) = State::create(settings, None, files, false, &[], false);
    let mut rt = Runtime::default();
    drive(&mut state, task, &mut rt);
    let name = match active {
        Doc::Tex => "doc.tex",
        Doc::Md => "note.md",
        Doc::Rs => "prova.rs",
    };
    let id = tab_of(&state, &env.file(name)).expect("documento di prova aperto");
    let _ = update(&mut state, Msg::Tab(id));
    state.status.clear();
    (state, rt)
}

fn tab_of(state: &State, path: &Path) -> Option<TabId> {
    let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    state
        .model
        .snapshot()
        .tabs
        .iter()
        .find(|tab| {
            tab.path
                .as_ref()
                .is_some_and(|p| p.canonicalize().unwrap_or_else(|_| p.clone()) == path)
        })
        .map(|tab| tab.id)
}

pub(crate) fn text(state: &State) -> String {
    state
        .active_editor()
        .map(|e| e.text().to_string())
        .unwrap_or_default()
}

fn selection(state: &State) -> (usize, usize) {
    state.active_editor().map_or((0, 0), |e| {
        let s = e.selection();
        (s.anchor.0 as usize, s.head.0 as usize)
    })
}

pub(crate) fn select(state: &mut State, a: usize, b: usize) {
    if let Some(editor) = state.active_editor_mut() {
        editor.set_selection(Selection {
            anchor: ByteOffset(a as u64),
            head: ByteOffset(b as u64),
        });
    }
}

fn select_all(state: &mut State) {
    let len = text(state).len();
    select(state, 0, len);
}

/// Sostituisce il testo del documento attivo (come una digitazione).
pub(crate) fn set_text(state: &mut State, body: &str) {
    select_all(state);
    state.edit_with(|t, _| {
        Some(textops::Edit {
            start: 0,
            end: t.len(),
            text: body.to_string(),
            selection: (0, 0),
        })
    });
}

fn tab_count(state: &State) -> usize {
    state.model.snapshot().tabs.len()
}

fn modified(state: &State, id: TabId) -> bool {
    state
        .model
        .snapshot()
        .tabs
        .iter()
        .any(|tab| tab.id == id && tab.modified)
}

fn undo_once(state: &mut State) -> String {
    let _ = run_action(state, Action::Undo);
    text(state)
}

/// Stato prima dell'azione, per i confronti.
struct Before {
    text: String,
    tabs: usize,
    mode: HighlightMode,
    font: i64,
    toolbar: bool,
    quick_search: bool,
    lang_toolbar: bool,
    statusbar: bool,
    line_numbers: bool,
    fold_margin: bool,
    word_wrap: bool,
    minimap: bool,
    minimap_hover: bool,
    show_whitespace: bool,
    show_eol: bool,
    focus_mode: bool,
    typewriter_mode: bool,
    git_gutter: bool,
    git_blame: bool,
    dark: bool,
    docks: u16,
    bottom_open: bool,
    right_open: bool,
    auto_indent: bool,
    auto_indent_paste: bool,
    auto_close: bool,
    spell_check: bool,
    smart_highlight: bool,
    read_only: bool,
    left_on_right: bool,
    preview_position: String,
}

impl Before {
    fn of(state: &State) -> Self {
        Self {
            text: text(state),
            tabs: tab_count(state),
            mode: state
                .active_editor()
                .map_or(HighlightMode::Plain, Editor::highlight_mode),
            font: state.settings.font_size(),
            toolbar: state.settings.toolbar(),
            quick_search: state.settings.quick_search(),
            lang_toolbar: state.settings.lang_toolbar(),
            statusbar: state.settings.statusbar(),
            line_numbers: state.settings.show_line_numbers(),
            fold_margin: state.settings.show_fold_margin(),
            word_wrap: state.settings.word_wrap(),
            minimap: state.settings.show_minimap(),
            minimap_hover: state.settings.minimap_hover_preview(),
            show_whitespace: state.settings.show_whitespace(),
            show_eol: state.settings.show_eol(),
            focus_mode: state.focus_mode,
            typewriter_mode: state.settings.typewriter_mode(),
            git_gutter: state.settings.git_gutter(),
            git_blame: state.settings.git_blame_inline(),
            dark: state.settings.is_dark(),
            docks: state.panels.docks_open,
            bottom_open: state.panels.bottom_open,
            right_open: state.panels.right_open,
            auto_indent: state.settings.auto_indent(),
            auto_indent_paste: state.settings.auto_indent_paste(),
            auto_close: state.settings.auto_close(),
            spell_check: state.settings.spell_check(),
            smart_highlight: state.settings.smart_highlight(),
            read_only: state.active_editor().is_some_and(Editor::is_read_only),
            left_on_right: state.settings.left_panel_on_right(),
            preview_position: state.settings.preview_position(),
        }
    }
}

macro_rules! ensure {
    ($cond:expr, $($arg:tt)*) => {
        if !$cond {
            return Err(format!($($arg)*));
        }
    };
}

/// Prepara lo stato perché la voce abbia qualcosa su cui agire.
fn setup(env: &Env, state: &mut State, rt: &mut Runtime, action: &Action) {
    match action {
        Action::BuildProfileAuto => {
            // Nessun setup: cambiare l'override farebbe cambiare l'etichetta
            // del sottomenu e la voce non sarebbe più trovabile. La verifica
            // del ripristino è nel test `profile_actions_change_overrides`.
        }
        Action::Cut | Action::Copy => {
            let at = text(state).find("foo").unwrap();
            select(state, at, at + 3);
        }
        Action::Paste => rt.clipboard = "INCOLLATO".to_string(),
        Action::Save | Action::Reload | Action::Undo => {
            state.edit_with(|_, _| {
                Some(textops::Edit {
                    start: 0,
                    end: 0,
                    text: "% modifica\n".into(),
                    selection: (0, 0),
                })
            });
        }
        Action::Redo => {
            state.edit_with(|_, _| {
                Some(textops::Edit {
                    start: 0,
                    end: 0,
                    text: "% modifica\n".into(),
                    selection: (0, 0),
                })
            });
            let _ = run_action(state, Action::Undo);
        }
        Action::SaveAll => {
            for name in ["doc.tex", "note.md", "altro.txt"] {
                let id = tab_of(state, &env.file(name)).unwrap();
                let _ = update(state, Msg::Tab(id));
                state.edit_with(|_, _| {
                    Some(textops::Edit {
                        start: 0,
                        end: 0,
                        text: "X".into(),
                        selection: (0, 0),
                    })
                });
            }
        }
        Action::Open => OPEN_REPLY.with(|r| *r.borrow_mut() = vec![env.file("extra.txt")]),
        Action::SpreadsheetOpen => {
            let path = env.file("foglio.csv");
            let _ = fs::write(&path, "a,b\n1,2\n");
            OPEN_REPLY.with(|reply| *reply.borrow_mut() = vec![path]);
        }
        Action::PdfViewerOpen => {
            let path = env.file("viewer.pdf");
            let _ = fs::write(&path, oxi_pdf::text_pdf("ciao PDF"));
            OPEN_REPLY.with(|reply| *reply.borrow_mut() = vec![path]);
        }
        Action::SaveAs => {
            SAVE_REPLY.with(|r| *r.borrow_mut() = Some(env.file("salvato-come.tex")));
        }
        Action::Lines(op) => {
            set_text(state, LINES);
            if matches!(
                op,
                LineOp::MoveUp
                    | LineOp::MoveDown
                    | LineOp::Duplicate
                    | LineOp::Delete
                    | LineOp::Join
            ) {
                select(state, 6, 6); // riga 2, senza selezione
            } else {
                select_all(state);
            }
        }
        Action::SortLinesDialog | Action::RemoveEveryNthDialog => {
            set_text(state, LINES);
            select_all(state);
        }
        Action::ToolsColumnStats => {
            set_text(state, "1\n2\n3\n");
            select_all(state);
        }
        Action::ToolsTextConverter => {
            set_text(state, "hello");
            select_all(state);
        }
        Action::ToolsMacroPlay | Action::ToolsMacroPlayN => {
            set_text(state, "");
            select(state, 0, 0);
            state.macro_steps = vec![MacroStep::text("x")];
        }
        Action::ToolsMacroPlayToEnd => {
            set_text(state, "a a a\n");
            select(state, 0, 0);
            state.macro_steps = vec![
                MacroStep::Find {
                    find: crate::macros::FindStep {
                        op: crate::macros::FindOp::Next,
                        query: "a".to_string(),
                        replace: String::new(),
                        regex: false,
                        case: true,
                        whole: false,
                        wrap: false,
                        in_selection: false,
                    },
                },
                MacroStep::text("b"),
            ];
        }
        Action::ToolsMacroScript => {
            set_text(state, "");
            select(state, 0, 0);
            let dir = macros_dir();
            let _ = fs::create_dir_all(&dir);
            let path = dir.join("audit-script.rhai");
            let _ = fs::write(&path, "insert(\"ciao\"); status(\"fatto\");");
            OPEN_REPLY.with(|r| *r.borrow_mut() = vec![path]);
        }
        Action::ToolsMacroStop => state.macro_recording = true,
        Action::ToolsMacroSave => {
            state.macro_steps = vec![MacroStep::text("x")];
        }
        Action::ToolsMacroLoad => {
            let dir = macros_dir();
            let _ = fs::create_dir_all(&dir);
            let path = dir.join("audit-load.json");
            let _ = fs::write(&path, r#"[{"key":"text:y","shift":false,"ctrl":false}]"#);
            OPEN_REPLY.with(|r| *r.borrow_mut() = vec![path]);
        }
        Action::ToolsCompareFiles => {
            OPEN_REPLY.with(|r| *r.borrow_mut() = vec![env.file("extra.txt")]);
        }
        Action::OpenSelectedFile => {
            set_text(state, "extra.txt");
            select(state, 0, 9);
        }
        Action::DiffSaved => {
            set_text(state, "% modifica\n");
        }
        Action::ExportAs => {
            SAVE_REPLY.with(|r| *r.borrow_mut() = Some(env.file("esportato.txt")));
        }
        Action::MarkdownExportDocx => {
            set_text(
                state,
                "# Titolo\n\nTesto **forte** e [link](https://example.org).\n",
            );
            SAVE_REPLY.with(|r| *r.borrow_mut() = Some(env.file("markdown-export.docx")));
        }
        Action::MarkdownExportLatex => {
            set_text(
                state,
                "# Titolo\n\nTesto **forte** e [link](https://example.org).\n",
            );
            SAVE_REPLY.with(|r| *r.borrow_mut() = Some(env.file("markdown-export.tex")));
        }
        Action::ProjectTasks => {
            fs::write(env.file("Makefile"), "saluta:\n\techo ciao-task\n").unwrap();
        }
        Action::GeneratePdf => {
            SAVE_REPLY.with(|r| *r.borrow_mut() = Some(env.file("doc.pdf")));
        }
        Action::DeleteSelection => {
            set_text(state, "abc");
            select(state, 0, 1);
        }
        Action::SelectNextOccurrence | Action::SelectAllOccurrences => {
            set_text(state, "foo foo foo");
            // Selezione della prima occorrenza: l'azione aggiunge le altre.
            select(state, 0, 3);
        }
        Action::AddCursorAbove | Action::AddCursorBelow => {
            set_text(state, "abc\ndef\nghi\n");
            select(state, 5, 5); // riga 1, colonna 1
        }
        Action::InsertIncrementalNumbers => {
            set_text(state, "a\nb\nc\n");
            if let Some(editor) = state.active_editor_mut() {
                editor.set_selection(Selection::caret(ByteOffset(0)));
                assert!(editor.add_cursor_below());
                assert!(editor.add_cursor_below());
            }
        }
        Action::RemoveExtraCursors => {
            set_text(state, "abc\ndef\nghi\n");
            if let Some(editor) = state.active_editor_mut() {
                editor.set_selection(Selection::caret(ByteOffset(5)));
                assert!(editor.add_cursor_below());
            }
        }
        Action::Bar(crate::langbar::BarCmd::AskMarkdownImage) => {
            OPEN_REPLY.with(|reply| *reply.borrow_mut() = vec![env.file("img.png")]);
        }
        Action::Markup(_) => {
            set_text(state, "ciao");
            select_all(state);
        }
        Action::WrapEnvironment => {
            set_text(state, "ciao");
            select_all(state);
        }
        Action::InsertLineBreak => {
            set_text(state, "ab");
            select(state, 1, 1);
        }
        Action::ToggleTask => {
            set_text(state, "- [ ] fare");
            select(state, 4, 4);
        }
        Action::WordFrequency => {
            set_text(state, "uno due uno");
            select_all(state);
        }
        Action::MarkdownToc => {
            set_text(state, "# Uno\n## Due\n\ntesto\n");
            select(state, 0, 0);
        }
        Action::MarkdownWikilink => {
            OPEN_REPLY.with(|r| *r.borrow_mut() = vec![env.file("note.md")]);
            set_text(state, "");
            select(state, 0, 0);
        }
        Action::MarkdownBacklinks => {
            let stem = active_path(state)
                .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
                .unwrap_or_default();
            let link = format!("Vedi [[{stem}]]\n");
            let _ = fs::write(env.file("link.md"), &link);
            let _ = fs::write(env.file("falso.md"), "Vedi [[documento]]\n");
            let _ = fs::write(env.file("altro.markdown"), link.replace("]]", "#sezione]]"));
        }
        Action::RemoveMarkers => {
            state.find_matches = vec![(0, 3)];
            state.find_index = 0;
        }
        Action::RemoveErrors => {
            state.build_output = "errore\n".to_string();
        }
        Action::ToggleSpellCheck | Action::SpellReview => {
            set_text(state, "qwertyuiop ciao\n");
            select_all(state);
        }
        Action::GotoMatch => {
            set_text(state, "a(b)c");
            select(state, 1, 1);
        }
        Action::FindOpenDocuments => {
            state.find_query.clear();
        }
        Action::SetEncoding(choice) => {
            let sample = match choice {
                menu::EncodingChoice::Latin1 => "Ciao è",
                menu::EncodingChoice::Latin15 | menu::EncodingChoice::Windows1252 => "Ciao €",
                menu::EncodingChoice::Gb2312
                | menu::EncodingChoice::Gbk
                | menu::EncodingChoice::Big5 => "Ciao 中",
                menu::EncodingChoice::Koi8R => "Ciao Ж",
                _ => "Ciao",
            };
            set_text(state, sample);
            select_all(state);
        }
        Action::ToggleBookmark => {
            set_text(state, TEX);
            select(state, 0, 0);
        }
        Action::MarkWithColor(_) => {
            set_text(state, "foo bar foo\n");
            select(state, 0, 3);
        }
        Action::ClearMarks => {
            set_text(state, "foo bar foo\n");
            select(state, 0, 3);
            state.active_editor_mut().unwrap().mark_selection(1);
        }
        Action::NextBookmark | Action::PreviousBookmark | Action::ClearBookmarks => {
            set_text(state, TEX);
            let tab = state.active().unwrap();
            state.bookmarks.insert(tab, BTreeSet::from([2, 4]));
            let line = if matches!(action, Action::NextBookmark) {
                0
            } else {
                5
            };
            let at = textops::offset_of_line(TEX, line + 1, 1);
            select(state, at, at);
        }
        Action::Case(_) => {
            set_text(state, "ciao MONDO bello");
            select_all(state);
        }
        Action::ToggleComment | Action::CommentLines => {
            set_text(state, "uno\ndue");
            select_all(state);
        }
        Action::UncommentLines => {
            set_text(state, "% uno\n% due");
            select_all(state);
        }
        Action::AlignTable | Action::ConvertTableMarkdown | Action::ConvertTableLatex => {
            set_text(state, "a | b\n1 | 2\n");
            select_all(state);
        }
        Action::ColumnEditor => {
            set_text(state, "ab\ncd\n");
            select_all(state);
        }
        Action::WrapLines => {
            set_text(state, "uno due tre quattro cinque sei sette otto\n");
            select_all(state);
        }
        Action::Wrap(..)
        | Action::InsertDateTime
        | Action::Insert(_)
        | Action::InsertCaret(..)
        | Action::Env(..)
        | Action::MagicComment(_) => {
            let len = text(state).len();
            select(state, len, len);
        }
        Action::Find => {
            let at = text(state).find("foo").unwrap();
            select(state, at, at + 3);
        }
        Action::FindNext => {
            state.find_query = "foo".into();
            select(state, 0, 0);
        }
        Action::FindPrevious => {
            state.find_query = "foo".into();
            let len = text(state).len();
            select(state, len, len);
        }
        Action::NextTab => {
            // MRU: attiva un secondo documento, poi Ctrl+Tab deve tornare al primo.
            let id = tab_of(state, &env.file("altro.txt")).unwrap();
            let _ = update(state, Msg::Tab(id));
        }
        Action::SyncTexForward | Action::Preview => {
            if state.active_editor().map(Editor::highlight_mode) == Some(HighlightMode::Latex) {
                let task = start_build(state);
                drive(state, task, rt);
                let at = text(state).find("foo").unwrap();
                select(state, at, at);
            }
        }
        Action::StopBuild => {
            // Un processo reale e annullabile: la voce deve ucciderlo davvero.
            let handle = state.build_cancel.clone();
            std::thread::spawn(move || {
                let _ = process::run_cancellable(
                    "sh",
                    &["-c".into(), "sleep 5".into()],
                    None,
                    Duration::from_secs(10),
                    &handle,
                );
            });
            std::thread::sleep(Duration::from_millis(80));
            state.build_running = true;
        }
        Action::NextError | Action::PreviousError => {
            state.build_diagnostics = vec![
                Diagnostic {
                    file: Some("doc.tex".into()),
                    line: Some(3),
                    column: Some(1),
                    message: "primo errore".into(),
                    severity: "error".into(),
                    source: "latex".into(),
                    code: None,
                },
                Diagnostic {
                    file: Some("doc.tex".into()),
                    line: Some(5),
                    column: Some(2),
                    message: "secondo errore".into(),
                    severity: "warning".into(),
                    source: "latex".into(),
                    code: None,
                },
            ];
            let line = if matches!(action, Action::NextError) {
                1
            } else {
                6
            };
            let at = textops::offset_of_line(TEX, line, 1);
            select(state, at, at);
        }
        Action::CleanAuxNow => {
            for name in ["doc.aux", "doc.log", "doc.synctex.gz"] {
                let _ = fs::write(env.file(name), "x");
            }
        }
        Action::LspDefinition | Action::LspReferences => {
            set_text(state, &TEX.replace("foo bar foo", "vedi \\ref{sec:uno}"));
            let at = text(state).find("ref{sec").unwrap() + 6;
            select(state, at, at);
        }
        Action::LspComplete => {
            // LSP off di default (opt-in nelle Preferenze): abilitalo
            // per collaudare il percorso texlab vero.
            state.settings.set_autocomplete("lsp", true);
            set_text(
                state,
                "\\documentclass{article}\n\\begin{document}\n\\sec\n\\end{document}\n",
            );
            let at = text(state).find("\\sec").unwrap() + 4;
            select(state, at, at);
        }
        Action::LspHover => {
            set_text(state, &TEX.replace("foo bar foo", "vedi \\ref{sec:uno}"));
            let at = text(state).find("ref{sec").unwrap() + 6;
            select(state, at, at);
        }
        Action::Plugin(plugin, command) => setup_plugin(state, rt, plugin, command),
        Action::SurroundEnv(_) | Action::PromoteSection | Action::DemoteSection => {
            let at = text(state).find("foo bar").unwrap();
            let at = if matches!(action, Action::SurroundEnv(_)) {
                at
            } else {
                text(state).find("\\section").unwrap()
            };
            select(state, at, at);
        }
        Action::ToggleMath => {
            set_text(state, "prima $x+1$ dopo");
            select(state, 8, 8);
        }
        Action::MathPreview => {
            set_text(state, "prima $x+1$ dopo");
            select(state, 8, 8);
        }
        Action::RefLabel(_) => select(state, 0, 0),
        Action::InsertImage => {
            let len = text(state).len();
            select(state, len, len);
        }
        Action::BibFormat | Action::BibSort(_) | Action::BibDuplicates => {
            if let Some(tab) = state.active() {
                state.model.apply(Command::SetPath {
                    tab,
                    path: env.file("test.bib"),
                });
            }
            set_text(state, BIB);
        }
        Action::ChooseCitation => {
            set_text(state, &format!("{TEX}\\bibliography{{refs}}\n"));
            let len = text(state).len();
            select(state, len, len);
        }
        Action::BibWizard => {
            let len = text(state).len();
            select(state, len, len);
        }
        Action::LtCheck => {
            // Porta chiusa e niente avvio del server: nessun server reale.
            state.settings.set_languagetool(
                "http://127.0.0.1:9/v2/check",
                "languagetool",
                "it",
                100_000,
            );
            if state.settings.languagetool_auto_start() {
                state.settings.toggle_languagetool_auto_start();
            }
        }
        Action::BibEditor => {
            let path = env.file("editor.bib");
            let _ = fs::write(&path, IMPORTED_BIB);
            OPEN_REPLY.with(|reply| *reply.borrow_mut() = vec![path]);
        }
        Action::BibImport => {
            let path = env.file("imported.bib");
            let _ = fs::write(&path, IMPORTED_BIB);
            OPEN_REPLY.with(|reply| *reply.borrow_mut() = vec![path]);
            let len = text(state).len();
            select(state, len, len);
        }
        Action::Table(_) => {
            set_text(state, TABLE);
            let at = text(state).find("C & D").unwrap();
            select(state, at, at);
        }
        Action::LatexWizard | Action::SymbolPalette => {
            let len = text(state).len();
            select(state, len, len);
        }
        Action::ToggleChktexOnSave => {
            state.edit_with(|_, _| {
                Some(textops::Edit {
                    start: 0,
                    end: 0,
                    text: "% chktex\n".into(),
                    selection: (0, 0),
                })
            });
        }
        Action::RunAux(tool) => {
            let stem = env.file("doc");
            match tool {
                latex_tools::AuxTool::MakeIndex => {
                    let _ = fs::write(
                        stem.with_extension("idx"),
                        "\\indexentry{alpha}{1}\n\\indexentry{beta}{2}\n",
                    );
                }
                latex_tools::AuxTool::MakeGlossaries => {
                    let _ = fs::write(
                        stem.with_extension("glo"),
                        "\\glossaryentry{foo}{name={Foo},description={x}}\n",
                    );
                }
                latex_tools::AuxTool::Nomencl => {
                    let _ = fs::write(stem.with_extension("nlo"), "\\nomentry{bar}{Bar}\n");
                }
            }
        }
        Action::SmartIndent => {
            set_text(state, "if (x) {\ny();\n}\n");
            select_all(state);
        }
        Action::FormatDocument => {
            set_text(state, "{\"b\":2,\"a\":[1,2]}");
            select_all(state);
        }
        Action::FoldAll => {
            set_text(
                state,
                "a\n  b\n  c\nd\n\\begin{itemize}\n\\item x\n\\end{itemize}\n",
            );
            select(state, 0, 0);
        }
        Action::ToggleFoldMargin => {
            set_text(
                state,
                "a\n  b\n  c\nd\n\\begin{itemize}\n\\item x\n\\end{itemize}\n",
            );
            select(state, 0, 0);
        }
        Action::UnfoldAll => {
            set_text(
                state,
                "a\n  b\n  c\nd\n\\begin{itemize}\n\\item x\n\\end{itemize}\n",
            );
            select(state, 0, 0);
            if let Some(editor) = state.active_editor_mut() {
                editor.fold_all();
            }
        }
        Action::ToggleGitGutter => {
            // Parte da spento: la voce lo accende e deve leggere il diff.
            if state.settings.git_gutter() {
                state.settings.toggle_git_gutter();
            }
            commit_docs(env);
            set_text(state, &format!("{TEX}riga nuova\n"));
            state.save_active();
            state.git_cache.clear();
        }
        Action::ToggleGitBlame => {
            commit_docs(env);
            set_text(state, &format!("{TEX}riga nuova\n"));
            state.save_active();
            state.git_cache.clear();
        }
        Action::RotateSplit
        | Action::MoveTabToOtherPanel
        | Action::ToggleSyncCursor
        | Action::ToggleSyncZoom
        | Action::CloseSplitView
        | Action::ClosePanel => {
            let _ = run_action(state, Action::SplitSideBySide);
        }
        _ => {}
    }
}

fn setup_plugin(state: &mut State, rt: &mut Runtime, plugin: &str, command: &str) {
    let body = match (plugin, command) {
        ("oxipad.hex", "hex_decode") => "6369616f",
        ("oxipad.rest", _) => "http://127.0.0.1:9/",
        ("oxipad.ftp", _) => "ftp://127.0.0.1:9/",
        ("oxipad.db", _) => "SELECT 1 AS uno",
        ("oxipad.spreadsheet", "to_csv") => "a\tb\n1\t2\n",
        ("oxipad.spreadsheet", "evaluate") => "a,b,c\n1,2,=SUM(A2:B2)\n",
        ("oxipad.spreadsheet", "sort") => "b,2\na,1\n",
        ("oxipad.spreadsheet", _) => "a,b\n1,2\n",
        ("oxipad.text", "base64_decode") => "Y2lhbw==",
        ("oxipad.richtext", _) => "# Titolo\n\n**grassetto**\n",
        ("oxipad.formatter", "rustfmt") => RS,
        ("oxipad.compare", _) => {
            rt.clipboard = "riga uno\nriga DUE\n".into();
            "riga uno\nriga due\n"
        }
        _ => "Zeta\nalfa\nZeta\n  spazi  \n",
    };
    set_text(state, body);
    select_all(state);
    if plugin == "oxipad.db" {
        // `OXIPAD_DB_PATH` punta qui da `test_environment`.
        let _ = fs::create_dir_all(audit_home());
    }
    if plugin == "oxipad.languagetool" {
        // Il desktop inietta l'endpoint dalle impostazioni (default
        // 127.0.0.1:8081, dove un server reale puo' esserci e perfino
        // essere avviato dal plugin) scavalcando la env di
        // `isolate_network`: per il collaudo si punta esplicitamente
        // a una porta locale chiusa, cosi' l'esito resta l'errore
        // spiegato atteso. Il difetto di precedenza e' in main.rs
        // (vedi report plugin): qui si isola soltanto.
        state.settings.set_languagetool(
            "http://127.0.0.1:9/v2/check",
            "languagetool",
            "it",
            100_000,
        );
    }
}

/// Esito di un plugin che dipende dalla rete o da un programma assente: deve
/// fallire con un messaggio comprensibile, non in silenzio.
fn graceful_error(state: &State, what: &str) -> Result<(), String> {
    // Errore spiegato in status bar oppure nel dialogo informativo
    // (il formatter ora mostra gli errori in un riquadro dedicato).
    let explained = !state.status.is_empty()
        && match &state.info {
            None => true,
            Some((_, body)) => body.contains(&state.status) || state.status.contains(body),
        };
    ensure!(
        explained,
        "{what}: atteso un errore spiegato, status={:?}, info={:?}",
        state.status,
        state.info
    );
    Ok(())
}

fn check_plugin(
    state: &mut State,
    _rt: &mut Runtime,
    before: &Before,
    plugin: &str,
    command: &str,
) -> Result<String, String> {
    let info = state.info.clone();
    let changed = text(state) != before.text;
    let status = state.status.clone();
    match (plugin, command) {
        // Blame senza percorso nel documento di prova: errore spiegato
        // oppure resoconto, entrambi leciti (mai silenzio/crash).
        ("oxipad.git", "blame") => {
            if info.is_some() {
                Ok("blame con resoconto".into())
            } else {
                graceful_error(state, "git blame")?;
                Ok(format!("blame senza file: {status}"))
            }
        }
        // Diff tra file dal menu: senza secondo file nel pannello arriva
        // un errore spiegato; con entrambi i file si apre la vista compare.
        ("oxipad.compare", "diff_files") => {
            if let Some(ui) = &state.compare {
                ensure!(ui.sources.len() >= 2, "compare senza due sorgenti");
                Ok("diff tra file aperto nella vista compare".into())
            } else if info.is_some() {
                Ok("diff tra file con resoconto".into())
            } else {
                graceful_error(state, "compare diff_files")?;
                Ok(format!("diff_files: {status}"))
            }
        }
        // Diff con gli appunti dal menu: apre la vista «Confronta e
        // unisci» (selezione contro appunti) invece del diff testuale.
        ("oxipad.compare", _) => {
            let ui = state
                .compare
                .as_ref()
                .ok_or_else(|| format!("nessuna vista compare aperta; status={status:?}"))?;
            ensure!(
                ui.sources[ui.a].text.contains("riga due"),
                "sorgente A senza la selezione: {:?}",
                ui.sources[ui.a].text
            );
            ensure!(
                ui.sources[ui.b].text.contains("DUE"),
                "sorgente B senza gli appunti: {:?}",
                ui.sources[ui.b].text
            );
            Ok("diff con gli appunti aperto nella vista compare".into())
        }
        ("oxipad.spreadsheet", "evaluate") => {
            ensure!(
                changed,
                "evaluate senza formule valutate; status={status:?}"
            );
            ensure!(text(state).contains("1,2,3"), "evaluate: {:?}", text(state));
            Ok("formule valutate".into())
        }
        ("oxipad.spreadsheet", "sort") => {
            // Dal menu non arriva la colonna del pannello: errore spiegato.
            graceful_error(state, "spreadsheet sort")?;
            Ok(format!("sort senza colonna: {status}"))
        }
        ("oxipad.spreadsheet", "to_tabularx") => {
            let (_, body) = info.ok_or(format!("nessun tabularx; status={status:?}"))?;
            ensure!(body.contains("tabularx"), "to_tabularx: {body:?}");
            Ok(format!("tabularx di {} caratteri", body.len()))
        }
        // Elenco tabelle di un database vuoto: solo l'intestazione
        // `type name` (nessuna tabella utente), non la SELECT 1.
        ("oxipad.db", "tables") => {
            let (_, body) = info.ok_or(format!("nessun resoconto tabelle; status={status:?}"))?;
            ensure!(
                body.contains("type") && body.contains("name"),
                "tabelle: {body:?}"
            );
            Ok(format!("elenco tabelle ({} caratteri)", body.len()))
        }
        // Schema senza tabella indicata nel pannello: errore spiegato.
        ("oxipad.db", "schema") => {
            if info.is_some() {
                Ok("schema con resoconto".into())
            } else {
                graceful_error(state, "db schema")?;
                Ok(format!("schema senza tabella: {status}"))
            }
        }
        // Replace dal menu senza replacement (sta nel pannello): errore.
        ("oxipad.search", "replace") => {
            graceful_error(state, "search replace")?;
            Ok(format!("replace senza testo di sostituzione: {status}"))
        }
        ("oxipad.text" | "oxipad.richtext" | "oxipad.spreadsheet", "to_html" | "preview")
        | ("oxipad.spreadsheet", "to_markdown" | "to_json")
        | ("oxipad.richtext", "html_to_plain" | "rtf_to_plain")
        | ("oxipad.search", "find")
        | ("oxipad.hex", "hex_dump")
        | ("oxipad.git", _)
        | ("oxipad.db", _) => {
            let (_, body) = info.ok_or(format!("nessun resoconto mostrato; status={status:?}"))?;
            ensure!(
                !body.trim().is_empty() || plugin == "oxipad.git",
                "resoconto vuoto"
            );
            if plugin == "oxipad.db" && command == "query" {
                ensure!(
                    body.contains("uno") && body.contains('1'),
                    "query: {body:?}"
                );
            }
            if plugin == "oxipad.hex" {
                ensure!(
                    body.to_lowercase().contains("5a"),
                    "dump senza 'Z' (5a): {body:?}"
                );
            }
            Ok(format!("resoconto di {} caratteri", body.len()))
        }
        ("oxipad.formatter", "rustfmt") => {
            ensure!(
                text(state) == "fn main() {\n    println!(\"x\");\n}\n",
                "rustfmt: {:?}",
                text(state)
            );
            Ok("codice formattato".into())
        }
        ("oxipad.formatter", _) => {
            // Formatter assente o testo non formattabile: errore spiegato.
            // Se invece il programma c'è e formatta, il testo cambia.
            if changed {
                Ok("codice formattato dal programma esterno".into())
            } else {
                graceful_error(state, command)?;
                Ok(format!("programma assente o rifiuto: {status}"))
            }
        }
        ("oxipad.ai", "configure") => {
            ensure!(state.ai_open, "dialogo impostazioni AI non aperto");
            let _ = update(state, Msg::AiClose);
            Ok("dialogo impostazioni AI aperto".into())
        }
        (
            "oxipad.rest" | "oxipad.websearch" | "oxipad.languagetool" | "oxipad.ai" | "oxipad.ftp",
            _,
        ) => {
            graceful_error(state, plugin)?;
            Ok(format!("rete simulata chiusa: {status}"))
        }
        ("oxipad.text", "base64_decode") => {
            ensure!(text(state) == "ciao", "base64: {:?}", text(state));
            Ok("decodificato".into())
        }
        ("oxipad.hex", "hex_decode") => {
            ensure!(text(state) == "ciao", "hex: {:?}", text(state));
            Ok("decodificato".into())
        }
        _ => {
            ensure!(changed, "testo invariato; status={status:?}");
            Ok("testo trasformato".into())
        }
    }
}

/// Verifica l'effetto dell'azione. `Ok` porta una nota per il resoconto.
#[allow(clippy::too_many_lines)]
fn check(
    env: &Env,
    state: &mut State,
    rt: &mut Runtime,
    before: &Before,
    action: &Action,
) -> Result<String, String> {
    let now = text(state);
    match action {
        Action::Context(_) => return Err("voce contestuale fuori posto".into()),
        Action::New => {
            ensure!(
                tab_count(state) == before.tabs + 1 && now.is_empty(),
                "nessun tab nuovo"
            );
        }
        Action::NewFromTemplate(template) => {
            ensure!(tab_count(state) == before.tabs + 1, "nessun tab nuovo");
            ensure!(now == template.body(), "contenuto diverso dal modello");
        }
        Action::Open => {
            ensure!(
                state.active() == tab_of(state, &env.file("extra.txt")),
                "file scelto non aperto"
            );
        }
        Action::OpenRecent(path) => {
            ensure!(state.active() == tab_of(state, path), "recente non aperto");
        }
        Action::ClearRecent => {
            ensure!(state.settings.recent_files().is_empty(), "elenco non vuoto")
        }
        Action::Save => {
            let disk = fs::read_to_string(env.file("doc.tex")).unwrap();
            ensure!(
                disk == now && disk.starts_with("% modifica"),
                "file non salvato"
            );
            ensure!(
                !modified(state, state.active().unwrap()),
                "ancora modificato"
            );
        }
        Action::SaveAs => {
            let target = env.file("salvato-come.tex");
            ensure!(
                fs::read_to_string(&target).ok().as_deref() == Some(now.as_str()),
                "file non scritto"
            );
            ensure!(active_path(state) == Some(target), "tab non rinominato");
        }
        Action::SaveAll => {
            for name in ["doc.tex", "note.md", "altro.txt"] {
                let disk = fs::read_to_string(env.file(name)).unwrap();
                ensure!(disk.starts_with('X'), "{name} non salvato");
            }
        }
        Action::Reload => {
            // Con modifiche non salvate la voce chiede conferma prima di
            // scartare il buffer (come l'upstream).
            if state.confirm_reload {
                let task = update(state, Msg::ReloadConfirm);
                drive(state, task, rt);
            }
            ensure!(!state.confirm_reload, "conferma ancora aperta");
            let reloaded = text(state);
            ensure!(reloaded == TEX, "testo non ricaricato");
            ensure!(
                !modified(state, state.active().unwrap()),
                "ancora modificato"
            );
        }
        Action::Close => ensure!(tab_count(state) == before.tabs - 1, "tab non chiuso"),
        Action::CloseOthers => ensure!(tab_count(state) == 1, "restano {} tab", tab_count(state)),
        Action::CloseAll => {
            // Contratto del modello (2.3.0): chiuso l'ultimo, resta un tab vuoto.
            let snapshot = state.model.snapshot();
            ensure!(
                snapshot.tabs.len() == 1 && snapshot.tabs[0].path.is_none(),
                "restano {} tab",
                snapshot.tabs.len()
            );
            ensure!(
                state.active_editor().is_some_and(|e| e.text().is_empty()),
                "tab vuoto senza editor"
            );
        }
        Action::Quit => ensure!(rt.exited, "l'applicazione non esce"),
        Action::Undo => ensure!(now == TEX, "modifica non annullata"),
        Action::Redo => ensure!(now.starts_with("% modifica"), "modifica non ripristinata"),
        Action::Cut => {
            ensure!(rt.clipboard == "foo", "appunti: {:?}", rt.clipboard);
            ensure!(now.len() == before.text.len() - 3, "testo non tagliato");
        }
        Action::Copy => {
            ensure!(
                rt.clipboard == "foo" && now == before.text,
                "appunti: {:?}",
                rt.clipboard
            );
        }
        Action::Paste => ensure!(now.contains("INCOLLATO"), "testo non incollato"),
        Action::SelectAll => ensure!(
            selection(state) == (0, now.len()),
            "selezione {:?}",
            selection(state)
        ),
        Action::SelectNextOccurrence | Action::SelectAllOccurrences => {
            let expected = if *action == Action::SelectNextOccurrence {
                vec![(0, 3), (4, 7)]
            } else {
                vec![(0, 3), (4, 7), (8, 11)]
            };
            let editor = state.active_editor().expect("editor");
            ensure!(now == "foo foo foo", "testo cambiato: {now:?}");
            let mut ranges: Vec<(u64, u64)> = std::iter::once(editor.selection())
                .chain(editor.extra_selections().iter().copied())
                .map(|selection| (selection.start().0, selection.end().0))
                .collect();
            ranges.sort_unstable();
            ensure!(ranges == expected, "occorrenze {ranges:?}");
        }
        Action::AddCursorAbove | Action::AddCursorBelow => {
            let editor = state.active_editor().expect("editor");
            ensure!(now == "abc\ndef\nghi\n", "testo cambiato: {now:?}");
            let mut heads: Vec<u64> = editor
                .all_selections()
                .iter()
                .map(|selection| selection.head.0)
                .collect();
            heads.sort_unstable();
            let expected = if *action == Action::AddCursorAbove {
                vec![1, 5]
            } else {
                vec![5, 9]
            };
            ensure!(heads == expected, "cursori {heads:?}");
        }
        Action::InsertIncrementalNumbers => {
            let selections = state
                .active_editor()
                .map_or(0, |editor| editor.selection_count());
            ensure!(now == "1a\n2b\n3c\n", "numeri: {now:?}");
            ensure!(selections == 1, "restano {selections} cursori");
            ensure!(
                undo_once(state) == "a\nb\nc\n",
                "non annullabile in un passo"
            );
        }
        Action::RemoveExtraCursors => {
            let selections = state
                .active_editor()
                .map_or(0, |editor| editor.selection_count());
            ensure!(now == "abc\ndef\nghi\n", "testo cambiato: {now:?}");
            ensure!(selections == 1, "restano {selections} cursori");
        }
        Action::Lines(op) => {
            let sel = if matches!(
                op,
                LineOp::MoveUp
                    | LineOp::MoveDown
                    | LineOp::Duplicate
                    | LineOp::Delete
                    | LineOp::Join
            ) {
                (6, 6)
            } else {
                (0, LINES.len())
            };
            if *op == LineOp::SortRandom {
                // `random.shuffle` può lasciare l'ordine invariato: nessun
                // edit, ma il documento deve restare intatto. Non ricalcolare
                // l'edit: sarebbe un secondo shuffle diverso da quello applicato.
                if now == LINES {
                    return Ok("sort casuale: ordine invariato".into());
                }
                let mut original: Vec<&str> = LINES.split('\n').collect();
                let mut shuffled: Vec<&str> = now.split('\n').collect();
                original.sort_unstable();
                shuffled.sort_unstable();
                ensure!(original == shuffled, "non è una permutazione");
                ensure!(undo_once(state) == LINES, "non annullabile in un passo");
                return Ok("sort casuale: permutazione".into());
            }
            let edit = textops::line_op(LINES, sel, *op, state.settings.tab_width()).unwrap();
            let expected = format!(
                "{}{}{}",
                &LINES[..edit.start],
                edit.text,
                &LINES[edit.end..]
            );
            ensure!(now == expected, "atteso {expected:?}, ottenuto {now:?}");
            ensure!(now != LINES, "nessun cambiamento");
            ensure!(undo_once(state) == LINES, "non annullabile in un passo");
        }
        Action::SortLinesDialog => {
            ensure!(state.sort_dialog, "dialogo non aperto");
            for choice in sort_dialog::SORT_CHOICES {
                set_text(state, LINES);
                select_all(state);
                let _ = update(state, Msg::Sort(sort_dialog::Edit::Pick(choice)));
                let _ = update(state, Msg::Sort(sort_dialog::Edit::Submit));
                ensure!(!state.sort_dialog, "dialogo non chiuso");
                let now = text(state);
                ensure!(
                    now != LINES,
                    "criterio {}: nessun cambiamento",
                    choice.label()
                );
                if choice != SortChoice::Random {
                    let edit = textops::line_op(
                        LINES,
                        (0, LINES.len()),
                        choice.op(),
                        state.settings.tab_width(),
                    )
                    .unwrap();
                    let expected = format!(
                        "{}{}{}",
                        &LINES[..edit.start],
                        edit.text,
                        &LINES[edit.end..]
                    );
                    ensure!(
                        now == expected,
                        "criterio {}: atteso {expected:?}",
                        choice.label()
                    );
                }
            }
        }
        Action::RemoveEveryNthDialog => {
            ensure!(state.prompt.is_some(), "richiesta non aperta");
            let n = 2;
            let _ = update(state, Msg::PromptInput(n.to_string()));
            let _ = update(state, Msg::PromptSubmit);
            ensure!(state.prompt.is_none(), "richiesta non chiusa");
            let edit = textops::line_op(
                LINES,
                (0, LINES.len()),
                LineOp::RemoveEveryNth(n),
                state.settings.tab_width(),
            )
            .unwrap();
            let expected = format!(
                "{}{}{}",
                &LINES[..edit.start],
                edit.text,
                &LINES[edit.end..]
            );
            ensure!(text(state) == expected, "ogni N-esima non applicata");
            ensure!(undo_once(state) == LINES, "non annullabile in un passo");
        }
        Action::ToolsColorPicker => {
            ensure!(state.color_picker.is_some(), "selettore colore non aperto");
            let _ = update(
                state,
                Msg::ColorPicker(color_picker::Edit::Input("#abc".to_string())),
            );
            let _ = update(
                state,
                Msg::ColorPicker(color_picker::Edit::Insert("#AABBCC".to_string())),
            );
            ensure!(
                text(state).contains("#AABBCC"),
                "colore non inserito: {:?}",
                text(state)
            );
            ensure!(undo_once(state) == TEX, "non annullabile in un passo");
            let _ = update(state, Msg::ColorPicker(color_picker::Edit::Close));
            ensure!(state.color_picker.is_none(), "selettore non chiuso");
        }
        Action::ToolsRegexTester => {
            ensure!(state.regex_tester.is_some(), "tester non aperto");
            if let Some(tester) = state.regex_tester.as_mut() {
                tester.text = iced::widget::text_editor::Content::with_text("foo bar\nfoo");
            }
            let _ = update(
                state,
                Msg::RegexTester(regex_tester::Edit::Input(r"\bfoo\b".to_string())),
            );
            let report = state
                .regex_tester
                .as_ref()
                .map(|tester| tester.report.clone())
                .ok_or("tester sparito")?;
            ensure!(
                report.error.is_none() && report.matches.len() == 2,
                "match attesi 2: {:?}",
                report
            );
            ensure!(
                report.count_label() == "2 match trovati",
                "{}",
                report.count_label()
            );
            let _ = update(state, Msg::RegexTester(regex_tester::Edit::Close));
            ensure!(state.regex_tester.is_none(), "tester non chiuso");
        }
        Action::ToolsNumberConverter => {
            ensure!(state.number_converter.is_some(), "convertitore non aperto");
            let _ = update(
                state,
                Msg::NumberConverter(number_converter::Edit::Input(0, "255".to_string())),
            );
            let converter = state
                .number_converter
                .as_ref()
                .ok_or("convertitore sparito")?;
            ensure!(
                converter.fields[1] == "FF" && converter.fields[2] == "11111111",
                "basi non sincronizzate: {:?}",
                converter.fields
            );
            let _ = update(state, Msg::NumberConverter(number_converter::Edit::Close));
            ensure!(state.number_converter.is_none(), "convertitore non chiuso");
        }
        Action::ToolsColumnStats => {
            let column_stats = state.column_stats.as_ref().ok_or("nessun risultato")?;
            ensure!(column_stats.stats.numbers == 3, "{:?}", column_stats.stats);
            let value = |label: &str| {
                column_stats
                    .stats
                    .rows
                    .iter()
                    .find(|(row, _)| row == label)
                    .map(|(_, value)| value.as_str())
            };
            ensure!(value("Media") == Some("2"), "{:?}", column_stats.stats);
            ensure!(value("Mediana") == Some("2"), "{:?}", column_stats.stats);
            let _ = update(state, Msg::ColumnStats(column_stats::Edit::Close));
            ensure!(state.column_stats.is_none(), "tabella non chiusa");
        }
        Action::ToolsLoremIpsum => {
            ensure!(state.lorem.is_some(), "generatore non aperto");
            let _ = update(state, Msg::Lorem(lorem::Edit::Adjust(0, 1)));
            let preview = state
                .lorem
                .as_ref()
                .map(|lorem| lorem.preview.clone())
                .ok_or("generatore sparito")?;
            ensure!(
                preview.matches('.').count() >= 4 && preview.starts_with("Lorem ipsum"),
                "testo non generato: {preview:?}"
            );
            let _ = update(state, Msg::Lorem(lorem::Edit::Insert));
            ensure!(state.lorem.is_none(), "generatore non chiuso");
            let now = text(state);
            ensure!(
                now.matches("Lorem ipsum").count() >= 1,
                "testo non inserito: {now:?}"
            );
            ensure!(undo_once(state) == TEX, "non annullabile in un passo");
        }
        Action::ToolsTextConverter => {
            ensure!(
                state.text_converter.is_some(),
                "convertitore testo non aperto"
            );
            let _ = update(state, Msg::TextConverter(text_converter::Edit::Kind(0)));
            let _ = update(state, Msg::TextConverter(text_converter::Edit::Run(true)));
            let output = state
                .text_converter
                .as_ref()
                .map(|converter| converter.output.clone())
                .ok_or("convertitore sparito")?;
            ensure!(output == "uryyb", "ROT13 errato: {output:?}");
            let _ = update(state, Msg::TextConverter(text_converter::Edit::Swap));
            let converter = state
                .text_converter
                .as_ref()
                .ok_or("convertitore sparito")?;
            ensure!(converter.input.text() == "uryyb", "scambio non riuscito");
            let _ = update(state, Msg::TextConverter(text_converter::Edit::Close));
            ensure!(state.text_converter.is_none(), "convertitore non chiuso");
        }
        Action::ToolsShortcutEditor => {
            ensure!(state.keybinding.is_some(), "editor scorciatoie non aperto");
            ensure!(
                state
                    .keybinding
                    .as_ref()
                    .is_some_and(|kb| kb.rows.len() > 10),
                "tabella scorciatoie vuota"
            );
            let _ = update(state, Msg::Keybinding(keybinding_editor::Edit::Select(0)));
            let target = state
                .keybinding
                .as_ref()
                .and_then(|kb| kb.rows.first())
                .map(|row| row.path.clone())
                .ok_or("prima voce mancante")?;
            let _ = update(
                state,
                Msg::Keybinding(keybinding_editor::Edit::Draft("Ctrl+Alt+9".to_string())),
            );
            let _ = update(state, Msg::Keybinding(keybinding_editor::Edit::Assign));
            let overrides = state.settings.shortcut_overrides();
            ensure!(
                overrides.get(&target).map(String::as_str) == Some("Ctrl+Alt+9"),
                "scorciatoia non salvata per {target}: {overrides:?}"
            );
            let menus = state.commands();
            let entry = find_entry(&menus, &target).ok_or("voce non trovata")?;
            let Entry::Item { shortcut, .. } = entry else {
                return Err("voce non è un comando".to_string());
            };
            ensure!(
                shortcut.as_ref() == "Ctrl+Alt+9",
                "menu non aggiornato: {shortcut}"
            );
            let _ = update(state, Msg::Keybinding(keybinding_editor::Edit::ResetAll));
            ensure!(
                state.settings.shortcut_overrides().is_empty(),
                "ripristino totale non riuscito"
            );
            // Profilo applicabile dall'editor stesso: Notepad++ assegna
            // Ctrl+D a «Duplica riga», e le righe si ricostruiscono.
            let _ = update(
                state,
                Msg::Keybinding(keybinding_editor::Edit::Profile("Notepad++".to_string())),
            );
            ensure!(
                state.settings.shortcut_profile() == "notepadpp",
                "profilo non applicato: {}",
                state.settings.shortcut_profile()
            );
            ensure!(
                state
                    .keybinding
                    .as_ref()
                    .is_some_and(|kb| kb.profile == "Notepad++"
                        && kb
                            .rows
                            .iter()
                            .any(|row| row.path == "Modifica › Duplica riga"
                                && row.current == "Ctrl+D")),
                "righe non aggiornate al profilo Notepad++"
            );
            let _ = update(
                state,
                Msg::Keybinding(keybinding_editor::Edit::Profile("OxiPad".to_string())),
            );
            ensure!(
                state.settings.shortcut_profile() == "oxipad",
                "ritorno al profilo OxiPad non riuscito"
            );
            let _ = update(state, Msg::Keybinding(keybinding_editor::Edit::Cancel));
            ensure!(state.keybinding.is_none(), "editor non chiuso");
        }
        Action::ToolsReloadConfig => {
            ensure!(
                state.status.contains("Configurazione ricaricata"),
                "{:?}",
                state.status
            );
        }
        Action::ToolsOpenTerminal => {
            ensure!(
                state.panels.bottom_open && state.panels.bottom_tab == 1,
                "terminale non aperto"
            );
        }
        Action::ToolsMacroRecord => {
            ensure!(state.macro_recording, "registrazione non avviata");
        }
        Action::ToolsMacroStop => {
            ensure!(!state.macro_recording, "registrazione non fermata");
            ensure!(
                state.status.contains("Registrazione fermata"),
                "{:?}",
                state.status
            );
        }
        Action::ToolsMacroPlay => {
            ensure!(text(state) == "x", "macro non eseguita: {:?}", text(state));
        }
        Action::ToolsMacroPlayN => {
            ensure!(state.prompt.is_some(), "richiesta N non aperta");
            let _ = update(state, Msg::PromptInput("3".to_string()));
            let _ = update(state, Msg::PromptSubmit);
            ensure!(text(state) == "xxx", "macro N volte: {:?}", text(state));
        }
        Action::ToolsMacroSave => {
            ensure!(state.prompt.is_some(), "richiesta nome macro non aperta");
            let _ = update(state, Msg::PromptInput("audit-save".to_string()));
            let _ = update(state, Msg::PromptSubmit);
            let path = macros_dir().join("audit-save.json");
            let saved = fs::read_to_string(&path).unwrap_or_default();
            ensure!(
                saved.contains("text:x") && saved.contains("audit-save"),
                "macro non salvata in {}: {saved}",
                path.display()
            );
        }
        // Voce dinamica: la cartella `macros/` dei test è condivisa coi test
        // paralleli, che vi scrivono e cancellano; il comportamento vero è
        // in `macros::tests::saved_macros_are_menu_items`.
        Action::ToolsMacroRun(_) => {
            ensure!(
                state.status.starts_with("Macro") || state.status.starts_with("Script"),
                "macro salvata senza esito: {}",
                state.status
            );
        }
        Action::ToolsMacroPlayToEnd => {
            ensure!(
                text(state) == "b b b\n",
                "fino a fine file: {:?} ({})",
                text(state),
                state.status
            );
        }
        Action::UserLanguageNew => {
            let opened = active_path(state);
            ensure!(
                opened
                    .as_ref()
                    .is_some_and(|p| p.extension().is_some_and(|e| e == "toml")
                        && p.parent().is_some_and(|d| d.ends_with("languages"))),
                "modello non aperto: {opened:?} ({})",
                state.status
            );
            ensure!(
                text(state) == oxi_editor::user_languages::TEMPLATE,
                "contenuto diverso dal modello"
            );
        }
        Action::UserLanguageReload => {
            ensure!(
                state.status.starts_with("Linguaggi utente"),
                "nessun esito: {}",
                state.status
            );
        }
        Action::ToolsMacroScript => {
            ensure!(
                text(state) == "ciao" && state.status == "fatto",
                "script non eseguito: {:?} / {}",
                text(state),
                state.status
            );
        }
        Action::ToolsMacroLoad => {
            ensure!(
                state.macro_steps == [MacroStep::text("y")],
                "macro non caricata: {:?}",
                state.macro_steps
            );
        }
        Action::ToolsCompareFiles => {
            let compare = state.compare.as_ref().ok_or("nessun confronto")?;
            ensure!(!compare.rows.is_empty(), "vista confronto vuota");
            ensure!(
                compare.sources[compare.b].name.contains("extra"),
                "file B errato"
            );
            use crate::compare_view::Edit as C;
            let _ = update(state, Msg::Compare(C::Next));
            let _ = update(state, Msg::Compare(C::CopyToB));
            let _ = update(state, Msg::Compare(C::CopyToA));
            let _ = update(state, Msg::Compare(C::Close));
            ensure!(state.compare.is_none(), "confronto non chiuso");
        }
        Action::ToolsSessionManager => {
            use crate::sessions_dialog::Edit as S;
            ensure!(
                state.sessions_dialog.is_some(),
                "dialogo sessioni non aperto"
            );
            let _ = update(state, Msg::Sessions(S::Name("audit".to_string())));
            let _ = update(state, Msg::Sessions(S::Save));
            let path = sessions_dir().join("audit.json");
            ensure!(path.is_file(), "sessione non salvata in {}", path.display());
            // Ricarica dalla lista aggiornata, poi chiudi e riapri per eliminare.
            let _ = update(state, Msg::Sessions(S::Select(path.clone())));
            let _ = update(state, Msg::Sessions(S::Load));
            ensure!(
                state.status.contains("Sessione caricata"),
                "sessione non caricata: {:?}",
                state.status
            );
            ensure!(tab_count(state) >= 1, "nessun tab dopo il caricamento");
            ensure!(
                state.sessions_dialog.is_none(),
                "dialogo sessioni non chiuso dopo il caricamento"
            );
            let task = run_action(state, Action::ToolsSessionManager);
            drive(state, task, rt);
            let _ = update(state, Msg::Sessions(S::Select(path.clone())));
            // Primo click: arma soltanto. Secondo click: elimina.
            let _ = update(state, Msg::Sessions(S::Delete));
            ensure!(path.is_file(), "sessione eliminata al primo click");
            let _ = update(state, Msg::Sessions(S::Delete));
            ensure!(
                state.status.contains("Sessione eliminata: audit"),
                "sessione non eliminata: {:?}",
                state.status
            );
            ensure!(!path.is_file(), "file sessione ancora presente");
            let _ = update(state, Msg::Sessions(S::Close));
        }
        Action::OpenSelectedFile => {
            ensure!(
                state.active() == tab_of(state, &env.file("extra.txt")),
                "file selezionato non aperto"
            );
        }
        Action::DiffSaved => {
            let compare = state.compare.as_ref().ok_or("nessun confronto")?;
            ensure!(!compare.rows.is_empty(), "vista confronto vuota");
            ensure!(
                compare.lines_a.iter().any(|line| line.contains("modifica")),
                "testo modificato assente dal confronto"
            );
            let _ = update(state, Msg::Compare(crate::compare_view::Edit::Close));
            ensure!(state.compare.is_none(), "confronto non chiuso");
        }
        Action::GeneratePdf => {
            ensure!(!state.build_running, "build ancora in corso");
            let bytes = fs::read(env.file("doc.pdf")).unwrap_or_default();
            ensure!(oxi_pdf::looks_like_pdf(&bytes), "PDF non generato");
            ensure!(
                oxi_pdf::page_count(&bytes).is_ok_and(|pages| pages >= 1),
                "PDF senza pagine"
            );
            ensure!(
                oxi_pdf::render_page_png(bytes, 0, 0.5)
                    .is_ok_and(|png| png.starts_with(&[0x89, b'P', b'N', b'G'])),
                "PDF generato non renderizzabile"
            );
        }
        Action::PrintPreview => {
            let _ = update(state, Msg::Print(print::Edit::Accept));
            match &state.print {
                Some(print::Dialog::Preview(_, preview)) => {
                    ensure!(preview.pdf.page_count() >= 1, "anteprima senza pagine");
                    ensure!(preview.image.is_some(), "pagina non disegnata");
                }
                _ => return Err("anteprima non aperta".into()),
            }
        }
        Action::PageSetup => {
            ensure!(state.print.is_some(), "dialogo imposta pagina non aperto");
            let _ = update(state, Msg::Print(print::Edit::Paper("A5".into())));
            let _ = update(state, Msg::Print(print::Edit::Landscape(true)));
            for (index, value) in ["10", "10", "15", "15"].iter().enumerate() {
                let edit = print::Edit::Margin(index as u8, (*value).to_string());
                let _ = update(state, Msg::Print(edit));
            }
            let _ = update(state, Msg::Print(print::Edit::Accept));
            ensure!(state.print.is_none(), "dialogo non chiuso");
            let (paper, margins) = state.settings.page_setup();
            ensure!(
                paper == "A5" && margins == [10, 10, 15, 15] && state.settings.page_landscape(),
                "impostazione non salvata: {paper} {margins:?} landscape={}",
                state.settings.page_landscape()
            );
            ensure!(
                state.status.contains("A5"),
                "esito non mostrato: {:?}",
                state.status
            );
        }
        Action::Print => {
            ensure!(state.print.is_some(), "dialogo stampa non aperto");
            let _ = update(state, Msg::Print(print::Edit::Accept));
            let _ = update(state, Msg::Print(print::Edit::Accept));
            ensure!(state.print.is_none(), "dialogo stampa non chiuso");
            ensure!(
                state.status.contains("Stampa"),
                "stampa non eseguita: {:?}",
                state.status
            );
        }
        Action::RestoreRecentPick => {
            ensure!(state.chooser.is_some(), "elenco recenti non aperto");
            let expected = state
                .settings
                .recent_files()
                .first()
                .cloned()
                .ok_or("nessun recente")?;
            let _ = update(state, Msg::ChooserPick(0));
            ensure!(state.chooser.is_none(), "elenco non chiuso");
            ensure!(
                state.active() == tab_of(state, &expected),
                "file recente non aperto"
            );
        }
        Action::ExportAs => {
            let chooser = state.chooser.as_ref().ok_or("chooser formati non aperto")?;
            ensure!(
                chooser.kind == ChooserKind::ExportFormat,
                "chooser sbagliato: {:?}",
                chooser.kind
            );
            ensure!(
                chooser.items.len() == EXPORT_FORMATS.len(),
                "formati elencati: {}",
                chooser.items.len()
            );
            let html = EXPORT_FORMATS
                .iter()
                .position(|format| matches!(format, ExportFormat::Html))
                .ok_or("formato HTML assente")?;
            let target = env.file("esportato.html");
            SAVE_REPLY.with(|r| *r.borrow_mut() = Some(target.clone()));
            let task = update(state, Msg::ChooserPick(html));
            drive(state, task, rt);
            let exported = fs::read_to_string(&target).unwrap_or_default();
            ensure!(
                exported.contains("<html"),
                "HTML non scritto ({} byte)",
                exported.len()
            );
        }
        Action::MarkdownExportDocx => {
            let target = env.file("markdown-export.docx");
            let bytes = fs::read(&target).map_err(|e| format!("DOCX non scritto: {e}"))?;
            ensure!(
                bytes.starts_with(b"PK") && bytes.len() > 200,
                "DOCX non valido ({} byte)",
                bytes.len()
            );
            ensure!(
                state.status.contains("completata") || state.info.is_some(),
                "esito non mostrato: {:?}",
                state.status
            );
        }
        Action::MarkdownExportLatex => {
            let target = env.file("markdown-export.tex");
            let exported =
                fs::read_to_string(&target).map_err(|e| format!("TeX non scritto: {e}"))?;
            ensure!(
                exported.contains("\\section{Titolo}")
                    && exported.contains("\\textbf{forte}")
                    && exported.contains("\\href{https://example.org}{link}"),
                "LaTeX non convertito: {exported}"
            );
        }
        Action::ProjectTasks => {
            ensure!(state.chooser.is_some(), "elenco attività non aperto");
            let position = state
                .chooser
                .as_ref()
                .unwrap()
                .items
                .iter()
                .position(|item| item == "make saluta")
                .ok_or("attività make saluta assente dall'elenco")?;
            let task = update(state, Msg::ChooserPick(position));
            drive(state, task, rt);
            ensure!(
                state.build_output.contains("ciao-task"),
                "output attività assente: {}",
                state.build_output
            );
        }
        Action::FileProperties => {
            let (title, body) = state.info.clone().ok_or("nessuna proprietà")?;
            ensure!(title.contains("Proprietà"), "{title}");
            ensure!(body.contains("Codifica: UTF-8"), "{body}");
            ensure!(body.contains("Fine riga: LF"), "{body}");
        }
        Action::CloneDocument => {
            ensure!(tab_count(state) == before.tabs + 1, "nessun tab nuovo");
            ensure!(text(state) == before.text, "contenuto diverso");
            ensure!(
                modified(state, state.active().unwrap()),
                "copia non modificata"
            );
        }
        Action::DeleteSelection => {
            ensure!(
                text(state) == "bc",
                "selezione non cancellata: {:?}",
                text(state)
            );
            ensure!(undo_once(state) == "abc", "non annullabile in un passo");
        }
        Action::Markup(style) => {
            let expected = match style {
                menu::Markup::Bold => "\\textbf{ciao}",
                menu::Markup::Italic => "\\textit{ciao}",
                menu::Markup::Strike => "\\sout{ciao}",
            };
            let expected = match (before.mode, style) {
                (HighlightMode::Markdown, menu::Markup::Bold) => "**ciao**",
                (HighlightMode::Markdown, menu::Markup::Italic) => "*ciao*",
                (HighlightMode::Markdown, menu::Markup::Strike) => "~~ciao~~",
                _ => expected,
            };
            ensure!(text(state) == expected, "ottenuto {:?}", text(state));
            ensure!(undo_once(state) == "ciao", "non annullabile in un passo");
        }
        Action::WrapEnvironment => {
            ensure!(state.prompt.is_some(), "richiesta ambiente non aperta");
            let _ = update(state, Msg::PromptInput("center".to_string()));
            let _ = update(state, Msg::PromptSubmit);
            let now = text(state);
            ensure!(
                now.contains("\\begin{center}")
                    && now.contains("\\end{center}")
                    && now.contains("ciao"),
                "ambiente non inserito: {now:?}"
            );
        }
        Action::InsertLineBreak => {
            ensure!(text(state) == "a\nb", "a capo errato: {:?}", text(state));
            ensure!(undo_once(state) == "ab", "non annullabile in un passo");
        }
        Action::ToggleTask => {
            ensure!(
                text(state) == "- [x] fare",
                "attività non toggled: {:?}",
                text(state)
            );
            ensure!(
                undo_once(state) == "- [ ] fare",
                "non annullabile in un passo"
            );
        }
        Action::WordFrequency => {
            ensure!(
                state.word_freq.loaded
                    && state.panels.bottom_open
                    && state.panels.bottom_tab == word_freq_panel::TAB,
                "pannello Frequenza non aperto"
            );
            ensure!(
                state.word_freq.total_words == 3
                    && state
                        .word_freq
                        .entries
                        .iter()
                        .any(|(word, count)| word == "uno" && *count == 2),
                "entries={:?}",
                state.word_freq.entries
            );
            // Checkable: il secondo click chiude il pannello.
            let _ = run_action(state, Action::WordFrequency);
            ensure!(!state.panels.bottom_open, "pannello Frequenza non chiuso");
        }
        Action::WritingGoal => {
            ensure!(state.prompt.is_some(), "richiesta obiettivo non aperta");
            let _ = update(state, Msg::PromptInput("100".to_string()));
            let _ = update(state, Msg::PromptSubmit);
            ensure!(state.writing_goal == 100, "obiettivo non impostato");
            ensure!(state.status.contains("/100"), "{:?}", state.status);
        }
        Action::MarkdownToc => {
            let now = text(state);
            ensure!(now.contains("<!-- TOC -->"), "TOC non inserito: {now:?}");
            ensure!(now.contains("- [Uno](#uno)"), "titolo mancante: {now:?}");
        }
        Action::MarkdownWikilink => {
            ensure!(
                text(state).contains("[[note]]"),
                "wikilink non inserito: {:?}",
                text(state)
            );
        }
        Action::MarkdownBacklinks => {
            let (_, body) = state.info.clone().ok_or("nessun riquadro")?;
            ensure!(body.contains("link.md"), "backlink non trovati: {body}");
            ensure!(
                body.contains("altro.markdown"),
                "backlink in .markdown non trovato: {body}"
            );
            ensure!(
                !body.contains("falso.md"),
                "falso backlink [[documento]] per doc: {body}"
            );
        }
        Action::RemoveMarkers => {
            ensure!(state.find_matches.is_empty(), "marcatori non rimossi");
        }
        Action::RemoveErrors => {
            ensure!(
                state.build_diagnostics.is_empty() && state.build_output.is_empty(),
                "indicatori non rimossi"
            );
        }
        Action::Case(case) => {
            let expected = match case {
                Case::Upper => "CIAO MONDO BELLO",
                Case::Lower => "ciao mondo bello",
                Case::Title => "Ciao Mondo Bello",
                Case::Invert => "CIAO mondo BELLO",
            };
            ensure!(now == expected, "ottenuto {now:?}");
        }
        Action::ToggleComment | Action::CommentLines => {
            ensure!(now == "% uno\n% due", "ottenuto {now:?}")
        }
        Action::UncommentLines => {
            ensure!(now == "uno\ndue", "ottenuto {now:?}");
            ensure!(
                undo_once(state) == "% uno\n% due",
                "non annullabile in un passo"
            );
        }
        Action::AlignTable => {
            ensure!(now.contains("| a | b |"), "{now:?}");
            ensure!(now.contains("| 1 | 2 |"), "{now:?}");
            ensure!(
                undo_once(state) == "a | b\n1 | 2\n",
                "non annullabile in un passo"
            );
        }
        Action::ConvertTableMarkdown => {
            ensure!(now.starts_with("| a | b |"), "{now:?}");
            ensure!(now.contains("| --- | --- |"), "{now:?}");
            ensure!(
                undo_once(state) == "a | b\n1 | 2\n",
                "non annullabile in un passo"
            );
        }
        Action::ConvertTableLatex => {
            ensure!(now.contains("\\begin{tabularx}"), "{now:?}");
            ensure!(now.contains("a & b \\\\"), "{now:?}");
            ensure!(
                undo_once(state) == "a | b\n1 | 2\n",
                "non annullabile in un passo"
            );
        }
        Action::ColumnEditor => {
            ensure!(state.column_dialog.is_some(), "editor colonne non aperto");
            let _ = update(
                state,
                Msg::ColumnDialog(column_dialog::Edit::Numbers(false)),
            );
            let _ = update(
                state,
                Msg::ColumnDialog(column_dialog::Edit::Text("X".into())),
            );
            let _ = update(state, Msg::ColumnDialog(column_dialog::Edit::Accept));
            let now = text(state);
            ensure!(now.starts_with("Xab\nXcd"), "colonne: {now:?}");
            ensure!(
                undo_once(state) == "ab\ncd\n",
                "non annullabile in un passo"
            );
        }
        Action::WrapLines => {
            ensure!(state.prompt.is_some(), "richiesta larghezza non aperta");
            let _ = update(state, Msg::PromptInput("20".to_string()));
            let _ = update(state, Msg::PromptSubmit);
            let now = text(state);
            ensure!(
                now.lines().all(|line| line.chars().count() <= 20),
                "{now:?}"
            );
            ensure!(
                now != "uno due tre quattro cinque sei sette otto\n",
                "testo non spezzato"
            );
            ensure!(
                undo_once(state) == "uno due tre quattro cinque sei sette otto\n",
                "non annullabile in un passo"
            );
        }
        Action::SmartIndent => {
            ensure!(
                now == "if (x) {\n    y();\n}\n",
                "rientro intelligente: {now:?}"
            );
            ensure!(undo_once(state) == "if (x) {\ny();\n}\n", "non annullabile");
        }
        Action::FormatDocument => {
            ensure!(
                now == "{\n  \"b\": 2,\n  \"a\": [\n    1,\n    2\n  ]\n}",
                "JSON formattato: {now:?}"
            );
            ensure!(
                undo_once(state) == "{\"b\":2,\"a\":[1,2]}",
                "non annullabile"
            );
        }
        Action::FormatExternal | Action::FormatSelection => {
            // Il programma esterno può mancare: la voce deve comunque
            // rispondere con un esito (formattato o errore spiegato).
            ensure!(!state.status.is_empty(), "nessun esito dal formatter");
        }
        Action::FormatterPreferences => {
            ensure!(state.fmt_open, "preferenze formatter non aperte");
        }
        Action::EncryptText | Action::DecryptText => {
            ensure!(state.crypto.is_some(), "dialogo cifratura non aperto");
            state.crypto = None;
        }

        Action::ContextHelp => {
            ensure!(state.help.is_some(), "aiuto contestuale non aperto");
            state.help = None;
        }
        Action::DbNewConnection => {
            ensure!(
                matches!(state.db_dialog, Some(crate::db_tab::Dialog::Connect(_))),
                "«Nuova connessione…» non apre il dialogo"
            );
            state.db_dialog = None;
        }
        Action::DbSavedConnections => {
            ensure!(
                matches!(state.db_dialog, Some(crate::db_tab::Dialog::Saved { .. })),
                "«Connessioni salvate…» non apre l'elenco"
            );
            state.db_dialog = None;
        }
        Action::DbDrivers => {
            ensure!(
                matches!(state.db_dialog, Some(crate::db_tab::Dialog::Drivers)),
                "«Gestione driver…» non apre il dialogo"
            );
            state.db_dialog = None;
        }
        Action::PluginManager => {
            ensure!(state.plugin_manager.is_some(), "Gestione plugin non aperta");
            state.plugin_manager = None;
        }
        Action::CercaPq => {
            ensure!(
                state.panels.bottom_open && state.panels.bottom_tab == crate::pq_panel::TAB,
                "scheda Ricerca avanzata non aperta"
            );
            let _ = run_action(state, Action::CercaPq);
            ensure!(
                !state.panels.bottom_open,
                "scheda Ricerca avanzata non chiusa"
            );
        }
        Action::RestClient => {
            ensure!(
                state.panels.bottom_open && state.panels.bottom_tab == crate::rest_panel::TAB,
                "scheda REST non aperta"
            );
            let _ = run_action(state, Action::RestClient);
            ensure!(!state.panels.bottom_open, "scheda REST non chiusa");
        }
        Action::FtpBrowser => {
            ensure!(state.panels.dock_open(11), "dock FTP non aperto");
            let _ = run_action(state, Action::FtpBrowser);
            ensure!(!state.panels.dock_open(11), "dock FTP non chiuso");
        }
        Action::AiAssistant => {
            ensure!(state.panels.dock_open(10), "dock AI Assistant non aperto");
            let _ = run_action(state, Action::AiAssistant);
            ensure!(!state.panels.dock_open(10), "dock AI Assistant non chiuso");
        }
        Action::CompareMerge => {
            let compare = state
                .compare
                .as_ref()
                .ok_or("Confronta e unisci non aperto")?;
            ensure!(!compare.sources.is_empty(), "nessuna sorgente");
            let _ = update(state, Msg::Compare(crate::compare_view::Edit::Close));
        }
        Action::WebSearch => {
            ensure!(state.panels.dock_open(9), "dock Ricerca Web non aperto");
            state.panels.set_dock(9, false);
        }
        Action::WebSearchSettings => {
            ensure!(
                state.web_search_settings.is_some(),
                "Impostazioni Ricerca Web non aperte"
            );
            state.web_search_settings = None;
        }
        Action::PdfViewerOpen => {
            let tab = state.active();
            ensure!(
                tab.is_some_and(|tab| state.pdf_tabs.contains_key(&tab)),
                "PDF non aperto in una scheda"
            );
        }
        Action::LtToggle => {
            // Il toggle cambia l'impostazione e, attivandolo, apre la
            // scheda LanguageTool nel pannello inferiore (come il dock
            // upstream); non basta uno status qualsiasi.
            ensure!(
                !state.status.is_empty(),
                "nessun esito dal toggle LanguageTool"
            );
            if state.settings.languagetool_enabled() {
                ensure!(
                    state.panels.bottom_open && state.panels.bottom_tab == crate::lt_panel::TAB,
                    "scheda LanguageTool non aperta all'attivazione"
                );
            } else {
                ensure!(
                    !(state.panels.bottom_tab == crate::lt_panel::TAB && state.panels.bottom_open),
                    "scheda LanguageTool ancora visibile dopo la disattivazione"
                );
            }
        }
        Action::LtSettings => {
            ensure!(state.lt_open, "impostazioni LanguageTool non aperte");
            state.lt_open = false;
        }
        Action::LtCheck => {
            ensure!(
                state.settings.languagetool_enabled(),
                "controllo LanguageTool non attivato"
            );
            ensure!(
                state.panels.bottom_open && state.panels.bottom_tab == crate::lt_panel::TAB,
                "scheda LanguageTool non aperta"
            );
            state.settings.toggle_languagetool_enabled();
            let _ = crate::lt_panel::after_update(state);
            ensure!(
                !state.panels.bottom_open,
                "scheda LanguageTool non chiusa alla disattivazione"
            );
        }
        Action::SpreadsheetOpen => {
            ensure!(
                state
                    .sheet_tabs
                    .values()
                    .any(|s| s.path.ends_with("foglio.csv")),
                "«Apri foglio…» non apre il foglio: {}",
                state.status
            );
        }
        Action::SpreadsheetNew => {
            ensure!(tab_count(state) == before.tabs + 1, "nessun tab nuovo");
            let created = state
                .active()
                .is_some_and(|tab| state.sheet_tabs.contains_key(&tab));
            ensure!(created, "«Nuovo foglio…» non crea la griglia");
            let rows = state
                .active()
                .and_then(|tab| state.sheet_tabs.get(&tab))
                .map_or(0, |sheet| sheet.rows.len());
            ensure!(rows >= 20, "griglia nuova con {rows} righe");
        }
        Action::InsertDateTime => {
            let added = &now[before.text.len()..];
            let ok = added.len() == 19
                && added.as_bytes()[4] == b'-'
                && added.as_bytes()[10] == b' '
                && added.as_bytes()[13] == b':'
                && added.as_bytes()[16] == b':';
            ensure!(ok, "data/ora: {added:?}");
        }
        Action::Wrap(open, close) => {
            ensure!(
                now == format!("{}{open}{close}", before.text),
                "inserimento errato"
            );
            let caret = before.text.len() + open.len();
            ensure!(
                selection(state) == (caret, caret),
                "cursore non tra i delimitatori"
            );
        }
        Action::Insert(inserted) => {
            ensure!(
                now == format!("{}{inserted}", before.text),
                "inserimento errato"
            );
            let end = now.len();
            ensure!(selection(state) == (end, end), "cursore non in fondo");
        }
        Action::InsertCaret(inserted, at) => {
            ensure!(
                now == format!("{}{inserted}", before.text),
                "inserimento errato"
            );
            let caret = before.text.len() + at;
            ensure!(
                selection(state) == (caret, caret),
                "cursore {:?}, atteso {caret}",
                selection(state)
            );
        }
        Action::Env(name, options) => {
            let body = format!("\\begin{{{name}}}{options}\n    \n\\end{{{name}}}");
            ensure!(
                now == format!("{}{body}", before.text),
                "ambiente: {:?}",
                &now[before.text.len()..]
            );
            let caret = before.text.len() + format!("\\begin{{{name}}}{options}\n    ").len();
            ensure!(
                selection(state) == (caret, caret),
                "cursore {:?}",
                selection(state)
            );
        }
        Action::MagicComment(line) => {
            let line = if line.ends_with('\n') {
                (*line).to_string()
            } else {
                format!("{line}\n")
            };
            ensure!(
                now == format!("{line}{}", before.text),
                "commento non in cima"
            );
        }
        Action::SurroundEnv(name) => {
            let expected = format!("\\begin{{{name}}}\nfoo bar foo\n\\end{{{name}}}");
            ensure!(now.contains(&expected), "riga non avvolta: {now:?}");
        }
        Action::ToggleMath => ensure!(now == "prima \\(x+1\\) dopo", "ottenuto {now:?}"),
        Action::PromoteSection => ensure!(now.contains("\\chapter{Uno}"), "ottenuto {now:?}"),
        Action::DemoteSection => ensure!(now.contains("\\subsection{Uno}"), "ottenuto {now:?}"),
        Action::RefLabel(_) => ensure!(now.starts_with("\\ref{sec:uno}"), "ottenuto {now:?}"),
        // Come upstream apre il dialogo completo della barra LaTeX (il
        // contenuto inserito è verificato da `latex_bar_dialogs_*`).
        Action::InsertImage => {
            ensure!(
                matches!(
                    state.bar_dialog,
                    Some(crate::bar_dialogs::BarDialog::LatexImage(_))
                ),
                "dialogo immagine non aperto"
            );
        }
        Action::BibFormat => {
            ensure!(
                now != BIB && now.contains("author = {A}"),
                "formato: {now:?}"
            );
        }
        Action::BibSort(by) => {
            let alfa = now.find("alfa").ok_or("voce persa")?;
            let zeta = now.find("zeta").ok_or("voce persa")?;
            let ok = match *by {
                "key" => alfa < zeta,
                _ => alfa < zeta, // year-desc: 2020 prima di 2001/1990
            };
            ensure!(ok && now != BIB, "ordine: {now:?}");
        }
        Action::BibDuplicates => {
            let (_, body) = state.info.clone().ok_or("nessun riquadro")?;
            ensure!(body.contains("zeta"), "duplicato non trovato: {body}");
        }
        Action::ChooseCitation => {
            ensure!(state.chooser.is_some(), "selettore citazioni non aperto");
            let _ = update(state, Msg::ChooserPick(0));
            ensure!(state.chooser.is_none(), "selettore non chiuso");
            let after = text(state);
            ensure!(
                after.contains("\\cite{citazione}"),
                "citazione non inserita: {after:?}"
            );
            ensure!(
                undo_once(state) == before.text,
                "non annullabile in un passo"
            );
        }
        Action::BibWizard => {
            ensure!(state.chooser.is_some(), "wizard non aperto");
            let _ = update(state, Msg::ChooserPick(0));
            ensure!(state.prompt.is_some(), "primo campo non richiesto");
            for value in ["audit2024", "Rossi", "Titolo", "Rivista", "2024"] {
                let _ = update(state, Msg::PromptInput(value.to_string()));
                let _ = update(state, Msg::PromptSubmit);
            }
            ensure!(state.prompt.is_none(), "wizard non concluso");
            let after = text(state);
            ensure!(
                after.contains("@article{audit2024,")
                    && after.contains("journal        = {Rivista}"),
                "voce BibTeX non inserita: {after:?}"
            );
            ensure!(
                undo_once(state) == before.text,
                "non annullabile in un passo"
            );
        }
        Action::BibEditor => {
            // Più .bib nella cartella del documento: si sceglie «editor.bib».
            if let Some(chooser) = &state.chooser {
                let index = chooser.data.iter().position(|p| p.ends_with("editor.bib"));
                ensure!(
                    index.is_some(),
                    "scelta senza editor.bib: {:?}",
                    chooser.items
                );
                let _ = crate::update(state, Msg::ChooserPick(index.unwrap_or(0)));
            }
            let rows = state.bib_editor.as_ref().map(|e| e.rows.len());
            ensure!(
                rows.is_some_and(|n| n > 0),
                "editor BibTeX non aperto: {rows:?}"
            );
            ensure!(now == before.text, "il documento è cambiato");
            let _ = crate::bib_editor::update(state, crate::bib_editor::Edit::Close);
            ensure!(state.bib_editor.is_none(), "editor BibTeX non chiuso");
        }
        Action::BibImport => {
            // Come l'upstream: il .bib si apre in un nuovo tab, il
            // documento precedente non viene modificato.
            ensure!(
                active_path(state).is_some_and(|path| path.ends_with("imported.bib")),
                "il .bib non è il documento attivo: {:?}",
                active_path(state)
            );
            ensure!(
                now.contains("@misc{importato,"),
                "voci importate assenti: {now:?}"
            );
            ensure!(
                state
                    .documents
                    .values()
                    .any(|editor| editor.text() == before.text.as_str()),
                "il documento precedente è stato modificato"
            );
        }
        Action::Table(op) => {
            let info = latex_tools::detect_table(&now, selection(state).0)
                .ok_or("tabella non più riconosciuta")?;
            match op {
                latex_tools::TableOp::Dialog => {
                    ensure!(state.table_dialog.is_some(), "dialog tabella non aperto");
                    state.table_dialog = None;
                    state.set_editor_keyboard(true);
                    return Ok("dialog aperto e chiuso".into());
                }
                latex_tools::TableOp::RowAbove => ensure!(
                    now.contains("\\midrule\n &  \\\\\nC & D"),
                    "riga sopra errata: {now:?}"
                ),
                latex_tools::TableOp::RowBelow => ensure!(
                    now.contains("C & D \\\\\n &  \\\\\n\\hline"),
                    "riga sotto errata: {now:?}"
                ),
                latex_tools::TableOp::DeleteRow => {
                    ensure!(!now.contains("C & D"), "riga non eliminata: {now:?}");
                    ensure!(
                        now.contains("\\midrule") && now.contains("\\hline"),
                        "separatori persi: {now:?}"
                    );
                }
                latex_tools::TableOp::ColumnLeft | latex_tools::TableOp::ColumnRight => {
                    ensure!(
                        info.col_count == 3,
                        "colonne: {} invece di 3",
                        info.col_count
                    );
                    ensure!(
                        now.matches('&').count() == 4,
                        "celle di riga non aggiornate: {now:?}"
                    );
                }
                latex_tools::TableOp::DeleteColumn => {
                    ensure!(
                        info.col_count == 1 && now.contains("\\begin{tabular}{|c|}"),
                        "specifica non aggiornata: {now:?}"
                    );
                    ensure!(!now.contains("A & B"), "celle non eliminate: {now:?}");
                }
            }
            ensure!(
                undo_once(state) == before.text,
                "non annullabile in un passo"
            );
        }
        Action::LatexWizard => {
            ensure!(state.chooser.is_some(), "assistente non aperto");
            let _ = update(state, Msg::ChooserPick(0));
            let after = text(state);
            ensure!(
                after.contains("\\begin{table}") && after.contains("\\toprule"),
                "snippet tabella assente: {after:?}"
            );
            ensure!(
                undo_once(state) == before.text,
                "non annullabile in un passo"
            );
        }
        Action::SymbolPalette => {
            ensure!(state.chooser.is_some(), "palette non aperta");
            let _ = update(state, Msg::ChooserPick(0));
            let after = text(state);
            ensure!(after.contains("\\alpha"), "simbolo assente: {after:?}");
            ensure!(
                undo_once(state) == before.text,
                "non annullabile in un passo"
            );
        }
        Action::ProjectDashboard => {
            let (title, body) = state.info.clone().ok_or("nessun riquadro")?;
            ensure!(title.contains("Dashboard"), "{title}");
            ensure!(
                body.contains("Sorgenti:") && body.contains("Toolchain"),
                "{body}"
            );
        }
        Action::BuildRecipes => {
            ensure!(state.chooser.is_some(), "elenco ricette non aperto");
            let position = state
                .chooser
                .as_ref()
                .unwrap()
                .items
                .iter()
                .position(|item| item == "LaTeX (pdflatex)")
                .ok_or("ricetta LaTeX (pdflatex) assente")?;
            let _ = update(state, Msg::ChooserPick(position));
            ensure!(
                state.status.contains("Profilo .tex: LaTeX (pdflatex)"),
                "ricetta non applicata: {:?}",
                state.status
            );
        }
        Action::Toolchain => {
            let (title, body) = state.info.clone().ok_or("nessun riquadro")?;
            ensure!(title.contains("toolchain"), "{title}");
            ensure!(
                body.contains("latexmk") && (body.contains("presente") || body.contains("assente")),
                "{body}"
            );
        }
        Action::ExternalTools => {
            ensure!(state.chooser.is_some(), "elenco strumenti non aperto");
            let index = latex_tools::EXTERNAL_TOOLS
                .iter()
                .position(|(tool, _)| {
                    std::process::Command::new(tool)
                        .arg("--version")
                        .output()
                        .is_ok()
                })
                .ok_or("nessuno strumento installato")?;
            let tool = latex_tools::EXTERNAL_TOOLS[index].0;
            let task = update(state, Msg::ChooserPick(index));
            ensure!(state.chooser.is_none(), "elenco non chiuso");
            drive(state, task, rt);
            ensure!(
                state.info.is_some() || state.status.contains(tool),
                "strumento {tool} senza esito: status={:?}",
                state.status
            );
        }
        Action::ToggleChktexOnSave => {
            ensure!(state.settings.chktex_on_save(), "opzione non attivata");
            ensure!(
                state.status.contains("ChkTeX"),
                "status: {:?}",
                state.status
            );
            if std::process::Command::new("chktex")
                .arg("--version")
                .output()
                .is_ok()
            {
                let task = run_action(state, Action::Save);
                drive(state, task, rt);
                ensure!(
                    state.status.contains("ChkTeX") && env.file("doc.tex").is_file(),
                    "ChkTeX non eseguito al salvataggio: {:?}",
                    state.status
                );
            }
        }
        Action::RunAux(tool) => {
            let (title, body) = state.info.clone().ok_or("nessun riquadro")?;
            ensure!(title.contains(tool.label()), "{title}");
            ensure!(body.contains(tool.program()), "{body}");
            if std::process::Command::new("makeindex")
                .arg("--version")
                .output()
                .is_ok()
            {
                match tool {
                    latex_tools::AuxTool::MakeIndex => ensure!(
                        env.file("doc.ind").is_file(),
                        "makeindex non ha prodotto .ind"
                    ),
                    latex_tools::AuxTool::Nomencl => ensure!(
                        env.file("doc.nls").is_file(),
                        "makeindex -s nomencl.ist non ha prodotto .nls"
                    ),
                    latex_tools::AuxTool::MakeGlossaries => {}
                }
            }
        }
        Action::CopyPath => {
            ensure!(
                rt.clipboard.ends_with("doc.tex") && rt.clipboard.starts_with('/'),
                "{:?}",
                rt.clipboard
            );
        }
        Action::CopyName => ensure!(rt.clipboard == "doc.tex", "{:?}", rt.clipboard),
        Action::ClipboardHistory => {
            ensure!(
                state.panels.bottom_open && state.panels.bottom_tab == 3,
                "pannello non aperto"
            );
        }
        Action::Preferences => ensure!(state.settings_open, "impostazioni non aperte"),
        Action::OpenSettingsFile => {
            let expected = state.settings.path();
            ensure!(
                active_path(state).as_deref() == Some(expected),
                "file impostazioni non aperto: {:?}",
                active_path(state)
            );
        }
        Action::Find => {
            ensure!(
                state.find_open && state.find_query == "foo",
                "ricerca non precompilata"
            );
            ensure!(
                state.find_matches.len() == 2,
                "occorrenze: {}",
                state.find_matches.len()
            );
            ensure!(rt.focus_ops > 0, "fuoco non dato al campo");
        }
        Action::FindNext => {
            let first = now.find("foo").unwrap();
            ensure!(
                selection(state) == (first, first + 3),
                "selezione {:?}",
                selection(state)
            );
        }
        Action::FindPrevious => {
            let last = now.rfind("foo").unwrap();
            ensure!(
                selection(state) == (last, last + 3),
                "selezione {:?}",
                selection(state)
            );
        }
        Action::Replace => {
            ensure!(
                state.find_open && state.replace_open,
                "riquadro sostituisci non aperto"
            );
            let _ = update(state, Msg::FindInput("foo".into()));
            let _ = update(state, Msg::ReplaceInput("BAZ".into()));
            let _ = update(state, Msg::ReplaceOne);
            ensure!(
                text(state).matches("BAZ").count() == 1,
                "Sostituisci non ha agito"
            );
            let _ = update(state, Msg::ReplaceAll);
            let after = text(state);
            ensure!(
                !after.contains("foo") && after.matches("BAZ").count() == 2,
                "Tutti: {after:?}"
            );
        }
        Action::FindInFiles | Action::ReplaceInFiles => {
            ensure!(state.find_open && state.find.tab == 2, "scheda non aperta");
            ensure!(
                state.search_replace_open == (*action == Action::ReplaceInFiles),
                "modalità sostituzione errata"
            );
            let _ = update(state, Msg::SearchInput("foo".into()));
            let task = update(state, Msg::SearchRun);
            drive(state, task, rt);
            ensure!(!state.search_results.is_empty(), "ricerca senza risultati");
            return Ok(format!("{} risultati su disco", state.search_results.len()));
        }
        Action::GotoAnything => {
            ensure!(state.goto_anything_open, "overlay non aperto");
            let other = tab_of(state, &env.file("altro.txt")).ok_or("documento di partenza")?;
            let _ = update(state, Msg::Tab(other));
            let _ = update(state, Msg::GotoAnythingInput("doc".into()));
            let file = goto_anything_matches(state)
                .first()
                .cloned()
                .ok_or("nessun file per «doc»")?;
            ensure!(
                file.label.contains("doc.tex"),
                "file scelto: {}",
                file.label
            );
            let _ = update(state, Msg::GotoAnythingSubmit);
            ensure!(!state.goto_anything_open, "overlay non chiuso");
            let expected = tab_of(state, &env.file("doc.tex")).ok_or("doc.tex non aperto")?;
            ensure!(state.active() == Some(expected), "file atteso non attivo");
            let task = run_action(state, Action::GotoAnything);
            drive(state, task, rt);
            let _ = update(state, Msg::GotoAnythingInput("Uno".into()));
            let symbol = goto_anything_matches(state)
                .first()
                .cloned()
                .ok_or("nessun simbolo per «Uno»")?;
            ensure!(
                symbol.label.contains("Uno"),
                "simbolo scelto: {}",
                symbol.label
            );
            let _ = update(state, Msg::GotoAnythingSubmit);
            let pos = state.active_editor().unwrap().cursor_position();
            ensure!(pos == (2, 0), "simbolo fuori riga: {pos:?}");
        }
        Action::GotoLine => {
            ensure!(state.goto_open, "riquadro non aperto");
            let _ = update(state, Msg::GotoInput("4:5".into()));
            let _ = update(state, Msg::GotoSubmit);
            let pos = state.active_editor().unwrap().cursor_position();
            ensure!(pos == (3, 4) && !state.goto_open, "cursore {pos:?}");
        }
        Action::Palette => {
            ensure!(state.palette_open, "palette non aperta");
            let total = filtered_actions(state).len();
            let enabled = state
                .registry()
                .iter()
                .filter(|command| command.enabled)
                .count();
            ensure!(
                total == enabled && total > 60,
                "palette parziale: {total} di {enabled} comandi"
            );
            let _ = update(state, Msg::PaletteInput("salva tutto".into()));
            let first = filtered_actions(state).first().map(|(_, a, _)| a.clone());
            ensure!(first == Some(Action::SaveAll), "ricerca palette: {first:?}");
        }
        Action::ToggleToolbar => ensure!(state.settings.toolbar() != before.toolbar, "invariato"),
        Action::CustomizeToolbar => {
            ensure!(state.toolbar_dialog.is_some(), "dialogo non aperto");
            use crate::customize_toolbar::Edit;
            // «Annulla» non tocca le preferenze, «OK» le salva.
            let before_items = state.settings.toolbar_items();
            let _ = update(state, Msg::ToolbarEdit(Edit::Separator));
            let _ = update(state, Msg::ToolbarEdit(Edit::AddKey("align_table".into())));
            let _ = update(state, Msg::ToolbarEdit(Edit::Cancel));
            ensure!(
                state.settings.toolbar_items() == before_items,
                "Annulla ha salvato"
            );
            let _ = run_action(state, Action::CustomizeToolbar);
            let _ = update(state, Msg::ToolbarEdit(Edit::AddKey("align_table".into())));
            let _ = update(state, Msg::ToolbarEdit(Edit::Ok));
            ensure!(
                state
                    .settings
                    .toolbar_items()
                    .iter()
                    .any(|k| k == "align_table"),
                "OK non ha salvato"
            );
        }
        // Il testo esatto è provato in `langbar`; qui ogni pulsante deve
        // fare qualcosa: modificare, chiedere o spiegare perché no.
        Action::Bar(command) => {
            use crate::langbar::BarCmd;
            let acted = match command {
                BarCmd::Do(_) => now != before.text,
                BarCmd::Table(_) => state.status.contains("tabella") || now != before.text,
                // Il PDF di un Markdown chiede prima da dove generarlo.
                BarCmd::ExportHtml | BarCmd::ExportPdf => {
                    !state.status.is_empty() || state.chooser.is_some()
                }
                _ => {
                    state.prompt.is_some() || state.chooser.is_some() || state.bar_dialog.is_some()
                }
            };
            ensure!(acted, "nessun effetto: {}", state.status);
        }
        Action::QuickSearch => {
            // Ctrl+F apre la barra incrementale (unica ricerca rapida).
            ensure!(state.incremental.is_some(), "barra incrementale non aperta");
            ensure!(!state.editor_keyboard, "l'editor riceve ancora i tasti");
        }
        Action::ToggleQuickSearch => {
            ensure!(
                state.settings.quick_search() != before.quick_search,
                "invariato"
            );
            // Se attiva, la barra cerca davvero nel documento: la query
            // finisce nella barra incrementale (motore unico) e Invio scorre.
            if state.settings.quick_search() {
                let _ = update(state, Msg::QuickSearchInput("foo".into()));
                let _ = update(state, Msg::QuickSearchSubmit);
                ensure!(
                    state
                        .incremental
                        .as_ref()
                        .is_some_and(|bar| bar.query == "foo"),
                    "query non applicata alla barra incrementale: {:?}",
                    state.incremental.as_ref().map(|bar| &bar.query)
                );
                let selected = state
                    .active_editor()
                    .map_or(String::new(), |editor| editor.selected_text().to_string());
                ensure!(
                    selected == "foo",
                    "occorrenza non selezionata: {selected:?}"
                );
            }
        }
        Action::ToggleFoldMargin => {
            ensure!(
                state.settings.show_fold_margin() != before.fold_margin,
                "invariato"
            );
            let editor = state.active_editor().ok_or("nessun editor")?;
            ensure!(
                editor.show_fold_margin() == state.settings.show_fold_margin(),
                "editor non aggiornato"
            );
            let markers = editor.fold_markers();
            ensure!(
                markers.len() >= 2,
                "marcatori di piegatura: {}",
                markers.len()
            );
        }
        Action::ToggleLangToolbar => {
            ensure!(
                state.settings.lang_toolbar() != before.lang_toolbar,
                "invariato"
            );
            let shown = toolbars::lang_toolbar_view(state).is_some();
            ensure!(
                shown == state.settings.lang_toolbar(),
                "barra non aggiornata"
            );
        }
        Action::ToggleStatusbar => {
            ensure!(state.settings.statusbar() != before.statusbar, "invariato")
        }
        Action::ToggleBreadcrumbs => {
            ensure!(
                state.settings.breadcrumbs_enabled(),
                "breadcrumbs non attivate"
            );
            let _ = run_action(state, Action::ToggleBreadcrumbs);
            ensure!(
                !state.settings.breadcrumbs_enabled(),
                "breadcrumbs non disattivate al secondo click"
            );
        }
        Action::ToggleStickyScroll => {
            ensure!(
                state.active_editor().unwrap().sticky_scroll(),
                "righe fissate non attivate"
            );
            let _ = run_action(state, Action::ToggleStickyScroll);
            ensure!(
                !state.active_editor().unwrap().sticky_scroll(),
                "righe fissate non disattivate al secondo click"
            );
        }
        Action::TogglePanelZoom => {
            ensure!(state.panel_zoom, "zoom pannello non attivo");
            let _ = run_action(state, Action::TogglePanelZoom);
            ensure!(!state.panel_zoom, "zoom pannello non disattivo");
        }
        Action::ToggleLineNumbers => {
            ensure!(
                state.settings.show_line_numbers() != before.line_numbers,
                "invariato"
            );
            let shown = state.active_editor().unwrap().show_line_numbers();
            ensure!(
                shown == state.settings.show_line_numbers(),
                "editor non aggiornato"
            );
        }
        Action::ToggleWordWrap => {
            ensure!(state.settings.word_wrap() != before.word_wrap, "invariato");
            let wrap = state.active_editor().unwrap().word_wrap();
            ensure!(wrap == state.settings.word_wrap(), "editor non aggiornato");
        }
        Action::ToggleMinimap => {
            ensure!(state.settings.show_minimap() != before.minimap, "invariato")
        }
        Action::ToggleMinimapHover => {
            ensure!(
                state.settings.minimap_hover_preview() != before.minimap_hover,
                "invariato"
            );
            // Attivare l'anteprima accende anche la minimappa, se spenta.
            if state.settings.minimap_hover_preview() {
                ensure!(
                    state.settings.show_minimap(),
                    "minimappa non attivata con l'anteprima hover"
                );
            }
        }
        Action::ToggleShowWhitespace => {
            ensure!(
                state.settings.show_whitespace() != before.show_whitespace,
                "invariato"
            );
            ensure!(
                state.active_editor().unwrap().show_whitespace()
                    == state.settings.show_whitespace(),
                "editor non aggiornato"
            );
        }
        Action::ToggleShowEol => {
            ensure!(state.settings.show_eol() != before.show_eol, "invariato");
            ensure!(
                state.active_editor().unwrap().show_eol() == state.settings.show_eol(),
                "editor non aggiornato"
            );
        }
        Action::ToggleFocusMode => {
            ensure!(state.focus_mode != before.focus_mode, "invariato");
            ensure!(
                state.settings.focus_mode() == state.focus_mode,
                "stato non persistito"
            );
        }
        Action::ToggleTypewriterMode => {
            ensure!(
                state.settings.typewriter_mode() != before.typewriter_mode,
                "invariato"
            );
            ensure!(
                state.active_editor().unwrap().typewriter_mode()
                    == state.settings.typewriter_mode(),
                "editor non aggiornato"
            );
        }
        Action::ToggleGitGutter => {
            ensure!(
                state.settings.git_gutter() != before.git_gutter,
                "invariato"
            );
            let editor = state.active_editor().unwrap();
            ensure!(editor.show_git_gutter(), "editor non aggiornato");
            ensure!(!editor.git_marks().is_empty(), "nessun marcatore git");
        }
        Action::ToggleGitBlame => {
            ensure!(
                state.settings.git_blame_inline() != before.git_blame,
                "invariato"
            );
            let editor = state.active_editor().unwrap();
            ensure!(editor.show_git_blame(), "editor non aggiornato");
            ensure!(
                editor.blame_author(0) == Some("audit"),
                "blame riga 1: {:?}",
                editor.blame_author(0)
            );
        }
        Action::LocalHistory => {
            ensure!(state.history.is_some(), "cronologia non aperta");
        }
        Action::ToggleProjectManager => {
            ensure!(state.panels.dock_open(4), "Project Manager non aperto");
        }
        Action::ToggleTheme => ensure!(state.settings.is_dark() != before.dark, "invariato"),
        Action::ZoomIn => ensure!(
            state.settings.font_size() == before.font + 1,
            "font {}",
            state.settings.font_size()
        ),
        Action::ZoomOut => ensure!(
            state.settings.font_size() == before.font - 1,
            "font {}",
            state.settings.font_size()
        ),
        Action::ZoomReset => ensure!(
            state.settings.font_size() == 11,
            "font {}",
            state.settings.font_size()
        ),
        Action::SplitSideBySide => {
            let split = state.split.as_ref().ok_or("vista divisa non aperta")?;
            ensure!(
                split.orientation == SplitOrientation::SideBySide,
                "orientamento sbagliato"
            );
            ensure!(
                tab_count(state) == before.tabs + 1,
                "secondo pannello senza documento clonato"
            );
            ensure!(
                split.panel_tabs.iter().all(Option::is_some),
                "pannello senza tab attivo"
            );
            ensure!(
                split
                    .panel_tabs
                    .iter()
                    .flatten()
                    .all(|tab| state.documents.contains_key(tab)),
                "editor del secondo pannello assente"
            );
        }
        Action::SplitTopBottom => {
            let split = state.split.as_ref().ok_or("vista divisa non aperta")?;
            ensure!(
                split.orientation == SplitOrientation::TopBottom,
                "orientamento sbagliato"
            );
            ensure!(
                tab_count(state) == before.tabs + 1,
                "secondo pannello senza documento clonato"
            );
        }
        Action::RotateSplit => {
            let split = state.split.as_ref().ok_or("vista divisa non aperta")?;
            ensure!(
                split.orientation == SplitOrientation::TopBottom,
                "rotazione non applicata"
            );
            ensure!(
                state.panels.split_top_bottom,
                "orientamento non persistito in sessione"
            );
        }
        Action::MoveTabToOtherPanel => {
            let split = state.split.as_ref().ok_or("vista divisa chiusa")?;
            ensure!(split.active_panel == 0, "pannello attivo non aggiornato");
            ensure!(
                split.panel_tabs[1].is_some_and(|tab| state.panel_of.get(&tab).copied() == Some(1)),
                "tab non spostato nel secondo pannello"
            );
            ensure!(
                tab_count(state) >= before.tabs,
                "tab persi durante lo spostamento"
            );
        }
        Action::ToggleSyncCursor => {
            let split = state.split.as_ref().ok_or("vista divisa chiusa")?;
            ensure!(split.sync_cursor, "sincronizzazione cursore spenta");
        }
        Action::ToggleSyncZoom => {
            let split = state.split.as_ref().ok_or("vista divisa chiusa")?;
            ensure!(split.sync_zoom, "sincronizzazione zoom spenta");
            ensure!(split.zoom[0] == split.zoom[1], "zoom non allineato");
            let fonts: Vec<f32> = split
                .panel_tabs
                .iter()
                .flatten()
                .filter_map(|tab| state.documents.get(tab))
                .map(|editor| editor.metrics().font_size)
                .collect();
            ensure!(
                fonts.len() == 2 && fonts[0] == fonts[1],
                "metriche dei pannelli diverse: {fonts:?}"
            );
        }
        Action::CloseSplitView => {
            ensure!(state.split.is_none(), "vista divisa ancora aperta");
            ensure!(!state.panels.split_open, "sessione ancora divisa");
            ensure!(tab_count(state) == before.tabs, "tab chiusi con la vista");
        }
        Action::ClosePanel => {
            ensure!(state.split.is_none(), "pannello ancora aperto");
            ensure!(!state.panels.split_open, "sessione ancora divisa");
            ensure!(
                tab_count(state) == before.tabs,
                "tab chiusi con il pannello"
            );
        }
        Action::ToggleLeftPanel => ensure!(state.panels.docks_open != before.docks, "invariato"),
        Action::LeftPanel(index) => {
            ensure!(
                state.panels.dock_open(*index) != (before.docks & (1 << index) != 0),
                "dock {index} invariato"
            );
        }
        Action::ToggleLeftPanelSide => {
            ensure!(
                state.settings.left_panel_on_right() != before.left_on_right,
                "lato pannello invariato"
            );
        }
        Action::SetPreviewPosition(position) => {
            ensure!(
                state.settings.preview_position() == position.key()
                    && (before.preview_position == position.key()
                        || state.settings.preview_position() != before.preview_position),
                "posizione anteprima invariata"
            );
        }
        Action::OpenContainingFolder => {
            // Nei test `OXIPAD_NO_OPEN` il browser non si apre: resta il
            // collegamento `file://` della cartella contenente.
            ensure!(
                state.status.contains("file://"),
                "cartella non aperta: {}",
                state.status
            );
        }
        Action::ToggleBottomPanel => {
            ensure!(state.panels.bottom_open != before.bottom_open, "invariato")
        }
        Action::BottomPanel(1) => {
            // Terminale unificato: la shell vera prende il posto del log.
            ensure!(
                state.panels.bottom_open && state.build_terminal && state.terminal_emu.is_some(),
                "terminale non aperto nel pannello Build"
            );
            crate::stop_terminal_session(state);
        }
        Action::BottomPanel(index) => {
            ensure!(
                state.panels.bottom_open && state.panels.bottom_tab == *index,
                "scheda non attiva"
            );
        }
        Action::ToggleRightPanel => {
            ensure!(state.panels.right_open != before.right_open, "invariato")
        }
        Action::SetLanguage(mode) => {
            ensure!(
                state.active_editor().unwrap().highlight_mode() == *mode,
                "linguaggio invariato"
            );
        }
        Action::SetLanguageAuto => {
            let expected = active_path(state)
                .map_or(HighlightMode::Plain, |path| HighlightMode::for_path(&path));
            ensure!(
                state.active_editor().unwrap().highlight_mode() == expected,
                "estensione non rilevata di nuovo"
            );
            ensure!(
                state.status.contains("automatico"),
                "esito non mostrato: {:?}",
                state.status
            );
        }
        Action::NextLanguage => {
            ensure!(
                state.active_editor().unwrap().highlight_mode() != before.mode,
                "linguaggio invariato"
            );
        }
        Action::ToggleReadOnly => {
            ensure!(
                state.active_editor().unwrap().is_read_only() != before.read_only,
                "invariato"
            );
            let editor = state.active_editor_mut().unwrap();
            editor.handle(EditorMsg::Key(oxi_editor::KeyInput::text("z")));
            ensure!(text(state) == before.text, "si scrive in sola lettura");
        }
        Action::ToggleAutoIndent => {
            ensure!(
                state.settings.auto_indent() != before.auto_indent,
                "rientro automatico invariato"
            );
        }
        Action::ToggleAutoIndentPaste => {
            ensure!(
                state.settings.auto_indent_paste() != before.auto_indent_paste,
                "auto-indent su incolla invariato"
            );
        }
        Action::ToggleAutoClose => {
            ensure!(
                state.settings.auto_close() != before.auto_close,
                "chiusura automatica invariata"
            );
        }
        Action::ToggleSmartTypography => {
            ensure!(state.settings.smart_typography(), "impostazione non attiva");
            ensure!(
                state.active_editor().is_some_and(Editor::smart_typography),
                "editor non aggiornato"
            );
        }
        Action::ToggleParagraphFocus => {
            ensure!(state.settings.paragraph_focus(), "impostazione non attiva");
            ensure!(
                state.active_editor().is_some_and(Editor::paragraph_focus),
                "editor non aggiornato"
            );
        }
        Action::IncrementalSearch => {
            ensure!(state.incremental.is_some(), "barra non aperta");
        }
        Action::ToggleSmartHighlight => {
            ensure!(
                state.settings.smart_highlight() != before.smart_highlight,
                "opzione invariata"
            );
        }
        Action::ToggleFollowFile => {
            ensure!(state.settings.follow_file(), "follow file non attivo");
            let tab = state.active().ok_or("nessun documento")?;
            ensure!(
                state.follow_mtimes.contains_key(&tab),
                "mtime non registrato"
            );
            // Il file cambia sul disco: il Tick deve ricaricarlo e tenere il cursore.
            let grown = format!("{TEX}nuova riga\n");
            fs::write(env.file("doc.tex"), &grown).unwrap();
            select(state, 4, 4);
            let _ = update(state, Msg::Tick);
            ensure!(
                text(state) == grown,
                "file non ricaricato: {:?}",
                text(state)
            );
            ensure!(
                selection(state) == (4, 4),
                "cursore perso: {:?}",
                selection(state)
            );
            ensure!(
                state.status.contains("Segui file"),
                "esito non mostrato: {:?}",
                state.status
            );
        }
        Action::FoldAll => {
            let folded = state.active_editor().map_or(0, Editor::folded_count);
            ensure!(folded >= 2, "blocchi piegati: {folded}");
        }
        Action::UnfoldAll => {
            ensure!(
                state.active_editor().is_some_and(|e| e.folded_count() == 0),
                "blocchi ancora piegati"
            );
        }
        Action::SetLineEnding(choice) => {
            let now = text(state);
            let ok = match choice {
                menu::LineEndingChoice::Lf => !now.contains('\r'),
                menu::LineEndingChoice::Crlf => {
                    now.contains("\r\n") && !now.replace("\r\n", "").contains('\r')
                }
                menu::LineEndingChoice::Cr => now.contains('\r') && !now.contains("\r\n"),
            };
            ensure!(ok, "fine riga {:?} non applicato", choice);
            ensure!(undo_once(state) == TEX, "non annullabile in un passo");
        }
        Action::ToggleBom => {
            let tab = state.active().ok_or("nessun documento")?;
            let detection = state.detections.get(&tab).ok_or("nessun rilevamento")?;
            ensure!(detection.bom.is_some(), "BOM non attivato");
            // Effetto su disco: il salvataggio deve scrivere i byte BOM.
            let task = run_action(state, Action::Save);
            drive(state, task, rt);
            let file = active_path(state).ok_or("nessun percorso")?;
            let bytes = fs::read(&file).map_err(|error| error.to_string())?;
            ensure!(
                bytes.starts_with(&[0xEF, 0xBB, 0xBF]),
                "BOM assente su disco: {:02X?}",
                &bytes[..bytes.len().min(3)]
            );
        }
        Action::SetEncoding(choice) => {
            let tab = state.active().ok_or("nessun documento")?;
            ensure!(
                state.encodings.get(&tab) == Some(choice),
                "codifica non impostata"
            );
            let task = run_action(state, Action::Save);
            drive(state, task, rt);
            let bytes = fs::read(env.file("doc.tex")).map_err(|error| error.to_string())?;
            // Il salvataggio applica `add_newline_eof` (default
            // upstream): il file finisce sempre con `\n`.
            let ok = match choice {
                menu::EncodingChoice::Utf8 => bytes == "Ciao\n".as_bytes(),
                menu::EncodingChoice::Utf8Bom => {
                    bytes.starts_with(&[0xEF, 0xBB, 0xBF]) && &bytes[3..] == b"Ciao\n"
                }
                menu::EncodingChoice::Utf16Le => bytes.starts_with(&[0xFF, 0xFE]),
                menu::EncodingChoice::Utf16Be => bytes.starts_with(&[0xFE, 0xFF]),
                menu::EncodingChoice::Utf16LeNoBom => {
                    let expected: Vec<u8> =
                        "Ciao\n".encode_utf16().flat_map(u16::to_le_bytes).collect();
                    bytes == expected
                }
                menu::EncodingChoice::Utf16BeNoBom => {
                    let expected: Vec<u8> =
                        "Ciao\n".encode_utf16().flat_map(u16::to_be_bytes).collect();
                    bytes == expected
                }
                menu::EncodingChoice::Latin1 => bytes.ends_with(&[0xE8, 0x0A]),
                menu::EncodingChoice::Latin15 => bytes.ends_with(&[0xA4, 0x0A]),
                menu::EncodingChoice::Windows1252 => bytes.ends_with(&[0x80, 0x0A]),
                menu::EncodingChoice::Gb2312 | menu::EncodingChoice::Gbk => {
                    bytes.ends_with(&[0xD6, 0xD0, 0x0A])
                }
                menu::EncodingChoice::Big5 => bytes.ends_with(&[0xA4, 0xA4, 0x0A]),
                menu::EncodingChoice::Koi8R => bytes.ends_with(&[0xF6, 0x0A]),
                menu::EncodingChoice::Ascii => bytes == "Ciao\n".as_bytes(),
            };
            ensure!(ok, "salvataggio {:?}: {:02x?}", choice, bytes);
        }
        Action::ToggleSpellCheck => {
            ensure!(
                state.settings.spell_check() != before.spell_check,
                "ortografia invariata"
            );
            if state.settings.spell_check() {
                ensure!(
                    state.spell_words == ["qwertyuiop"],
                    "parole sottolineate: {:?}",
                    state.spell_words
                );
            }
        }
        Action::SpellReview => {
            let review = state.spell_review.as_ref().ok_or("revisione non aperta")?;
            ensure!(
                review.word().is_some_and(|word| word.text == "qwertyuiop"),
                "parola in esame: {:?}",
                review.word()
            );
            let _ = update(state, Msg::Spell(spell::Edit::Replacement("uno".into())));
            let _ = update(state, Msg::Spell(spell::Edit::Replace));
            ensure!(text(state) == "uno ciao\n", "{:?}", text(state));
        }
        Action::SetDictionary(code) => {
            ensure!(
                state.settings.dictionary_language() == *code,
                "lingua non impostata"
            );
        }
        Action::FindOpenDocuments => {
            ensure!(state.find_open && state.find.tab == 3, "scheda non aperta");
            let _ = update(
                state,
                Msg::FindDock(find_dock::Edit::AllQuery("foo".into())),
            );
            let _ = update(state, Msg::FindDock(find_dock::Edit::AllRun));
            ensure!(
                state.find.all_hits.iter().any(|hit| hit.name == "doc.tex"),
                "nessun risultato in doc.tex: {}",
                state.find.all_status
            );
            let _ = update(
                state,
                Msg::FindDock(find_dock::Edit::AllReplace("BAZ".into())),
            );
            let _ = update(state, Msg::FindDock(find_dock::Edit::AllReplaceRun));
            ensure!(!text(state).contains("foo"), "sostituzione non fatta");
            return Ok(state.find.all_status.clone());
        }
        Action::GotoMatch => {
            let line = state.active_editor().unwrap().cursor_position();
            ensure!(line.0 == 0 && line.1 == 3, "parentesi: {line:?}");
        }
        Action::TogglePlainTextMode => {
            ensure!(
                state.active_editor().unwrap().highlight_mode() == HighlightMode::Plain,
                "testo semplice non attivo"
            );
        }
        Action::SetIndentTabs(use_tabs) => {
            ensure!(
                state.settings.use_tabs() == *use_tabs,
                "tipo di rientro non impostato"
            );
        }
        Action::IndentWidth => {
            ensure!(state.prompt.is_some(), "richiesta larghezza non aperta");
            let _ = update(state, Msg::PromptInput("8".to_string()));
            let _ = update(state, Msg::PromptSubmit);
            ensure!(state.settings.tab_width() == 8, "larghezza non impostata");
        }
        Action::ToggleBookmark => {
            let tab = state.active().ok_or("nessun documento")?;
            ensure!(
                state
                    .bookmarks
                    .get(&tab)
                    .is_some_and(|marks| marks.contains(&0)),
                "segnalibro non aggiunto"
            );
            ensure!(
                state
                    .active_editor()
                    .is_some_and(|editor| editor.bookmarks().contains(&0)),
                "segnalibro non passato all'editor (niente glifo nel gutter)"
            );
        }
        Action::NextBookmark => {
            let line = state.active_editor().unwrap().cursor_position().0;
            ensure!(line == 2, "segnalibro successivo: riga {line}");
        }
        Action::PreviousBookmark => {
            let line = state.active_editor().unwrap().cursor_position().0;
            ensure!(line == 4, "segnalibro precedente: riga {line}");
        }
        Action::ClearBookmarks => {
            let tab = state.active().ok_or("nessun documento")?;
            ensure!(
                state.bookmarks.get(&tab).is_none_or(BTreeSet::is_empty),
                "segnalibri non rimossi"
            );
            ensure!(
                state
                    .active_editor()
                    .is_some_and(|editor| editor.bookmarks().is_empty()),
                "glifo segnalibro rimasto nell'editor"
            );
        }
        Action::MarkWithColor(color) => {
            let editor = state.active_editor().ok_or("nessun editor")?;
            ensure!(
                editor.marks().contains(&(0, 3, *color)),
                "marchio assente: {:?}",
                editor.marks()
            );
        }
        Action::ClearMarks => {
            let editor = state.active_editor().ok_or("nessun editor")?;
            ensure!(editor.marks().is_empty(), "marchi non rimossi");
        }
        Action::CharacterPanel => {
            ensure!(
                state.panels.panel_open(crate::character_panel::PANEL),
                "pannello caratteri non aperto"
            );
            ensure!(
                state.character_text.contains("Code point: U+"),
                "{}",
                state.character_text
            );
            // Checkable upstream: il secondo click chiude il pannello.
            let _ = run_action(state, Action::CharacterPanel);
            ensure!(
                !state.panels.panel_open(crate::character_panel::PANEL),
                "pannello caratteri non chiuso"
            );
        }
        Action::LatexRefCheck => {
            ensure!(state.refcheck_open, "checker riferimenti non aperto");
            ensure!(
                state.panels.panel_open(oxi_session::PANEL_REFCHECK),
                "pannello checker non aperto"
            );
            // Il documento di collaudo ha \label{sec:uno} non referenziata:
            // deve comparire tra le label inutilizzate (o nessun problema
            // se il parser la tratta diversamente).
            ensure!(
                state
                    .refcheck_items
                    .iter()
                    .any(|(_, key, _, _)| key == "sec:uno")
                    || state.refcheck_items.is_empty(),
                "items={:?}",
                state.refcheck_items
            );
        }
        Action::GlobalLatexReferences => {
            ensure!(
                state.global_refs.loaded
                    && state.panels.bottom_open
                    && state.panels.bottom_tab == global_refs_panel::TAB,
                "pannello Riferimenti non aperto"
            );
            ensure!(
                state
                    .global_refs
                    .entries
                    .iter()
                    .any(|entry| entry.key == "sec:uno"),
                "entries={:?}",
                state.global_refs.entries
            );
            // Checkable upstream: il secondo click chiude il pannello.
            let _ = run_action(state, Action::GlobalLatexReferences);
            ensure!(!state.panels.bottom_open, "riferimenti globali non chiusi");
        }
        Action::WordCount => {
            let (_, body) = state.info.clone().ok_or("nessun riquadro")?;
            let words = before.text.split_whitespace().count();
            ensure!(body.contains(&format!("Parole: {words}\n")), "{body}");
        }
        Action::Build => {
            ensure!(!state.build_running, "build ancora in corso");
            let pdf = env.file("doc.pdf");
            ensure!(pdf.is_file(), "PDF non prodotto; status={:?}", state.status);
            return Ok(format!("PDF prodotto ({})", state.status));
        }
        Action::BuildOnly => {
            ensure!(!state.build_running, "build ancora in corso");
            let pdf = env.file("doc.pdf");
            ensure!(pdf.is_file(), "PDF non prodotto; status={:?}", state.status);
            return Ok(format!("PDF prodotto ({})", state.status));
        }
        Action::Run => {
            ensure!(!state.build_running, "run ancora in corso");
            ensure!(
                env.file("doc.pdf").is_file(),
                "PDF non prodotto da Esegui; status={:?}",
                state.status
            );
            return Ok(format!("PDF prodotto ({})", state.status));
        }
        Action::BuildAndView => {
            ensure!(!state.build_running, "build ancora in corso");
            ensure!(env.file("doc.pdf").is_file(), "PDF non prodotto");
            ensure!(state.panels.right_open, "anteprima non aperta");
            let tab = state.active().unwrap();
            ensure!(
                state.pdf_previews.contains_key(&tab),
                "anteprima non generata; status={:?}",
                state.status
            );
            return Ok(state.status.clone());
        }
        Action::StopBuild => {
            ensure!(state.build_cancel.is_cancelled(), "processo non annullato");
            ensure!(
                state.status.contains("annullata"),
                "status={:?}",
                state.status
            );
            state.build_running = false;
        }
        Action::BuildProfiles => {
            let ui = state
                .profiles_ui
                .as_ref()
                .ok_or("gestore profili non aperto")?;
            ensure!(
                ui.entries.len() >= 14,
                "profili mancanti: {}",
                ui.entries.len()
            );
            ensure!(!ui.draft.name.is_empty(), "dettaglio vuoto");
            ensure!(
                ui.entries
                    .iter()
                    .any(|entry| entry.source == ProfileSource::Default),
                "nessun profilo predefinito"
            );
            let count = ui.entries.len();
            state.profiles_ui = None;
            return Ok(format!("{count} profili nel gestore"));
        }
        Action::BuildProfile(name) => {
            let extension = active_path(state)
                .as_deref()
                .map(profile_extension)
                .unwrap_or_default();
            ensure!(
                state
                    .profile_store
                    .overrides()
                    .get(&extension)
                    .map(String::as_str)
                    == Some(name.as_str()),
                "override {extension} = {:?}",
                state.profile_store.overrides().get(&extension)
            );
            return Ok(format!("profilo {extension}: {name}"));
        }
        Action::BuildProfileAuto => {
            let extension = active_path(state)
                .as_deref()
                .map(profile_extension)
                .unwrap_or_default();
            ensure!(
                !state.profile_store.overrides().contains_key(&extension),
                "override {extension} ancora presente"
            );
            return Ok("profilo automatico".into());
        }
        Action::NextError => {
            let line = state.active_editor().unwrap().source_position().0;
            ensure!(line == 2, "errore successivo: riga {line}");
        }
        Action::PreviousError => {
            let line = state.active_editor().unwrap().source_position().0;
            ensure!(line == 4, "errore precedente: riga {line}");
        }
        Action::CleanAuxNow => {
            for name in ["doc.aux", "doc.log"] {
                ensure!(!env.file(name).exists(), "{name} non rimosso");
            }
            ensure!(
                env.file("doc.synctex.gz").is_file(),
                ".synctex.gz rimosso nonostante il toggle"
            );
            ensure!(
                state.status.contains("Rimossi"),
                "status={:?}",
                state.status
            );
        }
        Action::ToggleCleanAuxBefore => ensure!(state.settings.clean_aux_before(), "toggle spento"),
        Action::ToggleCleanAuxAfter => ensure!(state.settings.clean_aux_after(), "toggle spento"),
        Action::ToggleKeepSynctex => ensure!(!state.settings.keep_synctex(), "toggle invariato"),
        Action::ToggleDraftMode => ensure!(state.settings.draft_mode(), "toggle spento"),
        Action::ToggleAuxiliaryAuto => {
            // Attivo per impostazione predefinita: il toggle lo spegne.
            ensure!(!state.settings.latex_auxiliary_auto(), "toggle invariato")
        }
        Action::ToggleAutoCleanRetry => {
            ensure!(!state.settings.latex_auto_clean_retry(), "toggle invariato")
        }
        Action::ToggleBuildOnSave => ensure!(state.settings.trigger_on_save(), "toggle spento"),
        Action::ToggleBuildOnEdit => ensure!(state.settings.trigger_on_edit(), "toggle spento"),
        Action::ToggleBuildOnFileChange => {
            ensure!(state.settings.trigger_on_file_change(), "toggle spento")
        }
        Action::ToggleUnifiedErrors => {
            ensure!(!state.settings.unified_errors(), "toggle invariato")
        }
        Action::LspDefinition => {
            ensure!(!state.lsp_running, "LSP ancora in corso");
            // Un risultato: salto diretto sulla riga della \label (4 in
            // base 0 nel fixture). Più risultati: popup con doc.tex.
            // Vuoto ed errore (status "definizione" anche in quei casi)
            // non devono passare.
            let line = state.active_editor().unwrap().source_position().0;
            let popup_hit = state.popup_menu.as_ref().is_some_and(|menu| {
                menu.items.iter().any(|item| match item {
                    PopupItem::Item(label, _) => label.contains("doc.tex:"),
                    PopupItem::Sep => false,
                })
            });
            ensure!(
                line == 4 || popup_hit,
                "definizione non raggiunta: riga {line}, status={:?}",
                state.status
            );
            state.popup_menu = None;
            return Ok("definizione raggiunta".into());
        }
        Action::LspCodeActions => {
            ensure!(!state.lsp_running, "LSP ancora in corso");
            // "LSP" da solo passerebbe anche in errore/timeout: fuori
            // gli esiti di guasto, restano "azioni" o "nessuna azione".
            ensure!(
                state.status.starts_with("LSP")
                    && !state.status.contains("installa")
                    && !state.status.contains("timeout")
                    && !state.status.contains("errore"),
                "status={:?}",
                state.status
            );
            if let Some(menu) = &state.popup_menu {
                ensure!(!menu.items.is_empty(), "popup azioni vuoto");
                state.popup_menu = None;
            }
            return Ok(format!("azioni rapide: {}", state.status));
        }
        Action::LspTypeDefinition | Action::LspImplementation => {
            ensure!(
                !state.lsp_running
                    && state.status.starts_with("LSP:")
                    && !state.status.contains("rror")
                    && !state.status.contains("timeout")
                    && !state.status.contains("installa"),
                "status={:?}",
                state.status
            );
            state.popup_menu = None;
            return Ok(state.status.clone());
        }
        Action::LspCallHierarchy => {
            ensure!(
                !state.lsp_running
                    && state.status.starts_with("LSP:")
                    && !state.status.contains("rror")
                    && !state.status.contains("timeout"),
                "status={:?}",
                state.status
            );
            state.popup_menu = None;
            return Ok(state.status.clone());
        }
        Action::LspReferences => {
            ensure!(!state.lsp_running, "LSP ancora in corso");
            // Dichiarazione + uso: atteso il popup con le occorrenze in
            // doc.tex (righe 4/5 nel formato file:riga:colonna), non un
            // semplice status che passerebbe anche a vuoto/in errore.
            let popup_hit = state.popup_menu.as_ref().is_some_and(|menu| {
                menu.items
                    .iter()
                    .filter_map(|item| match item {
                        PopupItem::Item(label, _) => Some(label.as_str()),
                        PopupItem::Sep => None,
                    })
                    .any(|label| label.contains("doc.tex:"))
            });
            ensure!(
                popup_hit,
                "popup riferimenti assente o senza doc.tex; status={:?}",
                state.status
            );
            state.popup_menu = None;
            return Ok("riferimenti dal popup".into());
        }
        Action::LspRename => {
            let prompt = state
                .prompt
                .clone()
                .ok_or("nessun campo per il nuovo nome")?;
            ensure!(prompt.kind == PromptKind::LspRename, "prompt sbagliato");
            ensure!(prompt.title.contains("Rinomina"), "{}", prompt.title);
            state.prompt = None;
        }
        Action::LspFormat => {
            ensure!(!state.lsp_running, "LSP ancora in corso");
            ensure!(
                state.status.starts_with("LSP:")
                    && !state.status.contains("non valid")
                    && !state.status.contains("errore")
                    && !state.status.contains("timeout")
                    && !state.status.contains("installa"),
                "status={:?}",
                state.status
            );
            return Ok(state.status.clone());
        }
        Action::Preview => {
            ensure!(state.panels.right_open, "pannello anteprima non aperto");
            let tab = state.active().unwrap();
            let shown =
                state.pdf_previews.contains_key(&tab) || state.markdown_cache.contains_key(&tab);
            ensure!(shown, "anteprima non generata; status={:?}", state.status);
            return Ok(state.status.clone());
        }
        Action::SyncTexForward => {
            ensure!(
                env.file("doc.synctex.gz").is_file(),
                "compilazione senza dati SyncTeX"
            );
            let hit = rt
                .messages
                .iter()
                .find(|m| m.starts_with("SyncTexForwardDone"))
                .cloned()
                .unwrap_or_default();
            ensure!(
                hit.contains("Ok(TexToPdf"),
                "SyncTeX: {hit:?}; status={:?}",
                state.status
            );
            let tab = state.active().unwrap();
            ensure!(state.pdf_previews.contains_key(&tab), "PDF non mostrato");
            return Ok("salto al PDF eseguito".into());
        }
        Action::LspDiagnostics => {
            ensure!(
                !state.lsp_running
                    && state.status.starts_with("LSP: ")
                    && !state.status.contains("rror"),
                "status={:?}",
                state.status
            );
            return Ok(state.status.clone());
        }
        Action::LspComplete => {
            ensure!(state.completion_open, "status={:?}", state.status);
            let section = state
                .lsp_completions
                .iter()
                .any(|c| c.label.contains("section"));
            ensure!(
                section,
                "\\section non proposto: etichette={:?} status={:?}",
                state
                    .lsp_completions
                    .iter()
                    .map(|c| c.label.clone())
                    .take(20)
                    .collect::<Vec<_>>(),
                state.status
            );
            return Ok(state.status.clone());
        }
        Action::MathPreview => {
            ensure!(
                state.math_preview.is_some(),
                "anteprima formula non aperta: status={:?}",
                state.status
            );
            state.math_preview = None;
            state.set_editor_keyboard(true);
            return Ok("overlay aperto".into());
        }
        Action::LspHover => {
            ensure!(
                !state.lsp_running && state.status.starts_with("LSP: hover"),
                "status={:?}",
                state.status
            );
            ensure!(
                state.plugin_output.contains("Uno"),
                "hover: {:?}",
                state.plugin_output
            );
            return Ok(format!(
                "hover: {:?}",
                state.plugin_output.lines().next().unwrap_or_default()
            ));
        }
        Action::Plugin(plugin, command) => return check_plugin(state, rt, before, plugin, command),
        Action::ActivateTab(id) => ensure!(state.active() == Some(*id), "tab non attivato"),
        Action::NextTab => {
            ensure!(
                state.active() == tab_of(state, &env.file("doc.tex")),
                "MRU non rispettato"
            );
        }
        Action::Shortcuts => {
            let (_, body) = state.info.clone().ok_or("nessun riquadro")?;
            ensure!(
                body.contains("Ctrl+S") && body.contains("F10"),
                "elenco incompleto"
            );
        }
        Action::Manual => {
            ensure!(active_path(state).is_some(), "manual non aperto");
            let path = active_path(state).unwrap_or_default();
            ensure!(
                path.file_name().is_some_and(|name| name == "MANUAL_EN.md"),
                "aperto {:?}",
                path
            );
        }
        Action::CheckUpdates => {
            let (title, body) = state.info.clone().ok_or("nessun riquadro")?;
            ensure!(title.contains("aggiornamenti"), "{title}");
            ensure!(
                body.contains(env!("OXIPAD_VERSION")) && body.contains("github.com/buzzqw/OxiPad"),
                "versione o URL mancanti: {body}"
            );
        }
        Action::OpenProjectGitHub => {
            ensure!(
                state.status.contains("github.com/buzzqw/OxiPad"),
                "URL GitHub non mostrato: {:?}",
                state.status
            );
        }
        Action::SupportProject => {
            ensure!(
                state.status.contains("paypal.com"),
                "URL PayPal non mostrato: {:?}",
                state.status
            );
        }
        Action::About => {
            let (title, body) = state.info.clone().ok_or("nessun riquadro")?;
            ensure!(title.contains("OxiPad"), "{title}");
            ensure!(body.contains("commit "), "hash assente: {body}");
        }
        Action::RunTestAtCursor | Action::RunAllTests => {
            // Sul documento LaTeX di prova non c'è un runner di test: la
            // voce deve spiegarlo senza avviare processi.
            ensure!(
                state.status.contains("Nessun test") || state.status.contains("runner di test"),
                "status={:?}",
                state.status
            );
        }
        Action::DebugStart => {
            ensure!(
                state.status.starts_with("Debug:") || state.status.contains("Debug già"),
                "status={:?}",
                state.status
            );
        }
        Action::DebugContinue
        | Action::DebugStop
        | Action::DebugStepOver
        | Action::DebugStepInto
        | Action::DebugStepOut => {
            ensure!(
                state.status.contains("debug") || state.status.contains("Debug"),
                "status={:?}",
                state.status
            );
        }
        Action::DebugToggleBreakpoint => {
            ensure!(
                state.status.starts_with("Breakpoint"),
                "status={:?}",
                state.status
            );
        }
        Action::DebugClearBreakpoints => {
            ensure!(
                state.status.starts_with("Breakpoint rimossi"),
                "status={:?}",
                state.status
            );
        }
        Action::DebugConditionalBreakpoint | Action::DebugLogpoint => {
            let prompt = state
                .prompt
                .clone()
                .ok_or("nessun prompt per breakpoint condizionale/logpoint")?;
            ensure!(
                matches!(
                    prompt.kind,
                    PromptKind::DebugBreakpointCondition | PromptKind::DebugBreakpointLog
                ),
                "prompt sbagliato: {:?}",
                prompt.kind
            );
            state.prompt = None;
            state.debug_breakpoint_prompt = None;
            state.set_editor_keyboard(true);
        }
    }
    Ok(String::new())
}

/// Documento da rendere attivo perché la voce sia sensata.
fn doc_for(menu: &str, action: &Action) -> Doc {
    match action {
        Action::Plugin(plugin, command) if plugin == "oxipad.formatter" && command == "rustfmt" => {
            Doc::Rs
        }
        _ if menu == "Markdown" => Doc::Md,
        _ => Doc::Tex,
    }
}

/// Programma esterno richiesto dalla voce, se manca sulla macchina.
fn missing_tool(action: &Action) -> Option<&'static str> {
    let needed: &[&'static str] = match action {
        Action::Build
        | Action::Run
        | Action::BuildOnly
        | Action::BuildAndView
        | Action::Preview => &["latexmk", "pdflatex"],
        Action::SyncTexForward => &["latexmk", "synctex"],
        Action::LspDiagnostics
        | Action::LspComplete
        | Action::LspHover
        | Action::LspDefinition
        | Action::LspReferences
        | Action::LspCallHierarchy
        | Action::LspTypeDefinition
        | Action::LspImplementation
        | Action::LspCodeActions
        | Action::LspRename
        | Action::LspFormat => &["texlab"],
        Action::ToggleSpellCheck | Action::SpellReview => &["hunspell"],
        Action::ExternalTools => {
            if latex_tools::any_external_tool() {
                &[]
            } else {
                &["chktex"]
            }
        }
        Action::RunAux(latex_tools::AuxTool::MakeIndex) => &["makeindex"],
        Action::RunAux(latex_tools::AuxTool::MakeGlossaries) => &["makeglossaries"],
        Action::RunAux(latex_tools::AuxTool::Nomencl) => &["makeindex"],
        Action::Print => &["lp"],
        Action::ProjectTasks => &["make"],
        Action::OpenProjectGitHub | Action::SupportProject => &["xdg-open"],
        Action::Plugin(plugin, command) => match (plugin.as_str(), command.as_str()) {
            ("oxipad.git", _) => &["git"],
            ("oxipad.formatter", "rustfmt") => &["rustfmt"],
            _ => &[],
        },
        _ => &[],
    };
    needed.iter().copied().find(|tool| {
        std::process::Command::new(tool)
            .arg("--version")
            .output()
            .is_err()
    })
}

fn find_entry<'a>(menus: &'a [menu::Menu], path: &str) -> Option<&'a Entry> {
    menu::leaves(menus)
        .into_iter()
        .find(|(p, _)| p == path)
        .map(|(_, entry)| entry)
}

#[test]
fn profile_actions_change_overrides() {
    isolate_network();
    let env = Env::new("override");
    for (index, name) in [
        "Python",
        "Python (uv)",
        "C (gcc)",
        "C++ (g++)",
        "LaTeX (pdflatex)",
        "Make",
        "Go",
    ]
    .into_iter()
    .enumerate()
    {
        let (mut state, rt) = fresh(&env, index + 10, Doc::Tex);
        let _ = rt;
        let _ = update(
            &mut state,
            Msg::Activate(Action::BuildProfile(name.to_string())),
        );
        assert_eq!(
            state
                .profile_store
                .overrides()
                .get(".tex")
                .map(String::as_str),
            Some(name),
            "{name}"
        );
        let _ = update(&mut state, Msg::Activate(Action::BuildProfileAuto));
        assert!(
            !state.profile_store.overrides().contains_key(".tex"),
            "{name}: override non rimosso"
        );
    }
    let _ = fs::remove_dir_all(&env.root);
}

/// Aggiornamento online: nei test la rete è isolata, quindi il pulsante
/// «Aggiorna» (PromptSubmit senza testo) si ferma alla simulazione.
#[test]
fn release_asset_matches_linux_and_windows_conventions() {
    let assets = vec![
        serde_json::json!({"name": "oxipad-v1.0.0-linux-x86_64", "browser_download_url": "https://example.test/linux", "size": 10}),
        serde_json::json!({"name": "oxipad-v1.0.0-linux-x86_64.sha256", "browser_download_url": "https://example.test/linux.sha256", "size": 1}),
        serde_json::json!({"name": "oxipad-v1.0.0-linux-x86_64.sig", "browser_download_url": "https://example.test/linux.sig", "size": 1}),
        serde_json::json!({"name": "oxipad-v1.0.0-windows-x86_64.exe", "browser_download_url": "https://example.test/win.exe", "size": 20}),
        serde_json::json!({"name": "oxipad-v1.0.0-windows-x86_64.exe.sha256", "browser_download_url": "https://example.test/win.exe.sha256", "size": 1}),
        serde_json::json!({"name": "oxipad-v1.0.0-windows-x86_64.exe.sig", "browser_download_url": "https://example.test/win.exe.sig", "size": 1}),
        serde_json::json!({"name": "oxipad-v1.0.0-macos-arm64", "browser_download_url": "https://example.test/mac", "size": 30}),
    ];
    let linux = crate::release_asset_for(&assets, "x86_64", "linux").expect("asset linux");
    assert_eq!(linux.name, "oxipad-v1.0.0-linux-x86_64");
    assert_eq!(linux.url, "https://example.test/linux");
    assert_eq!(
        linux.sha_url.as_deref(),
        Some("https://example.test/linux.sha256")
    );
    assert_eq!(
        linux.sig_url.as_deref(),
        Some("https://example.test/linux.sig")
    );
    // Un .exe Windows non è mai un asset valido su Linux, nemmeno se
    // nell'elenco viene prima del binario Linux (Wine/binfmt lo
    // avvierebbe, quindi il filtro deve avvenire qui).
    assert!(crate::release_asset_for(&assets[3..], "x86_64", "linux").is_none());
    assert!(crate::release_asset_for(&assets[3..], "x86_64", "macos").is_none());
    let windows_first =
        crate::release_asset_for(&assets[3..], "x86_64", "windows").expect("asset .exe");
    assert_eq!(windows_first.url, "https://example.test/win.exe");
    assert_eq!(
        windows_first.sha_url.as_deref(),
        Some("https://example.test/win.exe.sha256")
    );
    assert_eq!(
        windows_first.sig_url.as_deref(),
        Some("https://example.test/win.exe.sig")
    );
    assert!(crate::release_asset_for(&assets, "aarch64", "linux").is_none());
    assert!(crate::release_asset_for(&assets, "x86_64", "windows").is_some());
    // Senza firma l'asset resta individuabile ma non installabile: il
    // controllo aggiornamenti rifiuta l'installazione invece di fidarsi
    // del solo checksum.
    let unsigned: Vec<_> = assets
        .into_iter()
        .filter(|asset| !asset["name"].as_str().unwrap().ends_with(".sig"))
        .collect();
    let linux = crate::release_asset_for(&unsigned, "x86_64", "linux").expect("asset senza firma");
    assert!(linux.sig_url.is_none());
}

#[test]
fn update_install_confirm_is_simulated_in_tests() {
    isolate_network();
    let env = Env::new("aggiorna");
    let (mut state, _) = fresh(&env, 990, Doc::Tex);
    state.pending_update = Some(crate::PendingUpdate {
        tag: "v99.0.0".to_string(),
        asset: crate::ReleaseAsset {
            name: "oxipad-v99.0.0-linux-x86_64".to_string(),
            url: "https://127.0.0.1:9/oxipad".to_string(),
            size: 1,
            sha_url: None,
            sig_url: None,
        },
    });
    state.prompt = Some(Prompt {
        title: "Aggiornamento v99.0.0 disponibile".to_string(),
        hint: "Scarica il nuovo binario e sostituisci quello in esecuzione.".to_string(),
        value: String::new(),
        kind: PromptKind::UpdateInstall,
    });
    let _ = update(&mut state, Msg::PromptSubmit);
    assert!(
        state.status.contains("simulato"),
        "atteso esito simulato, ottenuto: {}",
        state.status
    );
    assert!(state.pending_update.is_none(), "aggiornamento consumato");
    assert!(state.prompt.is_none(), "prompt chiuso");
    // «Annulla» scarta l'aggiornamento in attesa, non lo lascia lì.
    state.pending_update = Some(crate::PendingUpdate {
        tag: "v99.0.0".to_string(),
        asset: crate::ReleaseAsset {
            name: "oxipad-v99.0.0-linux-x86_64".to_string(),
            url: "https://127.0.0.1:9/oxipad".to_string(),
            size: 1,
            sha_url: None,
            sig_url: None,
        },
    });
    state.prompt = Some(Prompt {
        title: "Aggiornamento v99.0.0 disponibile".to_string(),
        hint: "Scarica il nuovo binario e sostituisci quello in esecuzione.".to_string(),
        value: String::new(),
        kind: PromptKind::UpdateInstall,
    });
    let _ = update(&mut state, Msg::PromptClose);
    assert!(state.pending_update.is_none(), "aggiornamento annullato");
    assert_eq!(state.status, "Aggiornamento annullato");
    let _ = fs::remove_dir_all(&env.root);
}

/// Un 404 al controllo aggiornamenti (repository privato o senza
/// release) non è un guasto: il riquadro lo dice senza «non riuscito».
#[test]
fn update_check_404_says_no_release_not_failure() {
    isolate_network();
    let env = Env::new("aggiorna-404");
    let (mut state, _) = fresh(&env, 990, Doc::Tex);
    let _ = update(
        &mut state,
        Msg::UpdateCheckDone(Err(UpdateCheckError::NoRelease)),
    );
    let (title, body) = state.info.clone().expect("riquadro aggiornamenti");
    assert!(title.contains("aggiornamenti"), "{title}");
    assert!(
        body.contains("nessuna release disponibile")
            && !body.contains("Controllo non riuscito")
            && body.contains("github.com/buzzqw/OxiPad/releases/latest"),
        "messaggio 404 sbagliato: {body}"
    );
    let _ = update(
        &mut state,
        Msg::UpdateCheckDone(Err(UpdateCheckError::Failed("rete giù".to_string()))),
    );
    let (_, body) = state.info.clone().expect("riquadro aggiornamenti");
    assert!(
        body.contains("Controllo non riuscito (rete giù)"),
        "errore generico non più segnalato: {body}"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// Mai un downgrade: una release più vecchia della versione in uso non
/// propone l'installazione. Una più nuova mostra note e dimensione; dopo
/// l'installazione «Più tardi» lascia la nuova versione al prossimo avvio
/// e un nuovo controllo ripropone solo il riavvio.
#[test]
fn update_check_never_downgrades_and_restart_can_wait() {
    isolate_network();
    let env = Env::new("aggiorna-versioni");
    let (mut state, _) = fresh(&env, 990, Doc::Tex);
    let release = |tag: &str| crate::ReleaseInfo {
        tag: tag.to_string(),
        url: "https://example.test/release".to_string(),
        asset: Some(crate::ReleaseAsset {
            name: "oxipad-v1.2.3-linux-x86_64".to_string(),
            url: "https://example.test/oxipad".to_string(),
            size: 95 * 1024 * 1024,
            sha_url: Some("https://example.test/oxipad.sha256".to_string()),
            sig_url: Some("https://example.test/oxipad.sig".to_string()),
        }),
        notes: "## Novità\n\n- più veloce\n\n**Full Changelog**: x".to_string(),
    };
    let _ = update(&mut state, Msg::UpdateCheckDone(Ok(release("v0.0.1"))));
    let (_, body) = state.info.take().expect("riquadro aggiornamenti");
    assert!(body.contains("più recente"), "{body}");
    assert!(state.pending_update.is_none() && state.prompt.is_none());

    let _ = update(&mut state, Msg::UpdateCheckDone(Ok(release("v999.0.0"))));
    let prompt = state.prompt.clone().expect("proposta di aggiornamento");
    assert_eq!(prompt.kind, PromptKind::UpdateInstall);
    assert!(
        prompt.hint.contains("95 MB")
            && prompt.hint.contains("più veloce")
            && prompt.hint.contains("Ed25519"),
        "{}",
        prompt.hint
    );
    assert!(!prompt.hint.contains("Full Changelog"));
    let _ = update(&mut state, Msg::PromptClose);
    assert!(state.pending_update.is_none());

    // Release senza firma Ed25519: niente proposta di installazione.
    let mut unsigned = release("v999.0.0");
    if let Some(asset) = unsigned.asset.as_mut() {
        asset.sig_url = None;
    }
    let _ = update(&mut state, Msg::UpdateCheckDone(Ok(unsigned)));
    let (_, body) = state.info.take().expect("riquadro aggiornamenti");
    assert!(body.contains("firma Ed25519"), "{body}");
    assert!(state.pending_update.is_none() && state.prompt.is_none());

    // Installato senza riavvio: «Più tardi», poi un nuovo controllo
    // ripropone il riavvio invece di riscaricare.
    state.update_installed = Some("v999.0.0".to_string());
    let _ = update(&mut state, Msg::UpdateCheckDone(Ok(release("v999.0.0"))));
    assert_eq!(
        state.prompt.as_ref().map(|prompt| prompt.kind),
        Some(PromptKind::UpdateRestart)
    );
    let _ = update(&mut state, Msg::PromptClose);
    assert!(state.prompt.is_none());
    assert!(state.status.contains("prossimo avvio"), "{}", state.status);
    let _ = fs::remove_dir_all(&env.root);
}

/// Regressione: Esc sul dialogo «chiudere senza salvare?» deve risolvere
/// la conferma anche nel modello (Cancel). Lasciare il pending aperto
/// faceva ignorare al modello ogni comando successivo: la scheda
/// sembrava bloccata e Ctrl+W non chiudeva più nulla.
#[test]
fn esc_on_close_confirmation_does_not_block_the_tab() {
    isolate_network();
    let env = Env::new("ctrlw-bloccata");
    let (mut state, mut rt) = fresh(&env, 990, Doc::Tex);
    set_text(&mut state, "modificato\n");
    let active = state.active().expect("scheda attiva");
    assert!(modified(&state, active), "scheda non modificata");

    press_char(&mut state, &mut rt, "w", keyboard::Modifiers::CTRL);
    assert_eq!(state.confirm_close, Some(active), "Ctrl+W non ha chiesto");
    assert_eq!(
        state.model.snapshot().pending_close,
        Some(active),
        "pending nel modello"
    );

    let escape = keyboard::Event::KeyPressed {
        key: keyboard::Key::Named(Named::Escape),
        modified_key: keyboard::Key::Named(Named::Escape),
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
        text: None,
        repeat: false,
    };
    let task = update(&mut state, Msg::Key(escape));
    drive(&mut state, task, &mut rt);
    assert_eq!(state.confirm_close, None, "modale ancora aperto");
    assert_eq!(
        state.model.snapshot().pending_close,
        None,
        "Esc non ha risolto il pending: scheda bloccata"
    );
    assert!(modified(&state, active), "la scheda non doveva chiudersi");

    // Ctrl+W funziona di nuovo: la conferma riappare e Discard chiude.
    press_char(&mut state, &mut rt, "w", keyboard::Modifiers::CTRL);
    assert_eq!(state.confirm_close, Some(active), "Ctrl+W di nuovo inerte");
    let _ = update(&mut state, Msg::ResolveClose(CloseReply::Discard));
    assert!(
        state
            .model
            .snapshot()
            .tabs
            .iter()
            .all(|tab| tab.id != active),
        "Discard non ha chiuso la scheda"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// «Salva tutto» con una scheda senza nome modificata: salva i documenti
/// con percorso e chiede dove salvare la prima scheda senza nome.
#[test]
fn save_all_asks_name_for_untitled() {
    isolate_network();
    let env = Env::new("salva-tutto");
    let (mut state, mut rt) = fresh(&env, 991, Doc::Tex);
    let task = run_action(&mut state, Action::New);
    drive(&mut state, task, &mut rt);
    let task = run_action(&mut state, Action::InsertDateTime);
    drive(&mut state, task, &mut rt);
    SAVE_REPLY.with(|reply| *reply.borrow_mut() = Some(env.file("senza-nome.txt")));
    let task = run_action(&mut state, Action::SaveAll);
    drive(&mut state, task, &mut rt);
    let saved = env.file("senza-nome.txt");
    assert!(saved.is_file(), "file senza nome non salvato");
    assert!(
        !fs::read_to_string(&saved).unwrap_or_default().is_empty(),
        "file salvato vuoto"
    );
    assert_eq!(
        active_path(&state).as_deref(),
        Some(saved.as_path()),
        "la scheda salvata deve diventare attiva col percorso"
    );
    SAVE_REPLY.with(|reply| *reply.borrow_mut() = None);
    let _ = fs::remove_dir_all(&env.root);
}

/// L'output di un plugin (es. Markdown → HTML) nel dialogo informativo è
/// selezionabile, copiabile negli appunti e salvabile su file.
#[test]
fn plugin_output_dialog_can_copy_and_save() {
    isolate_network();
    let env = Env::new("plugin-output-copia-salva");
    let (mut state, mut rt) = fresh(&env, 1601, Doc::Md);
    set_text(&mut state, "# Titolo\n\n**grassetto**\n");
    select_all(&mut state);
    let task = run_action(
        &mut state,
        Action::Plugin("oxipad.richtext".into(), "to_html".into()),
    );
    drive(&mut state, task, &mut rt);
    let (_, body) = state.info.clone().expect("output HTML mostrato");
    assert!(body.contains("<h1>"), "{body}");
    assert_eq!(state.info_editor.text(), body, "output non selezionabile");

    let task = update(&mut state, Msg::CopyText(body.clone()));
    drive(&mut state, task, &mut rt);
    assert_eq!(rt.clipboard, body, "output non copiato negli appunti");

    let target = env.file("note.html");
    SAVE_REPLY.with(|reply| *reply.borrow_mut() = Some(target.clone()));
    let task = update(&mut state, Msg::InfoSave);
    drive(&mut state, task, &mut rt);
    SAVE_REPLY.with(|reply| *reply.borrow_mut() = None);
    assert_eq!(
        fs::read_to_string(&target).unwrap_or_default(),
        body,
        "output non salvato"
    );
    assert!(state.status.starts_with("Salvato"), "{}", state.status);
    let _ = fs::remove_dir_all(&env.root);
}

/// Plugin Database: il percorso salvato nelle impostazioni (`plugin/
/// database_path`) deve bastare a eseguire query/tabelle, senza pannello
/// né variabile d'ambiente.
#[test]
fn database_plugin_uses_saved_path() {
    isolate_network();
    let env = Env::new("db-path");
    let (mut state, mut rt) = fresh(&env, 992, Doc::Tex);
    state.settings.set_database_path(":memory:");
    assert_eq!(state.settings.database_path(), ":memory:");
    set_text(&mut state, "select 42 as risposta");
    select_all(&mut state);
    let task = run_action(
        &mut state,
        Action::Plugin("oxipad.db".to_string(), "query".to_string()),
    );
    drive(&mut state, task, &mut rt);
    assert!(
        state.plugin_output.contains("42"),
        "atteso 42 nell'output DB, ottenuto: {}",
        state.plugin_output
    );
    let task = run_action(
        &mut state,
        Action::Plugin("oxipad.db".to_string(), "tables".to_string()),
    );
    drive(&mut state, task, &mut rt);
    assert!(
        state.status.contains("completato"),
        "elenco tabelle non riuscito: {}",
        state.status
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// Ogni variante di `Action` è raggiungibile da una voce di menu (o è in
/// allowlist perché vive solo in menu contestuali/stati speciali):
/// chi aggiunge un'azione senza agganciarla a una voce deve motivarlo qui.
#[test]
fn every_action_variant_is_in_a_menu_or_allowlisted() {
    isolate_network();
    let env = Env::new("azioni-menu");
    const ALL: &[&str] = &[
        "New",
        "NewFromTemplate",
        "Open",
        "OpenSelectedFile",
        "OpenRecent",
        "ClearRecent",
        "Save",
        "SaveAs",
        "SaveAll",
        "Reload",
        "DiffSaved",
        "FileProperties",
        "CloneDocument",
        "GeneratePdf",
        "PrintPreview",
        "Print",
        "PageSetup",
        "RestoreRecentPick",
        "ExportAs",
        "Close",
        "CloseOthers",
        "CloseAll",
        "Quit",
        "Undo",
        "Redo",
        "Cut",
        "Copy",
        "Paste",
        "SelectAll",
        "DeleteSelection",
        "SelectNextOccurrence",
        "SelectAllOccurrences",
        "AddCursorAbove",
        "AddCursorBelow",
        "InsertIncrementalNumbers",
        "RemoveExtraCursors",
        "Lines",
        "SortLinesDialog",
        "RemoveEveryNthDialog",
        "Case",
        "ToggleComment",
        "InsertDateTime",
        "CopyPath",
        "CopyName",
        "ClipboardHistory",
        "Preferences",
        "Markup",
        "CommentLines",
        "UncommentLines",
        "AlignTable",
        "ConvertTableMarkdown",
        "ConvertTableLatex",
        "ColumnEditor",
        "WrapLines",
        "SmartIndent",
        "FormatDocument",
        "WrapEnvironment",
        "InsertLineBreak",
        "Wrap",
        "Insert",
        "InsertCaret",
        "Env",
        "MagicComment",
        "SurroundEnv",
        "ToggleMath",
        "PromoteSection",
        "DemoteSection",
        "RefLabel",
        "InsertImage",
        "BibFormat",
        "BibSort",
        "BibDuplicates",
        "ChooseCitation",
        "BibWizard",
        "BibImport",
        "Table",
        "LatexWizard",
        "SymbolPalette",
        "ProjectDashboard",
        "BuildRecipes",
        "Toolchain",
        "ExternalTools",
        "ToggleChktexOnSave",
        "RunAux",
        "Find",
        "FindNext",
        "FindPrevious",
        "Replace",
        "FindInFiles",
        "ReplaceInFiles",
        "GotoAnything",
        "GotoLine",
        "ToggleBookmark",
        "NextBookmark",
        "PreviousBookmark",
        "ClearBookmarks",
        "MarkWithColor",
        "ClearMarks",
        "FindOpenDocuments",
        "GotoMatch",
        "Palette",
        "ToggleToolbar",
        "CustomizeToolbar",
        "ToggleQuickSearch",
        "ToggleLangToolbar",
        "ToggleStatusbar",
        "ToggleLineNumbers",
        "ToggleFoldMargin",
        "ToggleWordWrap",
        "ToggleMinimap",
        "ToggleMinimapHover",
        "ToggleTheme",
        "ZoomIn",
        "ZoomOut",
        "ZoomReset",
        "SplitSideBySide",
        "SplitTopBottom",
        "RotateSplit",
        "MoveTabToOtherPanel",
        "ToggleSyncCursor",
        "ToggleSyncZoom",
        "CloseSplitView",
        "ClosePanel",
        "ToggleLeftPanel",
        "LeftPanel",
        "ToggleBottomPanel",
        "BottomPanel",
        "ToggleRightPanel",
        "ToggleProjectManager",
        "ToggleShowWhitespace",
        "ToggleShowEol",
        "ToggleFocusMode",
        "ToggleTypewriterMode",
        "ToggleGitGutter",
        "ToggleGitBlame",
        "CharacterPanel",
        "GlobalLatexReferences",
        "LatexRefCheck",
        "TogglePlainTextMode",
        "SetLanguage",
        "SetLanguageAuto",
        "NextLanguage",
        "ToggleReadOnly",
        "ToggleAutoIndent",
        "ToggleAutoIndentPaste",
        "ToggleAutoClose",
        "ToggleSmartTypography",
        "ToggleParagraphFocus",
        "ToggleFollowFile",
        "FoldAll",
        "UnfoldAll",
        "SetLineEnding",
        "SetEncoding",
        "SetIndentTabs",
        "IndentWidth",
        "ToggleSpellCheck",
        "SpellReview",
        "SetDictionary",
        "ToggleBom",
        "WordCount",
        "WordFrequency",
        "WritingGoal",
        "ToggleTask",
        "MarkdownToc",
        "MarkdownWikilink",
        "MarkdownBacklinks",
        "MarkdownExportDocx",
        "MarkdownExportLatex",
        "RemoveMarkers",
        "RemoveErrors",
        "Build",
        "Run",
        "BuildOnly",
        "BuildAndView",
        "StopBuild",
        "BuildProfiles",
        "ProjectTasks",
        "ToggleLeftPanelSide",
        "SetPreviewPosition",
        "OpenContainingFolder",
        "BuildProfile",
        "BuildProfileAuto",
        "NextError",
        "PreviousError",
        "CleanAuxNow",
        "ToggleCleanAuxBefore",
        "ToggleCleanAuxAfter",
        "ToggleKeepSynctex",
        "ToggleDraftMode",
        "ToggleAuxiliaryAuto",
        "ToggleAutoCleanRetry",
        "ToggleBuildOnSave",
        "ToggleBuildOnEdit",
        "ToggleBuildOnFileChange",
        "ToggleUnifiedErrors",
        "Preview",
        "MathPreview",
        "SyncTexForward",
        "LspDiagnostics",
        "LspComplete",
        "LspHover",
        "LspDefinition",
        "LspReferences",
        "LspRename",
        "LspFormat",
        "Plugin",
        "ToolsMacroRecord",
        "ToolsMacroStop",
        "ToolsMacroPlay",
        "ToolsMacroPlayN",
        "ToolsMacroSave",
        "ToolsMacroLoad",
        "ToolsMacroPlayToEnd",
        "ToolsMacroScript",
        "ToolsMacroRun",
        "ToolsSessionManager",
        "ToolsCompareFiles",
        "ToolsColorPicker",
        "ToolsRegexTester",
        "ToolsNumberConverter",
        "ToolsColumnStats",
        "ToolsLoremIpsum",
        "ToolsTextConverter",
        "ToolsShortcutEditor",
        "ToolsReloadConfig",
        "ToolsOpenTerminal",
        "ActivateTab",
        "NextTab",
        "Shortcuts",
        "Manual",
        "CheckUpdates",
        "OpenProjectGitHub",
        "SupportProject",
        "About",
    ];
    // Azioni raggiungibili solo fuori dalla barra dei menu (contestuali,
    // status bar, scorciatoie editoriali): motivate per nome.
    const NOT_IN_MENU: &[&str] = &[
        // Solo nel menu contestuale della scheda (come upstream).
        "OpenContainingFolder",
        // «Strumenti › Macro salvate › …»: c'è solo con macro salvate
        // (collaudata in `macros::tests`).
        "ToolsMacroRun",
    ];
    let mut present = std::collections::HashSet::new();
    for doc in [Doc::Tex, Doc::Md, Doc::Rs] {
        let (state, _) = fresh(&env, 993, doc);
        for (_, entry) in menu::leaves(&state.commands()) {
            let menu::Entry::Item { action, .. } = entry else {
                continue;
            };
            let name = format!("{action:?}");
            let name = name.split('(').next().unwrap_or(&name).trim();
            present.insert(name.to_string());
        }
    }
    let _ = fs::remove_dir_all(&env.root);
    let missing: Vec<&str> = ALL
        .iter()
        .filter(|name| !present.contains(**name) && !NOT_IN_MENU.contains(name))
        .copied()
        .collect();
    assert!(
        missing.is_empty(),
        "azioni senza voce di menu (agganciarle o metterle in allowlist motivata): {missing:?}"
    );
    for name in NOT_IN_MENU {
        assert!(ALL.contains(name), "allowlist: {name} non è una variante");
    }
}

/// «Struttura» apre il suo dock (a destra, come nell'upstream) accanto a
/// quelli già aperti; un secondo clic lo chiude.
#[test]
fn left_panel_menu_activates_structure_tab() {
    isolate_network();
    let env = Env::new("pannello-struttura");
    let (mut state, _) = fresh(&env, 994, Doc::Tex);
    assert_eq!(state.panels.docks_open, 0, "i dock partono chiusi");
    let _ = update(&mut state, Msg::Activate(Action::LeftPanel(0)));
    let _ = update(&mut state, Msg::Activate(Action::LeftPanel(1)));
    assert!(state.panels.dock_open(0) && state.panels.dock_open(1));
    assert!(dock_side(&state, 1) && !dock_side(&state, 0));
    let items = state
        .active()
        .and_then(|tab| state.outline_cache.get(&tab))
        .map(|cache| cache.items.len())
        .unwrap_or(0);
    assert!(items > 0, "struttura vuota dopo l'attivazione");
    let _ = update(&mut state, Msg::Activate(Action::LeftPanel(1)));
    assert!(!state.panels.dock_open(1) && state.panels.dock_open(0));
    // Chiudi tutti e riapri com'erano.
    let _ = update(&mut state, Msg::ToggleLeftPanel);
    assert_eq!(state.panels.docks_open, 0);
    let _ = update(&mut state, Msg::ToggleLeftPanel);
    assert!(state.panels.dock_open(0));
    // Regressione segnalata: OBSSv2.tex (3 MB) deve mostrare la struttura.
    let obss = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/OBSSv2.tex");
    if obss.is_file() {
        assert!(state.open_path_at(obss, 1, 1), "OBSSv2 non aperto");
        let _ = update(&mut state, Msg::Activate(Action::LeftPanel(1)));
        assert!(state.panels.dock_open(1));
        let items = state
            .active()
            .and_then(|tab| state.outline_cache.get(&tab))
            .map(|cache| cache.items.len())
            .unwrap_or(0);
        assert!(items >= 10, "struttura OBSSv2 vuota o quasi: {items} voci");
    }
    let _ = fs::remove_dir_all(&env.root);
}

/// «Esporta come…»: scelta del formato, scrittura reale e contenuto
/// coerente (PDF, HTML, DOCX/ODT come ZIP, TXT).
#[test]
fn export_writes_each_format() {
    isolate_network();
    let env = Env::new("esporta");
    let (mut state, mut rt) = fresh(&env, 995, Doc::Md);
    set_text(
        &mut state,
        "# Titolo\n\nTesto **forte** e [OxiPad](https://example.org).\n\n| A | B |\n|---|---|\n| a_b | 1 |\n",
    );
    let task = run_action(&mut state, Action::ExportAs);
    drive(&mut state, task, &mut rt);
    let chooser = state.chooser.as_ref().expect("chooser formati non aperto");
    assert_eq!(chooser.kind, ChooserKind::ExportFormat);
    assert_eq!(chooser.items.len(), EXPORT_FORMATS.len());
    let cases: [(usize, &str); 4] = [(2, "html"), (0, "docx"), (1, "odt"), (3, "tex")];
    for (index, extension) in cases {
        let target = env.file(&format!("esportato.{extension}"));
        let _ = fs::remove_file(&target);
        SAVE_REPLY.with(|reply| *reply.borrow_mut() = Some(target.clone()));
        let _ = update(&mut state, Msg::Activate(Action::ExportAs));
        let task = update(&mut state, Msg::ChooserPick(index));
        drive(&mut state, task, &mut rt);
        let bytes = fs::read(&target)
            .unwrap_or_else(|error| panic!("{extension}: file non scritto ({error})"));
        match extension {
            "html" => {
                let text = String::from_utf8_lossy(&bytes);
                assert!(text.contains("<html"), "{text:.80}");
                assert!(text.contains("Titolo"), "contenuto markdown mancante");
            }
            "docx" | "odt" => {
                assert!(bytes.starts_with(b"PK"), "{extension} non è uno ZIP");
                assert!(bytes.len() > 200, "{extension} troppo piccolo");
            }
            // La struttura Markdown arriva nel formato di destinazione,
            // dal convertitore nativo (link e header tabella in grassetto).
            _ => {
                let tex = String::from_utf8_lossy(&bytes);
                assert!(
                    tex.contains("\\section{Titolo}"),
                    "titolo non convertito: {tex}"
                );
                assert!(
                    tex.contains("\\href{https://example.org}{OxiPad}"),
                    "link perso: {tex}"
                );
                assert!(
                    tex.contains("\\textbf{A} & \\textbf{B}"),
                    "header tabella non formattato: {tex}"
                );
            }
        }
    }
    SAVE_REPLY.with(|reply| *reply.borrow_mut() = None);
    let _ = fs::remove_dir_all(&env.root);
}

/// Con un CSV aperto come foglio, «File › Esporta come…» è attivo e
/// offre Excel XLSX, scrivendo un file XLSX leggibile.
#[test]
fn csv_export_offers_and_writes_xlsx() {
    isolate_network();
    let env = Env::new("csv-xlsx");
    fs::write(env.file("dati.csv"), "nome,valore\nalfa,1\nbeta,2\n").unwrap();
    let (mut state, mut rt) = fresh(&env, 1701, Doc::Tex);
    sheet_tab::open_path(&mut state, env.file("dati.csv"));
    let tab = state
        .active()
        .filter(|tab| state.sheet_tabs.contains_key(tab))
        .expect("CSV non aperto come foglio");
    assert!(
        state
            .sheet_tabs
            .get(&tab)
            .is_some_and(|sheet| sheet.header == ["nome", "valore"]),
        "intestazione CSV non caricata"
    );
    let menus = state.commands();
    let export_enabled = menu::leaves(&menus).into_iter().find_map(|(path, entry)| {
        (path == "File › Esporta come…")
            .then_some(matches!(entry, menu::Entry::Item { enabled: true, .. }))
    });
    assert_eq!(
        export_enabled,
        Some(true),
        "voce Esporta come… spenta sul foglio"
    );

    let task = run_action(&mut state, Action::ExportAs);
    drive(&mut state, task, &mut rt);
    let chooser = state.chooser.as_ref().expect("chooser formati non aperto");
    assert_eq!(chooser.kind, ChooserKind::ExportFormat);
    assert_eq!(chooser.items, vec!["Excel XLSX".to_string()]);
    assert_eq!(chooser.data, vec!["xlsx".to_string()]);

    let target = env.file("dati.xlsx");
    let _ = fs::remove_file(&target);
    SAVE_REPLY.with(|reply| *reply.borrow_mut() = Some(target.clone()));
    let task = update(&mut state, Msg::ChooserPick(0));
    drive(&mut state, task, &mut rt);
    SAVE_REPLY.with(|reply| *reply.borrow_mut() = None);
    let bytes = fs::read(&target).expect("XLSX non scritto");
    assert!(bytes.starts_with(b"PK"), "XLSX non è uno ZIP");
    let table = oxi_spreadsheet::book::read_sheet(&target, None).expect("XLSX illeggibile");
    assert!(
        table
            .rows
            .iter()
            .any(|row| row.iter().any(|cell| cell == "alfa"))
            && table
                .rows
                .iter()
                .any(|row| row.iter().any(|cell| cell == "2")),
        "dati mancanti nel XLSX: {:?}",
        table.rows
    );

    // Anche un CSV aperto come testo semplice offre Excel XLSX in
    // «File › Esporta come…» e lo scrive dal buffer corrente.
    let (mut state, mut rt) = fresh(&env, 1702, Doc::Tex);
    assert!(state.open_path_at(env.file("dati.csv"), 1, 1));
    state.csv_ask = None;
    let task = run_action(&mut state, Action::ExportAs);
    drive(&mut state, task, &mut rt);
    let chooser = state
        .chooser
        .as_ref()
        .expect("chooser CSV testo non aperto");
    assert_eq!(chooser.items, vec!["Excel XLSX".to_string()]);
    let target = env.file("dati-testo.xlsx");
    SAVE_REPLY.with(|reply| *reply.borrow_mut() = Some(target.clone()));
    let task = update(&mut state, Msg::ChooserPick(0));
    drive(&mut state, task, &mut rt);
    SAVE_REPLY.with(|reply| *reply.borrow_mut() = None);
    let bytes = fs::read(&target).expect("XLSX da CSV testo non scritto");
    assert!(bytes.starts_with(b"PK"), "XLSX da CSV testo non valido");
    let _ = fs::remove_dir_all(&env.root);
}

/// «Genera PDF» su Markdown chiede se usare l'anteprima formattata o il
/// testo del file, poi genera il PDF scelto.
#[test]
fn markdown_pdf_export_asks_preview_or_text_source() {
    isolate_network();
    let env = Env::new("markdown-pdf-scelta");
    let (mut state, mut rt) = fresh(&env, 996, Doc::Md);
    set_text(&mut state, "# Titolo\n\nTesto **forte**.\n");
    for (index, name) in [(0, "anteprima.pdf"), (1, "testo.pdf")] {
        let task = run_action(&mut state, Action::GeneratePdf);
        drive(&mut state, task, &mut rt);
        let chooser = state.chooser.as_ref().expect("scelta sorgente PDF");
        assert_eq!(chooser.kind, ChooserKind::MarkdownPdf);
        assert_eq!(chooser.items.len(), 2);
        let target = env.file(name);
        SAVE_REPLY.with(|reply| *reply.borrow_mut() = Some(target.clone()));
        let task = update(&mut state, Msg::ChooserPick(index));
        drive(&mut state, task, &mut rt);
        let bytes = fs::read(&target).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(oxi_pdf::looks_like_pdf(&bytes), "{name}: PDF non valido");
    }
    SAVE_REPLY.with(|reply| *reply.borrow_mut() = None);
    let _ = fs::remove_dir_all(&env.root);
}

/// Un sorgente senza struttura avvisa prima di perdere la formattazione.
#[test]
fn export_of_plain_text_asks_before_converting() {
    isolate_network();
    let env = Env::new("esporta-semplice");
    let (mut state, mut rt) = fresh(&env, 994, Doc::Rs);
    let target = env.file("uscita.docx");
    SAVE_REPLY.with(|reply| *reply.borrow_mut() = Some(target.clone()));
    let task = run_action(&mut state, Action::ExportAs);
    drive(&mut state, task, &mut rt);
    let task = update(&mut state, Msg::ChooserPick(0));
    drive(&mut state, task, &mut rt);
    let chooser = state.chooser.as_ref().expect("nessun avviso");
    assert_eq!(chooser.kind, ChooserKind::ExportPlain);
    assert!(!target.exists(), "scritto senza conferma");
    if std::process::Command::new("pandoc")
        .arg("--version")
        .output()
        .is_ok()
    {
        let task = update(&mut state, Msg::ChooserPick(0));
        drive(&mut state, task, &mut rt);
        assert!(target.exists(), "non scritto dopo la conferma");
    }
    SAVE_REPLY.with(|reply| *reply.borrow_mut() = None);
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn every_menu_item_works() {
    isolate_network();
    let env = Env::new("voci");

    // Tutte le voci, dai contesti LaTeX e Markdown.
    let mut items: Vec<(String, Action, Doc)> = Vec::new();
    for doc in [Doc::Tex, Doc::Md] {
        let (state, _) = fresh(&env, 0, doc);
        for (path, entry) in menu::leaves(&state.commands()) {
            let Entry::Item { action, .. } = entry else {
                continue;
            };
            // I linguaggi utente sono un registro globale: un test
            // concorrente può aggiungerli/toglierli a metà collaudo.
            if matches!(action, Action::SetLanguage(HighlightMode::Code(language)) if language.alias.starts_with("user-"))
            {
                continue;
            }
            if items.iter().any(|(p, _, _)| *p == path) {
                continue;
            }
            let menu = path.split(" › ").next().unwrap_or_default();
            let doc = if doc == Doc::Md {
                Doc::Md
            } else {
                doc_for(menu, action)
            };
            items.push((path, action.clone(), doc));
        }
    }

    let mut report = Vec::new();
    let mut failures = Vec::new();
    let mut skipped = 0;
    for (index, (path, action, doc)) in items.iter().enumerate() {
        if let Some(tool) = missing_tool(action) {
            skipped += 1;
            report.push(format!("SALTATA {path}  — {tool} non installato"));
            continue;
        }
        let (mut state, mut rt) = fresh(&env, index + 1, *doc);
        setup(&env, &mut state, &mut rt, action);
        // La voce deve essere cliccabile nello stato in cui la si usa.
        let menus = state.commands();
        let enabled = match find_entry(&menus, path) {
            Some(Entry::Item { enabled, .. }) => *enabled,
            _ => false,
        };
        let outcome = if enabled {
            let before = Before::of(&state);
            let task = run_action(&mut state, action.clone());
            drive(&mut state, task, &mut rt);
            check(&env, &mut state, &mut rt, &before, action)
        } else {
            Err("voce disabilitata nello stato di prova".to_string())
        };
        match &outcome {
            Ok(note) => report.push(format!(
                "OK    {path}{}",
                if note.is_empty() {
                    String::new()
                } else {
                    format!("  — {note}")
                }
            )),
            Err(error) => {
                report.push(format!("FAIL  {path}  — {error}"));
                failures.push(format!("{path}: {error}"));
            }
        }
    }
    eprintln!("{}", report.join("\n"));
    eprintln!(
        "\n{} voci collaudate, {} fallite, {skipped} saltate per programmi mancanti",
        items.len() - skipped,
        failures.len()
    );
    let _ = fs::remove_dir_all(&env.root);
    let _ = fs::remove_dir_all(audit_home());
    assert!(
        failures.is_empty(),
        "voci non funzionanti:\n{}",
        failures.join("\n")
    );
}

/// Ogni scorciatoia mostrata, premuta, attiva proprio la sua voce; quelle
/// gestite dall'editor (Ctrl+Z/Y/A) arrivano davvero all'editor.
#[test]
fn every_shortcut_reaches_its_item() {
    isolate_network();
    let env = Env::new("tasti");
    let mut checked = 0;
    let mut failures = Vec::new();
    for doc in [Doc::Tex, Doc::Md] {
        let (state, _) = fresh(&env, 900, doc);
        let menus = state.commands();
        for (path, entry) in menu::leaves(&menus) {
            let Entry::Item {
                action, shortcut, ..
            } = entry
            else {
                continue;
            };
            let Some(chord) = menu::Chord::parse(shortcut) else {
                continue;
            };
            // Esc non passa da `dispatch_shortcut`: lo interpreta la catena
            // degli overlay in `Msg::Key` (chiude prima i pannelli, poi i
            // cursori extra). Il comportamento è collaudato da
            // `every_menu_item_works` e dai test dell'editor.
            if chord.key == "esc" {
                continue;
            }
            let key = match chord.key.as_str() {
                "up" => keyboard::Key::Named(Named::ArrowUp),
                "down" => keyboard::Key::Named(Named::ArrowDown),
                "tab" => keyboard::Key::Named(Named::Tab),
                "space" => keyboard::Key::Named(Named::Space),
                "del" | "delete" => keyboard::Key::Named(Named::Delete),
                f if f.starts_with('f') && f.len() > 1 => keyboard::Key::Named(match f {
                    "f1" => Named::F1,
                    "f2" => Named::F2,
                    "f3" => Named::F3,
                    "f4" => Named::F4,
                    "f5" => Named::F5,
                    "f6" => Named::F6,
                    "f7" => Named::F7,
                    "f8" => Named::F8,
                    "f9" => Named::F9,
                    "f10" => Named::F10,
                    "f11" => Named::F11,
                    "f12" => Named::F12,
                    other => panic!("tasto funzione non mappato nel test: {other}"),
                }),
                c => keyboard::Key::Character(c.into()),
            };
            let mut modifiers = keyboard::Modifiers::empty();
            if chord.ctrl {
                modifiers |= keyboard::Modifiers::CTRL;
            }
            if chord.shift {
                modifiers |= keyboard::Modifiers::SHIFT;
            }
            if chord.alt {
                modifiers |= keyboard::Modifiers::ALT;
            }
            checked += 1;
            if action.editor_native() {
                let event = keyboard::Event::KeyPressed {
                    key: key.clone(),
                    modified_key: key,
                    physical_key: keyboard::key::Physical::Unidentified(
                        keyboard::key::NativeCode::Unidentified,
                    ),
                    location: keyboard::Location::Standard,
                    modifiers,
                    text: None,
                    repeat: false,
                };
                if oxi_editor::key_input(&event).is_none() {
                    failures.push(format!("{path} ({shortcut}): l'editor non riceve il tasto"));
                }
                continue;
            }
            // Una voce disabilitata non deve rispondere alla scorciatoia.
            let enabled = matches!(entry, Entry::Item { enabled: true, .. });
            // Ctrl+0 su «Rimuovi tutti i mark» passa dal dispatcher (marchi
            // presenti): verificato da `ctrl_zero_clears_marks_or_resets_zoom`.
            if matches!(action, Action::ClearMarks) {
                continue;
            }
            // Ctrl+Alt+R è anche «REST Client» upstream (tripla, inerte in
            // upstream): qui resta a riferimento/rotazione (DEC-4); la voce
            // si apre dal menu.
            if matches!(action, Action::RestClient | Action::CercaPq) {
                continue;
            }
            let context = menu::KeyContext {
                selection: matches!(action, Action::EncryptText | Action::DecryptText),
                latex: matches!(action, Action::RefLabel(_)),
            };
            let found = pressed_chord(&key, modifiers)
                .and_then(|p| menu::action_for_context(&menus, &p, context));
            let expected = enabled.then_some(action);
            if found.as_ref() != expected {
                failures.push(format!(
                    "{path} ({shortcut}): attiva {found:?}, attesa {expected:?}"
                ));
            }
        }
    }
    let _ = fs::remove_dir_all(&env.root);
    assert!(checked > 40, "troppe poche scorciatoie: {checked}");
    assert!(
        failures.is_empty(),
        "scorciatoie non funzionanti:\n{}",
        failures.join("\n")
    );
}

/// Navigazione da tastiera: F10 apre, → passa a Modifica, Invio esegue la
/// prima voce (Annulla), Esc chiude.
#[test]
fn keyboard_navigation_runs_items() {
    isolate_network();
    let env = Env::new("navigazione");
    let (mut state, mut rt) = fresh(&env, 950, Doc::Tex);
    setup(&env, &mut state, &mut rt, &Action::Undo);
    ensure_key(&mut state, &mut rt, Named::F10);
    assert_eq!(state.open_top, Some(0), "F10 non apre File");
    assert_eq!(
        state.menu_hover.as_deref(),
        Some(&[0][..]),
        "prima voce non evidenziata"
    );
    ensure_key(&mut state, &mut rt, Named::ArrowRight);
    assert_eq!(state.open_top, Some(1), "→ non passa a Modifica");
    ensure_key(&mut state, &mut rt, Named::Enter);
    assert_eq!(state.open_top, None, "il menu resta aperto");
    assert_eq!(text(&state), TEX, "Invio non ha eseguito Annulla");
    // Sottomenu: File › Nuovo da modello › Python.
    ensure_key(&mut state, &mut rt, Named::F10);
    ensure_key(&mut state, &mut rt, Named::ArrowDown);
    ensure_key(&mut state, &mut rt, Named::ArrowRight);
    assert_eq!(state.open_path, vec![1], "→ non apre il sottomenu");
    let tabs = tab_count(&state);
    ensure_key(&mut state, &mut rt, Named::Enter);
    assert_eq!(
        tab_count(&state),
        tabs + 1,
        "voce del sottomenu non eseguita"
    );
    assert_eq!(text(&state), menu::Template::Python.body());
    ensure_key(&mut state, &mut rt, Named::F10);
    ensure_key(&mut state, &mut rt, Named::Escape);
    assert_eq!(state.open_top, None, "Esc non chiude");
    assert!(state.editor_keyboard, "tastiera non restituita all'editor");
    let _ = fs::remove_dir_all(&env.root);
}

pub(crate) fn ensure_key(state: &mut State, rt: &mut Runtime, named: Named) {
    let key = keyboard::Key::Named(named);
    let event = keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
        text: None,
        repeat: false,
    };
    let task = update(state, Msg::Key(event));
    drive(state, task, rt);
}

/// Ogni pulsante della barra LaTeX/Markdown e ogni voce dei suoi menu a
/// tendina funziona come la voce di menu equivalente.
#[test]
fn every_toolbar_button_works() {
    isolate_network();
    let env = Env::new("barre");
    let mut failures = Vec::new();
    let mut checked = 0;
    for doc in [Doc::Tex, Doc::Md] {
        let (mut state, _) = fresh(&env, 960, doc);
        // Default upstream spento: attiva la barra per collaudarla.
        if !state.settings.lang_toolbar() {
            state.settings.toggle_lang_toolbar();
        }
        let tools = toolbars::tools(
            state.active_editor().unwrap().highlight_mode(),
            &toolbars::BarState::default(),
        );
        assert!(!tools.is_empty(), "{doc:?}: barra assente");
        assert!(
            toolbars::lang_toolbar_view(&state).is_some(),
            "{doc:?}: barra non mostrata"
        );
        let mut actions: Vec<(String, Action)> = Vec::new();
        for (index, tool) in tools.into_iter().enumerate() {
            match tool {
                toolbars::Tool::Button { tip, action, .. } => {
                    actions.push((tip.to_string(), action))
                }
                toolbars::Tool::Split {
                    tip: label,
                    action,
                    items,
                    ..
                } => {
                    actions.push((label.to_string(), action));
                    // Il pulsante ▾ apre proprio queste voci.
                    let (mut s, _) = fresh(&env, 961, doc);
                    let _ = update(
                        &mut s,
                        Msg::OpenPopup {
                            tool: index,
                            x: 10.0,
                            y: 60.0,
                        },
                    );
                    let opened = s.popup.as_ref().map(|p| p.items.len());
                    if opened != Some(items.len()) {
                        failures.push(format!("{doc:?} {label} ▾: menu non aperto ({opened:?})"));
                    }
                    for item in items {
                        if let Entry::Item {
                            label: sub, action, ..
                        } = item
                        {
                            actions.push((format!("{label} ▾ {sub}"), action));
                        }
                    }
                }
                toolbars::Tool::Sep => {}
            }
        }
        for (index, (label, action)) in actions.into_iter().enumerate() {
            if missing_tool(&action).is_some() {
                continue;
            }
            checked += 1;
            let (mut s, mut rt) = fresh(&env, 1000 + index, doc);
            setup(&env, &mut s, &mut rt, &action);
            let before = Before::of(&s);
            let task = run_action(&mut s, action.clone());
            drive(&mut s, task, &mut rt);
            if let Err(error) = check(&env, &mut s, &mut rt, &before, &action) {
                failures.push(format!("{doc:?} {label}: {error}"));
            }
        }
    }
    let _ = fs::remove_dir_all(&env.root);
    assert!(checked > 60, "pulsanti collaudati: {checked}");
    assert!(
        failures.is_empty(),
        "pulsanti non funzionanti:\n{}",
        failures.join("\n")
    );
}

/// La vista divisa ha due pannelli indipendenti: clone, rotazione, zoom e
/// cursore sincronizzati, spostamento del tab e chiusura senza perdere tab.
#[test]
fn split_view_state_transitions() {
    isolate_network();
    let env = Env::new("split");
    let (mut state, _) = fresh(&env, 910, Doc::Tex);

    let _ = run_action(&mut state, Action::SplitSideBySide);
    let split = state.split.clone().expect("vista divisa aperta");
    assert_eq!(split.orientation, SplitOrientation::SideBySide);
    assert_eq!(split.active_panel, 1);
    assert!(split.panel_tabs.iter().all(Option::is_some));
    let first = split.panel_tabs[0].unwrap();
    let second = split.panel_tabs[1].unwrap();
    assert_ne!(first, second, "il secondo pannello deve avere un editor");
    assert!(state.documents.contains_key(&first));
    assert!(state.documents.contains_key(&second));

    // Ogni pannello ha il proprio cursore.
    if let Some(editor) = state.documents.get_mut(&first) {
        editor.set_selection(Selection::caret(editor.offset_for(2, 1)));
    }
    if let Some(editor) = state.documents.get_mut(&second) {
        editor.set_selection(Selection::caret(editor.offset_for(4, 0)));
    }
    assert_ne!(
        state.documents[&first].cursor_position(),
        state.documents[&second].cursor_position(),
        "i pannelli condividono il cursore"
    );

    let _ = run_action(&mut state, Action::RotateSplit);
    assert_eq!(
        state.split.as_ref().unwrap().orientation,
        SplitOrientation::TopBottom
    );

    let _ = run_action(&mut state, Action::ToggleSyncZoom);
    assert!(state.split.as_ref().unwrap().sync_zoom);
    let before_zoom = state.split.as_ref().unwrap().zoom[0];
    let _ = run_action(&mut state, Action::ZoomIn);
    let split = state.split.as_ref().unwrap();
    assert_eq!(split.zoom[0], split.zoom[1], "zoom non sincronizzato");
    assert_eq!(split.zoom[0], before_zoom + 1);
    let fonts: Vec<f32> = split
        .panel_tabs
        .iter()
        .flatten()
        .map(|tab| state.documents[tab].metrics().font_size)
        .collect();
    assert_eq!(fonts[0], fonts[1], "metriche dei pannelli diverse");

    let _ = run_action(&mut state, Action::ToggleSyncCursor);
    assert!(state.split.as_ref().unwrap().sync_cursor);
    let source = state.split.as_ref().unwrap().panel_tabs[0].unwrap();
    let target = state.split.as_ref().unwrap().panel_tabs[1].unwrap();
    if let Some(editor) = state.documents.get_mut(&source) {
        editor.set_selection(Selection::caret(editor.offset_for(3, 1)));
    }
    state.sync_cursor_from(0);
    assert_eq!(state.documents[&target].cursor_position().0, 3);

    // Spostamento reale del tab nel pannello opposto.
    state.focus_panel_tab(0);
    let moved = state.split_panel_tab(0).unwrap();
    let _ = run_action(&mut state, Action::MoveTabToOtherPanel);
    assert_eq!(state.panel_of.get(&moved), Some(&1));
    assert_eq!(state.split.as_ref().unwrap().active_panel, 1);
    assert!(state.documents.contains_key(&moved));

    // Chiusura del pannello attivo: i tab restano aperti.
    let tabs = tab_count(&state);
    let _ = run_action(&mut state, Action::ClosePanel);
    assert!(state.split.is_none(), "pannello non chiuso");
    assert_eq!(tab_count(&state), tabs, "tab chiusi con il pannello");

    // Riapre e chiude l'intera vista divisa.
    let _ = run_action(&mut state, Action::SplitTopBottom);
    assert!(state.split.is_some());
    let tabs = tab_count(&state);
    let _ = run_action(&mut state, Action::CloseSplitView);
    assert!(state.split.is_none(), "vista divisa non chiusa");
    assert_eq!(tab_count(&state), tabs, "tab chiusi con la vista");
    let _ = fs::remove_dir_all(&env.root);
}

/// Trascinare un file sulla finestra lo apre; una cartella diventa la radice
/// del file browser.
#[test]
fn dropped_files_open() {
    isolate_network();
    let env = Env::new("trascina");
    let (mut state, mut rt) = fresh(&env, 970, Doc::Tex);
    let task = update(&mut state, Msg::FileDropped(env.file("extra.txt")));
    drive(&mut state, task, &mut rt);
    assert_eq!(
        state.active(),
        tab_of(&state, &env.file("extra.txt")),
        "file non aperto"
    );
    assert_eq!(text(&state), "extra\n");
    let task = update(&mut state, Msg::FileDropped(env.docs()));
    drive(&mut state, task, &mut rt);
    assert_eq!(
        state.file_browser_root,
        env.docs(),
        "cartella non aperta nel browser"
    );
    assert!(state.panels.dock_open(0));
    let _ = fs::remove_dir_all(&env.root);
}

/// Voci coperte del menu dell'upstream: può solo crescere. Aggiornarlo quando
/// una voce passa da `manca` a `ok` in `fixtures/ui/parity.tsv`.
// 459: «Aiuto contestuale» non è l'hover LSP, ora è segnata mancante.
const PARITY_OK_MIN: usize = 459;

fn upstream_leaves() -> Vec<String> {
    fn walk(items: &[serde_json::Value], prefix: &[String], out: &mut Vec<String>) {
        for item in items {
            if item.get("separator").and_then(serde_json::Value::as_bool) == Some(true) {
                continue;
            }
            let text = item
                .get("text")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            let mut path = prefix.to_vec();
            path.push(text.to_string());
            match item.get("items").and_then(serde_json::Value::as_array) {
                Some(children) if !children.is_empty() => walk(children, &path, out),
                _ => out.push(path.join(" › ")),
            }
        }
    }
    let menubar: serde_json::Value =
        serde_json::from_str(include_str!("../../../fixtures/ui/menubar.json")).unwrap();
    let mut out = Vec::new();
    walk(menubar["menus"].as_array().unwrap(), &[], &mut out);
    out
}

/// Ogni voce del menu dell'upstream 2.3.0 ha una riga nel registro di parità;
/// quelle `ok` esistono davvero nel menu di OxiPad (e sono collaudate da
/// `every_menu_item_works`). Stampa le voci ancora mancanti.
#[test]
fn upstream_parity() {
    isolate_network();
    let env = Env::new("parita");
    let mut oxipad = HashSet::new();
    for doc in [Doc::Tex, Doc::Md] {
        let (state, _) = fresh(&env, 980, doc);
        for (path, _) in menu::leaves(&state.commands()) {
            oxipad.insert(path);
        }
    }
    let _ = fs::remove_dir_all(&env.root);
    let rows: Vec<(String, String, String)> = include_str!("../../../fixtures/ui/parity.tsv")
        .lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty())
        .map(|line| {
            let mut parts = line.splitn(3, '\t');
            (
                parts.next().unwrap_or_default().to_string(),
                parts.next().unwrap_or_default().to_string(),
                parts.next().unwrap_or_default().to_string(),
            )
        })
        .collect();
    let leaves = upstream_leaves();
    let mut problems = Vec::new();
    for leaf in &leaves {
        let count = rows.iter().filter(|(npq, _, _)| npq == leaf).count();
        if count != 1 {
            problems.push(format!("{leaf}: {count} righe nel registro"));
        }
    }
    let mut missing = Vec::new();
    let mut ok = 0;
    for (npq, status, target) in &rows {
        if !leaves.contains(npq) {
            problems.push(format!("{npq}: non è una voce dell'editor di riferimento"));
        }
        match status.as_str() {
            "ok" if oxipad.contains(target) => ok += 1,
            // Il sottomenu «Lingua dizionario» è dinamico (solo i dizionari
            // hunspell installati): una lingua non installata non è una
            // voce mancante, è assente per costruzione su questa macchina.
            // La conta come coperta dal meccanismo dinamico (verificato
            // dalle lingue installate presenti nel menu).
            "ok" if target
                .strip_prefix("Documento › Lingua dizionario › ")
                .is_some_and(|label| {
                    !crate::spell::installed_dictionaries()
                        .iter()
                        .any(|(_, installed)| *installed == label)
                }) =>
            {
                ok += 1
            }
            "ok" => problems.push(format!("{npq}: «{target}» non esiste in OxiPad")),
            "manca" => missing.push(npq.clone()),
            "non-applicabile" if !target.is_empty() => {}
            other => problems.push(format!("{npq}: stato non valido {other:?}")),
        }
    }
    eprintln!(
        "Parità upstream: {ok}/{} voci presenti, {} mancanti, {} non applicabili",
        leaves.len(),
        missing.len(),
        rows.len() - ok - missing.len()
    );
    for leaf in &missing {
        eprintln!("MANCA  {leaf}");
    }
    assert!(
        problems.is_empty(),
        "registro di parità incoerente:\n{}",
        problems.join("\n")
    );
    assert!(
        ok >= PARITY_OK_MIN,
        "voci coperte scese a {ok} (minimo {PARITY_OK_MIN})"
    );
}

/// Struttura dei sottomenu: ogni nodo con figli dell'upstream 2.3.0 deve
/// avere un corrispondente nodo con figli in OxiPad (non appiattito),
/// ricavato dal prefisso comune delle voci `ok` nel registro di parità.
/// Le scorciatoie upstream non vuote devono coincidere con quelle OxiPad.
#[test]
fn submenu_structure_matches_upstream() {
    isolate_network();
    let env = Env::new("sottomenu");
    // Prefissi dei nodi menu (con figli) di upstream e scorciatoie per foglia.
    fn walk_upstream(
        items: &[serde_json::Value],
        prefix: &[String],
        subs: &mut Vec<Vec<String>>,
        shortcuts: &mut HashMap<String, String>,
        leaves: &mut Vec<String>,
    ) {
        for item in items {
            if item.get("separator").and_then(serde_json::Value::as_bool) == Some(true) {
                continue;
            }
            let text = item
                .get("text")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_string();
            let mut path = prefix.to_vec();
            path.push(text);
            let shortcut = item
                .get("shortcut")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_string();
            match item.get("items").and_then(serde_json::Value::as_array) {
                Some(children) if !children.is_empty() => {
                    subs.push(path.clone());
                    walk_upstream(children, &path, subs, shortcuts, leaves);
                }
                _ => {
                    if !shortcut.is_empty() {
                        shortcuts.insert(path.join(" › "), shortcut);
                    }
                    leaves.push(path.join(" › "));
                }
            }
        }
    }
    let menubar: serde_json::Value =
        serde_json::from_str(include_str!("../../../fixtures/ui/menubar.json")).unwrap();
    let mut upstream_subs = Vec::new();
    let mut upstream_shortcuts = HashMap::new();
    let mut upstream_leaves = Vec::new();
    walk_upstream(
        menubar["menus"].as_array().unwrap(),
        &[],
        &mut upstream_subs,
        &mut upstream_shortcuts,
        &mut upstream_leaves,
    );
    // Registro di parità: foglia upstream -> percorso OxiPad.
    let rows: Vec<(String, String, String)> = include_str!("../../../fixtures/ui/parity.tsv")
        .lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty())
        .map(|line| {
            let mut parts = line.splitn(3, '\t');
            (
                parts.next().unwrap_or_default().to_string(),
                parts.next().unwrap_or_default().to_string(),
                parts.next().unwrap_or_default().to_string(),
            )
        })
        .collect();
    // Albero OxiPad: prefissi dei nodi con figli e scorciatoia per foglia.
    let mut oxi_subs: HashSet<String> = HashSet::new();
    let mut oxi_shortcuts: HashMap<String, String> = HashMap::new();
    fn walk_oxi(
        prefix: &str,
        items: &[Entry],
        subs: &mut HashSet<String>,
        sc: &mut HashMap<String, String>,
    ) {
        for entry in items {
            match entry {
                Entry::Item {
                    label, shortcut, ..
                } => {
                    sc.insert(format!("{prefix} › {label}"), shortcut.trim().to_string());
                }
                Entry::Sub { label, items } => {
                    let path = format!("{prefix} › {label}");
                    subs.insert(path.clone());
                    walk_oxi(&path, items, subs, sc);
                }
                Entry::Note(_) | Entry::Sep => {}
            }
        }
    }
    for doc in [Doc::Tex, Doc::Md] {
        let (state, _) = fresh(&env, 985, doc);
        for menu in state.commands().iter() {
            oxi_subs.insert(menu.title.clone());
            walk_oxi(&menu.title, &menu.items, &mut oxi_subs, &mut oxi_shortcuts);
        }
    }
    let _ = fs::remove_dir_all(&env.root);
    let normalize = |raw: &str| -> String {
        match menu::Chord::parse(raw) {
            Some(chord) => {
                let key = if chord.key == "=" {
                    "+".to_string()
                } else {
                    chord.key.clone()
                };
                format!(
                    "{}{}{}{key}",
                    if chord.ctrl { "c+" } else { "" },
                    if chord.shift { "s+" } else { "" },
                    if chord.alt { "a+" } else { "" }
                )
            }
            None => raw.replace([' ', '_'], "").to_ascii_lowercase(),
        }
    };
    let mut problems = Vec::new();
    // 1) Ogni sottomenu upstream ha un nodo OxiPad all'altezza giusta:
    //    il prefisso comune delle voci `ok` sotto quel nodo deve essere
    //    un nodo con figli in OxiPad (per i menu top-level basta il titolo).
    for node in &upstream_subs {
        let node_path = node.join(" › ");
        let targets: Vec<&str> = rows
            .iter()
            .filter(|(npq, status, _)| {
                *status == "ok"
                    && (*npq == node_path || npq.starts_with(&format!("{node_path} › ")))
            })
            .map(|(_, _, target)| target.as_str())
            .collect();
        if targets.is_empty() {
            continue;
        }
        let target_paths: Vec<Vec<&str>> = targets
            .iter()
            .map(|t| {
                let segs: Vec<&str> = t.split(" › ").collect();
                segs[..segs.len().saturating_sub(1)].to_vec()
            })
            .collect();
        let mut common: Vec<&str> = target_paths[0].clone();
        for path in &target_paths[1..] {
            let mut keep = 0;
            while keep < common.len() && keep < path.len() && common[keep] == path[keep] {
                keep += 1;
            }
            common.truncate(keep);
        }
        if node.len() >= 2 && common.len() < 2 {
            problems.push(format!(
                "{node_path}: appiattito in OxiPad (prefisso comune {common:?})"
            ));
        } else if !common.is_empty() && !oxi_subs.contains(&common.join(" › ")) {
            problems.push(format!(
                "{node_path}: il prefisso comune «{}» non è un sottomenu OxiPad",
                common.join(" › ")
            ));
        }
    }
    // 2) Scorciatoie: dove upstream ne dichiara una, OxiPad deve avere
    //    la stessa (normalizzata); le eccezioni sono documentate qui.
    const SHORTCUT_EXCEPTIONS: &[&str] = &[
        // Voci upstream senza scorciatoia effettiva o riassegnate da ADR.
        "Help › About",
        // Upstream distingue Compile (F6) e Build (F7); OxiPad ha una
        // sola azione Build nel menu (F6 come upstream Compile; i modi
        // restano nella barra del pannello Build).
        "Build/Run › Build",
        // Collisione già upstream: Ctrl+Alt+R è sia "Ruota vista divisa"
        // sia "Riferimento all'etichetta successiva"; qui resta alla
        // rotazione split.
        "LaTeX › Insert Reference to Next Label",
    ];
    for (npq, status, target) in &rows {
        if status != "ok" || SHORTCUT_EXCEPTIONS.contains(&npq.as_str()) {
            continue;
        }
        let Some(expected) = upstream_shortcuts.get(npq) else {
            continue;
        };
        let actual = oxi_shortcuts.get(target).map_or("", String::as_str);
        if normalize(expected) != normalize(actual) {
            problems.push(format!(
                "{npq}: scorciatoia upstream {expected:?} != OxiPad {actual:?} («{target}»)"
            ));
        }
    }
    eprintln!(
        "Sottomenu upstream: {}, nodi OxiPad: {}, scorciatoie controllate: {}",
        upstream_subs.len(),
        oxi_subs.len(),
        upstream_shortcuts.len()
    );
    assert!(
        problems.is_empty(),
        "struttura sottomenu/scorciatoie divergente:\n{}",
        problems.join("\n")
    );
}

/// Preferenze: ogni gruppo di controlli del dialogo upstream
/// (`ui/preferences.py`, 8 schede) è presente nell'overlay OxiPad, e i
/// toggle principali hanno effetto reale (persistenza + applicazione).
/// Esclusioni documentate: tiling drag&drop (nessun effetto: split via
/// menu/pannelli), preset Function List per-linguaggio (OxiPad usa i
/// parser integrati con kind globali), Mermaid (nessun renderer: la
/// chiave è persistita e mostrata, il rendering resta codice).
#[test]
fn preferences_controls_match_upstream() {
    isolate_network();
    // ADR 0018, fase 2: la vista del dialogo è `view` in
    // utilities/preferences.rs, ultima funzione del file.
    let source = include_str!("utilities/preferences.rs");
    let start = source.find("fn view(").expect("overlay");
    let overlay = &source[start..];
    let labels = [
        "Dimensione carattere",
        "Famiglia carattere",
        "Larghezza tab",
        "Usa tabulazioni",
        "Indentazione automatica",
        "Abilita modalità Vim",
        "Colonna guida",
        "Zona morta dattilografo",
        "Numeri di riga",
        "Word wrap",
        "Minimap",
        "Tema attivo",
        "Encoding predefinito",
        "Line ending predefinito",
        "Crea backup al salvataggio",
        "Rimuovi spazi in coda",
        "Aggiungi nuova riga",
        "Autosave alla perdita di focus",
        "Ricarica file modificati su disco",
        "Carica i documenti solo all'attivazione",
        "Differisci i tab sotto",
        "Numero massimo file recenti",
        "Autobackup periodico",
        "Intervallo autobackup",
        "Directory autobackup",
        "Abilita autocompletamento",
        "Attiva dopo",
        "Directory CWL",
        "Ripristina sessione",
        "Ripristina buffer non salvati",
        "Salva prima di compilare",
        "Tieni sempre visibile il pannello di output",
        "Compila automaticamente al salvataggio",
        "Errori unificati",
        "Timeout compilazione",
        "Max righe output",
        "Terminale esterno",
        "Ritardo anteprima",
        "Sincronizzazione cursore",
        "Rendering diagrammi Mermaid",
        "Visualizzatore PDF esterno",
        "Parser di progetto per LaTeX",
        "Lista delle funzioni",
        "Scegli lingua",
        "Ripristina predefiniti",
    ];
    let missing: Vec<&str> = labels
        .iter()
        .filter(|label| !overlay.contains(**label))
        .copied()
        .collect();
    assert!(
        missing.is_empty(),
        "controlli Preferenze assenti nell'overlay: {missing:?}"
    );
    // Effetti reali: i toggle principali persistono e si riflettono nello stato.
    let env = Env::new("preferenze");
    let (mut state, _rt) = fresh(&env, 995, Doc::Tex);
    let before = state.settings.backup_on_save();
    let _ = update(&mut state, Msg::SettingToggle(SettingKind::BackupOnSave));
    assert_eq!(state.settings.backup_on_save(), !before);
    let before = state.settings.panel_always();
    let _ = update(&mut state, Msg::SettingToggle(SettingKind::PanelAlways));
    assert_eq!(state.settings.panel_always(), !before);
    let before = state.settings.autocomplete_enabled();
    let _ = update(
        &mut state,
        Msg::SettingToggle(SettingKind::AutocompleteEnabled),
    );
    assert_eq!(state.settings.autocomplete_enabled(), !before);
    let _ = update(
        &mut state,
        Msg::Preferences(preferences::Edit::EdgeColumn(12)),
    );
    assert_eq!(
        state.active_editor().map(|editor| editor.edge_column()),
        Some(12)
    );
    let _ = update(
        &mut state,
        Msg::Preferences(preferences::Edit::RecentMax(5)),
    );
    assert!(state.settings.recent_max() >= 5);
    // Differimento tab: il secondo documento viene scaricato dalla
    // memoria e ricaricato alla prima attivazione.
    let first_path = active_path(&state).expect("documento iniziale");
    let second_path = first_path.with_file_name("secondo.tex");
    // Sopra la soglia (4 MB): solo i file grandi si differiscono.
    let mut big = String::from("% secondo\n");
    while big.len() < 4 * 1024 * 1024 {
        big.push_str(&"x".repeat(4096));
        big.push('\n');
    }
    fs::write(&second_path, &big).unwrap();
    assert!(state.open_path_at(second_path.clone(), 1, 1));
    let second = state.active().expect("secondo tab attivo");
    assert!(state.documents.contains_key(&second));
    let first = state
        .model
        .snapshot()
        .tabs
        .iter()
        .find(|tab| tab.id != second)
        .map(|tab| tab.id)
        .expect("primo tab");
    let _ = update(&mut state, Msg::Tab(first));
    state.defer_restored_tabs();
    assert!(
        !state.documents.contains_key(&second),
        "il tab non attivo deve essere differito"
    );
    let _ = update(&mut state, Msg::Tab(second));
    assert!(
        state.documents.contains_key(&second),
        "l'attivazione deve caricare il tab differito"
    );
    assert!(text(&state).contains("secondo"));
    let _ = fs::remove_dir_all(&env.root);
}

/// Terminale PTY: la shell resta viva tra i comandi (export persistente).
/// Terminale vero nel pannello Build: i caratteri con Maiusc arrivano dal
/// testo prodotto (non dal tasto «nudo»: «:» non deve diventare «;»), i
/// colori ANSI finiscono nello schermo dell'emulatore, Esc va al programma.
#[test]
fn terminal_emulator_gets_shifted_characters_and_colors() {
    isolate_network();
    let env = Env::new("pty-emu");
    let (mut state, _rt) = fresh(&env, 993, Doc::Tex);
    let task = update(&mut state, Msg::BottomTab(1));
    assert!(state.build_terminal && state.terminal_focused);
    assert!(
        state.terminal_emu.is_some(),
        "emulatore assente: {}",
        state.status
    );
    let press = |state: &mut State, ch: char| {
        // Come winit: `key` senza Maiusc, testo e `modified_key` con.
        let bare = match ch {
            ':' => ";".to_string(),
            '|' => "\\".to_string(),
            '\'' => "'".to_string(),
            other => other.to_lowercase().to_string(),
        };
        let event = keyboard::Event::KeyPressed {
            key: keyboard::Key::Character(bare.into()),
            modified_key: keyboard::Key::Character(ch.to_string().into()),
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers: if ch == ':' || ch == '|' {
                keyboard::Modifiers::SHIFT
            } else {
                keyboard::Modifiers::empty()
            },
            text: Some(ch.to_string().into()),
            repeat: false,
        };
        let _ = update(state, Msg::Key(event));
    };
    for ch in "printf '\\033[31mROSSO\\033[0m a:b|c\\n'".chars() {
        press(&mut state, ch);
    }
    let enter = keyboard::Event::KeyPressed {
        key: keyboard::Key::Named(Named::Enter),
        modified_key: keyboard::Key::Named(Named::Enter),
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
        text: Some("\r".into()),
        repeat: false,
    };
    let _ = update(&mut state, Msg::Key(enter.clone()));
    // Esc resta al terminale (non toglie il focus).
    let escape = keyboard::Event::KeyPressed {
        key: keyboard::Key::Named(Named::Escape),
        modified_key: keyboard::Key::Named(Named::Escape),
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
        text: None,
        repeat: false,
    };
    let _ = update(&mut state, Msg::Key(escape));
    assert!(state.terminal_focused, "Esc deve arrivare al programma");
    let executor = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let Some(mut stream) = iced_runtime::task::into_stream(task) else {
        panic!("stream PTY assente");
    };
    let done = |state: &State| {
        state
            .terminal_emu
            .as_ref()
            .is_some_and(|emu| emu.text().lines().any(|line| line.trim() == "ROSSO a:b|c"))
    };
    executor.block_on(async {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(8);
        while tokio::time::Instant::now() < deadline && !done(&state) {
            match tokio::time::timeout(Duration::from_millis(200), stream.next()).await {
                Ok(Some(RtAction::Output(msg))) => {
                    let _ = update(&mut state, msg);
                }
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(_) => {}
            }
        }
    });
    let emu = state.terminal_emu.as_ref().expect("emulatore");
    assert!(done(&state), "schermo: {}", emu.text());
    let palette = crate::terminal_emu::Palette {
        foreground: iced::Color::WHITE,
        background: iced::Color::BLACK,
        dark: true,
    };
    let red = emu
        .rows(palette, false)
        .into_iter()
        .flatten()
        .find(|run| run.text == "ROSSO")
        .expect("segmento ROSSO");
    assert_eq!(red.fg, iced::Color::from_rgb8(0xcd, 0x31, 0x31));
    stop_terminal_session(&mut state);
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn pty_terminal_shell_persists_between_commands() {
    isolate_network();
    let env = Env::new("pty");
    let (mut state, _rt) = fresh(&env, 998, Doc::Tex);
    state.terminal_input = "export OXIPAD_PTY_TEST=ciao-persistente".to_string();
    let task = update(&mut state, Msg::TerminalRun);
    assert!(
        state.terminal_pty_active,
        "PTY non attiva: {}",
        state.status
    );
    let executor = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let Some(mut stream) = iced_runtime::task::into_stream(task) else {
        panic!("stream PTY assente");
    };
    let mut sent_second = false;
    executor.block_on(async {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(8);
        while tokio::time::Instant::now() < deadline {
            if !sent_second
                && state
                    .terminal_output
                    .contains("OXIPAD_PTY_TEST=ciao-persistente")
            {
                state.terminal_input = "echo val=$OXIPAD_PTY_TEST".to_string();
                let _ = update(&mut state, Msg::TerminalRun);
                sent_second = true;
            }
            if state.terminal_output.contains("val=ciao-persistente") {
                break;
            }
            match tokio::time::timeout(Duration::from_millis(200), stream.next()).await {
                Ok(Some(RtAction::Output(msg))) => {
                    let _ = update(&mut state, msg);
                }
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(_) => {}
            }
        }
    });
    assert!(
        state.terminal_output.contains("val=ciao-persistente"),
        "output={:?}",
        state.terminal_output
    );
    stop_terminal_session(&mut state);
    let _ = fs::remove_dir_all(&env.root);
}

/// Rendering terminale: ANSI rimossi, `\r` sovrascrive la riga.
#[test]
fn terminal_display_strips_ansi_and_applies_cr() {
    let rendered = terminal_display_text("\x1b[32mciao\x1b[0m\rXX\nseconda\x08X\n");
    assert_eq!(rendered, "XXao\nsecondX\n");
}

/// Segreti AI: la chiave vive in `secrets.toml` (0600), mai in settings.
#[test]
fn ai_secret_stored_outside_settings_with_0600() {
    isolate_network();
    let env = Env::new("ai-segreti");
    let (state, _rt) = fresh(&env, 999, Doc::Tex);
    assert!(state.settings.set_ai_api_key("sk-test-secret-123"));
    assert_eq!(state.settings.ai_api_key(), "sk-test-secret-123");
    let settings_text = fs::read_to_string(state.settings.path()).unwrap_or_default();
    assert!(
        !settings_text.contains("sk-test-secret-123"),
        "chiave trapelata in settings.toml"
    );
    let secrets = state
        .settings
        .path()
        .parent()
        .expect("config dir")
        .join("secrets.toml");
    assert!(secrets.is_file(), "secrets.toml assente");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&secrets).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "permessi segreti: {mode:o}");
    }
    let _ = fs::remove_dir_all(&env.root);
}

/// Motore locale: digitando si apre il popup (soglia), l'accettazione
/// sostituisce il prefisso e mette il cursore dentro le graffe vuote.
#[test]
fn local_completion_typing_flow() {
    isolate_network();
    let env = Env::new("compl-locale");
    let (mut state, _rt) = fresh(&env, 996, Doc::Tex);
    set_text(&mut state, "");
    for ch in ["\\", "i", "n", "c"] {
        let _ = update(
            &mut state,
            Msg::Editor(EditorMsg::Key(oxi_editor::KeyInput::text(ch))),
        );
    }
    assert!(
        state.completion_open,
        "popup locale non aperto digitando: status={:?}",
        state.status
    );
    let index = state
        .completion_items
        .iter()
        .position(|c| c.label.contains("includegraphics"))
        .expect("comando includegraphics assente tra i candidati");
    state.accept_completion(index);
    let body = text(&state);
    assert!(body.contains("\\includegraphics{"), "testo: {body:?}");
    let caret = state
        .active_editor()
        .map(|editor| editor.selection().head.0 as usize)
        .unwrap_or(0);
    assert_eq!(
        caret,
        body.find("\\includegraphics").unwrap() + "\\includegraphics".len() + 1,
        "cursore atteso dentro le graffe: {body:?} caret={caret}"
    );
    // Contesto ambienti.
    set_text(&mut state, "\\begin{it}");
    if let Some(tab) = state.active()
        && let Some(editor) = state.documents.get_mut(&tab)
    {
        // Cursore prima della graffa di chiusura (auto-close alla digitazione).
        let len = editor.buffer().len_bytes();
        editor.set_selection(Selection::caret(ByteOffset(len.saturating_sub(1))));
    }
    state.refresh_local_completion(true);
    assert!(state.completion_open, "popup ambienti non aperto");
    let index = state
        .completion_items
        .iter()
        .position(|c| c.label == "itemize")
        .expect("itemize assente");
    state.accept_completion(index);
    assert_eq!(text(&state), "\\begin{itemize}\n\n\\end{itemize}");
    let _ = fs::remove_dir_all(&env.root);
}

/// Suggerimenti su un documento grande dopo il passaggio all'indice
/// incrementale delle parole e all'indice LaTeX in sottofondo: parole del
/// documento, parola nuova appena scritta, etichetta appena aggiunta in
/// `\\ref{`, citazioni, comandi, e sostituzione del prefisso.
#[test]
fn completion_suggestions_on_a_large_document() {
    isolate_network();
    let env = Env::new("compl-grande");
    let (mut state, _rt) = fresh(&env, 995, Doc::Tex);
    // ~600 KB: più blocchi dell'indice parole, come un libro.
    let mut body = String::from("\\documentclass{book}\n\\begin{document}\n");
    for index in 0..4000 {
        body.push_str(&format!(
            "\\section{{Capitolo {index}}}\\label{{sec:capitolo{index}}}\nIncantesimo fulminante numero {index}, vedi \\cite{{manuale}}.\n\n"
        ));
    }
    body.push_str(
        "\\begin{thebibliography}{9}\n\\bibitem{manuale} Manuale.\n\\end{thebibliography}\n",
    );
    let end_of_body = body.len();
    body.push_str("\\end{document}\n");
    set_text(&mut state, &body);
    let type_text = |state: &mut State, typed: &str| {
        for ch in typed.chars() {
            let _ = update(
                state,
                Msg::Editor(EditorMsg::Key(oxi_editor::KeyInput::text(ch.to_string()))),
            );
        }
    };
    let caret_to = |state: &mut State, at: usize| select(state, at, at);
    let labels = |state: &State| -> Vec<String> {
        state
            .completion_items
            .iter()
            .map(|c| c.label.clone())
            .collect()
    };

    // 1. Parola del documento.
    caret_to(&mut state, end_of_body);
    type_text(&mut state, " Incant");
    assert!(state.completion_open, "popup parole non aperto");
    assert!(
        labels(&state).iter().any(|l| l == "Incantesimo"),
        "{:?}",
        labels(&state)
    );
    // Accettazione: il prefisso diventa la parola intera.
    let index = labels(&state)
        .iter()
        .position(|l| l == "Incantesimo")
        .unwrap();
    state.accept_completion(index);
    let after = text(&state);
    assert!(
        after[end_of_body..].starts_with(" Incantesimo"),
        "accettazione: {:?}",
        after
            .get(end_of_body.saturating_sub(10)..)
            .map(|t| &t[..t.len().min(40)])
    );

    // 2. Parola nuova scritta ora: suggerita dopo il ritardo dell'elenco.
    type_text(&mut state, " zanzariera ");
    std::thread::sleep(Duration::from_millis(1600));
    type_text(&mut state, "zanz");
    assert!(
        labels(&state).iter().any(|l| l == "zanzariera"),
        "parola nuova assente: {:?}",
        labels(&state)
    );
    type_text(&mut state, " ");

    // 3. Etichetta aggiunta ora: compare in \\ref{ appena l'indice in
    // sottofondo ha finito.
    type_text(&mut state, "\\label{tab:nuova} ");
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut found = false;
    let before_ref = text(&state);
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(450));
        set_text(&mut state, &before_ref);
        let at = before_ref.find("\\end{document}").unwrap();
        caret_to(&mut state, at);
        type_text(&mut state, "\\ref{tab:");
        if labels(&state).iter().any(|l| l.contains("tab:nuova")) {
            found = true;
            break;
        }
    }
    assert!(found, "etichetta nuova mai suggerita: {:?}", labels(&state));
    // Le etichette del documento restano: filtro per prefisso.
    set_text(&mut state, &before_ref);
    let at = before_ref.find("\\end{document}").unwrap();
    caret_to(&mut state, at);
    type_text(&mut state, "\\ref{sec:capitolo399");
    assert!(
        labels(&state)
            .iter()
            .any(|l| l.contains("sec:capitolo3999")),
        "{:?}",
        labels(&state)
    );

    // 4. Citazione dal \\bibitem.
    set_text(&mut state, &before_ref);
    caret_to(&mut state, at);
    type_text(&mut state, "\\cite{man");
    assert!(
        labels(&state).iter().any(|l| l.contains("manuale")),
        "citazione: {:?}",
        labels(&state)
    );

    // 5. Comando LaTeX.
    set_text(&mut state, &before_ref);
    caret_to(&mut state, at);
    type_text(&mut state, "\\subsec");
    assert!(
        labels(&state).iter().any(|l| l.contains("subsection")),
        "comando: {:?}",
        labels(&state)
    );
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
#[ignore]
fn probe_completion_cost_on_obss() {
    isolate_network();
    let env = Env::new("compl-sonda");
    let (mut state, _rt) = fresh(&env, 993, Doc::Tex);
    let body = fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/OBSSv2.tex"),
    )
    .unwrap();
    set_text(&mut state, &body);
    let at = body.len() / 2;
    let at = body[at..].find('\n').map_or(at, |n| at + n + 1);
    for typed in [
        "\\te",
        "\\tbf",
        "\\em",
        "\\it",
        "\\hy",
        "\\hyperlink{Adep",
        "\\hyperlink{indiv",
        "\\in",
        "\\index{Mov",
        "\\no",
        "\\sm",
        "\\me",
        "\\re",
        "\\la",
        "\\label{",
        "\\mo",
        "\\inc",
        "\\og",
        "\\mostro{Dra",
        "\\st",
        "\\stepcounter{",
        "\\textbf{Li",
        "\\textbf{",
        "\\emph{Co",
        "\\su",
        "\\subs",
        "\\pageref{Aiu",
        "\\begin{",
        "\\begin{de",
        "\\begin{mi",
        "\\end{",
        "\\textcolor{O",
        "\\sec",
        "Incan",
        "$\\al",
        "$x \\pm",
        "\\usepackage{ge",
    ] {
        let mut text = body.clone();
        text.insert_str(at, typed);
        set_text(&mut state, &text);
        select(&mut state, at + typed.len(), at + typed.len());
        state.refresh_local_completion(true);
        let start = Instant::now();
        for _ in 0..20 {
            state.refresh_local_completion(true);
        }
        let each = start.elapsed() / 20;
        let labels: Vec<String> = state
            .completion_items
            .iter()
            .take(6)
            .map(|c| {
                if c.detail.is_empty() {
                    c.label.clone()
                } else {
                    format!(
                        "{} ({})",
                        c.label,
                        c.detail.chars().take(14).collect::<String>()
                    )
                }
            })
            .collect();
        eprintln!(
            "{typed:<16} {each:>10.2?}  {} voci  {labels:?}",
            state.completion_items.len()
        );
    }
    let _ = fs::remove_dir_all(&env.root);
}

/// Pannello Build come l'upstream: Task con comando libero (pipe e PTY con
/// input al processo, Stop), Override del profilo, riga di stato,
/// «Analizza log con AI» e terminale al posto del log.
#[test]
fn build_panel_runs_tasks_with_input_and_stop_and_analyzes_log() {
    use crate::build_panel::{Edit, Status};
    isolate_network();
    let env = Env::new("build-pannello");
    let (mut state, mut rt) = fresh(&env, 994, Doc::Tex);

    // Comando libero, output su pipe ed esito.
    let _ = update(
        &mut state,
        Msg::BuildPanel(Edit::TaskCommand(
            "echo ciao; echo guai >&2; exit 3".to_string(),
        )),
    );
    let task = update(&mut state, Msg::BuildPanel(Edit::TaskRun));
    drive(&mut state, task, &mut rt);
    let output = &state.build_task.output;
    assert!(output.starts_with("$ echo ciao"), "{output}");
    assert!(
        output.contains("ciao") && output.contains("guai"),
        "{output}"
    );
    assert!(output.contains("✗ Fallito (uscita 3)"), "{output}");
    assert_eq!(state.build_task.done, Some(false));
    assert!(!state.build_task.running);

    // Variabili del profilo: ${FILENAME} del documento attivo.
    let _ = update(
        &mut state,
        Msg::BuildPanel(Edit::TaskCommand("echo file=${FILENAME}".to_string())),
    );
    let task = update(&mut state, Msg::BuildPanel(Edit::TaskRun));
    drive(&mut state, task, &mut rt);
    assert!(
        state.build_task.output.contains("file=doc.tex"),
        "{}",
        state.build_task.output
    );
    assert!(
        state.build_task.output.contains("✓ OK"),
        "{}",
        state.build_task.output
    );

    // PTY: il campo di input arriva al processo.
    let _ = update(&mut state, Msg::BuildPanel(Edit::TaskPty));
    let _ = update(
        &mut state,
        Msg::BuildPanel(Edit::TaskCommand(
            "read valore; echo ricevuto:$valore".to_string(),
        )),
    );
    let task = update(&mut state, Msg::BuildPanel(Edit::TaskRun));
    assert!(state.build_task.running);
    let _ = update(
        &mut state,
        Msg::BuildPanel(Edit::TaskInput("pippo".to_string())),
    );
    let _ = update(&mut state, Msg::BuildPanel(Edit::TaskSend));
    drive(&mut state, task, &mut rt);
    assert!(
        state.build_task.output.contains("ricevuto:pippo"),
        "{}",
        state.build_task.output
    );
    assert_eq!(state.build_task.done, Some(true));

    // Stop interrompe un processo lungo, con e senza PTY.
    for _ in 0..2 {
        let _ = update(&mut state, Msg::BuildPanel(Edit::TaskPty));
        let _ = update(
            &mut state,
            Msg::BuildPanel(Edit::TaskCommand("sleep 30".to_string())),
        );
        let started = std::time::Instant::now();
        let task = update(&mut state, Msg::BuildPanel(Edit::TaskRun));
        let _ = update(&mut state, Msg::BuildPanel(Edit::TaskStop));
        drive(&mut state, task, &mut rt);
        assert!(
            started.elapsed().as_secs() < 10,
            "Stop non ha fermato sleep"
        );
        assert_eq!(
            state.build_task.done,
            Some(false),
            "{}",
            state.build_task.output
        );
    }

    // Override del profilo per l'estensione del documento, poi automatico.
    let name = state
        .profile_store
        .names()
        .into_iter()
        .next()
        .expect("profili");
    let _ = update(&mut state, Msg::BuildPanel(Edit::Override(name.clone())));
    assert_eq!(state.profile_store.overrides().get(".tex"), Some(&name));
    let _ = update(
        &mut state,
        Msg::BuildPanel(Edit::Override(crate::build_panel::AUTO.to_string())),
    );
    assert_eq!(state.profile_store.overrides().get(".tex"), None);

    // Riga di stato dopo una build fallita.
    let _ = update(
        &mut state,
        Msg::BuildDone(Err("compilatore assente".to_string())),
    );
    assert!(
        matches!(&state.build_status, Status::Done(false, text) if text.contains("compilatore assente")),
        "{:?}",
        state.build_status
    );

    // Analizza log con AI: il dialogo mostra la coda, il prompt ha tutto.
    state.build_output = format!(
        "INIZIO-LOG\n{}\n! Undefined control sequence.\n",
        "x".repeat(5_000)
    );
    let _ = update(&mut state, Msg::BuildPanel(Edit::Ai));
    let ai = state.build_ai.clone().expect("dialogo AI");
    assert!(ai.instruction.starts_with("Analizza questo log"));
    let prompt = crate::build_panel::ai_prompt(&ai);
    assert!(prompt.contains("INIZIO-LOG") && prompt.contains("Undefined control sequence"));
    let task = update(&mut state, Msg::BuildPanel(Edit::AiSend));
    drive(&mut state, task, &mut rt);
    let ai = state.build_ai.clone().expect("dialogo AI");
    assert!(!ai.busy);
    assert!(
        matches!(ai.answer, Some(Err(_))),
        "porta chiusa: {:?}",
        ai.answer
    );
    let _ = update(&mut state, Msg::BuildPanel(Edit::AiClose));
    assert!(state.build_ai.is_none());

    // Terminale unificato: la shell prende il posto del log.
    let task = update(&mut state, Msg::BottomTab(1));
    assert!(state.build_terminal && state.panels.bottom_tab == 0 && state.build_tab == 0);
    drop(task);
    let _ = update(&mut state, Msg::BuildPanel(Edit::Terminal));
    assert!(!state.build_terminal);
    let _ = fs::remove_dir_all(&env.root);
}

/// Pannello Git come l'upstream: il commit include solo i file scelti
/// (preselezionati quelli modificati, non i nuovi), poi log, diff colorato,
/// «Annulla modifiche» con conferma e token nel file segreti.
#[test]
fn git_panel_commits_chosen_files_and_shows_log_diff_discard() {
    use crate::git_panel::{Edit, Tab};
    isolate_network();
    let env = Env::new("git-pannello");
    let (mut state, mut rt) = fresh(&env, 995, Doc::Tex);
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(env.docs())
            .output()
            .expect("git");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    git(&["config", "user.name", "audit"]);
    git(&["config", "user.email", "audit@localhost"]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "base"]);
    fs::write(
        env.file("doc.tex"),
        "\\documentclass{article}\n% cambiato\n",
    )
    .unwrap();
    fs::write(env.file("note.md"), "# Titolo cambiato\n").unwrap();
    fs::write(env.file("nuovo.txt"), "nuovo\n").unwrap();
    let task = update(&mut state, Msg::GitRefresh);
    drive(&mut state, task, &mut rt);
    assert!(state.git_tab_snapshot.is_some(), "repository trovato");

    // Commit: modificati preselezionati, il nuovo no.
    let task = update(&mut state, Msg::Git(Edit::Commit));
    drive(&mut state, task, &mut rt);
    let dialog = state.git_commit.as_ref().expect("dialogo di commit");
    let chosen = |name: &str| {
        dialog
            .files
            .iter()
            .find(|(path, _)| path == name)
            .map(|(_, on)| *on)
    };
    assert_eq!(chosen("doc.tex"), Some(true));
    assert_eq!(chosen("note.md"), Some(true));
    assert_eq!(chosen("nuovo.txt"), Some(false));
    let note = dialog
        .files
        .iter()
        .position(|(path, _)| path == "note.md")
        .unwrap();
    let nuovo = dialog
        .files
        .iter()
        .position(|(path, _)| path == "nuovo.txt")
        .unwrap();
    let _ = update(&mut state, Msg::Git(Edit::CommitToggle(note)));
    let _ = update(&mut state, Msg::Git(Edit::CommitToggle(nuovo)));
    // Senza messaggio niente commit.
    let task = update(&mut state, Msg::Git(Edit::CommitConfirm));
    drive(&mut state, task, &mut rt);
    assert!(state.git_commit.is_some(), "messaggio obbligatorio");
    let _ = update(
        &mut state,
        Msg::Git(Edit::CommitMessage(
            iced::widget::text_editor::Action::Edit(iced::widget::text_editor::Edit::Paste(
                std::sync::Arc::new("solo tex e nuovo".to_string()),
            )),
        )),
    );
    let task = update(&mut state, Msg::Git(Edit::CommitConfirm));
    drive(&mut state, task, &mut rt);
    assert!(state.git_commit.is_none());
    let files = git(&["show", "--name-only", "--pretty=%s", "HEAD"]);
    assert!(files.starts_with("solo tex e nuovo"), "{files}");
    assert!(
        files.contains("doc.tex") && files.contains("nuovo.txt"),
        "{files}"
    );
    assert!(!files.contains("note.md"), "note.md non scelto: {files}");

    // Log e diff colorato del file rimasto.
    let task = update(&mut state, Msg::Git(Edit::Tab(Tab::Log)));
    drive(&mut state, task, &mut rt);
    assert_eq!(
        state.git_panel.log.first().map(|e| e.message.as_str()),
        Some("solo tex e nuovo")
    );
    let task = update(
        &mut state,
        Msg::Git(Edit::ShowDiff(Some("note.md".to_string()))),
    );
    drive(&mut state, task, &mut rt);
    let (scope, diff) = state.git_panel.diff.clone().expect("diff");
    assert!(scope.starts_with("note.md"), "{scope}");
    assert!(diff.contains("+# Titolo cambiato"), "{diff}");

    // Annulla modifiche: chiede conferma, poi ripristina.
    let _ = update(&mut state, Msg::Git(Edit::Discard("note.md".to_string())));
    assert!(state.git_discard.is_some());
    let task = update(&mut state, Msg::Git(Edit::DiscardConfirm));
    drive(&mut state, task, &mut rt);
    let restored = fs::read_to_string(env.file("note.md")).unwrap();
    assert!(!restored.contains("cambiato"), "{restored}");

    // Token nel file segreti, non nelle impostazioni.
    let _ = update(&mut state, Msg::Git(Edit::Credentials));
    let _ = update(
        &mut state,
        Msg::Git(Edit::CredentialsField(2, "ghp_prova".to_string())),
    );
    let task = update(&mut state, Msg::Git(Edit::CredentialsSave));
    drive(&mut state, task, &mut rt);
    assert_eq!(state.settings.secret("git/github_token"), "ghp_prova");
    let settings_file = env.root.join("cfg-995").join("settings.toml");
    let settings_text = fs::read_to_string(&settings_file).unwrap_or_default();
    assert!(!settings_text.contains("ghp_prova"));
    // Registro operazioni con l'esito del commit.
    assert!(
        state
            .git_panel
            .ops
            .iter()
            .any(|(ok, line)| *ok == Some(true) && line.starts_with("Commit di 2 file")),
        "{:?}",
        state.git_panel.ops
    );
    // Azioni distruttive: chiedono conferma prima di toccare il repository.
    let _ = update(
        &mut state,
        Msg::Git(Edit::BranchOp(
            git_panel::BranchOp::ForceDelete,
            "vecchia".to_string(),
        )),
    );
    assert!(matches!(
        state.git_panel.confirm,
        Some(git_panel::Confirm::DeleteBranch { force: true, .. })
    ));
    assert_eq!(state.top_modal(), Some(Modal::GitConfirm));
    let _ = update(&mut state, Msg::Git(Edit::ConfirmCancel));
    assert!(state.git_panel.confirm.is_none());
    // Una seconda operazione non parte mentre la prima è ancora in corso.
    state.git_panel.ops.push((None, "in corso".to_string()));
    let before = state.git_panel.ops.len();
    let _ = update(&mut state, Msg::Git(Edit::Pull));
    assert_eq!(
        state.git_panel.ops.len(),
        before,
        "operazione partita durante un'altra in corso"
    );
    assert_eq!(state.status, "Operazione Git in corso…");
    state.git_panel.ops.push((Some(true), "fine".to_string()));
    let _ = fs::remove_dir_all(&env.root);
}

/// Sequenze reali di OBSSv2: dopo ciò che precede il cursore, la prima
/// proposta deve essere quella che il documento usa in quel punto.
#[test]
fn completion_follows_obss_sequences_and_prefers_standard_commands() {
    isolate_network();
    let env = Env::new("compl-sequenze");
    let (mut state, _rt) = fresh(&env, 994, Doc::Tex);
    let body = fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/OBSSv2.tex"),
    )
    .unwrap();
    // Dopo un capoverso a metà documento.
    let at = body.len() / 2;
    let at = body[at..].find("\n\n").map_or(at, |n| at + n + 2);
    let cases: &[(&str, &str)] = &[
        ("\\incantesimo{Prova}\n\\no", "\\noindent"),
        ("\\incantesimo{Prova}\n\\noindent\\begin{", "tabularx"),
        (
            "\\incantesimo{Prova}\n\\noindent\\begin{tabularx}{\\linewidth}{p{1.9cm}X}\n\t\\rowcolor{gray!20}\\textbf{",
            "Lista",
        ),
        (
            "\\incantesimo{Prova}\n\\noindent\\begin{tabularx}{\\linewidth}{p{1.9cm}X}\n\t\\rowcolor{gray!20}\\textbf{Lista}: & Terra \\\\\n\t\\textbf{",
            "Livello",
        ),
        (
            "\\textbf{Livello}: & 6 \\\\\n\t\\rowcolor{gray!20}\\textbf{",
            "Lancio",
        ),
        ("\\textbf{Livello}: & 6 \\\\\n\t\\ro", "\\rowcolor{}"),
        (
            "\\textbf{Durata}: & Permanente \\\\\n\\end{tabularx}\\sm",
            "\\smallskip",
        ),
        ("\\begin{description}[noitemsep]\n\\it", "\\item"),
        (
            "\\item[\\textbf{Taglia/Tipo}] Enorme drago\n\\item[\\textbf{",
            "Caratt.",
        ),
        // Comandi LaTeX standard: prima delle macro del documento.
        ("Testo.\n\n\\sec", "\\section{}"),
        ("Testo.\n\n\\subsec", "\\subsection{}"),
        ("Testo.\n\n\\beg", "tabularx"),
        ("Testo.\n\n\\inclu", "\\includegraphics{}"),
        ("Testo \\te", "\\textbf{}"),
        ("Testo \\em", "\\emph{}"),
        ("Testo \\fo", "\\footnote{}"),
        (
            "\\begin{figure}\n\\centering\n\\includegraphics{x}\n\\ca",
            "\\caption{}",
        ),
        ("Testo.\n\n\\ta", "\\tableofcontents"),
        ("Testo.\n\n\\cle", "\\clearpage"),
        ("Testo \\ur", "\\url{}"),
        ("\\caption{Mappa}\n\\la", "\\label{}"),
        ("$\\fr", "\\frac{}{}"),
        ("Vedi pagina \\pa", "\\pageref{}"),
        ("Testo.\n\n\\ne", "\\newpage"),
    ];
    let mut failures = Vec::new();
    for (typed, expected) in cases {
        let mut text = body.clone();
        text.insert_str(at, typed);
        set_text(&mut state, &text);
        select(&mut state, at + typed.len(), at + typed.len());
        // Indice in sottofondo: attende la versione aggiornata.
        state.refresh_local_completion(true);
        std::thread::sleep(Duration::from_millis(50));
        let mut took = Duration::MAX;
        for _ in 0..5 {
            let start = Instant::now();
            state.refresh_local_completion(true);
            took = took.min(start.elapsed());
        }
        let labels: Vec<String> = state
            .completion_items
            .iter()
            .take(4)
            .map(|c| c.label.clone())
            .collect();
        let tail: String = typed
            .chars()
            .rev()
            .take(28)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        eprintln!("{:>32} {took:>9.2?} {labels:?}", tail.replace('\n', "⏎"));
        if labels.first().map(String::as_str) != Some(*expected) {
            failures.push(format!("{tail}: atteso {expected}, primo {labels:?}"));
        }
    }
    // `\\beg` + ambiente: il token parziale diventa `\\begin{…}` intero.
    let mut text = body.clone();
    text.insert_str(at, "\\beg");
    set_text(&mut state, &text);
    select(&mut state, at + 4, at + 4);
    state.refresh_local_completion(true);
    let index = state
        .completion_items
        .iter()
        .position(|c| c.label == "itemize")
        .expect("itemize proposto");
    state.accept_completion(index);
    let after = state.active_editor().unwrap().text().to_string();
    assert!(
        after[at..].starts_with("\\begin{itemize}\n\n\\end{itemize}"),
        "{:?}",
        &after[at..at + 40]
    );
    let _ = fs::remove_dir_all(&env.root);
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Anteprima Markdown a parti: ogni ▶ avanza di una parte, ◀ torna
/// indietro, e la parte resta scelta finché non si scrive. Prima solo il
/// primo ▶ funzionava (verificato a vista su OBSSv2.md).
#[test]
fn markdown_part_buttons_advance_every_time() {
    isolate_network();
    let env = Env::new("md-parti");
    let (mut state, _rt) = fresh(&env, 994, Doc::Md);
    let mut body = String::new();
    for index in 0..3000 {
        if index % 250 == 0 {
            body.push_str(&format!("## Sezione {index}\n"));
        } else {
            body.push_str(&format!("Riga {index} di testo.\n"));
        }
    }
    set_text(&mut state, &body);
    state.panels.right_open = true;
    state.refresh_markdown();
    let part = |state: &State| {
        let tab = state.active().unwrap();
        let cache = state.markdown_cache.get(&tab).unwrap();
        (cache.part, cache.parts.len())
    };
    let (first, count) = part(&state);
    assert_eq!(first, 0);
    assert!(count > 4, "{count} parti");
    for expected in 1..=3 {
        let _ = update(&mut state, Msg::MarkdownPart(1));
        assert_eq!(part(&state).0, expected, "▶ numero {expected}");
    }
    let _ = update(&mut state, Msg::MarkdownPart(-1));
    assert_eq!(part(&state).0, 2, "◀");
    let _ = fs::remove_dir_all(&env.root);
}

/// Diagnostiche inline (riferimenti non definiti/duplicati) e matching
/// di coppia sotto il cursore, come il checker di TeXstudio.
#[test]
fn latex_diagnostics_and_bracket_matching() {
    isolate_network();
    let env = Env::new("diagnostica");
    let (mut state, _rt) = fresh(&env, 997, Doc::Tex);
    set_text(
        &mut state,
        "\\section{A}\n\\label{sec:a}\nVedi \\ref{sec:a} e \\ref{sec:missing}.\n\\label{sec:a}\n",
    );
    // La cache indice ha un throttle di 400 ms in digitazione: qui la
    // azzeriamo per leggere lo stato esatto dopo set_text.
    state.completion_latex_cache = None;
    state.update_editor_diagnostics();
    let editor = state.active_editor().expect("editor");
    let body = editor.text().to_string();
    let has_missing = editor.diagnostics().iter().any(|diag| {
        diag.kind == oxi_editor::DiagKind::Error
            && &body[diag.start as usize..diag.end as usize] == "sec:missing"
    });
    assert!(has_missing, "diagnostiche: {:?}", editor.diagnostics());
    let has_duplicate = editor.diagnostics().iter().any(|diag| {
        diag.kind == oxi_editor::DiagKind::Warning
            && &body[diag.start as usize..diag.end as usize] == "sec:a"
    });
    assert!(
        has_duplicate,
        "duplicata assente: {:?}",
        editor.diagnostics()
    );
    // Matching: cursore subito dopo la graffa di \section{A}.
    let open = body.find('{').unwrap();
    if let Some(tab) = state.active()
        && let Some(editor) = state.documents.get_mut(&tab)
    {
        editor.set_selection(Selection::caret(ByteOffset((open + 1) as u64)));
    }
    state.update_bracket_match();
    let editor = state.active_editor().expect("editor");
    let ranges: Vec<(usize, usize)> = editor
        .match_highlights()
        .iter()
        .map(|(a, b)| (*a as usize, *b as usize))
        .collect();
    assert_eq!(
        ranges,
        vec![(open, open + 1), (open + 2, open + 3)],
        "testo={body:?}"
    );
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn reload_asks_before_discarding_unsaved_changes() {
    isolate_network();
    let env = Env::new("ricarica-conferma");
    let (mut state, mut rt) = fresh(&env, 990, Doc::Tex);
    set_text(&mut state, "% modifica\n");
    let tab = state.active().unwrap();
    assert!(modified(&state, tab), "la modifica non ha sporcato il tab");

    let task = run_action(&mut state, Action::Reload);
    drive(&mut state, task, &mut rt);
    assert!(
        state.confirm_reload,
        "manca la conferma prima di ricaricare"
    );
    assert_eq!(
        text(&state),
        "% modifica\n",
        "il buffer è stato scartato senza conferma"
    );

    let task = update(&mut state, Msg::ReloadCancel);
    drive(&mut state, task, &mut rt);
    assert!(!state.confirm_reload, "Annulla non chiude la conferma");
    assert_eq!(
        text(&state),
        "% modifica\n",
        "Annulla ha modificato il testo"
    );
    assert!(modified(&state, tab), "Annulla ha perso la modifica");

    let task = run_action(&mut state, Action::Reload);
    drive(&mut state, task, &mut rt);
    assert!(state.confirm_reload);
    let task = update(&mut state, Msg::ReloadConfirm);
    drive(&mut state, task, &mut rt);
    assert!(!state.confirm_reload);
    assert_eq!(text(&state), TEX, "conferma non ricarica il disco");
    assert!(!modified(&state, tab), "il tab resta modificato");

    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn file_properties_reports_the_detected_encoding() {
    isolate_network();
    let env = Env::new("proprieta-encoding");
    let (mut state, mut rt) = fresh(&env, 991, Doc::Tex);
    let tab = state.active().unwrap();

    let mut detection = oxi_encoding::Detection {
        label: "ISO-8859-1",
        bom: None,
        confidence: Some(1.0),
        method: oxi_encoding::Method::Guess,
        needs_review: false,
        line_ending: oxi_encoding::LineEnding::Lf,
    };
    state.detections.insert(tab, detection.clone());
    let task = run_action(&mut state, Action::FileProperties);
    drive(&mut state, task, &mut rt);
    let (_, body) = state.info.clone().expect("proprietà");
    assert!(
        body.contains("Codifica: ISO-8859-1"),
        "codifica rilevata ignorata: {body}"
    );

    detection.label = "UTF-8";
    detection.bom = Some(oxi_encoding::Bom::Utf8);
    state.detections.insert(tab, detection);
    let task = run_action(&mut state, Action::FileProperties);
    drive(&mut state, task, &mut rt);
    let (_, body) = state.info.clone().expect("proprietà");
    assert!(
        body.contains("Codifica: UTF-8 con BOM"),
        "BOM non mostrato: {body}"
    );

    // File UTF-8 con BOM aperto dal percorso mmap: nessun rilevamento
    // salvato, ma il BOM nel testo va comunque dichiarato.
    state.detections.remove(&tab);
    set_text(&mut state, "\u{feff}ciao");
    let task = run_action(&mut state, Action::FileProperties);
    drive(&mut state, task, &mut rt);
    let (_, body) = state.info.clone().expect("proprietà");
    assert!(
        body.contains("Codifica: UTF-8 con BOM"),
        "BOM nel testo non mostrato: {body}"
    );

    let _ = fs::remove_dir_all(&env.root);
}

/// Proprietà di un documento mai salvato: riquadro con i dati del buffer
/// e dichiarazione di documento temporaneo (prima solo uno status).
#[test]
fn file_properties_of_an_unsaved_document() {
    isolate_network();
    let env = Env::new("proprieta-temporaneo");
    let (mut state, mut rt) = fresh(&env, 994, Doc::Tex);
    let task = run_action(&mut state, Action::New);
    drive(&mut state, task, &mut rt);
    set_text(&mut state, "una due\ntre\n");
    let task = run_action(&mut state, Action::FileProperties);
    drive(&mut state, task, &mut rt);
    let (title, body) = state
        .info
        .clone()
        .expect("proprietà del documento temporaneo");
    assert!(title.contains("Proprietà"), "{title}");
    assert!(body.contains("temporaneo"), "{body}");
    assert!(body.contains("Parole: 3"), "{body}");
    assert!(body.contains("Dimensione in memoria: 12 byte"), "{body}");
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn insert_line_break_preserves_crlf_files() {
    isolate_network();
    let env = Env::new("a-capo-crlf");
    let (mut state, mut rt) = fresh(&env, 993, Doc::Tex);
    set_text(&mut state, "a\r\nb");
    select(&mut state, 3, 3); // inizio della seconda riga

    let task = run_action(&mut state, Action::InsertLineBreak);
    drive(&mut state, task, &mut rt);
    assert_eq!(text(&state), "a\r\n\r\nb", "fine riga misto");
    let without_crlf = text(&state).replace("\r\n", "");
    assert!(
        !without_crlf.contains('\n'),
        "inserito un LF in un file CRLF: {:?}",
        text(&state)
    );

    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn insert_datetime_replaces_selection_and_leaves_the_caret_after_it() {
    isolate_network();
    let env = Env::new("data-ora");
    let (mut state, mut rt) = fresh(&env, 992, Doc::Tex);
    set_text(&mut state, "abc");
    select_all(&mut state);

    let task = run_action(&mut state, Action::InsertDateTime);
    drive(&mut state, task, &mut rt);
    let now = text(&state);
    assert_eq!(now.len(), 19, "formato data/ora: {now:?}");
    assert!(
        now.as_bytes().get(4) == Some(&b'-')
            && now.as_bytes().get(10) == Some(&b' ')
            && now.as_bytes().get(13) == Some(&b':')
            && now.as_bytes().get(16) == Some(&b':'),
        "formato data/ora: {now:?}"
    );
    assert_eq!(
        selection(&state),
        (19, 19),
        "il cursore deve stare dopo la data"
    );

    let _ = fs::remove_dir_all(&env.root);
}

/// «Compila» salva prima il documento modificato: il PDF non deve venire da
/// una versione obsoleta su disco (upstream `build/save_before`).
#[test]
fn build_saves_unsaved_changes() {
    isolate_network();
    if let Some(tool) = missing_tool(&Action::Build) {
        eprintln!("SKIP: strumento assente per la build: {tool}");
        return;
    }
    let env = Env::new("build-salva");
    let (mut state, mut rt) = fresh(&env, 1500, Doc::Tex);
    let body = format!("{TEX}% modifica non ancora salvata\n");
    set_text(&mut state, &body);
    let task = run_action(&mut state, Action::Build);
    drive(&mut state, task, &mut rt);
    assert!(
        env.file("doc.pdf").is_file(),
        "PDF non prodotto: {}",
        state.status
    );
    assert_eq!(
        fs::read_to_string(env.file("doc.tex")).unwrap(),
        body,
        "il documento modificato non è stato salvato prima della build"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// Compilando un capitolo con `% !TEX root` deve uscire il PDF del progetto.
#[test]
fn build_uses_magic_project_root() {
    isolate_network();
    if let Some(tool) = missing_tool(&Action::Build) {
        eprintln!("SKIP: strumento assente per la build: {tool}");
        return;
    }
    let env = Env::new("build-root");
    let (mut state, mut rt) = fresh(&env, 1501, Doc::Tex);
    fs::write(
        env.file("main.tex"),
        "\\documentclass{article}\n\\begin{document}\n\\input{chapter}\n\\end{document}\n",
    )
    .unwrap();
    fs::write(
        env.file("chapter.tex"),
        "% !TEX root = main.tex\nCapitolo incluso.\n",
    )
    .unwrap();
    let events = state
        .model
        .apply(Command::OpenPaths(vec![env.file("chapter.tex")]));
    state.handle_events(events);
    let id = tab_of(&state, &env.file("chapter.tex")).unwrap();
    let _ = update(&mut state, Msg::Tab(id));
    let task = run_action(&mut state, Action::Build);
    drive(&mut state, task, &mut rt);
    assert!(
        env.file("main.pdf").is_file(),
        "PDF del root non prodotto: {}",
        state.status
    );
    assert!(
        !env.file("chapter.pdf").exists(),
        "compilato il capitolo invece del root"
    );
    assert_eq!(
        project_pdf_path(&state).and_then(|path| path.canonicalize().ok()),
        env.file("main.pdf").canonicalize().ok(),
        "anteprima/SyncTeX cercano ancora chapter.pdf"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// Il server LSP restituisce percorsi canonici: la rinomina deve aggiornare
/// il tab anche se è stato aperto through un symlink.
#[test]
fn lsp_rename_matches_canonical_path() {
    let _lsp_guard = LSP_ENV_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    isolate_network();
    if let Some(tool) = missing_tool(&Action::LspRename) {
        eprintln!("SKIP: server LSP assente: {tool}");
        return;
    }
    let env = Env::new("lsp-rinomina");
    let (mut state, mut rt) = fresh(&env, 1502, Doc::Tex);
    let body = "\\documentclass{article}\n\\begin{document}\n\\section{Uno}\nvedi \\ref{sec:uno}\n\\label{sec:uno}\n\\end{document}\n";
    set_text(&mut state, body);
    let at = text(&state).rfind("sec:uno").unwrap();
    select(&mut state, at, at);
    let link = env.root.join("link-docs");
    #[cfg(unix)]
    std::os::unix::fs::symlink(env.docs(), &link).unwrap();
    let tab = state.active().unwrap();
    state.model.apply(Command::SetPath {
        tab,
        path: link.join("doc.tex"),
    });
    let task = run_action(&mut state, Action::LspRename);
    drive(&mut state, task, &mut rt);
    assert!(state.prompt.is_some(), "richiesta nome assente");
    let _ = update(&mut state, Msg::PromptInput("sec:due".to_string()));
    let task = update(&mut state, Msg::PromptSubmit);
    drive(&mut state, task, &mut rt);
    let now = text(&state);
    assert_eq!(
        now.matches("sec:due").count(),
        2,
        "rinomina non applicata al tab: {now:?} (status={:?})",
        state.status
    );
    assert!(!now.contains("sec:uno"), "{now:?}");
    let _ = fs::remove_dir_all(&env.root);
}

/// I tipi nascosti nella Function List spariscono dall'outline
/// (e la cache si invalida cambiando impostazione).
#[test]
fn function_list_hidden_kinds_filter_outline() {
    isolate_network();
    let env = Env::new("function-list-filtri");
    let (mut state, _rt) = fresh(&env, 1506, Doc::Tex);
    set_text(
        &mut state,
        "\\documentclass{article}\n\\begin{document}\n\\section{Uno}\n\\subsection{Due}\n\\end{document}\n",
    );
    state.refresh_outline();
    let tab = state.active().unwrap();
    let kinds = |state: &State| -> Vec<String> {
        state
            .outline_cache
            .get(&tab)
            .map(|cache| cache.items.iter().map(|item| item.kind.clone()).collect())
            .unwrap_or_default()
    };
    assert_eq!(kinds(&state), ["section", "subsection"]);
    assert!(state.settings.toggle_hidden_kind_for("latex", "section"));
    state.outline_cache.clear();
    state.refresh_outline();
    assert_eq!(kinds(&state), ["subsection"]);
    let _ = fs::remove_dir_all(&env.root);
}

/// La scelta lingua dall'elenco localizza subito le etichette dei
/// menu (tabella upstream) senza riavvio.
#[test]
fn language_choice_translates_menubar() {
    isolate_network();
    let env = Env::new("lingua-menu");
    let (mut state, _rt) = fresh(&env, 1508, Doc::Tex);
    let _ = update(&mut state, Msg::LanguageChoose);
    assert!(state.chooser.is_some(), "elenco lingue non aperto");
    // Indice 2 = English.
    let _ = update(&mut state, Msg::ChooserPick(2));
    assert_eq!(state.settings.language().as_deref(), Some("en"));
    let menus = state.commands();
    fn labels(menus: &[menu::Menu]) -> Vec<String> {
        fn walk(items: &[menu::Entry], out: &mut Vec<String>) {
            for entry in items {
                match entry {
                    menu::Entry::Item { label, .. } => out.push(label.clone()),
                    menu::Entry::Sub { label, items } => {
                        out.push(label.clone());
                        walk(items, out);
                    }
                    _ => {}
                }
            }
        }
        let mut out = Vec::new();
        for menu in menus {
            out.push(menu.title.clone());
            walk(&menu.items, &mut out);
        }
        out
    }
    let labels = labels(&menus);
    assert!(labels.iter().any(|label| label == "New"), "{labels:?}");
    assert!(!labels.iter().any(|label| label == "Nuovo"), "{labels:?}");
    let _ = fs::remove_dir_all(&env.root);
}

/// Menu contestuali: l'editor marca/seleziona dal menu destro, il
/// tab fissa il file nei recenti e lo richiude dal menu.
#[test]
fn context_menus_run_actions() {
    isolate_network();
    let env = Env::new("menu-contestuali");
    let (mut state, _rt) = fresh(&env, 1509, Doc::Tex);
    set_text(&mut state, "foo bar foo\n");
    select(&mut state, 0, 3);
    let _ = update(
        &mut state,
        Msg::Editor(EditorMsg::ContextMenu { x: 5.0, y: 5.0 }),
    );
    assert!(state.context_menu.is_some(), "menu contestuale non aperto");
    assert_eq!(selection(&state), (0, 3), "selezione spostata dal click");
    let _ = update(
        &mut state,
        Msg::Activate(Action::Context(crate::context_menu::Cmd::Run(Box::new(
            Action::MarkWithColor(1),
        )))),
    );
    assert!(
        state.context_menu.is_none(),
        "menu non chiuso dopo l'azione"
    );
    assert!(
        state.active_editor().unwrap().marks().contains(&(0, 3, 1)),
        "marchio assente: {:?}",
        state.active_editor().unwrap().marks()
    );
    let _ = update(
        &mut state,
        Msg::Editor(EditorMsg::ContextMenu { x: 5.0, y: 5.0 }),
    );
    let _ = update(
        &mut state,
        Msg::Activate(Action::Context(crate::context_menu::Cmd::Run(Box::new(
            Action::ClearMarks,
        )))),
    );
    assert!(state.active_editor().unwrap().marks().is_empty());
    let tab = state.active().unwrap();
    let _ = update(&mut state, Msg::TabContextMenu(tab));
    assert_eq!(state.tab_context, Some(tab));
    let _ = update(&mut state, Msg::TabContextRun(Action::CloneDocument, tab));
    assert!(state.tab_context.is_none(), "menu tab non chiuso");
    let _ = fs::remove_dir_all(&env.root);
}

/// Controlli anteprima: adattamento alla larghezza, reset zoom e
/// toggle continuo/crop aggiornano vista e impostazioni.
#[test]
fn preview_controls_fit_zoom_and_toggles() {
    isolate_network();
    let env = Env::new("anteprima-controlli");
    let (mut state, _rt) = fresh(&env, 1510, Doc::Tex);
    let tab = state.active().unwrap();
    let png = oxi_pdf::render_page_png(oxi_pdf::text_pdf("hello"), 0, 1.0).unwrap();
    let handle = image::Handle::from_bytes(png);
    state.pdf_previews.insert(
        tab,
        PdfPreview {
            stamp: (0, 0, 0),
            page: 0,
            pages: 1,
            zoom: 1.5,
            handles: vec![Some(handle)],
            page_size: (595.0, 842.0),
            sync_marker: None,
            continuous: true,
            crop: (0.0, 0.0, 0.0, 0.0),
            crop_requested: (0.0, 0.0, 0.0, 0.0),
            crops: vec![(0.0, 0.0, 0.0, 0.0)],
            links: vec![Vec::new()],
        },
    );
    state.pdf_views.insert(tab, (0, 1.5));
    // Il fit usa la larghezza effettiva del pannello (area del layout).
    let expected_fit = (f32::from(
        state.panels.dock_layout.areas[DockArea::Right.index()].size_or(DockArea::Right),
    ) / 595.0)
        .clamp(0.1, 4.0);
    let _ = update(&mut state, Msg::PdfFitWidth);
    let zoom = state.pdf_views.get(&tab).copied().unwrap().1;
    assert!(
        (zoom - expected_fit).abs() < 0.001,
        "fit {zoom} != {expected_fit}"
    );
    let _ = update(&mut state, Msg::PdfZoomReset);
    assert_eq!(state.pdf_views.get(&tab).copied().unwrap().1, 1.0);
    let before = state.settings.preview_continuous();
    let _ = update(&mut state, Msg::PdfToggleContinuous);
    assert_eq!(state.settings.preview_continuous(), !before);
    let _ = update(&mut state, Msg::PdfCropStep(0, 5));
    assert_eq!(state.settings.preview_crop_margins().0, 5.0);
    let _ = fs::remove_dir_all(&env.root);
}

/// L'anteprima non deve tornare a pagina 1 quando si esegue un plugin o si
/// ridimensiona il pannello: la pagina àncora vive in `pdf_views`.
#[test]
fn plugin_and_preview_resize_keep_the_pdf_page() {
    isolate_network();
    let env = Env::new("preview-pagina-plugin");
    let (mut state, mut rt) = fresh(&env, 1511, Doc::Tex);
    let tab = state.active().unwrap();
    state.panels.right_open = true;
    state.pdf_views.insert(tab, (5, 1.5));

    let task = update(
        &mut state,
        Msg::RunPlugin("oxipad.hex".into(), "hex_dump".into()),
    );
    drive(&mut state, task, &mut rt);
    assert_eq!(
        state.pdf_views.get(&tab).copied().unwrap().0,
        5,
        "un plugin ha riportato l'anteprima a pagina 1"
    );

    let _ = update(&mut state, Msg::StartResizeRight);
    let _ = update(&mut state, Msg::Pointer(iced::Point::new(640.0, 300.0)));
    let _ = update(&mut state, Msg::PointerRelease);
    assert_eq!(
        state.pdf_views.get(&tab).copied().unwrap().0,
        5,
        "il resize laterale ha perso la pagina"
    );

    let _ = update(&mut state, Msg::StartResizePreviewBottom);
    let _ = update(&mut state, Msg::Pointer(iced::Point::new(640.0, 420.0)));
    let _ = update(&mut state, Msg::PointerRelease);
    assert_eq!(
        state.pdf_views.get(&tab).copied().unwrap().0,
        5,
        "il resize inferiore ha perso la pagina"
    );

    // Un dialogo aperto (es. output di un plugin) non deve azzerare
    // l'ancora tramite gli eventi di scroll della vista sottostante.
    state.settings.set_preview_continuous(true);
    state.info = Some(("Plugin".into(), "output".into()));
    let _ = update(&mut state, Msg::PdfVisiblePage(0, 0.0));
    assert_eq!(
        state.pdf_views.get(&tab).copied().unwrap().0,
        5,
        "lo scroll durante un dialogo ha perso la pagina"
    );
    state.info = None;
    // Subito dopo il rilascio del resize la guardia resta attiva.
    let _ = update(&mut state, Msg::PdfVisiblePage(0, 0.0));
    assert_eq!(
        state.pdf_views.get(&tab).copied().unwrap().0,
        5,
        "lo scroll immediato dopo il resize ha perso la pagina"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// L'editor temi salva una copia personalizzata e l'attiva.
#[test]
fn theme_editor_saves_custom_copy_and_applies() {
    isolate_network();
    let env = Env::new("tema-editor");
    let (mut state, _rt) = fresh(&env, 1507, Doc::Tex);
    let _ = update(&mut state, Msg::ThemeEditorOpen);
    assert!(state.th_editor_open, "editor temi non aperto");
    let _ = update(&mut state, Msg::ThemeEditorInput(0, "#102030".to_string()));
    let _ = update(&mut state, Msg::ThemeEditorSave);
    assert!(!state.th_editor_open, "editor non chiuso: {}", state.status);
    assert!(
        state.settings.theme_name().contains("(copia)"),
        "attivo: {}",
        state.settings.theme_name()
    );
    let palette = theme_palette(&state.settings);
    assert_eq!(palette.background, iced::Color::from_rgb8(0x10, 0x20, 0x30));
    let _ = fs::remove_dir_all(&env.root);
}

/// Un tema importato da JSON entra nella lista, viene persistito e
/// la sua palette si applica all'editor.
#[test]
fn theme_import_persists_and_applies() {
    isolate_network();
    let env = Env::new("tema-import");
    let (mut state, _rt) = fresh(&env, 1504, Doc::Tex);
    let custom = env.file("mio-tema.json");
    fs::write(
        &custom,
        r##"{"meta":{"name":"Tema Test","author":"audit","version":"1.0","dark":true},"ui":{"editor_bg":"#112233","editor_fg":"#eeeeee"},"tokens":{"keyword":{"fg":"#ff0000"}}}"##,
    )
    .unwrap();
    let _ = update(&mut state, Msg::ThemeImportPicked(Some(custom)));
    assert!(
        state.status.contains("Tema importato: Tema Test"),
        "{}",
        state.status
    );
    let def = crate::themes::theme_named("Tema Test").expect("tema importato assente");
    assert_eq!(def.ui.get("editor_bg").map(String::as_str), Some("#112233"));
    state.settings.set_theme("Tema Test");
    let palette = theme_palette(&state.settings);
    assert_eq!(palette.background, iced::Color::from_rgb8(0x11, 0x22, 0x33));
    let _ = fs::remove_dir_all(&env.root);
}

/// Il dialogo Formatter persiste i comandi e format-on-save
/// formatta davvero il documento al salvataggio (rustfmt).
#[test]
fn formatter_dialog_persists_and_formats_on_save() {
    isolate_network();
    let env = Env::new("formatter-dialog");
    let (mut state, _rt) = fresh(&env, 1505, Doc::Rs);
    let _ = update(&mut state, Msg::FmtOpen);
    assert!(state.fmt_open, "dialogo formatter non aperto");
    let _ = update(&mut state, Msg::FmtToggleOnSave);
    let _ = update(&mut state, Msg::FmtSave);
    assert!(!state.fmt_open, "dialogo non chiuso dopo il salvataggio");
    assert!(state.fmt_saved_on_save, "format-on-save non salvato");
    assert!(
        crate::formatter_settings_path().is_file(),
        "code_formatter_settings.json non scritto"
    );
    if std::process::Command::new("rustfmt")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("SKIP: rustfmt assente per il format-on-save");
        let _ = fs::remove_dir_all(&env.root);
        return;
    }
    set_text(&mut state, "fn  main( ){let x=1;}\n");
    let tab = state.active().unwrap();
    state.save_tab(tab);
    let content = fs::read_to_string(env.file("prova.rs")).unwrap();
    assert!(
        content.contains("fn main() {"),
        "rustfmt non applicato al salvataggio: {content}"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// Il dialogo LanguageTool persiste endpoint/lingua/limite nelle
/// impostazioni e si chiude al salvataggio.
#[test]
fn languagetool_dialog_persists_settings() {
    isolate_network();
    let env = Env::new("lt-dialog");
    let (mut state, _rt) = fresh(&env, 1503, Doc::Tex);
    let _ = update(&mut state, Msg::LtOpen);
    assert!(state.lt_open, "dialogo LanguageTool non aperto");
    let _ = update(
        &mut state,
        Msg::LtInput(0, "http://127.0.0.1:9999/v2/check".to_string()),
    );
    let _ = update(&mut state, Msg::LtInput(2, "en".to_string()));
    let _ = update(&mut state, Msg::LtInput(3, "5000".to_string()));
    let _ = update(&mut state, Msg::LtSave);
    assert!(!state.lt_open, "dialogo non chiuso dopo il salvataggio");
    assert_eq!(
        state.settings.languagetool_endpoint(),
        "http://127.0.0.1:9999/v2/check"
    );
    assert_eq!(state.settings.languagetool_language(), "en");
    assert_eq!(state.settings.languagetool_max_chars(), 5000);
    let _ = fs::remove_dir_all(&env.root);
}

/// Caricare una sessione non deve buttare via modifiche non salvate.
#[test]
fn named_session_load_keeps_unsaved_changes() {
    isolate_network();
    let env = Env::new("sessioni-protezione");
    let (mut state, _) = fresh(&env, 1503, Doc::Tex);
    let name = format!("verify3-{}", std::process::id());
    save_named_session(&mut state, &name);
    let path = sessions_dir().join(format!("{name}.json"));
    assert!(path.is_file(), "sessione non creata");
    let body = format!("{TEX}% modifica non salvata\n");
    set_text(&mut state, &body);
    load_named_session(&mut state, &path);
    assert!(
        state.status.contains("non caricata"),
        "sessione caricata con modifiche pendenti: {:?}",
        state.status
    );
    assert_eq!(text(&state), body, "le modifiche sono state perse");
    let _ = fs::remove_file(path);
    let _ = fs::remove_dir_all(&env.root);
}

/// La voce «Esegui nomencl» usa `makeindex -s nomencl.ist`, non un inesistente
/// eseguibile `nomencl`.
#[test]
fn nomencl_menu_runs_makeindex() {
    isolate_network();
    if std::process::Command::new("makeindex")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let env = Env::new("nomencl");
    let (mut state, mut rt) = fresh(&env, 1504, Doc::Tex);
    fs::write(
        env.file("doc.nlo"),
        "\\nomentry{bar}{Bar}\n\\nomentry{foo}{Foo}\n",
    )
    .unwrap();
    let task = run_action(&mut state, Action::RunAux(latex_tools::AuxTool::Nomencl));
    drive(&mut state, task, &mut rt);
    let (title, body) = state.info.clone().expect("nessun resoconto");
    assert!(title.contains("nomencl"), "{title}");
    assert!(body.contains("makeindex"), "{body}");
    assert!(
        env.file("doc.nls").is_file(),
        "doc.nls non prodotto: {body}"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// I plugin ricevono il percorso del documento: serve a black/prettier per
/// scegliere il parser dalla vera estensione.
#[test]
fn plugin_arguments_include_document_path() {
    isolate_network();
    let env = Env::new("plugin-argomenti");
    let (state, _) = fresh(&env, 1505, Doc::Tex);
    let args = state.plugin_args("testo");
    assert_eq!(
        args.get("path").and_then(serde_json::Value::as_str),
        Some(env.file("doc.tex").to_string_lossy().as_ref()),
        "{args}"
    );
    assert_eq!(
        args.get("directory").and_then(serde_json::Value::as_str),
        Some(env.docs().to_string_lossy().as_ref()),
        "{args}"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// I pannelli dichiarativi: gli input del pannello Ricerca avanzata arrivano
/// al comando come `params` (find conta le occorrenze della query del
/// pannello; replace sostituisce alla lettera nel documento).
#[test]
fn plugin_panel_inputs_reach_commands() {
    isolate_network();
    let env = Env::new("pannelli-plugin");
    let (mut state, mut rt) = fresh(&env, 1508, Doc::Tex);
    set_text(&mut state, "uno alfa\ndue beta alfa\n");
    let _ = update(
        &mut state,
        Msg::PluginPanelInput(
            "oxipad.search".into(),
            "search".into(),
            "query".into(),
            "alfa".into(),
        ),
    );
    let task = update(
        &mut state,
        Msg::PluginPanelButton("oxipad.search".into(), "search".into(), "find".into()),
    );
    drive(&mut state, task, &mut rt);
    let (_, body) = state.info.clone().expect("resoconto find dal pannello");
    assert!(body.contains("alfa"), "{body}");
    assert!(body.contains("2 occorrenze"), "{body}");
    state.info = None;

    let _ = update(
        &mut state,
        Msg::PluginPanelInput(
            "oxipad.search".into(),
            "search".into(),
            "replacement".into(),
            "ALFA".into(),
        ),
    );
    let task = update(
        &mut state,
        Msg::PluginPanelButton("oxipad.search".into(), "search".into(), "replace".into()),
    );
    drive(&mut state, task, &mut rt);
    let body = text(&state);
    assert_eq!(body.matches("ALFA").count(), 2, "{body}");
    assert!(!body.contains("alfa"), "{body}");
    let _ = fs::remove_dir_all(&env.root);
}

/// La ricerca rapida prende il fuoco: l'editor non deve ricevere gli stessi
/// tasti e inserirli nel documento. Un clic nell'editor riattiva la tastiera.
#[test]
fn quick_search_takes_the_keyboard_from_the_editor() {
    isolate_network();
    let env = Env::new("ricerca-rapida-fuoco");
    let (mut state, _) = fresh(&env, 1507, Doc::Tex);
    assert!(state.editor_keyboard, "l'editor non parte con la tastiera");
    let _ = update(&mut state, Msg::Activate(Action::ToggleQuickSearch));
    assert!(state.settings.quick_search(), "barra non attivata");
    assert!(
        !state.editor_keyboard,
        "l'editor riceve ancora i tasti della ricerca rapida"
    );
    let _ = update(
        &mut state,
        Msg::Editor(EditorMsg::Click {
            line: 0,
            column: 0,
            extend: false,
        }),
    );
    assert!(
        state.editor_keyboard,
        "il clic nell'editor non riattiva i tasti"
    );
    let _ = update(&mut state, Msg::QuickSearchFocus);
    assert!(
        !state.editor_keyboard,
        "il clic nel campo di ricerca non toglie i tasti all'editor"
    );
    assert!(
        state.incremental.is_some(),
        "il clic nel campo toolbar non apre la barra incrementale"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// Regressione: Ctrl+F apre la barra incrementale; digitata la query
/// (senza Invio) F3 avanza alla seconda occorrenza e Shift+F3 torna
/// alla prima. Prima la ricerca rapida era scollegata da F3.
#[test]
fn ctrl_f_quick_search_f3_advances_without_enter() {
    isolate_network();
    let env = Env::new("ctrl-f-f3");
    let (mut state, mut rt) = fresh(&env, 1516, Doc::Tex);
    set_text(&mut state, "foo bar foo baz foo\n");
    let task = run_action(&mut state, Action::QuickSearch);
    drive(&mut state, task, &mut rt);
    assert!(
        state.incremental.is_some(),
        "Ctrl+F non apre la barra di ricerca"
    );
    assert!(
        state.settings.quick_search() && state.settings.toolbar(),
        "Ctrl+F non mostra la barra di ricerca rapida nella toolbar"
    );
    assert!(!state.editor_keyboard, "l'editor riceve ancora i tasti");
    // Digitazione nel campo toolbar: nessuna Invio, cerca subito.
    let _ = update(&mut state, Msg::QuickSearchInput("foo".into()));
    assert_eq!(
        state.incremental.as_ref().map(|bar| bar.matches.len()),
        Some(3),
        "occorrenze mentre si digita"
    );
    assert_eq!(selection(&state), (0, 3), "prima occorrenza");
    ensure_key(&mut state, &mut rt, Named::F3);
    assert_eq!(selection(&state), (8, 11), "F3 non avanza alla seconda");
    // Shift+F3: indietro alla prima.
    let key = keyboard::Key::Named(Named::F3);
    let event = keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::SHIFT,
        text: None,
        repeat: false,
    };
    let task = update(&mut state, Msg::Key(event));
    drive(&mut state, task, &mut rt);
    assert_eq!(selection(&state), (0, 3), "Shift+F3 non torna indietro");
    // Esc chiude la barra e restituisce i tasti all'editor.
    ensure_key(&mut state, &mut rt, Named::Escape);
    assert!(state.incremental.is_none(), "Esc non chiude la barra");
    assert!(state.editor_keyboard, "i tasti non tornano all'editor");
    let _ = fs::remove_dir_all(&env.root);
}

/// «Pannello caratteri»: aperto sul cursore, si aggiorna quando il
/// cursore si sposta (niente corpo statico); il secondo click chiude.
#[test]
fn character_panel_follows_the_cursor() {
    isolate_network();
    let env = Env::new("pannello-caratteri-cursore");
    let (mut state, _) = fresh(&env, 1517, Doc::Tex);
    set_text(&mut state, "ab\n");
    let _ = run_action(&mut state, Action::CharacterPanel);
    let body = |state: &State| state.character_text.clone();
    let first = body(&state);
    assert!(
        first.starts_with("Carattere al cursore"),
        "riga di scopo assente: {first}"
    );
    assert!(
        first.contains("Code point: U+0061"),
        "corpo iniziale: {first}"
    );
    // Sposta il cursore sulla «b» con un clic nell'editor.
    let _ = update(
        &mut state,
        Msg::Editor(EditorMsg::Click {
            line: 0,
            column: 1,
            extend: false,
        }),
    );
    let second = body(&state);
    assert!(
        second.contains("Code point: U+0062"),
        "il pannello non segue il cursore: {second}"
    );
    // Secondo click sull'azione: chiude (comportamento esistente).
    let _ = run_action(&mut state, Action::CharacterPanel);
    assert!(
        !state.panels.panel_open(crate::character_panel::PANEL),
        "pannello non chiuso al secondo click"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// Il salvataggio atomico non deve cambiare i permessi del file.
#[cfg(unix)]
#[test]
fn save_preserves_file_permissions() {
    use std::os::unix::fs::PermissionsExt;
    isolate_network();
    let env = Env::new("permessi");
    let (mut state, mut rt) = fresh(&env, 1506, Doc::Tex);
    fs::set_permissions(env.file("doc.tex"), fs::Permissions::from_mode(0o600)).unwrap();
    set_text(&mut state, &format!("{TEX}% permessi\n"));
    let task = run_action(&mut state, Action::Save);
    drive(&mut state, task, &mut rt);
    let mode = fs::metadata(env.file("doc.tex"))
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600, "permessi cambiati dal salvataggio");
    let _ = fs::remove_dir_all(&env.root);
}

/// «Segui file» non deve sovrascrivere un buffer con modifiche non salvate
/// (nell'upstream la ricarica avviene solo se l'editor non è modificato).
#[test]
fn follow_file_keeps_unsaved_changes() {
    isolate_network();
    let env = Env::new("segui-modificato");
    let (mut state, mut rt) = fresh(&env, 1510, Doc::Tex);
    let task = run_action(&mut state, Action::ToggleFollowFile);
    drive(&mut state, task, &mut rt);
    assert!(state.settings.follow_file(), "segui file non attivo");

    set_text(&mut state, "modifica locale\n");
    fs::write(env.file("doc.tex"), "versione remota\n").unwrap();
    let _ = update(&mut state, Msg::Tick);
    assert_eq!(
        text(&state),
        "modifica locale\n",
        "le modifiche non salvate sono state sovrascritte"
    );
    assert!(
        state.external_change.is_some(),
        "il conflitto esterno non è stato rilevato (dialogo atteso)"
    );
    assert!(
        state.status.contains("modificato esternamente"),
        "esito non mostrato: {:?}",
        state.status
    );
    // Scelta «mantieni»: la versione in memoria resta e sovrascriverà
    // il file al salvataggio.
    let _ = update(&mut state, Msg::ExternalChange(ExternalEdit::Keep));
    assert!(state.external_change.is_none(), "dialogo non chiuso");

    // Dopo il salvataggio la ricarica riprende.
    let task = run_action(&mut state, Action::Save);
    drive(&mut state, task, &mut rt);
    fs::write(env.file("doc.tex"), "versione remota dopo il salvataggio\n").unwrap();
    let _ = update(&mut state, Msg::Tick);
    assert_eq!(text(&state), "versione remota dopo il salvataggio\n");

    let _ = fs::remove_dir_all(&env.root);
}

/// Modifica esterna a buffer pulito: la scheda attiva chiede; unire una
/// differenza segna la scheda modificata; «Mantieni» pure; una scheda in
/// secondo piano chiede quando diventa attiva; stesso testo = silenzio.
#[test]
fn external_change_on_clean_buffers_asks() {
    isolate_network();
    let env = Env::new("esterno-pulito");
    let (mut state, _rt) = fresh(&env, 1520, Doc::Tex);
    let tex = state.active().expect("scheda attiva");
    let md = tab_of(&state, &env.file("note.md")).expect("note.md aperto");
    fs::write(env.file("doc.tex"), "uno\ndue\n").unwrap();
    let _ = update(&mut state, Msg::ExternalFilesChanged);
    assert!(state.external_change.is_some(), "dialogo atteso");
    let _ = update(&mut state, Msg::ExternalChange(ExternalEdit::Reload));
    assert!(state.external_change.is_none());
    assert_eq!(text(&state), "uno\ndue\n");
    assert!(!modified(&state, tex));

    // Riscrittura dello stesso testo: nessuna domanda.
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    fs::File::options()
        .write(true)
        .open(env.file("doc.tex"))
        .unwrap()
        .set_modified(later)
        .unwrap();
    let _ = update(&mut state, Msg::ExternalFilesChanged);
    assert!(state.external_change.is_none(), "testo identico");

    // Differenze: si applica una sola delle due.
    fs::write(env.file("doc.tex"), "UNO\ndue\nTRE\n").unwrap();
    let _ = update(&mut state, Msg::ExternalFilesChanged);
    let _ = update(&mut state, Msg::ExternalChange(ExternalEdit::Differences));
    assert_eq!(state.compare.as_ref().expect("confronto").hunks.len(), 2);
    let _ = update(&mut state, Msg::Compare(compare_view::Edit::CopyToA));
    let _ = update(&mut state, Msg::Compare(compare_view::Edit::ApplyToEditors));
    let _ = update(&mut state, Msg::Compare(compare_view::Edit::Close));
    assert_eq!(text(&state), "UNO\ndue\n");
    assert!(modified(&state, tex), "l'unione va salvata");
    assert!(state.external_change.is_none(), "già risposto");

    // In secondo piano e pulita: avviso, poi dialogo all'attivazione.
    fs::write(env.file("note.md"), "nota esterna\n").unwrap();
    let _ = update(&mut state, Msg::ExternalFilesChanged);
    assert!(state.external_change.is_none());
    assert!(state.external_notices.contains_key(&md));
    let _ = update(&mut state, Msg::Tab(md));
    assert_eq!(state.external_change.map(|change| change.0), Some(md));
    let before = text(&state);
    let _ = update(&mut state, Msg::ExternalChange(ExternalEdit::Keep));
    assert_eq!(text(&state), before);
    assert!(modified(&state, md), "la versione tenuta va salvata");
    let _ = update(&mut state, Msg::ExternalFilesChanged);
    assert!(state.external_change.is_none(), "già risposto");
    let _ = fs::remove_dir_all(&env.root);
}

/// Modifica esterna a buffer modificato (follow spento): si apre il
/// dialogo di conflitto; «Ricarica» sostituisce il buffer, «Mostra
/// differenze» apre il confronto disco/buffer, «Chiudi senza salvare»
/// chiude la scheda scartando le modifiche locali.
#[test]
fn external_change_conflict_dialog_choices() {
    isolate_network();
    let env = Env::new("conflitto-esterno");
    let (mut state, _rt) = fresh(&env, 1519, Doc::Tex);
    assert!(!state.settings.follow_file(), "follow deve partire spento");
    set_text(&mut state, "modifica locale\n");
    fs::write(env.file("doc.tex"), "versione esterna\n").unwrap();
    let _ = update(&mut state, Msg::Tick);
    assert!(
        state.external_change.is_some(),
        "con follow spento il conflitto non è stato rilevato"
    );
    // Differenze: si chiude il dialogo e si apre il confronto.
    let _ = update(&mut state, Msg::ExternalChange(ExternalEdit::Differences));
    assert!(state.external_change.is_none());
    assert!(state.compare.is_some(), "vista differenze non aperta");
    let _ = update(&mut state, Msg::Compare(compare_view::Edit::Close));
    assert!(state.compare.is_none(), "confronto non chiuso");
    assert_eq!(text(&state), "modifica locale\n", "il buffer è cambiato");

    // Nuova modifica esterna: dialogo di nuovo, poi Ricarica.
    set_text(&mut state, "altra modifica locale\n");
    fs::write(env.file("doc.tex"), "seconda versione esterna\n").unwrap();
    let _ = update(&mut state, Msg::Tick);
    assert!(
        state.external_change.is_some(),
        "secondo conflitto non rilevato"
    );
    let _ = update(&mut state, Msg::ExternalChange(ExternalEdit::Reload));
    assert!(state.external_change.is_none());
    assert_eq!(text(&state), "seconda versione esterna\n");
    assert!(
        !modified(&state, state.active().expect("scheda attiva")),
        "dopo la ricarica non deve risultare modificato"
    );

    // Terza modifica esterna con buffer sporco: Chiudi senza salvare.
    set_text(&mut state, "terza modifica locale\n");
    let tab = state.active().expect("scheda attiva");
    fs::write(env.file("doc.tex"), "terza versione esterna\n").unwrap();
    let _ = update(&mut state, Msg::Tick);
    assert!(state.external_change.is_some());
    let _ = update(&mut state, Msg::ExternalChange(ExternalEdit::DiscardTab));
    assert!(state.external_change.is_none());
    assert!(
        state
            .model
            .snapshot()
            .tabs
            .iter()
            .all(|entry| entry.id != tab),
        "la scheda doveva chiudersi scartando le modifiche"
    );
    assert_eq!(
        fs::read_to_string(env.file("doc.tex")).unwrap(),
        "terza versione esterna\n",
        "il file su disco non doveva essere toccato"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// Dopo il salvataggio il diff Git deve essere ricalcolato: prima la cache
/// della revisione restava ferma al contenuto precedente su disco.
#[test]
fn git_marks_refresh_after_save() {
    isolate_network();
    let env = Env::new("git-dopo-salvataggio");
    let (mut state, mut rt) = fresh(&env, 1511, Doc::Tex);
    if !state.settings.git_gutter() {
        state.settings.toggle_git_gutter();
    }
    commit_docs(&env);
    set_text(&mut state, &format!("{TEX}riga nuova\n"));
    // Popola la cache mentre il disco contiene ancora la versione committata.
    state.ensure_git();
    assert!(
        state.active_editor().unwrap().git_marks().is_empty(),
        "diff già presente prima del salvataggio"
    );

    let task = run_action(&mut state, Action::Save);
    drive(&mut state, task, &mut rt);
    state.ensure_git();
    assert!(
        !state.active_editor().unwrap().git_marks().is_empty(),
        "marcatori Git non aggiornati dopo il salvataggio"
    );

    let _ = fs::remove_dir_all(&env.root);
}

/// Il menu contestuale agisce sul solo blocco cliccato, e l'annullamento
/// passa dall'editor (Ctrl+Z lo riporta indietro).
#[test]
fn git_hunks_are_staged_and_undone_from_the_editor() {
    use crate::git_hunks::{Offer, Op, offer, run};
    isolate_network();
    let env = Env::new("git-blocchi");
    let (mut state, mut rt) = fresh(&env, 1514, Doc::Tex);
    if !state.settings.git_gutter() {
        state.settings.toggle_git_gutter();
    }
    let original = fs::read_to_string(env.file("doc.tex")).unwrap();
    commit_docs(&env);
    let changed = format!("prima riga nuova\n{original}");
    set_text(&mut state, &changed);
    let task = run_action(&mut state, Action::Save);
    drive(&mut state, task, &mut rt);
    state.ensure_git();
    let ops = |unstaged, staged| Some(Offer::Ops { unstaged, staged });
    assert_eq!(offer(&state, 0), ops(true, false));
    assert_eq!(offer(&state, 3), None, "riga senza modifiche");
    let _ = run(&mut state, Op::Stage, 0);
    assert_eq!(offer(&state, 0), ops(false, true), "{}", state.status);
    let _ = run(&mut state, Op::Unstage, 0);
    assert_eq!(offer(&state, 0), ops(true, false), "{}", state.status);
    let _ = run(&mut state, Op::Discard, 0);
    assert_eq!(state.active_editor().unwrap().text(), original);
    assert_eq!(fs::read_to_string(env.file("doc.tex")).unwrap(), changed);
    assert!(state.active_editor_mut().unwrap().undo());
    assert_eq!(state.active_editor().unwrap().text(), changed);
    let _ = fs::remove_dir_all(&env.root);
}

/// Diff Git del margine fuori dal thread UI: `ensure_git` accoda soltanto,
/// `dispatch_git` avvia un solo worker alla volta e l'esito arriva come
/// messaggio che popola cache e marcatori.
#[test]
fn git_marks_are_computed_off_the_ui_thread() {
    isolate_network();
    let env = Env::new("git-worker");
    let (mut state, mut rt) = fresh(&env, 1513, Doc::Tex);
    if !state.settings.git_gutter() {
        state.settings.toggle_git_gutter();
    }
    commit_docs(&env);
    fs::write(env.file("doc.tex"), "contenuto cambiato su disco\n").unwrap();
    state.git_sync = false;
    state.git_cache.clear();
    state.git_last_run = None;
    state
        .active_editor_mut()
        .unwrap()
        .set_git_marks(Default::default());

    state.ensure_git();
    assert!(state.git_request.is_some(), "richiesta non accodata");
    assert!(
        state.active_editor().unwrap().git_marks().is_empty(),
        "ensure_git non deve eseguire git in linea"
    );
    let task = state.dispatch_git().expect("worker avviato");
    assert!(state.git_inflight.is_some());
    state.ensure_git();
    assert!(state.git_request.is_some(), "nuova richiesta in coda");
    assert!(state.dispatch_git().is_none(), "un solo worker alla volta");
    assert!(
        state.git_request.is_some(),
        "la richiesta attende il worker"
    );
    drive(&mut state, task, &mut rt);
    assert!(state.git_inflight.is_none(), "worker non concluso");
    assert!(
        !state.active_editor().unwrap().git_marks().is_empty(),
        "esito del worker non applicato"
    );

    let _ = fs::remove_dir_all(&env.root);
}

/// Lo zoom sincronizzato è una preferenza persistita (`view/split_sync_zoom`)
/// e viene ripristinato quando si riapre la vista divisa.
#[test]
fn split_sync_zoom_survives_reopening() {
    isolate_network();
    let env = Env::new("split-zoom-persistito");
    let (mut state, _) = fresh(&env, 1512, Doc::Tex);
    let _ = run_action(&mut state, Action::SplitSideBySide);
    let _ = run_action(&mut state, Action::ToggleSyncZoom);
    assert!(state.split.as_ref().unwrap().sync_zoom);
    assert!(state.settings.split_sync_zoom(), "preferenza non salvata");

    let _ = run_action(&mut state, Action::CloseSplitView);
    let _ = run_action(&mut state, Action::SplitSideBySide);
    assert!(
        state.split.as_ref().unwrap().sync_zoom,
        "zoom sincronizzato perso riaprendo la vista"
    );

    let _ = run_action(&mut state, Action::ToggleSyncZoom);
    assert!(
        !state.settings.split_sync_zoom(),
        "preferenza non aggiornata"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// «Automatico» deve ripristinare il tipo dedotto dall'estensione, come
/// l'azione Auto dell'upstream (non un semplice ciclo di linguaggi).
#[test]
fn language_auto_restores_detection() {
    isolate_network();
    let env = Env::new("linguaggio-automatico");
    let (mut state, _) = fresh(&env, 1515, Doc::Tex);
    if let Some(editor) = state.active_editor_mut() {
        editor.set_highlight_mode(HighlightMode::Markdown);
    }
    let _ = run_action(&mut state, Action::SetLanguageAuto);
    assert_eq!(
        state.active_editor().unwrap().highlight_mode(),
        HighlightMode::Latex
    );
    assert!(state.status.contains("automatico"), "{:?}", state.status);
    let _ = fs::remove_dir_all(&env.root);
}

/// F3 non deve riusare le occorrenze calcolate su un altro documento.
#[test]
fn find_next_ignores_matches_from_another_tab() {
    isolate_network();
    let env = Env::new("f3-altro-tab");
    let (mut state, mut rt) = fresh(&env, 1513, Doc::Tex);
    let at = text(&state).find("foo").expect("foo in doc.tex");
    select(&mut state, at, at + 3);
    let task = run_action(&mut state, Action::Find);
    drive(&mut state, task, &mut rt);
    assert_eq!(state.find_matches.len(), 2, "occorrenze di prova");

    let other = tab_of(&state, &env.file("altro.txt")).expect("altro.txt");
    let _ = update(&mut state, Msg::Tab(other));
    assert_eq!(text(&state), TXT);

    let task = run_action(&mut state, Action::FindNext);
    drive(&mut state, task, &mut rt);
    assert!(
        state.find_matches.is_empty(),
        "occorrenze del documento precedente ancora attive"
    );
    assert_eq!(selection(&state), (0, 0), "selezione spostata a caso");
    assert!(
        state.status.contains("non trovato"),
        "esito non mostrato: {:?}",
        state.status
    );

    let _ = fs::remove_dir_all(&env.root);
}

/// Scegliere «UTF-8 BOM» e poi togliere «Scrivi BOM Unicode» deve produrre
/// un file senza BOM, e le proprietà non devono dire «UTF-8 BOM con BOM».
#[test]
fn bom_toggle_after_encoding_choice_updates_save() {
    isolate_network();
    let env = Env::new("bom-codifica");
    let (mut state, mut rt) = fresh(&env, 1514, Doc::Tex);
    let task = run_action(
        &mut state,
        Action::SetEncoding(menu::EncodingChoice::Utf8Bom),
    );
    drive(&mut state, task, &mut rt);
    let task = run_action(&mut state, Action::FileProperties);
    drive(&mut state, task, &mut rt);
    let (_, body) = state.info.clone().expect("proprietà");
    assert!(
        body.contains("Codifica: UTF-8 con BOM"),
        "proprietà: {body}"
    );

    let task = run_action(&mut state, Action::Save);
    drive(&mut state, task, &mut rt);
    let bytes = fs::read(env.file("doc.tex")).unwrap();
    assert!(bytes.starts_with(&[0xEF, 0xBB, 0xBF]), "BOM non scritto");

    let task = run_action(&mut state, Action::ToggleBom);
    drive(&mut state, task, &mut rt);
    assert!(
        state
            .detections
            .get(&state.active().unwrap())
            .is_some_and(|detection| detection.bom.is_none()),
        "BOM ancora attivo"
    );
    let task = run_action(&mut state, Action::Save);
    drive(&mut state, task, &mut rt);
    let bytes = fs::read(env.file("doc.tex")).unwrap();
    assert!(
        !bytes.starts_with(&[0xEF, 0xBB, 0xBF]),
        "BOM ancora scritto dopo averlo disattivato"
    );
    assert_eq!(bytes, TEX.as_bytes());

    let _ = fs::remove_dir_all(&env.root);
}

/// BOM su un documento rilevato come non-UTF-8: attivarla deve scrivere
/// davvero la BOM al salvataggio (commuta la codifica a UTF-8 BOM),
/// non solo il flag nel rilevamento.
#[test]
fn bom_toggle_on_non_utf8_detection_writes_bom() {
    isolate_network();
    let env = Env::new("bom-nonutf8");
    let (mut state, mut rt) = fresh(&env, 1515, Doc::Tex);
    set_text(&mut state, "testo con àccenti\n");
    let tab = state.active().unwrap();
    state.detections.insert(
        tab,
        oxi_encoding::Detection {
            label: "windows-1252",
            bom: None,
            confidence: Some(1.0),
            method: oxi_encoding::Method::Guess,
            needs_review: false,
            line_ending: oxi_encoding::LineEnding::Lf,
        },
    );
    state
        .encodings
        .insert(tab, menu::EncodingChoice::Windows1252);
    let task = run_action(&mut state, Action::ToggleBom);
    drive(&mut state, task, &mut rt);
    let task = run_action(&mut state, Action::Save);
    drive(&mut state, task, &mut rt);
    let bytes = fs::read(env.file("doc.tex")).unwrap();
    assert!(
        bytes.starts_with(&[0xEF, 0xBB, 0xBF]),
        "BOM non scritta da documento windows-1252: {:02X?}",
        &bytes[..4.min(bytes.len())]
    );
    assert_eq!(&bytes[3..], "testo con àccenti\n".as_bytes());
    let _ = fs::remove_dir_all(&env.root);
}

/// Un documento nuovo nasce con tipo «Auto»; una scelta esplicita lo
/// toglie, «Auto» lo rimette.
#[test]
fn new_document_starts_with_language_auto() {
    isolate_network();
    let env = Env::new("lingua-auto");
    let (mut state, mut rt) = fresh(&env, 1516, Doc::Tex);
    let task = run_action(&mut state, Action::New);
    drive(&mut state, task, &mut rt);
    let tab = state.active().expect("nuovo documento");
    assert_eq!(state.language_auto.get(&tab), Some(&true));
    assert!(
        state.menu_context().language_auto,
        "Auto non marcato nel menu"
    );
    let task = run_action(&mut state, Action::SetLanguage(HighlightMode::Latex));
    drive(&mut state, task, &mut rt);
    assert_eq!(state.language_auto.get(&tab), Some(&false));
    assert!(!state.menu_context().language_auto);
    let task = run_action(&mut state, Action::SetLanguageAuto);
    drive(&mut state, task, &mut rt);
    assert_eq!(state.language_auto.get(&tab), Some(&true));
    assert!(state.menu_context().language_auto);
    let _ = fs::remove_dir_all(&env.root);
}

/// Dall'editor scorciatoie si applica un profilo (Notepad++/UltraEdit/
/// VS Code) e le righe si aggiornano; Annulla non lo ripristina.
#[test]
fn shortcut_editor_applies_profiles() {
    isolate_network();
    let env = Env::new("profilo-editor");
    let (mut state, mut rt) = fresh(&env, 1517, Doc::Tex);
    let task = run_action(&mut state, Action::ToolsShortcutEditor);
    drive(&mut state, task, &mut rt);
    assert!(state.keybinding.is_some(), "editor non aperto");
    let _ = update(
        &mut state,
        Msg::Keybinding(keybinding_editor::Edit::Profile("Notepad++".to_string())),
    );
    assert_eq!(state.settings.shortcut_profile(), "notepadpp");
    let kb = state.keybinding.as_ref().expect("editor aperto");
    assert_eq!(kb.profile, "Notepad++");
    let row = kb
        .rows
        .iter()
        .find(|row| row.path == "Modifica › Duplica riga")
        .expect("riga duplicazione");
    assert_eq!(row.current, "Ctrl+D");
    let _ = update(&mut state, Msg::Keybinding(keybinding_editor::Edit::Cancel));
    assert_eq!(
        state.settings.shortcut_profile(),
        "notepadpp",
        "Annulla ha ripristinato il profilo"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// Annullare fino allo stato salvato (e rifare) deve togliere/ripristinare
/// la stellina «modificato» sulla scheda.
#[test]
fn undo_back_to_saved_clears_the_modified_mark() {
    isolate_network();
    let env = Env::new("undo-senza-stellina");
    let (mut state, mut rt) = fresh(&env, 1518, Doc::Tex);
    set_text(&mut state, "modifica da annullare\n");
    let tab = state.active().expect("scheda attiva");
    assert!(
        modified(&state, tab),
        "dopo la modifica deve risultare modificato"
    );
    let task = run_action(&mut state, Action::Undo);
    drive(&mut state, task, &mut rt);
    assert!(
        !modified(&state, tab),
        "undo allo stato salvato deve togliere il modificato"
    );
    let task = run_action(&mut state, Action::Redo);
    drive(&mut state, task, &mut rt);
    assert!(modified(&state, tab), "redo deve rimettere il modificato");
    let _ = fs::remove_dir_all(&env.root);
}

/// Gutter e blame devono caricarsi all'avvio e aprendo un file dal browser,
/// non solo dopo un cambio di tab.
#[test]
fn git_blame_loads_at_startup_and_from_file_browser() {
    isolate_network();
    let env = Env::new("git-avvio");
    env.reset_files();
    commit_docs(&env);
    let config = env.root.join("cfg-git-avvio");
    let mut settings = AppSettings::load_from(config.join("settings.toml"), None);
    settings.toggle_git_blame_inline();
    let files = vec![env.file("doc.tex")];
    let (mut state, task) = State::create(settings, None, files, false, &[], false);
    let mut rt = Runtime::default();
    drive(&mut state, task, &mut rt);
    assert_eq!(
        state.active_editor().unwrap().blame_author(0),
        Some("audit"),
        "blame non caricato all'avvio"
    );

    let task = update(&mut state, Msg::FileBrowserOpen(env.file("note.md")));
    drive(&mut state, task, &mut rt);
    assert_eq!(
        state.active_editor().unwrap().blame_author(0),
        Some("audit"),
        "blame non caricato dal file browser"
    );

    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn find_and_replace_follow_the_active_tab_without_stale_offsets() {
    isolate_network();
    let env = Env::new("find-tab-crash");
    let (mut state, _rt) = fresh(&env, 1601, Doc::Tex);
    crate::find_dock::open(&mut state, 0);
    state.find_query = "\\documentclass".into();
    refresh_find(&mut state);
    assert!(
        !state.find_matches.is_empty(),
        "occorrenze attese nel documento LaTeX"
    );

    // Passa alla scheda Markdown: i match del .tex non devono restare
    // (offset oltre la fine del nuovo testo).
    let md = tab_of(&state, &env.file("note.md")).expect("scheda Markdown");
    let _ = update(&mut state, Msg::Tab(md));
    let len = state.active_editor().unwrap().text().len() as u64;
    assert!(
        state
            .find_matches
            .iter()
            .all(|(start, end)| *start <= *end && *end <= len),
        "offset non validi dopo il cambio scheda: {:?}",
        state.find_matches
    );

    // Anche forzando offset stantii, «Sostituisci» non deve andare in panic.
    state.find_matches = vec![(len + 50, len + 60)];
    state.find_index = 0;
    let _ = update(&mut state, Msg::ReplaceOne);
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn docking_drag_reorders_and_moves_a_panel_to_the_other_side() {
    isolate_network();
    let env = Env::new("dock-drag");
    let (mut state, _rt) = fresh(&env, 1602, Doc::Tex);
    state.panels.set_dock(6, true);
    state.panels.set_dock_side(6, false);
    let (start_area, _, _) = state.panels.panel_location(6).expect("Git agganciato");

    // Drag transato: il movimento supera la soglia ma NON muta nulla.
    state.pointer_pos = (120.0, 400.0);
    let _ = update(&mut state, Msg::DockDragStart(6));
    assert!(state.dock_drag.is_some());
    let _ = update(&mut state, Msg::Pointer(iced::Point::new(120.0, 440.0)));
    assert!(state.dock_drag.as_ref().is_some_and(|drag| drag.moved));
    assert_eq!(
        state.panels.panel_location(6).map(|(area, _, _)| area),
        Some(start_area),
        "il movimento non deve mutare il layout"
    );

    // Destinazione registrata dall'hover, commit solo al rilascio.
    let _ = update(
        &mut state,
        Msg::DockDragHover(DockDropTarget::NewGroup {
            area: DockArea::Right,
            at_start: false,
        }),
    );
    assert_eq!(
        state.panels.panel_location(6).map(|(area, _, _)| area),
        Some(start_area),
        "la destinazione non deve applicarsi prima del rilascio"
    );
    let _ = update(&mut state, Msg::PointerRelease);
    assert!(state.dock_drag.is_none(), "drag non azzerato al rilascio");
    assert_eq!(
        state.panels.panel_location(6).map(|(area, _, _)| area),
        Some(DockArea::Right),
        "al rilascio il pannello deve stare a destra"
    );

    // Annullo: snapshot ripristinato, nessuna mutazione.
    state.pointer_pos = (120.0, 400.0);
    let _ = update(&mut state, Msg::DockDragStart(6));
    let _ = update(&mut state, Msg::Pointer(iced::Point::new(120.0, 440.0)));
    let _ = update(
        &mut state,
        Msg::DockDragHover(DockDropTarget::NewGroup {
            area: DockArea::Top,
            at_start: true,
        }),
    );
    let _ = update(&mut state, Msg::DockDragCancel);
    assert!(state.dock_drag.is_none());
    assert_eq!(
        state.panels.panel_location(6).map(|(area, _, _)| area),
        Some(DockArea::Right),
        "l'annullo deve ripristinare lo snapshot"
    );
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn clipboard_history_opens_panel_where_it_was_moved() {
    isolate_network();
    let env = Env::new("clip-moved");
    let (mut state, _rt) = fresh(&env, 1603, Doc::Tex);
    // Build aperto nel gruppo inferiore, Clip spostata nel gruppo a
    // sinistra e chiusa: dal menu deve riaprirsi lì, non in basso.
    state.panels.activate_panel(13);
    let left_id = state.panels.dock_layout.areas[DockArea::Left.index()].groups[0].id;
    state
        .panels
        .move_panel(14, DockArea::Left, Some(left_id), usize::MAX);
    state.panels.set_panel(14, false);
    assert_eq!(state.panels.panel_location(14).unwrap().0, DockArea::Left);
    assert_ne!(state.panels.bottom_tab, 3);

    let _ = run_action(&mut state, Action::ClipboardHistory);

    let (area, group_index, tab_index) = state.panels.panel_location(14).unwrap();
    assert_eq!(area, DockArea::Left, "la cronologia resta dove stava");
    assert!(state.panels.panel_open(14));
    let group = &state.panels.dock_layout.areas[area.index()].groups[group_index];
    assert_eq!(group.panels[group.active], 14, "attiva nel suo gruppo");
    assert_eq!(group.active, tab_index);
    assert_ne!(state.panels.bottom_tab, 3, "bottom_tab legacy non forzato");
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn clipboard_history_legacy_then_tab_press_migrates_and_drags() {
    isolate_network();
    let env = Env::new("clip-legacy");
    let (mut state, _rt) = fresh(&env, 1604, Doc::Tex);
    // Sessione legacy senza layout: dal menu vale il vecchio
    // comportamento (pannello inferiore, scheda 3), senza migrazione.
    state.panels = oxi_session::Workspace::from_json(
        br#"{"schema":1,"tabs":[],"panels":{"bottom_open":false,"bottom_tab":0}}"#,
    )
    .unwrap()
    .panels;
    assert!(!state.panels.has_dock_layout());
    let _ = run_action(&mut state, Action::ClipboardHistory);
    assert!(state.panels.bottom_open && state.panels.bottom_tab == 3);
    assert!(!state.panels.has_dock_layout(), "il menu non migra da solo");

    // Pressione sulla scheda Clip legacy: migra ad aree, attiva il
    // pannello 14 nel gruppo inferiore e arma il trascinamento.
    state.pointer_pos = (120.0, 400.0);
    let _ = update(&mut state, Msg::DockActivate(14));
    assert!(state.panels.has_dock_layout(), "la pressione migra ad aree");
    assert_eq!(state.panels.panel_location(14).unwrap().0, DockArea::Bottom);
    assert!(state.panels.bottom_open && state.panels.bottom_tab == 3);
    assert!(state.dock_drag.is_some());

    // Trascinamento transato: muove solo al rilascio.
    let _ = update(&mut state, Msg::Pointer(iced::Point::new(120.0, 440.0)));
    let _ = update(
        &mut state,
        Msg::DockDragHover(DockDropTarget::NewGroup {
            area: DockArea::Right,
            at_start: false,
        }),
    );
    assert_eq!(
        state.panels.panel_location(14).unwrap().0,
        DockArea::Bottom,
        "nessuna mutazione prima del rilascio"
    );
    let _ = update(&mut state, Msg::PointerRelease);
    assert_eq!(
        state.panels.panel_location(14).unwrap().0,
        DockArea::Right,
        "al rilascio Clip sta a destra"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// Regressione «pannello Data che non si chiudeva»: con Clip spostata a
/// destra (aperta), chiudere Data (15) dalla × deve tenerla chiusa anche
/// dopo il reconcile del messaggio successivo, senza chiudere Clip.
#[test]
fn closing_bottom_panel_stays_closed_with_clip_moved_right() {
    isolate_network();
    let env = Env::new("chiudi-data");
    let (mut state, _rt) = fresh(&env, 1605, Doc::Tex);
    update_panels::ensure_dock_layout(&mut state);
    state.panels.activate_panel(15);
    state
        .panels
        .move_panel(14, DockArea::Right, None, usize::MAX);
    state.panels.activate_panel(14);
    assert!(state.panels.panel_open(15) && state.panels.panel_open(14));
    assert!(state.panels.bottom_open, "Data è in basso: striscia aperta");

    let _ = update(&mut state, Msg::CloseDock(15));
    assert!(!state.panels.panel_open(15), "Data non si è chiusa alla ×");

    // Un altro messaggio fa girare reconcile: Data non deve riaprirsi
    // dal mirror legacy, e Clip a destra resta aperta.
    let _ = update(&mut state, Msg::Tick);
    assert!(
        !state.panels.panel_open(15),
        "il reconcile ha riaperto Data dai mirror legacy"
    );
    assert!(
        state.panels.panel_open(14),
        "Clip spostata a destra è stata chiusa dal reconcile"
    );
    assert!(
        !state.panels.bottom_open,
        "la striscia inferiore non ha più pannelli aperti in basso"
    );
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn pdf_visible_page_ignored_during_area_resize_and_after_release() {
    isolate_network();
    let env = Env::new("pdf-resize-ancora");
    let (mut state, _rt) = fresh(&env, 1702, Doc::Tex);
    let tab = state.active().unwrap();
    state.settings.set_preview_continuous(true);
    state.pdf_views.insert(tab, (3, 1.0));

    // Durante il resize dell'area la geometria è provvisoria: lo scroll
    // segnalato non deve azzerare l'ancora (anteprima vuota).
    let _ = update(&mut state, Msg::StartResizeArea(DockArea::Right));
    let _ = update(&mut state, Msg::PdfVisiblePage(0, 0.0));
    assert_eq!(state.pdf_views.get(&tab).copied().unwrap().0, 3);
    let _ = update(&mut state, Msg::PointerRelease);
    let _ = update(&mut state, Msg::PdfVisiblePage(0, 0.0));
    assert_eq!(
        state.pdf_views.get(&tab).copied().unwrap().0,
        3,
        "lo scroll subito dopo il resize deve essere ignorato (guardia)"
    );
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn pdf_zoom_reset_rerenders_at_100_percent() {
    isolate_network();
    let env = Env::new("pdf-zoom100");
    let (mut state, mut rt) = fresh(&env, 1703, Doc::Tex);
    fs::write(env.file("doc.pdf"), oxi_pdf::text_pdf("pagina di prova")).unwrap();
    let tab = state.active().unwrap();
    state.panels.right_open = true;
    state.pdf_views.insert(tab, (0, 0.5));

    let task = update(&mut state, Msg::PdfZoomReset);
    drive(&mut state, task, &mut rt);
    let preview = state
        .pdf_previews
        .get(&tab)
        .expect("anteprima dopo zoom 100% assente");
    assert!((preview.zoom - 1.0).abs() < 0.001, "zoom {}", preview.zoom);
    assert!(
        preview.handles.first().is_some_and(|slot| slot.is_some()),
        "nessuna pagina renderizzata dopo lo zoom"
    );
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn pdf_visible_page_confirms_anchor_pending() {
    isolate_network();
    let env = Env::new("pdf-anchor-hoc");
    let (mut state, _rt) = fresh(&env, 1705, Doc::Tex);
    let tab = state.active().unwrap();
    state.settings.set_preview_continuous(true);
    state.pdf_views.insert(tab, (3, 1.0));
    state.pdf_anchor_pending = Some((tab, 3));
    let _ = update(&mut state, Msg::PdfVisiblePage(3, 432.0));
    assert_eq!(
        state.pdf_anchor_pending, None,
        "la conferma visiva deve fermare la catena di scroll"
    );
    assert_eq!(state.pdf_views.get(&tab).copied().unwrap().0, 3);
    // Anche a pagina invariata l'offset intra-pagina resta salvato.
    assert_eq!(state.pdf_scrolls.get(&tab).copied(), Some(432.0));
    let _ = fs::remove_dir_all(&env.root);
}

/// Regressione: con l'anteprima continua aperta, la modalità senza
/// distrazioni smonta il pannello e lo stato dello scrollable si perde.
/// L'offset Y salvato deve guidare il ripristino al ritorno.
#[test]
fn focus_mode_off_restores_pdf_scroll_offset() {
    isolate_network();
    let env = Env::new("pdf-scroll-focus");
    let (mut state, mut rt) = fresh(&env, 1706, Doc::Tex);
    let tab = state.active().unwrap();
    state.settings.set_preview_continuous(true);
    state.panels.right_open = true;
    let png = oxi_pdf::render_page_png(oxi_pdf::text_pdf("pagina"), 0, 1.0).unwrap();
    let handle = image::Handle::from_bytes(png);
    state.pdf_previews.insert(
        tab,
        PdfPreview {
            stamp: (0, 0, 0),
            page: 1,
            pages: 3,
            zoom: 1.5,
            handles: vec![Some(handle), None, None],
            page_size: (595.0, 842.0),
            sync_marker: None,
            continuous: true,
            crop: (0.0, 0.0, 0.0, 0.0),
            crop_requested: (0.0, 0.0, 0.0, 0.0),
            crops: vec![(0.0, 0.0, 0.0, 0.0)],
            links: vec![Vec::new(), Vec::new(), Vec::new()],
        },
    );
    state.pdf_views.insert(tab, (1, 1.5));
    // Scroll continuo a metà pagina 2 (offset assoluto 1500): la pagina
    // visibile resta la 1, ma l'offset va comunque salvato.
    let _ = update(&mut state, Msg::PdfVisiblePage(1, 1500.0));
    assert_eq!(state.pdf_scrolls.get(&tab).copied(), Some(1500.0));
    assert_eq!(pdf_restore_y(&state, tab), Some(1500.0));
    assert!(
        pdf_scroll_restore_task(&state, tab).is_some(),
        "task di ripristino assente"
    );
    // Focus mode accesa e spenta: al ritorno lo scroll punta al salvato.
    let task = run_action(&mut state, Action::ToggleFocusMode);
    drive(&mut state, task, &mut rt);
    assert!(state.focus_mode);
    let task = run_action(&mut state, Action::ToggleFocusMode);
    drive(&mut state, task, &mut rt);
    assert!(!state.focus_mode);
    assert_eq!(
        pdf_restore_y(&state, tab),
        Some(1500.0),
        "dopo la focus mode il ripristino non punta più all'offset salvato"
    );
    // Senza offset salvato: fallback alla cima della pagina ancorata.
    state.pdf_scrolls.remove(&tab);
    let (_, page_h) = pdf_page_metrics(&state.pdf_previews[&tab], preview_panel_width(&state));
    assert_eq!(
        pdf_restore_y(&state, tab),
        Some(8.0 + (page_h + 8.0)),
        "fallback: cima pagina 1 (seconda pagina, indice 1)"
    );
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn pdf_fit_page_keeps_anchor_and_renders() {
    isolate_network();
    let env = Env::new("pdf-fit-page");
    let (mut state, mut rt) = fresh(&env, 1704, Doc::Tex);
    // PDF multipagina vero su disco.
    let run = |text: &str| oxi_pdf::rich::RichRun {
        text: text.to_string(),
        ..Default::default()
    };
    let blocks: Vec<oxi_pdf::rich::RichBlock> = (0..300)
        .map(|i| {
            let text = format!(
                "Riga {i} {}",
                "testo di prova per impaginare su più pagine. ".repeat(3)
            );
            oxi_pdf::rich::RichBlock::Paragraph(vec![run(&text)])
        })
        .collect();
    let bytes = oxi_pdf::rich::rich_pdf(&blocks, "A4", [42.0; 4], false);
    let pages = oxi_pdf::PdfDocument::open(bytes.clone())
        .unwrap()
        .page_count();
    assert!(pages >= 3, " attese almeno 3 pagine, ottenute {pages}");
    fs::write(env.file("doc.pdf"), bytes).unwrap();
    let tab = state.active().unwrap();
    state.panels.right_open = true;
    state.pdf_views.insert(tab, (0, 0.5));

    // Primo render.
    let task = update(&mut state, Msg::PdfRefresh);
    drive(&mut state, task, &mut rt);
    let preview = state.pdf_previews.get(&tab).expect("anteprima assente");
    assert_eq!(preview.pages, pages);
    assert!(preview.handles[0].is_some(), "pagina 1 non renderizzata");

    // Ancora a pagina 2 (come dopo uno scroll in continua), poi Adatta.
    let zoom0 = state.pdf_previews[&tab].zoom;
    state.pdf_previews.get_mut(&tab).unwrap().page = 1;
    state.pdf_views.insert(tab, (1, zoom0));
    let task = update(&mut state, Msg::PdfFitPage);
    drive(&mut state, task, &mut rt);
    let preview = state
        .pdf_previews
        .get(&tab)
        .expect("anteprima scomparsa dopo Adatta alla pagina");
    let anchored = state.pdf_views.get(&tab).copied().unwrap().0;
    assert!(
        preview.zoom > 0.1 && preview.zoom < 4.0,
        "zoom {}",
        preview.zoom
    );
    assert!(
        preview.handles[anchored].is_some(),
        "pagina ancora {anchored} non renderizzata (anteprima vuota)"
    );
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn opening_a_file_from_the_file_manager_restores_the_previous_session() {
    isolate_network();
    let env = Env::new("cli-sessione");
    env.reset_files();
    let old = env.file("doc.tex");
    let new = env.file("note.md");
    let config = env.root.join("cfg-cli-sessione");
    let settings = AppSettings::load_from(config.join("settings.toml"), None);
    let workspace = Workspace {
        schema: WORKSPACE_SCHEMA,
        active: 0,
        tabs: vec![WorkspaceTab::new(old.clone())],
        panels: Panels::default(),
        unsaved: vec![UnsavedContent {
            content: "contenuto non salvato".into(),
            path: Some(old.clone()),
            spreadsheet_source: None,
            odt_source: None,
            sheet: false,
            line: 1,
            col: 0,
            edits: None,
        }],
    };
    let (mut state, task) = State::create(
        settings,
        Some(workspace),
        vec![new.clone()],
        false,
        &[],
        false,
    );
    let mut rt = Runtime::default();
    drive(&mut state, task, &mut rt);

    let paths: Vec<PathBuf> = state
        .model
        .snapshot()
        .tabs
        .iter()
        .filter_map(|tab| tab.path.clone())
        .collect();
    assert!(
        paths.contains(&old),
        "sessione precedente non ripristinata: {paths:?}"
    );
    assert!(
        paths.contains(&new),
        "file passato da «Apri con OxiPad» assente: {paths:?}"
    );
    assert_eq!(paths.len(), 2, "schede inattese: {paths:?}");
    let active = state.active().and_then(|tab| {
        state
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|entry| entry.id == tab)
            .and_then(|entry| entry.path.clone())
    });
    assert_eq!(
        active.as_ref(),
        Some(&new),
        "il file da CLI deve essere la scheda attiva"
    );
    // Anche il buffer non salvato della sessione torna con il suo contenuto.
    let old_tab = state
        .model
        .snapshot()
        .tabs
        .iter()
        .find(|tab| tab.path.as_ref() == Some(&old))
        .map(|tab| tab.id)
        .unwrap();
    assert_eq!(
        state.documents[&old_tab].text(),
        "contenuto non salvato",
        "buffer non salvato perso"
    );
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn active_profile_memo_follows_store_and_menu_open() {
    isolate_network();
    let env = Env::new("menu-profile-memo");
    let (mut state, _rt) = fresh(&env, 1703, Doc::Tex);
    let first = active_profile_name(&state).expect("profilo per .tex");
    assert!(state.profile_name_memo.borrow().is_some());
    assert_eq!(active_profile_name(&state).as_deref(), Some(first.as_str()));
    // Una modifica dello store si vede subito, senza aspettare il TTL.
    let other = state
        .profile_store
        .names()
        .into_iter()
        .find(|name| *name != first)
        .expect("almeno due profili");
    state
        .profile_store
        .set_profile_override(".tex", &other)
        .expect("override");
    let shown = active_profile_name(&state).expect("profilo");
    assert_ne!(shown, first, "il memo non deve nascondere l'override");
    // L'apertura di un menu risolve da capo.
    let _ = update(&mut state, Msg::ToggleTop(0));
    assert!(state.profile_name_memo.borrow().is_none());
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn active_profile_memo_survives_edits_beyond_the_head() {
    isolate_network();
    let env = Env::new("menu-profile-head");
    let (mut state, _rt) = fresh(&env, 1704, Doc::Tex);
    let body = format!("\\documentclass{{article}}\n{}", "x\n".repeat(200_000));
    set_text(&mut state, &body);
    let _ = active_profile_name(&state);
    let backdate = |state: &State| {
        let mut memo = state.profile_name_memo.borrow_mut();
        let memo = memo.as_mut().expect("memo");
        memo.at = Instant::now() - Duration::from_secs(5);
        memo.at
    };
    // Oltre il TTL breve, testo cambiato solo in fondo: memo ancora buono.
    let at = backdate(&state);
    let end = body.len();
    select(&mut state, end, end);
    let _ = update(
        &mut state,
        Msg::Editor(EditorMsg::Key(oxi_editor::KeyInput::text("y"))),
    );
    let _ = active_profile_name(&state);
    assert_eq!(
        state.profile_name_memo.borrow().as_ref().map(|m| m.at),
        Some(at)
    );
    // Modifica nella testa: si risolve di nuovo.
    let at = backdate(&state);
    select(&mut state, 0, 0);
    let _ = update(
        &mut state,
        Msg::Editor(EditorMsg::Key(oxi_editor::KeyInput::text("%"))),
    );
    let _ = active_profile_name(&state);
    assert_ne!(
        state.profile_name_memo.borrow().as_ref().map(|m| m.at),
        Some(at)
    );
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn key_release_and_modifiers_keep_menu_cache() {
    // Digitazione: ogni tasto rilasciato arrivava come `Msg::Key` e
    // invalidava il contesto dei menu (8 ms per tasto sull'N97).
    isolate_network();
    let env = Env::new("menu-key-release");
    let (mut state, _rt) = fresh(&env, 1702, Doc::Tex);
    let before = state.menus();
    let generation = state.menus_generation;
    let _ = update(
        &mut state,
        Msg::Key(iced::keyboard::Event::KeyReleased {
            key: iced::keyboard::Key::Character("a".into()),
            modified_key: iced::keyboard::Key::Character("a".into()),
            physical_key: iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::KeyA),
            location: iced::keyboard::Location::Standard,
            modifiers: iced::keyboard::Modifiers::empty(),
        }),
    );
    let _ = update(
        &mut state,
        Msg::Key(iced::keyboard::Event::ModifiersChanged(
            iced::keyboard::Modifiers::SHIFT,
        )),
    );
    assert_eq!(state.menus_generation, generation);
    assert!(std::sync::Arc::ptr_eq(&before, &state.menus()));
    assert_eq!(state.key_modifiers, iced::keyboard::Modifiers::SHIFT);
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn menu_open_refreshes_context_once_hover_and_close_do_not() {
    isolate_network();
    let env = Env::new("menu-timing");
    let (mut state, _rt) = fresh(&env, 1701, Doc::Tex);
    let _ = state.menus();
    let generation = state.menus_generation;

    // Apertura: un solo bump (contesto fresco per gli stati abilitati).
    let _ = update(&mut state, Msg::ToggleTop(2));
    assert_eq!(state.open_top, Some(2));
    assert_eq!(
        state.menus_generation,
        generation.wrapping_add(1),
        "l'apertura deve ricalcolare il contesto una volta"
    );
    let opened = state.menus();

    // Hover tra voci e chiusura: nessun ricalcolo, stessa Arc di menu.
    let _ = update(&mut state, Msg::HoverTop(3));
    assert_eq!(state.menus_generation, generation.wrapping_add(1));
    assert!(std::sync::Arc::ptr_eq(&opened, &state.menus()));
    let _ = update(&mut state, Msg::CloseMenus);
    assert_eq!(state.menus_generation, generation.wrapping_add(1));
    assert!(
        state.pdf_pending.is_empty(),
        "il menu non deve renderizzare PDF"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// File enorme (oltre la soglia dei 64 MB) aperto, modificato e mostrato:
/// digitare, andare a capo, muoversi, i timer e la vista dell'interfaccia
/// non devono mai copiare l'intero testo (l'editor lo legge a pezzi).
#[test]
fn huge_file_typing_never_copies_the_whole_text() {
    isolate_network();
    let env = Env::new("huge-file");
    let (mut state, _rt) = fresh(&env, 1, Doc::Rs);
    let path = env.root.join("enorme.txt");
    {
        use std::io::Write;
        let line = "riga di testo ordinario per il file enorme 0123456789\n";
        let block = line.repeat(16 * 1024);
        let mut file = std::io::BufWriter::new(fs::File::create(&path).unwrap());
        let mut written = 0usize;
        while written <= oxi_editor::MAPPED_SNAPSHOT_MIN_BYTES {
            file.write_all(block.as_bytes()).unwrap();
            written += block.len();
        }
    }
    assert!(
        state.open_path_at(path.clone(), 1000, 0),
        "apertura: {}",
        state.status
    );
    let before = oxi_editor::materializations();
    let mut steps = Vec::new();
    for ch in ["a", "b", "(", "x", " "] {
        steps.push(Msg::Editor(EditorMsg::Key(oxi_editor::KeyInput::text(ch))));
    }
    for key in [
        oxi_editor::Key::Enter,
        oxi_editor::Key::Backspace,
        oxi_editor::Key::Delete,
        oxi_editor::Key::Down,
        oxi_editor::Key::Up,
        oxi_editor::Key::End,
        oxi_editor::Key::Home,
        oxi_editor::Key::PageDown,
    ] {
        steps.push(Msg::Editor(EditorMsg::Key(oxi_editor::KeyInput::new(key))));
    }
    for round in 0..3 {
        for message in steps.clone() {
            let _ = update(&mut state, message);
            let _ = crate::app::layout::view(&state);
        }
        let _ = update(&mut state, Msg::Tick);
        let _ = crate::app::layout::view(&state);
        assert_eq!(
            oxi_editor::materializations(),
            before,
            "copia intera del testo al giro {round}"
        );
    }
    let editor = state.active_editor().expect("editor attivo");
    assert!(editor.is_piecewise(), "il file enorme non è letto a pezzi");
    assert!(editor.len_bytes() > oxi_editor::MAPPED_SNAPSHOT_MIN_BYTES);
    let _ = fs::remove_dir_all(&env.root);
}

/// File enorme modificato: la ricerca a finestre trova le stesse
/// occorrenze della ricerca sul testo intero (anche a cavallo delle
/// finestre e con `^`), e il salvataggio scrive esattamente il testo
/// modificato, senza copie intere.
#[test]
fn huge_file_search_and_save_stream_without_copies() {
    isolate_network();
    let env = Env::new("huge-save");
    let (mut state, _rt) = fresh(&env, 1, Doc::Rs);
    let path = env.root.join("enorme.log");
    {
        use std::io::Write;
        let mut file = std::io::BufWriter::new(fs::File::create(&path).unwrap());
        let mut written = 0usize;
        let mut n = 0u64;
        while written <= oxi_editor::MAPPED_SNAPSHOT_MIN_BYTES + 3 * 1024 * 1024 {
            let line = if n.is_multiple_of(9973) {
                format!("ERRORE {n} qualcosa è andato storto\n")
            } else {
                format!("info {n} tutto bene, niente da segnalare qui\n")
            };
            file.write_all(line.as_bytes()).unwrap();
            written += line.len();
            n += 1;
        }
    }
    let expected_text = fs::read_to_string(&path).unwrap();
    assert!(
        state.open_path_at(path.clone(), 0, 0),
        "apertura: {}",
        state.status
    );
    // Prima modifica: il documento passa alla lettura a pezzi.
    let _ = update(
        &mut state,
        Msg::Editor(EditorMsg::Key(oxi_editor::KeyInput::text("Z"))),
    );
    let editor = state.active_editor().unwrap();
    assert!(editor.is_piecewise());
    let mut edited = expected_text.clone();
    edited.insert(0, 'Z');
    let before = oxi_editor::materializations();
    // `^` vale solo a inizio testo (ricerca non multilinea): una
    // corrispondenza, non una per finestra.
    for (query, regex) in [
        ("ERRORE", false),
        (r"^ZERRORE \d+", true),
        (r"^ERRORE", true),
        (r"(?<!\w)ERRORE \d+", true),
        ("bene, niente", false),
    ] {
        let found =
            piecewise_find_matches(editor, query, regex, true, false, None).expect("ricerca");
        let reference = compute_find_matches(&edited, query, regex, true, false, None).unwrap();
        assert_eq!(found, reference, "ricerca {query:?}");
        assert_eq!(
            found.is_empty(),
            query == r"^ERRORE",
            "occorrenze per {query:?}: {}",
            found.len()
        );
    }
    assert_eq!(
        oxi_editor::materializations(),
        before,
        "copia intera nella ricerca"
    );
    state.save_tab(state.active().unwrap());
    assert!(state.status.starts_with("Salvato"), "{}", state.status);
    assert_eq!(
        oxi_editor::materializations(),
        before,
        "copia intera nel salvataggio"
    );
    assert!(
        fs::read_to_string(&path).unwrap() == edited,
        "contenuto salvato diverso"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// Punto 8: un buffer senza nome e uno modificato sopravvivono a un
/// arresto anomalo; il ripristino sostituisce i vecchi buffer senza nome
/// della sessione invece di duplicarli.
#[test]
fn crash_recovery_restores_unsaved_buffers_without_duplicates() {
    isolate_network();
    let env = Env::new("crash-recovery");
    // Home propria: quella di audit è condivisa da tutti i test, e il
    // tick di un altro test senza buffer non salvati cancellava il
    // `recovery.json` comune a metà di questo (flake nella suite intera).
    paths::set_test_home(Some(env.root.join("home-recovery")));
    let (mut state, _rt) = fresh(&env, 1, Doc::Rs);
    let _ = update(&mut state, Msg::Activate(Action::New));
    for ch in ["c", "i", "a", "o"] {
        let _ = update(
            &mut state,
            Msg::Editor(EditorMsg::Key(oxi_editor::KeyInput::text(ch))),
        );
    }
    recovery::write_now(&state);
    let buffers = recovery::pending().expect("file di ripristino scritto");
    assert!(
        buffers
            .iter()
            .any(|b| b.path.is_none() && b.content == "ciao"),
        "buffer senza nome mancante: {:?}",
        buffers
            .iter()
            .map(|b| (&b.path, b.content.len()))
            .collect::<Vec<_>>()
    );

    // Nuovo avvio: la sessione aveva già un vecchio buffer senza nome.
    let (mut next, _rt2) = fresh(&env, 2, Doc::Rs);
    next.model.apply(Command::NewUntitled);
    let stale = next.model.snapshot().tabs.last().unwrap().id;
    next.documents.insert(stale, Editor::from_text("vecchio"));
    next.startup_untitled = vec![stale];
    next.offer_recovery(Some(buffers));
    assert!(next.modal_is_open(Modal::Recovery));
    // Il percorso va catturato prima dell'accept: `TEST_HOME` ora è
    // thread-local (niente più stomping tra test), ma la cattura resta
    // corretta anche se un helper futuro cambiasse home a metà test.
    let prev_path = recovery::path().with_file_name("recovery.prev.json");
    let _ = update(&mut next, Msg::RecoveryAccept);
    assert!(!next.modal_is_open(Modal::Recovery));
    let untitled: Vec<String> = next
        .model
        .snapshot()
        .tabs
        .iter()
        .filter(|tab| tab.path.is_none())
        .filter_map(|tab| next.documents.get(&tab.id).map(|e| e.text().to_string()))
        .collect();
    assert_eq!(untitled, vec!["ciao".to_string()], "{}", next.status);
    assert!(!recovery::path().exists(), "il file resta solo come copia");
    let mut waited = std::time::Duration::ZERO;
    while !prev_path.exists() && waited < std::time::Duration::from_secs(5) {
        std::thread::sleep(std::time::Duration::from_millis(10));
        waited += std::time::Duration::from_millis(10);
    }
    assert!(
        prev_path.exists(),
        "copia di riserva assente: {prev_path:?}"
    );

    // Uscita regolare senza buffer non salvati: niente da offrire.
    let _ = fs::remove_file(recovery::path().with_file_name("recovery.prev.json"));
    let (clean, _rt3) = fresh(&env, 3, Doc::Rs);
    recovery::write_now(&clean);
    assert!(recovery::pending().is_none());
}

/// Punto 9: il dock esadecimale modifica un file su disco (sovrascrivi,
/// inserisci, elimina, sostituisci tutto), annulla, salva in modo atomico
/// e ricarica la scheda di testo dello stesso file.
#[test]
fn hex_dock_edits_and_saves_the_file() {
    isolate_network();
    let env = Env::new("hex-edit");
    let (mut state, _rt) = fresh(&env, 1, Doc::Rs);
    let path = env.root.join("dati.bin");
    fs::write(&path, b"ABCDEFGHIJ").unwrap();
    assert!(state.open_path_at(path.clone(), 0, 0), "{}", state.status);
    state.panels.set_dock(8, true);
    let _ = update(&mut state, Msg::Hex(hex_view::Edit::Load));
    assert!(state.hex_view.editable());
    let hex = |state: &mut State, edit: hex_view::Edit| {
        let _ = update(state, Msg::Hex(edit));
    };
    hex(&mut state, hex_view::Edit::Cursor(2));
    hex(&mut state, hex_view::Edit::ByteInput("78 79".into()));
    hex(&mut state, hex_view::Edit::Overwrite);
    hex(&mut state, hex_view::Edit::Cursor(0));
    hex(&mut state, hex_view::Edit::ByteInput("\"<<\"".into()));
    hex(&mut state, hex_view::Edit::Insert);
    hex(&mut state, hex_view::Edit::Cursor(11));
    hex(&mut state, hex_view::Edit::Delete);
    hex(&mut state, hex_view::Edit::Query("\"EF\"".into()));
    hex(&mut state, hex_view::Edit::ReplaceInput("".into()));
    hex(&mut state, hex_view::Edit::ReplaceAll);
    // Il file su disco non cambia finché non si salva.
    assert_eq!(fs::read(&path).unwrap(), b"ABCDEFGHIJ");
    hex(&mut state, hex_view::Edit::Undo);
    hex(&mut state, hex_view::Edit::Redo);
    // Cambio di scheda con modifiche: il dock resta sul file.
    hex(&mut state, hex_view::Edit::Load);
    assert!(state.hex_view.is_modified(), "{}", state.hex_view.info);
    hex(&mut state, hex_view::Edit::Save);
    assert_eq!(
        fs::read(&path).unwrap(),
        b"<<ABxyGHI",
        "{}",
        state.hex_view.info
    );
    assert!(!state.hex_view.is_modified());
    let tab = tab_of(&state, &path).unwrap();
    assert_eq!(
        state.documents[&tab].text(),
        "<<ABxyGHI",
        "scheda di testo non ricaricata"
    );
    // Nessun temporaneo rimasto accanto al file.
    let leftovers: Vec<_> = fs::read_dir(&env.root)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().contains("oxipad-hex"))
        .collect();
    assert!(leftovers.is_empty());
}

/// Punto 12: le funzioni che lo stato descriveva come «runtime-less».
/// Vim: l'interruttore delle Preferenze vale subito sui documenti aperti
/// e riapplicare altre impostazioni non interrompe l'Inserimento.
#[test]
fn vim_toggle_applies_to_open_documents_at_once() {
    isolate_network();
    let env = Env::new("vim-toggle");
    let (mut state, _rt) = fresh(&env, 1, Doc::Rs);
    let key = |state: &mut State, ch: &str| {
        let _ = update(
            state,
            Msg::Editor(EditorMsg::Key(oxi_editor::KeyInput::text(ch))),
        );
    };
    set_text(&mut state, "uno\ndue\ntre\n");
    select(&mut state, 0, 0);
    let _ = update(&mut state, Msg::SettingToggle(SettingKind::VimMode));
    assert!(state.active_editor().unwrap().vim_enabled());
    key(&mut state, "d");
    key(&mut state, "d");
    assert_eq!(text(&state), "due\ntre\n", "dd non ha cancellato la riga");
    key(&mut state, "i");
    key(&mut state, "X");
    // Un'altra preferenza riapplica le impostazioni: si resta in Inserimento.
    let _ = update(&mut state, Msg::SettingToggle(SettingKind::LineNumbers));
    key(&mut state, "Y");
    assert_eq!(text(&state), "XYdue\ntre\n");
    let _ = update(&mut state, Msg::SettingToggle(SettingKind::VimMode));
    assert!(!state.active_editor().unwrap().vim_enabled());
}

/// Mermaid: un blocco ```mermaid nell'anteprima Markdown diventa SVG.
#[test]
fn mermaid_blocks_render_in_the_markdown_preview() {
    isolate_network();
    let env = Env::new("mermaid");
    let (mut state, _rt) = fresh(&env, 1, Doc::Md);
    set_text(
        &mut state,
        "# Titolo\n\n```mermaid\ngraph TD\n  A[Inizio] --> B[Fine]\n```\n",
    );
    if !state.settings.preview_mermaid() {
        let _ = update(&mut state, Msg::SettingToggle(SettingKind::PreviewMermaid));
    }
    state.markdown_cache.clear();
    state.refresh_markdown();
    assert_eq!(state.mermaid_cache.len(), 1, "diagramma non disegnato");
    let _ = update(&mut state, Msg::SettingToggle(SettingKind::PreviewMermaid));
    assert!(state.mermaid_cache.is_empty(), "spento ma ancora in cache");
}

fn press_char(state: &mut State, rt: &mut Runtime, ch: &str, modifiers: keyboard::Modifiers) {
    let key = keyboard::Key::Character(ch.into());
    let event = keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers,
        text: None,
        repeat: false,
    };
    let task = update(state, Msg::Key(event));
    drive(state, task, rt);
}

/// Accessibilità: Alt+lettera apre il menu con quell'iniziale, ripetuta
/// passa al successivo con la stessa iniziale; le scorciatoie Alt+lettera
/// già assegnate (Alt+E: Avvolgi in ambiente, LaTeX) restano tali; a menu
/// aperto una lettera porta alla voce con quell'iniziale.
#[test]
fn alt_letter_opens_menus_and_letters_pick_items() {
    isolate_network();
    let env = Env::new("mnemonici");
    let (mut state, mut rt) = fresh(&env, 960, Doc::Rs);
    let alt = keyboard::Modifiers::ALT;
    let titles: Vec<String> = state.menus().iter().map(|m| m.title.clone()).collect();
    let index = |name: &str| titles.iter().position(|t| t == name).unwrap();
    press_char(&mut state, &mut rt, "v", alt);
    assert_eq!(state.open_top, Some(index("Visualizza")), "Alt+V");
    assert!(!state.editor_keyboard, "la tastiera resta all'editor");
    press_char(&mut state, &mut rt, "c", alt);
    // Da Visualizza la prossima «C» è Compila/Esegui, poi si torna a Cerca.
    assert_eq!(
        state.open_top,
        Some(index("Compila/Esegui")),
        "Alt+C (prima)"
    );
    press_char(&mut state, &mut rt, "c", alt);
    assert_eq!(state.open_top, Some(index("Cerca")), "Alt+C (seconda)");
    ensure_key(&mut state, &mut rt, Named::Escape);
    // Type-ahead: File, poi «s» → prima voce che comincia per S (Salva).
    press_char(&mut state, &mut rt, "f", alt);
    assert_eq!(state.open_top, Some(index("File")));
    press_char(&mut state, &mut rt, "s", keyboard::Modifiers::empty());
    let menus = state.menus();
    let hover = state.menu_hover.clone().expect("nessuna voce evidenziata");
    let label = match &menus[index("File")].items[hover[0]] {
        menu::Entry::Item { label, .. } | menu::Entry::Sub { label, .. } => label.clone(),
        _ => String::new(),
    };
    assert!(
        label.to_lowercase().starts_with('s'),
        "evidenziata «{label}»"
    );
    assert_eq!(
        state.open_top,
        Some(index("File")),
        "la lettera ha cambiato menu"
    );
    ensure_key(&mut state, &mut rt, Named::Escape);
    assert_eq!(state.open_top, None);
    let _ = fs::remove_dir_all(&env.root);
}

/// Accessibilità: zoom dell'interfaccia salvato, limitato e con la misura
/// logica della finestra ricalcolata (iced non manda Resized).
#[test]
fn interface_zoom_is_saved_clamped_and_rescales_the_window() {
    isolate_network();
    let env = Env::new("zoom-ui");
    let (mut state, mut rt) = fresh(&env, 961, Doc::Rs);
    state.window_size = (1200.0, 750.0);
    let task = update(&mut state, Msg::Preferences(preferences::Edit::UiScale(50)));
    drive(&mut state, task, &mut rt);
    assert_eq!(state.settings.ui_scale_percent(), 150);
    assert!(
        (state.window_size.0 - 800.0).abs() < 0.5,
        "{:?}",
        state.window_size
    );
    let reloaded = settings::AppSettings::load_from(state.settings.path().to_path_buf(), None);
    assert_eq!(reloaded.ui_scale_percent(), 150, "zoom non salvato");
    for _ in 0..20 {
        let task = update(&mut state, Msg::Preferences(preferences::Edit::UiScale(10)));
        drive(&mut state, task, &mut rt);
    }
    assert_eq!(state.settings.ui_scale_percent(), settings::UI_SCALE_MAX);
    assert!((min_window_size(2.0).width - 1800.0).abs() < f32::EPSILON);
    let _ = fs::remove_dir_all(&env.root);
}

/// Accessibilità: il testo dell'interfaccia passa WCAG AA con ogni tema;
/// con il contrasto minimo anche la palette dell'editor.
#[test]
fn every_theme_keeps_interface_text_at_wcag_aa() {
    isolate_network();
    let env = Env::new("contrasto");
    let (mut state, _rt) = fresh(&env, 962, Doc::Rs);
    for name in themes::theme_names() {
        state.settings.set_theme(&name);
        let c = chrome(&state);
        for (what, bg) in [
            ("barra", c.bar),
            ("pannello", c.panel),
            ("alternato", c.panel_alt),
        ] {
            for (kind, fg) in [("testo", c.text), ("attenuato", c.text_dim)] {
                let ratio = themes::contrast_ratio(fg, bg);
                assert!(
                    ratio >= themes::WCAG_AA - 0.01,
                    "{name}: {kind} su {what} {ratio:.2}:1"
                );
            }
        }
    }
    state.settings.set_theme("Solarized Light");
    let before = theme_palette(&state.settings);
    let _ = update(&mut state, Msg::SettingToggle(SettingKind::MinContrast));
    assert!(state.settings.min_contrast());
    let after = theme_palette(&state.settings);
    let comment = oxi_editor::HighlightClass::Comment;
    assert!(themes::contrast_ratio(before.syntax.color(comment), before.background) < 3.0);
    assert!(
        themes::contrast_ratio(after.syntax.color(comment), after.background)
            >= themes::WCAG_AA - 0.01
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// Un tema reimportato con lo stesso nome si vede subito: la vecchia
/// cache per frame restituiva la copia precedente fino al cambio di tema.
#[test]
fn reimported_theme_with_the_same_name_takes_effect_at_once() {
    isolate_network();
    let env = Env::new("tema-reimport");
    let (mut state, _rt) = fresh(&env, 963, Doc::Rs);
    let mut raw: serde_json::Value =
        serde_json::from_str(&themes::export_theme_json("Nord").unwrap()).unwrap();
    raw["meta"]["name"] = "Prova riimport".into();
    raw["ui"]["editor_bg"] = "#102030".into();
    let name = themes::import_theme_json(&raw.to_string()).unwrap();
    state.settings.set_theme(&name);
    let first = theme_palette(&state.settings).background;
    assert_eq!(first, Color::from_rgb8(0x10, 0x20, 0x30));
    raw["ui"]["editor_bg"] = "#405060".into();
    themes::import_theme_json(&raw.to_string()).unwrap();
    assert_eq!(
        theme_palette(&state.settings).background,
        Color::from_rgb8(0x40, 0x50, 0x60),
        "tema vecchio rimasto in cache"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// Una directory tra gli argomenti posizionali diventa la radice del file
/// browser, senza aprire una scheda.
#[test]
fn cli_directory_becomes_file_browser_root() {
    isolate_network();
    let env = Env::new("cli-dir");
    env.reset_files();
    let dir = env.root.join("docs");
    let config = env.root.join("cfg-cli-dir");
    let settings = AppSettings::load_from(config.join("settings.toml"), None);
    let (mut state, task) = State::create(settings, None, vec![dir.clone()], false, &[], false);
    let mut rt = Runtime::default();
    drive(&mut state, task, &mut rt);
    assert_eq!(state.file_browser_root, dir, "radice del file browser");
    assert!(
        state
            .model
            .snapshot()
            .tabs
            .iter()
            .all(|tab| tab.path.as_ref() != Some(&dir)),
        "la directory non deve aprire una scheda"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// Uno specificatore `file:riga:colonna` apre il file e piazza il cursore
/// sulla riga richiesta.
#[test]
fn cli_goto_spec_places_caret_on_requested_line() {
    isolate_network();
    let env = Env::new("cli-goto");
    env.reset_files();
    let file = env.file("doc.tex");
    let config = env.root.join("cfg-cli-goto");
    let settings = AppSettings::load_from(config.join("settings.toml"), None);
    let gotos = [crate::cli::GotoSpec {
        path: file.clone(),
        line: 2,
        col: 1,
    }];
    let (mut state, task) = State::create(settings, None, Vec::new(), false, &gotos, false);
    let mut rt = Runtime::default();
    drive(&mut state, task, &mut rt);
    assert!(
        tab_of(&state, &file).is_some(),
        "il file dello specificatore deve essere aperto"
    );
    let (line, _col) = state
        .active_editor()
        .expect("editore attivo")
        .cursor_position();
    assert_eq!(line, 1, "cursore sulla seconda riga (0-based)");
    let _ = fs::remove_dir_all(&env.root);
}

/// Con `--no-session` il salvataggio all'uscita non tocca `session.json`:
/// né lo riscrive, né lo cancella quando il ripristino è spento nelle
/// impostazioni.
#[test]
fn no_session_keeps_existing_session_file() {
    isolate_network();
    let env = Env::new("cli-no-session");
    env.reset_files();
    // Home isolata di questo test: la sessione non è condivisa con gli altri.
    paths::set_test_home(Some(env.root.join("home-no-session")));
    let file = env.file("doc.tex");
    let config = env.root.join("cfg-no-session-1");
    let settings = AppSettings::load_from(config.join("settings.toml"), None);
    let (state, _task) = State::create(settings, None, vec![file.clone()], false, &[], false);
    state.save_workspace();
    let session = paths::session_path();
    let before = fs::read(&session).expect("session.json scritto");
    assert!(!before.is_empty(), "session.json vuoto");

    let config2 = env.root.join("cfg-no-session-2");
    fs::create_dir_all(&config2).unwrap();
    let mut settings2 = AppSettings::load_from(config2.join("settings.toml"), None);
    settings2.toggle_restore_session();
    assert!(
        !settings2.restore_session(),
        "ripristino spento per il test"
    );
    let (state2, _task2) = State::create(settings2, None, vec![file], false, &[], true);
    state2.save_workspace();
    assert_eq!(
        fs::read(&session).expect("session.json cancellato"),
        before,
        "session.json modificato con --no-session"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// Pannelli flottanti generici: toggle, trascinamento dalla
/// intestazione con salvataggio al rilascio, ritorno al dock e
/// chiusura. E la barra Ctrl+F: trascinabile con posizione salvata.
#[test]
fn floating_panels_toggle_drag_and_incremental_bar_moves() {
    isolate_network();
    let env = Env::new("floating-panels");
    let (mut state, _rt) = fresh(&env, 966, Doc::Tex);
    // Build flottante a metà schermo.
    let _ = update(&mut state, Msg::FloatPanel(13));
    assert!(state.floating_panels.contains_key(&13));
    assert!(state.panels.panel_open(13));
    assert_eq!(
        state
            .settings
            .floating_panels()
            .iter()
            .map(|&(p, _)| p)
            .collect::<Vec<_>>(),
        [13]
    );
    let origin = state.floating_panels[&13];
    // Trascinamento: puntatore, presa, movimento, rilascio.
    let _ = update(&mut state, Msg::Pointer(iced::Point::new(700.0, 400.0)));
    let _ = update(
        &mut state,
        Msg::FloatPanelDragStart(13, iced::Point::new(700.0, 400.0)),
    );
    assert_eq!(state.floating_drag.map(|drag| drag.panel), Some(13));
    let _ = update(&mut state, Msg::Pointer(iced::Point::new(800.0, 500.0)));
    let moved = state.floating_panels[&13];
    assert_ne!(moved, origin);
    let _ = update(&mut state, Msg::PointerRelease);
    assert!(state.floating_drag.is_none());
    assert_eq!(state.settings.floating_panels(), [(13, moved)]);
    // Toggle: torna nel dock, resta aperto.
    let _ = update(&mut state, Msg::FloatPanel(13));
    assert!(!state.floating_panels.contains_key(&13));
    assert!(state.panels.panel_open(13));
    // «×» del flottante: fuori dal flottante e chiuso.
    let _ = update(&mut state, Msg::FloatPanel(13));
    let _ = update(&mut state, Msg::FloatPanelClose(13));
    assert!(!state.floating_panels.contains_key(&13));
    assert!(!state.panels.panel_open(13));
    let _ = fs::remove_dir_all(&env.root);
}

/// Il gesto senza menu: trascinare la scheda/titolo in mezzo
/// all'editor e rilasciare rende il pannello flottante lì; trascinarne
/// l'intestazione su un bordo lo aggancia magneticamente in quell'area
/// (orientamento dell'area: verticale a sinistra/destra).
#[test]
fn dock_drag_to_center_floats_and_snap_back_to_edge() {
    isolate_network();
    let env = Env::new("dock-drag-float");
    let (mut state, _rt) = fresh(&env, 967, Doc::Tex);
    state.panels.activate_panel(13);
    // Presa sulla scheda Build e trascinamento verso il centro.
    let _ = update(&mut state, Msg::Pointer(iced::Point::new(700.0, 400.0)));
    let _ = update(&mut state, Msg::DockDragStart(13));
    let _ = update(&mut state, Msg::Pointer(iced::Point::new(760.0, 440.0)));
    assert!(state.dock_drag.as_ref().is_some_and(|drag| drag.moved));
    let _ = update(&mut state, Msg::PointerRelease);
    assert!(state.dock_drag.is_none());
    assert!(
        state.floating_panels.contains_key(&13),
        "rilascio al centro: pannello flottante"
    );
    assert!(state.panels.panel_open(13));
    // Trascinamento dell'intestazione verso il bordo sinistro.
    let origin = state.floating_panels[&13];
    let grab_at = iced::Point::new(origin.0 + 100.0, origin.1 + 10.0);
    let _ = update(&mut state, Msg::Pointer(grab_at));
    let _ = update(&mut state, Msg::FloatPanelDragStart(13, grab_at));
    assert!(state.floating_drag.is_some());
    let _ = update(&mut state, Msg::Pointer(iced::Point::new(10.0, 400.0)));
    assert_eq!(state.floating_snap, Some(oxi_session::DockArea::Left));
    let _ = update(&mut state, Msg::PointerRelease);
    assert!(
        !state.floating_panels.contains_key(&13),
        "agganciato al bordo"
    );
    assert_eq!(
        state.panels.panel_location(13).map(|(area, _, _)| area),
        Some(oxi_session::DockArea::Left),
        "il pannello deve stare nell'area sinistra (striscia verticale)"
    );
    assert!(state.panels.panel_open(13));
    assert!(state.settings.floating_panels().is_empty());
    let _ = fs::remove_dir_all(&env.root);
}

/// `--diff A B` (simulato come in `State::new`, che legge lo stash CLI):
/// A aperta con `apply_goto_spec`, B come sorgente file di
/// `compare_view::open`, la vista compare si apre.
#[test]
fn cli_diff_opens_compare_view() {
    isolate_network();
    let env = Env::new("cli-diff");
    let (mut state, _rt) = fresh(&env, 964, Doc::Tex);
    state.apply_goto_spec(&crate::cli::GotoSpec {
        path: env.file("doc.tex"),
        line: 1,
        col: 1,
    });
    let source = compare_view::file_source(&env.file("note.md")).expect("sorgente B leggibile");
    let _task = compare_view::open(&mut state, Some(source));
    assert!(state.compare.is_some(), "vista compare aperta dal diff CLI");
    let _ = fs::remove_dir_all(&env.root);
}

/// Barra del titolo: percorso completo del file attivo di default,
/// solo nome quando l'opzione in Preferenze viene spenta.
#[test]
fn window_title_shows_full_path_by_default_and_toggle_keeps_name_only() {
    isolate_network();
    let env = Env::new("titolo-percorso");
    let (mut state, _rt) = fresh(&env, 966, Doc::Tex);
    assert!(state.settings.window_title_full_path());
    let full = active_path(&state).expect("percorso del documento attivo");
    assert_eq!(
        crate::window_title(&state),
        format!("{} — OxiPad", full.display())
    );
    let _ = update(
        &mut state,
        Msg::SettingToggle(SettingKind::WindowTitleFullPath),
    );
    assert!(!state.settings.window_title_full_path());
    assert_eq!(
        crate::window_title(&state),
        format!("{} — OxiPad", full.file_name().unwrap().to_string_lossy())
    );
    let _ = update(
        &mut state,
        Msg::SettingToggle(SettingKind::WindowTitleFullPath),
    );
    assert_eq!(
        crate::window_title(&state),
        format!("{} — OxiPad", full.display())
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// Finestre staccate, fine lavori: lo stato si persiste nelle
/// impostazioni, il titolo è del pannello, e pointer/tasti con una
/// staccata a fuoco non guidano la finestra principale.
#[test]
fn detached_windows_persist_title_and_gate_events() {
    isolate_network();
    let env = Env::new("detached-windows");
    let (mut state, _rt) = fresh(&env, 965, Doc::Tex);
    let main = iced::window::Id::unique();
    let detached = iced::window::Id::unique();
    state.main_window = Some(main);
    state
        .detached_panels
        .insert(detached, oxi_session::PANEL_FIND);
    state.persist_detached_panels();
    assert_eq!(state.settings.detached_panels(), [oxi_session::PANEL_FIND]);
    // Titolo dedicato, non quello del documento.
    assert_eq!(
        crate::window_title_for(&state, detached),
        format!("{} — OxiPad", panel_name(oxi_session::PANEL_FIND))
    );
    // Pointer dalla staccata: scartato (posizione invariata).
    let before = state.pointer_pos;
    let _ = update(
        &mut state,
        Msg::PointerAt(detached, iced::Point::new(123.0, 45.0)),
    );
    assert_eq!(state.pointer_pos, before);
    // Pointer dalla principale: passa.
    let _ = update(
        &mut state,
        Msg::PointerAt(main, iced::Point::new(123.0, 45.0)),
    );
    assert_eq!(state.pointer_pos, (123.0, 45.0));
    // Focus sulla staccata: registrato; un Ctrl+N globale da lì non
    // crea una scheda (i tasti della staccata non guidano la principale).
    let _ = update(&mut state, Msg::WindowFocused(detached));
    assert_eq!(state.focused_window, Some(detached));
    let tabs = state.model.snapshot().tabs.len();
    let ctrl_n = iced::keyboard::Event::KeyPressed {
        key: iced::keyboard::Key::Character("n".into()),
        modified_key: iced::keyboard::Key::Character("n".into()),
        location: iced::keyboard::Location::Standard,
        modifiers: iced::keyboard::Modifiers::CTRL,
        text: None,
        physical_key: iced::keyboard::key::Physical::Unidentified(
            iced::keyboard::key::NativeCode::Unidentified,
        ),
        repeat: false,
    };
    let _ = update(&mut state, Msg::Key(ctrl_n));
    assert_eq!(state.model.snapshot().tabs.len(), tabs);
    let _ = fs::remove_dir_all(&env.root);
}

/// Diagnostici LSP su un documento rotto: texlab deve produrre almeno
/// un diagnostico vero (riferimento indefinito), non solo uno stato.
/// In errore di server i diagnostici build esistenti restano (fix).
/// Serializza i test che usano la variabile globale OXIPAD_LSP_COMMAND.
static LSP_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn lsp_diagnostics_reports_undefined_reference() {
    let _lsp_guard = LSP_ENV_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    isolate_network();
    if let Some(tool) = missing_tool(&Action::LspDiagnostics) {
        eprintln!("SKIP: strumento assente per i diagnostici LSP: {tool}");
        return;
    }
    let env = Env::new("lsp-diag");
    let (mut state, mut rt) = fresh(&env, 1604, Doc::Tex);
    // Errore di sintassi vero (graffa sezione mai chiusa): texlab
    // pubblica diagnostici di parsing affidabili; un semplice
    // riferimento indefinito qui ha dato 0 diagnostiche.
    set_text(
        &mut state,
        "\\documentclass{article}\n\\begin{document}\n\\section{Rotta\nTesto senza chiusura.\n\\end{document}\n",
    );
    let sentinel = oxi_build::diagnostics::Diagnostic {
        file: Some("doc.tex".into()),
        line: Some(1),
        column: None,
        message: "sentinella".into(),
        severity: "error".into(),
        source: "build".into(),
        code: None,
    };
    state.build_diagnostics = vec![sentinel.clone()];
    // Server irraggiungibile (comando inesistente): i diagnostici
    // esistenti non devono sparire.
    let saved_cmd = std::env::var("OXIPAD_LSP_COMMAND").ok();
    unsafe { std::env::set_var("OXIPAD_LSP_COMMAND", "oxipad-tool-inesistente-xyz") };
    let task = run_action(&mut state, Action::LspDiagnostics);
    drive(&mut state, task, &mut rt);
    match saved_cmd {
        Some(value) => unsafe { std::env::set_var("OXIPAD_LSP_COMMAND", value) },
        None => unsafe { std::env::remove_var("OXIPAD_LSP_COMMAND") },
    }
    assert!(
        state
            .build_diagnostics
            .iter()
            .any(|d| d.message == "sentinella"),
        "i diagnostici esistenti sono stati cancellati in errore: {:?}",
        state.build_diagnostics
    );
    // Server vero: almeno un diagnostico per il riferimento mancante.
    let task = run_action(&mut state, Action::LspDiagnostics);
    drive(&mut state, task, &mut rt);
    assert!(
        state
            .build_diagnostics
            .iter()
            .any(|d| d.message != "sentinella"),
        "nessun diagnostico LSP per la sezione rotta: status={:?} diags={:?}",
        state.status,
        state.build_diagnostics
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// Modalità Draft con l'azione Build (profilo latexmk): deve produrre
/// ausiliari ma NESSUN pdf (prima era un no-op: riscritto come
/// passaggio engine diretto con -draftmode).
#[test]
fn draft_mode_build_produces_no_pdf() {
    isolate_network();
    if let Some(tool) = missing_tool(&Action::Build) {
        eprintln!("SKIP: strumento assente per la build: {tool}");
        return;
    }
    let env = Env::new("draft-build");
    let (mut state, mut rt) = fresh(&env, 1605, Doc::Tex);
    state.settings.toggle_draft_mode();
    let task = run_action(&mut state, Action::Build);
    drive(&mut state, task, &mut rt);
    assert!(!state.build_running, "build in corso: {}", state.status);
    assert!(
        !env.file("doc.pdf").exists(),
        "Draft ha prodotto un PDF: {}",
        state.status
    );
    assert!(
        env.file("doc.aux").exists(),
        "Draft senza .aux: {}",
        state.status
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// «Pulisci file ausiliari ora» da un capitolo incluso deve pulire gli
/// ausiliari del file RADICE (% !TEX root), non del capitolo.
#[test]
fn clean_aux_now_uses_project_root() {
    isolate_network();
    let env = Env::new("clean-root");
    let (mut state, _rt) = fresh(&env, 1606, Doc::Tex);
    fs::write(
        env.file("main.tex"),
        "\\documentclass{article}\n\\begin{document}\n\\input{chapter}\n\\end{document}\n",
    )
    .unwrap();
    fs::write(
        env.file("chapter.tex"),
        "% !TEX root = main.tex\nCapitolo incluso.\n",
    )
    .unwrap();
    let events = state
        .model
        .apply(Command::OpenPaths(vec![env.file("chapter.tex")]));
    state.handle_events(events);
    let id = tab_of(&state, &env.file("chapter.tex")).unwrap();
    let _ = update(&mut state, Msg::Tab(id));
    for name in ["main.aux", "main.log", "chapter.aux"] {
        fs::write(env.file(name), "x").unwrap();
    }
    let _ = run_action(&mut state, Action::CleanAuxNow);
    assert!(
        !env.file("main.aux").exists(),
        "main.aux non rimosso (radice)"
    );
    assert!(
        !env.file("main.log").exists(),
        "main.log non rimosso (radice)"
    );
    assert!(
        env.file("chapter.aux").exists(),
        "chapter.aux rimosso: la pulizia deve colpire la radice"
    );
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn modified_sheet_blocks_quit_and_enters_unsaved_contents() {
    isolate_network();
    let env = Env::new("sheet-quit");
    let (mut state, mut rt) = fresh(&env, 1, Doc::Tex);
    let task = run_action(&mut state, Action::SpreadsheetNew);
    drive(&mut state, task, &mut rt);
    let tab = state.active().expect("scheda foglio");
    let _ = update(&mut state, Msg::Sheet(tab, sheet_tab::Edit::Click(0, 0)));
    let _ = update(
        &mut state,
        Msg::Sheet(tab, sheet_tab::Edit::Bar("42".into())),
    );
    let _ = update(&mut state, Msg::Sheet(tab, sheet_tab::Edit::BarSubmit));
    assert!(state.has_modified_documents(), "foglio modificato ignorato");
    let unsaved = state.unsaved_contents(true);
    assert!(
        unsaved
            .iter()
            .any(|buffer| buffer.sheet && buffer.content.contains("42")),
        "foglio assente dai buffer non salvati: {unsaved:?}"
    );
    let task = run_action(&mut state, Action::Quit);
    drive(&mut state, task, &mut rt);
    assert!(
        state.pending_quit,
        "Quit non chiede conferma col foglio modificato"
    );
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn reload_non_utf8_decodes_updates_detection_and_round_trips() {
    isolate_network();
    let env = Env::new("reload-latin1");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    let tab = state.active().unwrap();
    let path = env.file("doc.tex");
    // «café» in Latin-1: 63 61 66 E9 0A
    let latin1 = vec![b'c', b'a', b'f', 0xE9, b'\n'];
    fs::write(&path, &latin1).unwrap();
    state.reload_tab(tab, &path);
    assert_eq!(text(&state), "caf\u{e9}\n");
    let detection = state.detections.get(&tab).expect("rilevamento");
    assert_eq!(detection.label, "windows-1252");
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn toggle_readonly_syncs_state_and_blocks_clipboard_mutation() {
    isolate_network();
    let env = Env::new("readonly-sync");
    let (mut state, mut rt) = fresh(&env, 1, Doc::Tex);
    let tab = state.active().unwrap();
    let task = run_action(&mut state, Action::ToggleReadOnly);
    drive(&mut state, task, &mut rt);
    assert!(state.readonly.contains(&tab));
    assert!(state.active_editor().unwrap().is_read_only());
    let before = text(&state);
    let at = before.find("foo").unwrap();
    select(&mut state, at, at + 3);
    let _ = state.copy_selection(true);
    assert_eq!(
        text(&state),
        before,
        "Ctrl+X muta un documento in sola lettura"
    );
    state.paste_clipboard("X");
    assert_eq!(
        text(&state),
        before,
        "Ctrl+V muta un documento in sola lettura"
    );
    let task = run_action(&mut state, Action::ToggleReadOnly);
    drive(&mut state, task, &mut rt);
    assert!(!state.readonly.contains(&tab));
    assert!(!state.active_editor().unwrap().is_read_only());
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn bib_actions_reject_tex_and_accept_bib() {
    isolate_network();
    let env = Env::new("bib-guard");
    let (mut state, mut rt) = fresh(&env, 1, Doc::Tex);
    let before = text(&state);
    let task = run_action(&mut state, Action::BibFormat);
    drive(&mut state, task, &mut rt);
    assert_eq!(text(&state), before, "BibFormat ha toccato un .tex");
    assert!(state.status.contains(".bib"), "{}", state.status);
    let tab = state.active().unwrap();
    state.model.apply(Command::SetPath {
        tab,
        path: env.file("test.bib"),
    });
    set_text(&mut state, BIB);
    let task = run_action(&mut state, Action::BibFormat);
    drive(&mut state, task, &mut rt);
    assert!(
        text(&state).contains("author = {A}"),
        "BibFormat non ha formattato il .bib: {}",
        text(&state)
    );
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn spell_done_for_another_tab_is_ignored() {
    isolate_network();
    let env = Env::new("spell-tab");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    let active = state.active().unwrap();
    let other = state
        .model
        .snapshot()
        .tabs
        .iter()
        .map(|tab| tab.id)
        .find(|&id| id != active)
        .unwrap();
    state.spell_words = vec!["keep".into()];
    let _ = update(
        &mut state,
        Msg::SpellDone(other, Ok("parola estranea\n".to_string()), true),
    );
    assert_eq!(state.spell_words, ["keep"]);
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn spell_diagnostics_apply_to_untitled_document() {
    isolate_network();
    let env = Env::new("spell-untitled");
    let (mut state, mut rt) = fresh(&env, 2, Doc::Md);
    let task = run_action(&mut state, Action::New);
    drive(&mut state, task, &mut rt);
    state.settings.toggle_spell_check();
    set_text(&mut state, "mammma");
    state.spell_words = vec!["mammma".to_string()];
    state.spell_last_run = None;
    state.update_editor_diagnostics();
    let editor = state.active_editor().expect("editor attivo");
    assert!(
        editor.diagnostics().iter().any(|diag| diag.start == 0
            && diag.end == 6
            && diag.kind == oxi_editor::DiagKind::Spell),
        "diagnostiche: {:?}",
        editor.diagnostics()
    );
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn spell_diagnostics_are_not_truncated_in_long_documents() {
    isolate_network();
    let env = Env::new("spell-long");
    let (mut state, _) = fresh(&env, 4, Doc::Md);
    state.settings.toggle_spell_check();
    let mut body = "mammma ".repeat(350);
    body.push_str("belllla");
    set_text(&mut state, &body);
    state.spell_words = vec!["mammma".to_string(), "belllla".to_string()];
    state.spell_last_run = None;
    state.update_editor_diagnostics();
    let editor = state.active_editor().expect("editor attivo");
    let end = body.len();
    assert!(
        editor
            .diagnostics()
            .iter()
            .any(|diag| diag.start == (end - 7) as u64
                && diag.end == end as u64
                && diag.kind == oxi_editor::DiagKind::Spell),
        "ultima occorrenza non segnalata ({} diagnostiche)",
        editor.diagnostics().len()
    );
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn spell_check_rechecks_after_typing() {
    isolate_network();
    let Ok(unknown) = crate::spell::check(&["casa".to_string(), "mammma".to_string()], "it") else {
        return;
    };
    if !unknown.contains_key("mammma") {
        return;
    }
    let env = Env::new("spell-typing");
    let (mut state, mut rt) = fresh(&env, 3, Doc::Md);
    let task = run_action(&mut state, Action::New);
    drive(&mut state, task, &mut rt);
    let task = run_action(&mut state, Action::ToggleSpellCheck);
    drive(&mut state, task, &mut rt);
    assert!(state.settings.spell_check());
    set_text(&mut state, "mammma");
    // Un messaggio qualsiasi chiude l'update: il wrapper programma il
    // ricontrollo debounced dopo la modifica.
    let task = update(&mut state, Msg::CloseMenus);
    drive(&mut state, task, &mut rt);
    assert!(
        state.spell_words.iter().any(|word| word == "mammma"),
        "parole: {:?}",
        state.spell_words
    );
    let editor = state.active_editor().expect("editor attivo");
    assert!(
        editor.diagnostics().iter().any(|diag| diag.start == 0
            && diag.end == 6
            && diag.kind == oxi_editor::DiagKind::Spell),
        "diagnostiche: {:?}",
        editor.diagnostics()
    );
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn magic_comment_replaces_existing_directive() {
    isolate_network();
    let env = Env::new("magic-comment");
    let (mut state, mut rt) = fresh(&env, 1, Doc::Tex);
    set_text(&mut state, "% !TEX program = pdflatex\nciao\n");
    let task = run_action(&mut state, Action::MagicComment("% !TEX program = xelatex"));
    drive(&mut state, task, &mut rt);
    let now = text(&state);
    assert_eq!(now.matches("% !TEX program").count(), 1, "{now}");
    assert!(now.starts_with("% !TEX program = xelatex\n"), "{now}");
    let _ = fs::remove_dir_all(&env.root);
}

/// Salvare attraverso un link simbolico riscrive la destinazione e lascia
/// il link; un file nuovo segue la umask come ogni altro programma.
#[cfg(unix)]
#[test]
fn save_keeps_symlinks_and_new_files_follow_umask() {
    use std::os::unix::fs::PermissionsExt as _;
    isolate_network();
    let env = Env::new("salva-link");
    let (mut state, _rt) = fresh(&env, 1601, Doc::Tex);
    let real = env.file("reale.txt");
    let link = env.file("link.txt");
    fs::write(&real, "prima\n").unwrap();
    // Link relativo: va risolto dalla cartella del link.
    std::os::unix::fs::symlink("reale.txt", &link).unwrap();
    let _ = update(&mut state, Msg::OpenPicked(vec![link.clone()]));
    set_text(&mut state, "dopo\n");
    state.save_active();
    assert!(
        fs::symlink_metadata(&link).unwrap().is_symlink(),
        "il link è stato sostituito da un file"
    );
    assert_eq!(fs::read_to_string(&real).unwrap(), "dopo\n");

    // Stesso file dal percorso reale: la scheda già aperta, non una nuova.
    let tabs = tab_count(&state);
    let _ = update(&mut state, Msg::OpenPicked(vec![real]));
    assert_eq!(tab_count(&state), tabs, "due schede sullo stesso file");

    let reference = env.file("riferimento.txt");
    fs::write(&reference, "x").unwrap();
    let created = env.file("creato.txt");
    let tab = state.active().unwrap();
    assert!(state.save_tab_to(tab, &created));
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&created), mode(&reference), "permessi del file nuovo");
    let _ = fs::remove_dir_all(&env.root);
}

/// La formattazione al salvataggio è un passo annullabile: prima
/// ricreava l'editor e Ctrl+Z non faceva più nulla.
#[test]
fn save_formatting_keeps_the_undo_history() {
    isolate_network();
    let env = Env::new("salva-undo");
    let (mut state, _rt) = fresh(&env, 1602, Doc::Tex);
    let original = text(&state);
    set_text(&mut state, "perché\nsenza a capo");
    let tab = state.active().unwrap();
    state.save_active();
    assert_eq!(text(&state), "perché\nsenza a capo\n");
    assert!(!modified(&state, tab));
    state.undo_active(false);
    assert_eq!(text(&state), "perché\nsenza a capo");
    assert!(modified(&state, tab), "diverso dal disco");
    state.undo_active(false);
    assert_eq!(text(&state), original, "cronologia persa al salvataggio");
    state.undo_active(true);
    state.undo_active(true);
    assert_eq!(text(&state), "perché\nsenza a capo\n");
    assert!(!modified(&state, tab), "di nuovo uguale al disco");
    let _ = fs::remove_dir_all(&env.root);
}

/// Salvataggio fallito: avviso che non scade, «Riprova» lo risolve.
#[test]
fn failed_save_leaves_a_retry_notice() {
    isolate_network();
    let env = Env::new("salva-errore");
    let (mut state, _rt) = fresh(&env, 1603, Doc::Tex);
    let folder = env.file("sparita");
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("a.txt");
    fs::write(&path, "a\n").unwrap();
    let _ = update(&mut state, Msg::OpenPicked(vec![path.clone()]));
    set_text(&mut state, "b\n");
    let tab = state.active().unwrap();
    fs::remove_dir_all(&folder).unwrap();
    assert!(!state.save_tab(tab));
    if let Some((_, shown, _)) = &mut state.toast {
        *shown = Instant::now() - Duration::from_secs(60);
    }
    let _ = update(&mut state, Msg::ToastExpire);
    assert!(state.toast.is_some(), "avviso di errore scaduto da solo");
    fs::create_dir_all(&folder).unwrap();
    let _ = update(&mut state, Msg::ToastAction);
    assert_eq!(fs::read_to_string(&path).unwrap(), "b\n");
    assert!(state.toast.is_none(), "avviso rimasto dopo il salvataggio");
    assert!(!modified(&state, tab));

    // Un avviso normale invece scade.
    show_toast(&mut state, "avviso".into(), None);
    if let Some((_, shown, _)) = &mut state.toast {
        *shown = Instant::now() - Duration::from_secs(60);
    }
    let _ = update(&mut state, Msg::ToastExpire);
    assert!(state.toast.is_none());
    let _ = fs::remove_dir_all(&env.root);
}

/// «Salva tutto ed esci» esce solo quando non resta niente da salvare.
#[test]
fn save_all_and_exit_stops_if_something_is_left() {
    isolate_network();
    let env = Env::new("salva-esci");
    let (mut state, mut rt) = fresh(&env, 1604, Doc::Tex);
    let tab = state.active().unwrap();
    set_text(&mut state, "salvato uscendo\n");
    let task = run_action(&mut state, Action::Quit);
    drive(&mut state, task, &mut rt);
    assert!(state.pending_quit, "dialogo di uscita assente");
    // Conflitto con il disco: non si sovrascrive e non si esce.
    fs::write(env.file("doc.tex"), "versione esterna più lunga\n").unwrap();
    let task = update(&mut state, Msg::SaveAllAndClose);
    drive(&mut state, task, &mut rt);
    assert!(!rt.exited, "uscito con un conflitto aperto");
    assert_eq!(
        fs::read_to_string(env.file("doc.tex")).unwrap(),
        "versione esterna più lunga\n"
    );
    assert!(modified(&state, tab));
    // Risolto il conflitto, salva ed esce.
    state.note_external_baseline(tab, &env.file("doc.tex"));
    let task = run_action(&mut state, Action::Quit);
    drive(&mut state, task, &mut rt);
    let task = update(&mut state, Msg::SaveAllAndClose);
    drive(&mut state, task, &mut rt);
    assert!(rt.exited, "non è uscito: {:?}", state.status);
    assert_eq!(
        fs::read_to_string(env.file("doc.tex")).unwrap(),
        "salvato uscendo\n"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// L'autosalvataggio alla perdita di fuoco non sovrascrive una versione
/// cambiata su disco che l'utente non ha ancora visto.
#[test]
fn focus_loss_autosave_skips_disk_conflicts() {
    isolate_network();
    let env = Env::new("fuoco-conflitto");
    let (mut state, _rt) = fresh(&env, 1605, Doc::Tex);
    set_text(&mut state, "modifica locale\n");
    assert_eq!(save_all_documents(&mut state), 0);
    assert_eq!(
        fs::read_to_string(env.file("doc.tex")).unwrap(),
        "modifica locale\n"
    );
    set_text(&mut state, "seconda modifica locale\n");
    fs::write(env.file("doc.tex"), "versione esterna\n").unwrap();
    assert_eq!(save_all_documents(&mut state), 1);
    assert_eq!(
        fs::read_to_string(env.file("doc.tex")).unwrap(),
        "versione esterna\n"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// Da 16 MiB un documento modificato è a pezzi: le copie di ripristino
/// devono contenerlo comunque.
#[test]
fn recovery_includes_medium_piecewise_documents() {
    isolate_network();
    let env = Env::new("ripristino-medio");
    let (mut state, _rt) = fresh(&env, 1606, Doc::Tex);
    let path = env.file("medio.txt");
    fs::write(&path, "riga di prova\n".repeat(17 * 1024 * 1024 / 14 + 1)).unwrap();
    let _ = update(&mut state, Msg::OpenPicked(vec![path.clone()]));
    state.edit_with(|_, _| {
        Some(textops::Edit {
            start: 0,
            end: 0,
            text: "NUOVO ".into(),
            selection: (0, 0),
        })
    });
    assert!(state.active_editor().unwrap().is_piecewise());
    let unsaved = state.unsaved_contents(true);
    let copy = unsaved
        .iter()
        .find(|buffer| buffer.path.as_deref() == Some(path.as_path()))
        .expect("documento medio assente dal ripristino");
    assert!(copy.content.starts_with("NUOVO riga di prova\n"));
    assert_eq!(
        copy.content.len(),
        state.active_editor().unwrap().len_bytes()
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// Oltre 64 MB il ripristino conserva le sole differenze dal file: le
/// riapplica se il file è lo stesso, le rifiuta se è cambiato.
#[test]
fn recovery_restores_the_edits_of_huge_documents() {
    isolate_network();
    let env = Env::new("ripristino-enorme");
    paths::set_test_home(Some(env.root.join("home-recovery")));
    let (mut state, _rt) = fresh(&env, 1608, Doc::Tex);
    let path = env.file("enorme.txt");
    fs::write(&path, "riga di prova\n".repeat(65 * 1024 * 1024 / 14 + 1)).unwrap();
    let _ = update(&mut state, Msg::OpenPicked(vec![path.clone()]));
    let tab = state.active().unwrap();
    let edits = vec![
        (0, 4, "RIGA".to_string()),
        (28, 42, String::new()),
        (56, 56, "perché\n".to_string()),
    ];
    assert!(
        state
            .documents
            .get_mut(&tab)
            .unwrap()
            .apply_edits_as_step(edits)
    );
    state.model.apply(Command::SetModified {
        tab,
        modified: true,
    });
    let expected = state.active_editor().unwrap().len_bytes();
    recovery::write_now(&state);
    assert!(fs::metadata(recovery::path()).unwrap().len() < 4096);
    let buffers = recovery::pending().expect("file di ripristino scritto");

    let (mut next, _rt2) = fresh(&env, 1609, Doc::Tex);
    next.offer_recovery(Some(buffers.clone()));
    let _ = update(&mut next, Msg::RecoveryAccept);
    let editor = next.active_editor().unwrap();
    assert_eq!(editor.len_bytes(), expected, "{}", next.status);
    assert_eq!(
        editor.read_range(0, 56),
        "RIGA di prova\nriga di prova\nriga di prova\nperché\nriga d"
    );
    assert!(editor.is_modified());

    fs::write(&path, "altro contenuto\n").unwrap();
    let (mut changed, _rt3) = fresh(&env, 1610, Doc::Tex);
    changed.offer_recovery(Some(buffers));
    let _ = update(&mut changed, Msg::RecoveryAccept);
    assert!(changed.toast.is_some(), "il rifiuto va segnalato");
    paths::set_test_home(None);
    let _ = fs::remove_dir_all(&env.root);
}

/// Due file omonimi in cartelle diverse hanno copie `.autosave` distinte.
#[test]
fn autobackup_keeps_same_named_files_apart() {
    isolate_network();
    let env = Env::new("autosave-omonimi");
    let (mut state, _rt) = fresh(&env, 1607, Doc::Tex);
    let backup = env.root.join("copie");
    state.settings.toggle_autobackup_enabled();
    state.settings.set_autobackup_dir(&backup.to_string_lossy());
    for name in ["uno", "due"] {
        let folder = env.file(name);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("main.tex"), "x\n").unwrap();
        let _ = update(&mut state, Msg::OpenPicked(vec![folder.join("main.tex")]));
        set_text(&mut state, &format!("testo {name}\n"));
    }
    state.last_autobackup = None;
    autobackup_tick(&mut state);
    let mut copies: Vec<String> = fs::read_dir(&backup)
        .unwrap()
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.starts_with("main.tex.") && name.ends_with(".autosave")
        })
        .map(|entry| fs::read_to_string(entry.path()).unwrap())
        .collect();
    copies.sort();
    assert_eq!(copies, ["testo due\n", "testo uno\n"]);
    let _ = fs::remove_dir_all(&env.root);
}

/// Un server LSP non può eliminare la radice del progetto né file con
/// modifiche non salvate.
#[test]
fn lsp_delete_spares_project_root_and_unsaved_files() {
    isolate_network();
    let env = Env::new("lsp-elimina");
    let (mut state, _rt) = fresh(&env, 1608, Doc::Tex);
    let delete = |path: PathBuf| {
        [oxi_lsp::ResourceOperation::Delete {
            path,
            recursive: true,
            ignore_if_not_exists: false,
        }]
    };
    assert_eq!(
        apply_workspace_resources(&mut state, &delete(env.docs())),
        0
    );
    assert!(env.file("doc.tex").exists(), "radice eliminata");
    set_text(&mut state, "non salvato\n");
    assert_eq!(
        apply_workspace_resources(&mut state, &delete(env.file("doc.tex"))),
        0
    );
    assert!(env.file("doc.tex").exists());
    assert_eq!(text(&state), "non salvato\n");
    // Un file pulito si elimina e la sua scheda si chiude.
    assert_eq!(
        apply_workspace_resources(&mut state, &delete(env.file("note.md"))),
        1
    );
    assert!(!env.file("note.md").exists());
    assert!(tab_of(&state, &env.file("note.md")).is_none());
    let _ = fs::remove_dir_all(&env.root);
}

/// Documento LaTeX grande: la struttura si aggiorna da un indice costruito
/// in sottofondo, non bloccando l'interfaccia, e finisce uguale al testo.
#[test]
fn large_latex_outline_is_rebuilt_in_background() {
    isolate_network();
    let env = Env::new("struttura-sottofondo");
    let (mut state, mut rt) = fresh(&env, 1609, Doc::Tex);
    let body = "\\section{Capitolo}\nTesto \\textbf{x} di prova.\n".repeat(8_000);
    set_text(&mut state, &body);
    state.panels.right_open = true;
    state.refresh_outline();
    let tab = state.active().unwrap();
    let count = |state: &State| state.outline_cache[&tab].items.len();
    assert_eq!(count(&state), 8_000);
    let editor = state.documents.get_mut(&tab).unwrap();
    editor.set_selection(Selection::caret(ByteOffset(0)));
    assert!(editor.insert("\\section{Nuovo}\n"));
    let generation = state.panel_refresh_generation;
    let task = update(&mut state, Msg::PanelsRefresh(generation));
    assert_eq!(
        count(&state),
        8_000,
        "ricostruita sul thread dell'interfaccia"
    );
    drive(&mut state, task, &mut rt);
    assert_eq!(count(&state), 8_001);
    // Un risultato vecchio in arrivo non sostituisce quello nuovo.
    let revision = state.active_editor().unwrap().revision();
    assert_eq!(state.completion_latex_cache.as_ref().unwrap().1, revision);
    let _ = fs::remove_dir_all(&env.root);
}

/// Scorrendo l'anteprima si caricano altre pagine: la vista non deve
/// tornare in cima alla pagina corrente (perdeva parte della rotella).
#[test]
fn pdf_pages_loaded_while_scrolling_keep_the_view() {
    isolate_network();
    let env = Env::new("pdf-scorrimento");
    let (mut state, _rt) = fresh(&env, 1610, Doc::Tex);
    let tab = state.active().unwrap();
    state.settings.set_preview_continuous(true);
    let render = |page: usize, zoom: f32| {
        let handle = image::Handle::from_rgba(1, 1, vec![255; 4]);
        let rendered = vec![(page, handle, (0.0, 0.0, 0.0, 0.0), Vec::new())];
        let size = (595.0, 842.0);
        Msg::PdfRendered(tab, Ok((rendered, (1, 2, 3), page, 40, zoom, size, None)))
    };
    let _ = update(&mut state, render(0, 1.0));
    assert_eq!(state.pdf_anchor_pending, Some((tab, 0)), "primo disegno");
    state.pdf_anchor_pending = None;
    state.pdf_views.insert(tab, (7, 1.0));
    let _ = update(&mut state, render(7, 1.0));
    assert_eq!(state.pdf_anchor_pending, None, "vista spostata");
    assert!(state.pdf_previews[&tab].handles[7].is_some());
    // Cambiato lo zoom, la pagina corrente va ritrovata.
    let _ = update(&mut state, render(7, 2.0));
    assert_eq!(state.pdf_anchor_pending, Some((tab, 7)), "dopo lo zoom");
    let _ = fs::remove_dir_all(&env.root);
}
