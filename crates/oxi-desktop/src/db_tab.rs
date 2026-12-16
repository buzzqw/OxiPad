//! Database (P-06), come `plugins/db_plugin.py` + `ui/db_widget.py` di
//! upstream: Plugin › Database › «Nuova connessione…», «Connessioni
//! salvate…», «Gestione driver…». Ogni connessione apre una scheda con
//! l'albero dello schema, più schede di query (editor SQL colorato con
//! completamento, F5 / Ctrl+Invio), risultati paginati (100 righe) con
//! annullamento, modifica delle celle via UPDATE, cronologia, esportazione
//! (CSV, TSV, XLSX, ODS e in più Markdown e JSON) e «Genera SQL» con il
//! provider dell'AI Assistant.
//!
//! Rispetto a upstream: una connessione sola per scheda (upstream ne apriva
//! una per ogni query), `NULL` distinto dalla stringa vuota, driver
//! integrati (niente pip). Oracle è fuori ambito (ADR 0017).

use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use iced::widget::{column, row, text_editor};
use oxi_db::{Cancel, ConnInfo, Db, Kind, QueryResult, SslMode};

use super::*;

pub const PAGE_SIZE: usize = 100;
const HISTORY_MAX: usize = 50;
const ROW_H: f32 = 22.0;
const HEAD_H: f32 = 26.0;
const NUM_W: f32 = 46.0;
pub const EDITOR_ID: &str = "oxipad-db-editor";
pub const CELL_ID: &str = "oxipad-db-cell";
pub const GRID_ID: &str = "oxipad-db-grid";
const AI_ID: &str = "oxipad-db-ai";
const NAME_ID: &str = "oxipad-db-conn-name";
const ACCENT: Color = Color::from_rgb(0.19, 0.55, 0.78);
const RED: Color = Color::from_rgb(0.88, 0.31, 0.31);
const GREEN: Color = Color::from_rgb(0.25, 0.65, 0.35);

type Shared = Arc<Mutex<Option<Db>>>;

#[derive(Debug, Clone, PartialEq)]
pub struct SchemaItem {
    pub name: String,
    pub kind: String,
    pub columns: Vec<(String, String)>,
}

pub struct Query {
    pub title: String,
    pub editor: text_editor::Content,
    pub result: Option<QueryResult>,
    pub error: String,
    pub sql: String,
    pub offset: usize,
    pub editable: Option<String>,
    pub selected: Option<(usize, usize)>,
    pub editing: Option<(usize, usize, String)>,
    scroll: (f32, f32),
    view: (f32, f32),
}

impl Query {
    fn new(number: usize) -> Self {
        Self {
            title: format!("Query {number}"),
            editor: text_editor::Content::new(),
            result: None,
            error: String::new(),
            sql: String::new(),
            offset: 0,
            editable: None,
            selected: None,
            editing: None,
            scroll: (0.0, 0.0),
            view: (800.0, 400.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rows {
    Page,
    All,
    First,
}

#[derive(Debug, Clone)]
pub struct ExportUi {
    pub format: usize,
    pub delimiter: usize,
    pub encoding: usize,
    pub header: bool,
    pub rows: Rows,
    pub limit: String,
    /// «Esporta tabella…» dall'albero: esporta tutta la tabella.
    pub table: Option<String>,
    path: Option<PathBuf>,
}

pub const FORMATS: [(&str, &str); 6] = [
    ("CSV (.csv)", "csv"),
    ("TSV (.tsv)", "tsv"),
    ("Excel (.xlsx)", "xlsx"),
    ("OpenDocument (.ods)", "ods"),
    ("Markdown (.md)", "md"),
    ("JSON (.json)", "json"),
];
const DELIMITERS: [(&str, char); 4] = [
    ("Virgola  ,", ','),
    ("Punto e virgola  ;", ';'),
    ("Tabulazione  \\t", '\t'),
    ("Barra verticale  |", '|'),
];
const ENCODINGS: [&str; 4] = ["utf-8", "utf-8-sig", "latin-1", "utf-16"];

pub struct DbTab {
    pub info: ConnInfo,
    password: String,
    db: Shared,
    cancel: Arc<Mutex<Option<Cancel>>>,
    pub connected: bool,
    pub status: String,
    pub error: bool,
    pub schema: Vec<SchemaItem>,
    expanded: HashSet<String>,
    filter: String,
    pub queries: Vec<Query>,
    pub current: usize,
    counter: usize,
    pub busy: bool,
    running: usize,
    generation: u64,
    pub ai_open: bool,
    ai_prompt: String,
    ai_status: String,
    ai_busy: bool,
    pub export: Option<ExportUi>,
}

impl Drop for DbTab {
    fn drop(&mut self) {
        if self.busy {
            cancel_in_background(&self.cancel);
        }
    }
}

fn cancel_in_background(cancel: &Arc<Mutex<Option<Cancel>>>) {
    if let Some(cancel) = cancel.lock().expect("cancel").clone() {
        std::thread::spawn(move || cancel.cancel());
    }
}

#[derive(Debug, Clone)]
pub enum Edit {
    Connected(Result<Vec<SchemaItem>, String>),
    Refresh,
    Filter(String),
    Toggle(String),
    TableMenu(String),
    Insert(String),
    Snippet(String, bool),
    CopyText(String),
    Editor(text_editor::Action),
    Run,
    RunSelection,
    Cancel,
    Clear,
    Done(u64, Result<QueryResult, String>),
    Prev,
    Next,
    History,
    HistoryPick(String),
    HistoryClear,
    NewQuery,
    Select(usize),
    CloseQuery(usize),
    Cell(usize, usize),
    CellOpen(usize, usize),
    CellMenu(usize, usize),
    CellInput(String),
    CellCommit,
    CellCancel,
    SetNull(usize, usize),
    Updated(usize, usize, usize, Option<String>, Result<(), String>),
    Complete,
    Scrolled(f32, f32, f32, f32),
    AiToggle,
    AiPrompt(String),
    AiGenerate,
    AiDone(Result<String, String>),
    ExportOpen(Option<String>),
    ExportFormat(usize),
    ExportDelimiter(usize),
    ExportEncoding(usize),
    ExportHeader(bool),
    ExportRows(Rows),
    ExportLimit(String),
    ExportOk,
    ExportCancel,
    ExportPicked(Option<PathBuf>),
    Exported(Result<usize, String>),
}

// ── Connessioni salvate ──────────────────────────────────────────────────

pub fn saved(state: &State) -> Vec<ConnInfo> {
    serde_json::from_str(&state.settings.get_string("db/connections")).unwrap_or_default()
}

fn store(state: &mut State, list: &[ConnInfo]) {
    let text = serde_json::to_string(list).unwrap_or_else(|_| "[]".into());
    state.settings.set_string("db/connections", &text);
}

fn passwords(state: &State) -> HashMap<String, String> {
    serde_json::from_str(&state.settings.secret("db/passwords")).unwrap_or_default()
}

pub fn password(state: &State, name: &str) -> String {
    passwords(state).get(name).cloned().unwrap_or_default()
}

fn store_password(state: &State, name: &str, password: Option<&str>) {
    let mut map = passwords(state);
    match password {
        Some(password) if !password.is_empty() => {
            map.insert(name.to_string(), password.to_string());
        }
        _ => {
            map.remove(name);
        }
    }
    state.settings.set_secret(
        "db/passwords",
        &serde_json::to_string(&map).unwrap_or_default(),
    );
}

/// Aggiunge o sostituisce (per nome) una connessione salvata.
/// Storicamente salva sempre la password passata (vuota = rimuove il
/// segreto salvato): semantica invariante per i chiamanti esistenti.
#[allow(dead_code)] // API storica del modulo; il dialogo usa add_saved_choice.
pub fn add_saved(state: &mut State, info: &ConnInfo, password: &str, old_name: Option<&str>) {
    add_saved_choice(state, info, Some(password), old_name);
}

/// Come [`add_saved`], ma `password_store` decide il destino del segreto:
/// `Some(p)` salva `p` (vuoto = rimuove), `None` non tocca il segreto già
/// salvato per questo nome (la password digitata resta solo nella sessione
/// aperta). Il rinominare rimuove comunque il segreto del vecchio nome.
fn add_saved_choice(
    state: &mut State,
    info: &ConnInfo,
    password_store: Option<&str>,
    old_name: Option<&str>,
) {
    let mut list = saved(state);
    if let Some(old) = old_name.filter(|old| *old != info.name) {
        list.retain(|c| c.name != old);
        store_password(state, old, None);
    }
    match list.iter_mut().find(|c| c.name == info.name) {
        Some(slot) => *slot = info.clone(),
        None => list.push(info.clone()),
    }
    store(state, &list);
    if let Some(password) = password_store {
        store_password(state, &info.name, Some(password));
    }
}

fn remove_saved(state: &mut State, name: &str) {
    let mut list = saved(state);
    list.retain(|c| c.name != name);
    store(state, &list);
    store_password(state, name, None);
}

// ── Cronologia ───────────────────────────────────────────────────────────

fn history(state: &State) -> Vec<String> {
    serde_json::from_str(&state.settings.get_string("db/query_history")).unwrap_or_default()
}

fn history_add(state: &mut State, sql: &str) {
    let sql = sql.trim();
    if sql.is_empty() {
        return;
    }
    let mut list = history(state);
    list.retain(|entry| entry != sql);
    list.insert(0, sql.to_string());
    list.truncate(HISTORY_MAX);
    let text = serde_json::to_string(&list).unwrap_or_else(|_| "[]".into());
    state.settings.set_string("db/query_history", &text);
}

// ── Lavori in un thread ──────────────────────────────────────────────────

fn background<T: Send + 'static>(
    job: impl FnOnce() -> T + Send + 'static,
    done: impl Fn(T) -> Msg + Send + 'static,
    lost: impl Fn() -> Msg + Send + 'static,
) -> Task<Msg> {
    let (sender, receiver) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = sender.send(job());
    });
    Task::perform(receiver, move |result| match result {
        Ok(value) => done(value),
        Err(_) => lost(),
    })
}

/// Esegue `job` sulla connessione della scheda, aprendola se serve.
fn with_db<T>(
    shared: &Shared,
    cancel: &Arc<Mutex<Option<Cancel>>>,
    info: &ConnInfo,
    password: &str,
    job: impl FnOnce(&mut Db) -> Result<T, String>,
) -> Result<T, String> {
    let mut guard = shared.lock().map_err(|_| "connessione non disponibile")?;
    if guard.is_none() {
        let (db, handle) = Db::open(info, password)?;
        *cancel.lock().expect("cancel") = Some(handle);
        *guard = Some(db);
    }
    let db = guard.as_mut().expect("aperta");
    job(db)
}

fn load_schema(db: &mut Db) -> Result<Vec<SchemaItem>, String> {
    let tables = db.tables()?;
    // Una query per tutte le colonne; se il server la rifiuta (permessi
    // su information_schema), si torna a una query per tabella.
    let mut all = db.all_columns().ok();
    let mut schema = Vec::with_capacity(tables.len());
    for (index, (name, kind)) in tables.into_iter().enumerate() {
        // Oltre 500 oggetti le colonne arrivano espandendo il nodo.
        let columns = if index >= 500 {
            Vec::new()
        } else if let Some(all) = all.as_mut() {
            all.remove(&name).unwrap_or_default()
        } else {
            db.columns(&name).unwrap_or_default()
        };
        schema.push(SchemaItem {
            name,
            kind,
            columns,
        });
    }
    Ok(schema)
}

// ── Apertura ─────────────────────────────────────────────────────────────

/// Apre (o riattiva) la scheda della connessione.
pub fn open_connection(state: &mut State, info: ConnInfo, password: String) -> Task<Msg> {
    if let Some((&tab, _)) = state
        .db_tabs
        .iter()
        .find(|(_, db)| db.info.name == info.name)
    {
        let events = state.model.apply(Command::ActivateTab(tab));
        state.handle_events(events);
        return Task::none();
    }
    let events = state.model.apply(Command::NewUntitled);
    state.handle_events(events);
    let Some(tab) = state.active() else {
        return Task::none();
    };
    state.documents.remove(&tab);
    let db = DbTab {
        info,
        password,
        db: Arc::new(Mutex::new(None)),
        cancel: Arc::new(Mutex::new(None)),
        connected: false,
        status: "Connessione…".into(),
        error: false,
        schema: Vec::new(),
        expanded: HashSet::new(),
        filter: String::new(),
        queries: vec![Query::new(1)],
        current: 0,
        counter: 1,
        busy: false,
        running: 0,
        generation: 0,
        ai_open: false,
        ai_prompt: String::new(),
        ai_status: String::new(),
        ai_busy: false,
        export: None,
    };
    state.db_tabs.insert(tab, db);
    Task::batch([refresh(state, tab), operation::focus(EDITOR_ID)])
}

fn refresh(state: &mut State, tab: TabId) -> Task<Msg> {
    let Some(db) = state.db_tabs.get_mut(&tab) else {
        return Task::none();
    };
    db.status = "Esecuzione…".into();
    db.error = false;
    let (shared, cancel, info, password) = (
        db.db.clone(),
        db.cancel.clone(),
        db.info.clone(),
        db.password.clone(),
    );
    background(
        move || with_db(&shared, &cancel, &info, &password, load_schema),
        move |result| Msg::Db(tab, Edit::Connected(result)),
        move || Msg::Db(tab, Edit::Connected(Err("interrotto".into()))),
    )
}

// ── Testo dell'editor ────────────────────────────────────────────────────

fn set_sql(query: &mut Query, sql: &str) {
    query.editor = text_editor::Content::with_text(sql);
}

fn insert_text(query: &mut Query, text: &str) {
    query
        .editor
        .perform(text_editor::Action::Edit(text_editor::Edit::Paste(
            Arc::new(text.to_string()),
        )));
}

/// Parola (identificatore) prima del cursore.
fn word_before_cursor(query: &Query) -> String {
    let cursor = query.editor.cursor().position;
    let Some(line) = query.editor.line(cursor.line) else {
        return String::new();
    };
    let before: String = line.text.chars().take(cursor.column).collect();
    let start = before
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_alphanumeric() || *c == '_')
        .last()
        .map_or(before.len(), |(i, _)| i);
    before[start..].to_string()
}

/// Completamenti per `prefix`: parole chiave, tabelle e colonne.
pub fn completions(schema: &[SchemaItem], prefix: &str) -> Vec<String> {
    if prefix.is_empty() {
        return Vec::new();
    }
    let low = prefix.to_lowercase();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let names = schema.iter().flat_map(|item| {
        std::iter::once(item.name.as_str()).chain(item.columns.iter().map(|(c, _)| c.as_str()))
    });
    for word in names.chain(oxi_db::KEYWORDS.iter().copied()) {
        if word.to_lowercase().starts_with(&low) && word != prefix && seen.insert(word) {
            out.push(word.to_string());
        }
    }
    out.truncate(30);
    out
}

// ── Aggiornamento ────────────────────────────────────────────────────────

fn run(state: &mut State, tab: TabId, sql: String, offset: usize, record: bool) -> Task<Msg> {
    let Some(db) = state.db_tabs.get_mut(&tab) else {
        return Task::none();
    };
    if db.busy || sql.trim().is_empty() {
        return Task::none();
    }
    let index = db.current;
    let query = &mut db.queries[index];
    query.sql = sql.clone();
    query.offset = offset;
    query.editing = None;
    db.busy = true;
    db.running = index;
    db.generation += 1;
    db.status = "Esecuzione…".into();
    db.error = false;
    let generation = db.generation;
    let (shared, cancel, info, password) = (
        db.db.clone(),
        db.cancel.clone(),
        db.info.clone(),
        db.password.clone(),
    );
    if record {
        history_add(state, &sql);
    }
    background(
        move || {
            with_db(&shared, &cancel, &info, &password, |db| {
                db.query(&sql, PAGE_SIZE, offset)
            })
        },
        move |result| Msg::Db(tab, Edit::Done(generation, result)),
        move || Msg::Db(tab, Edit::Done(generation, Err("interrotto".into()))),
    )
}

fn result_status(result: &QueryResult, offset: usize) -> String {
    let seconds = result.elapsed.as_secs_f64();
    if result.headers.is_empty() {
        return match result.affected {
            Some(n) => format!("Query eseguita · {n} righe interessate · {seconds:.2} s"),
            None => format!("Query eseguita · {seconds:.2} s"),
        };
    }
    let count = result.rows.len();
    if count == 0 {
        return format!("Nessuna riga · {seconds:.2} s");
    }
    let suffix = if result.has_more { " (altre…)" } else { "" };
    format!(
        "Righe {}–{}{suffix} · {seconds:.2} s",
        offset + 1,
        offset + count
    )
}

pub fn update(state: &mut State, tab: TabId, edit: Edit) -> Task<Msg> {
    if !state.db_tabs.contains_key(&tab) {
        return Task::none();
    }
    match edit {
        Edit::Connected(result) => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            match result {
                Ok(schema) => {
                    db.connected = true;
                    db.status = format!("{} oggetti (tabelle + viste)", schema.len());
                    db.error = false;
                    db.schema = schema;
                }
                Err(error) => {
                    db.status = format!("Errore di connessione: {error}");
                    db.error = true;
                }
            }
        }
        Edit::Refresh => return refresh(state, tab),
        Edit::Filter(value) => state.db_tabs.get_mut(&tab).expect("scheda").filter = value,
        Edit::Toggle(name) => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            if !db.expanded.remove(&name) {
                db.expanded.insert(name);
            }
        }
        Edit::TableMenu(name) => {
            let db = &state.db_tabs[&tab];
            let q = oxi_db::quote_ident(&name, db.info.kind);
            let columns: Vec<String> = db
                .schema
                .iter()
                .find(|item| item.name == name)
                .map(|item| item.columns.iter().map(|(c, _)| c.clone()).collect())
                .unwrap_or_default();
            let insert = if columns.is_empty() {
                format!("INSERT INTO {q} VALUES ();")
            } else {
                let kind = db.info.kind;
                let names: Vec<String> = columns
                    .iter()
                    .map(|c| oxi_db::quote_ident(c, kind))
                    .collect();
                let values = vec!["?"; columns.len()].join(", ");
                format!("INSERT INTO {q} ({})\nVALUES ({values});", names.join(", "))
            };
            let msg = |edit: Edit| Msg::Db(tab, edit);
            let items = vec![
                PopupItem::Item(
                    "SELECT * … LIMIT 100".into(),
                    msg(Edit::Snippet(format!("SELECT * FROM {q} LIMIT 100;"), true)),
                ),
                PopupItem::Item(
                    "SELECT * (tutto)".into(),
                    msg(Edit::Snippet(format!("SELECT * FROM {q};"), true)),
                ),
                PopupItem::Item(
                    "Conta righe".into(),
                    msg(Edit::Snippet(format!("SELECT COUNT(*) FROM {q};"), true)),
                ),
                PopupItem::Item(
                    "Mostra struttura".into(),
                    msg(Edit::Snippet(structure_sql(&name, db.info.kind), true)),
                ),
                PopupItem::Sep,
                PopupItem::Item(
                    "Copia nome tabella".into(),
                    msg(Edit::CopyText(name.clone())),
                ),
                PopupItem::Item("Genera INSERT".into(), msg(Edit::Snippet(insert, false))),
                PopupItem::Item(
                    "Genera DROP TABLE".into(),
                    msg(Edit::Snippet(format!("DROP TABLE {q};"), false)),
                ),
                PopupItem::Sep,
                PopupItem::Item("Esporta tabella…".into(), msg(Edit::ExportOpen(Some(name)))),
            ];
            return crate::update(state, Msg::PopupOpen(items));
        }
        Edit::Insert(text) => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            let current = db.current;
            insert_text(&mut db.queries[current], &text);
            return operation::focus(EDITOR_ID);
        }
        Edit::Snippet(sql, execute) => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            let current = db.current;
            set_sql(&mut db.queries[current], &sql);
            if execute {
                return run(state, tab, sql, 0, true);
            }
            return operation::focus(EDITOR_ID);
        }
        Edit::CopyText(text) => return iced::clipboard::write(text),
        Edit::Editor(action) => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            let current = db.current;
            db.queries[current].editor.perform(action);
        }
        Edit::Run | Edit::RunSelection => {
            let db = &state.db_tabs[&tab];
            let query = &db.queries[db.current];
            let selection = query.editor.selection().filter(|s| !s.trim().is_empty());
            if matches!(edit, Edit::RunSelection) && selection.is_none() {
                return Task::none();
            }
            let sql = selection.unwrap_or_else(|| query.editor.text());
            let sql = sql.trim().to_string();
            return run(state, tab, sql, 0, true);
        }
        Edit::Cancel => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            if db.busy {
                cancel_in_background(&db.cancel);
                db.status = "Annullamento…".into();
            }
        }
        Edit::Clear => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            let current = db.current;
            db.queries[current].editor = text_editor::Content::new();
            return operation::focus(EDITOR_ID);
        }
        Edit::Done(generation, result) => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            if generation != db.generation {
                return Task::none();
            }
            db.busy = false;
            let running = db.running.min(db.queries.len().saturating_sub(1));
            let kind_ok = !db.queries.is_empty();
            if !kind_ok {
                return Task::none();
            }
            let query = &mut db.queries[running];
            match result {
                Ok(result) => {
                    db.status = result_status(&result, query.offset);
                    db.error = false;
                    query.error.clear();
                    query.editable = if result.headers.is_empty() {
                        None
                    } else {
                        oxi_db::editable_table(&query.sql)
                    };
                    query.selected = None;
                    query.editing = None;
                    let schema_changed = result.headers.is_empty()
                        && query.sql.split_whitespace().next().is_some_and(|w| {
                            ["create", "drop", "alter"].contains(&w.to_lowercase().as_str())
                        });
                    query.result = Some(result);
                    query.scroll = (0.0, 0.0);
                    if schema_changed {
                        return refresh(state, tab);
                    }
                    return operation::scroll_to(
                        GRID_ID,
                        iced::widget::scrollable::AbsoluteOffset {
                            x: Some(0.0),
                            y: Some(0.0),
                        },
                    );
                }
                Err(error) => {
                    let low = error.to_lowercase();
                    let cancelled = low.contains("interrupt") || low.contains("cancel");
                    db.status = if cancelled {
                        "Annullata.".into()
                    } else {
                        "✗ Errore".into()
                    };
                    db.error = !cancelled;
                    query.error = error;
                    query.result = None;
                }
            }
        }
        Edit::Prev | Edit::Next => {
            let db = &state.db_tabs[&tab];
            let query = &db.queries[db.current];
            let Some(result) = &query.result else {
                return Task::none();
            };
            let offset = if matches!(edit, Edit::Next) {
                if !result.has_more {
                    return Task::none();
                }
                query.offset + PAGE_SIZE
            } else {
                if query.offset == 0 {
                    return Task::none();
                }
                query.offset.saturating_sub(PAGE_SIZE)
            };
            let sql = query.sql.clone();
            return run(state, tab, sql, offset, false);
        }
        Edit::History => {
            let list = history(state);
            let mut items: Vec<PopupItem> = Vec::new();
            if list.is_empty() {
                items.push(PopupItem::Item(
                    "(nessuna query recente)".into(),
                    Msg::PanelPress,
                ));
            }
            for sql in list.into_iter().take(20) {
                let mut label: String = sql.split_whitespace().collect::<Vec<_>>().join(" ");
                if label.chars().count() > 70 {
                    label = label.chars().take(69).collect::<String>() + "…";
                }
                items.push(PopupItem::Item(label, Msg::Db(tab, Edit::HistoryPick(sql))));
            }
            items.push(PopupItem::Sep);
            items.push(PopupItem::Item(
                "Cancella cronologia".into(),
                Msg::Db(tab, Edit::HistoryClear),
            ));
            return crate::update(state, Msg::PopupOpen(items));
        }
        Edit::HistoryPick(sql) => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            let current = db.current;
            set_sql(&mut db.queries[current], &sql);
            return operation::focus(EDITOR_ID);
        }
        Edit::HistoryClear => {
            state.settings.set_string("db/query_history", "[]");
        }
        Edit::NewQuery => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            db.counter += 1;
            db.queries.push(Query::new(db.counter));
            db.current = db.queries.len() - 1;
            return operation::focus(EDITOR_ID);
        }
        Edit::Select(index) => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            if index < db.queries.len() {
                db.current = index;
            }
        }
        Edit::CloseQuery(index) => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            if db.queries.len() <= 1
                || index >= db.queries.len()
                || (db.busy && db.running == index)
            {
                return Task::none();
            }
            db.queries.remove(index);
            if db.running > index {
                db.running -= 1;
            }
            if db.current >= db.queries.len() || db.current > index {
                db.current = db.current.saturating_sub(1).min(db.queries.len() - 1);
            }
        }
        Edit::Cell(row, col) => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            let current = db.current;
            let query = &mut db.queries[current];
            query.selected = Some((row, col));
            if query
                .editing
                .as_ref()
                .is_some_and(|(r, c, _)| (*r, *c) != (row, col))
            {
                query.editing = None;
            }
        }
        Edit::CellOpen(row, col) => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            let current = db.current;
            let query = &mut db.queries[current];
            query.selected = Some((row, col));
            if query.editable.is_none() || db.busy {
                return Task::none();
            }
            let value = query
                .result
                .as_ref()
                .and_then(|r| r.rows.get(row))
                .and_then(|r| r.get(col))
                .cloned()
                .flatten()
                .unwrap_or_default();
            query.editing = Some((row, col, value));
            return Task::batch([
                operation::focus(CELL_ID),
                operation::move_cursor_to_end(CELL_ID),
            ]);
        }
        Edit::CellMenu(row, col) => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            let current = db.current;
            let query = &mut db.queries[current];
            query.selected = Some((row, col));
            let value = query
                .result
                .as_ref()
                .and_then(|r| r.rows.get(row))
                .and_then(|r| r.get(col))
                .cloned()
                .flatten();
            let line = query
                .result
                .as_ref()
                .and_then(|r| r.rows.get(row))
                .map(|r| {
                    r.iter()
                        .map(|v| v.clone().unwrap_or_default())
                        .collect::<Vec<_>>()
                        .join("\t")
                })
                .unwrap_or_default();
            let mut items = vec![
                PopupItem::Item(
                    "Copia valore".into(),
                    Msg::Db(tab, Edit::CopyText(value.unwrap_or_default())),
                ),
                PopupItem::Item("Copia riga".into(), Msg::Db(tab, Edit::CopyText(line))),
            ];
            if query.editable.is_some() {
                items.push(PopupItem::Sep);
                items.push(PopupItem::Item(
                    "Modifica cella".into(),
                    Msg::Db(tab, Edit::CellOpen(row, col)),
                ));
                items.push(PopupItem::Item(
                    "Imposta NULL".into(),
                    Msg::Db(tab, Edit::SetNull(row, col)),
                ));
            }
            return crate::update(state, Msg::PopupOpen(items));
        }
        Edit::CellInput(value) => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            let current = db.current;
            if let Some((_, _, text)) = &mut db.queries[current].editing {
                *text = value;
            }
        }
        Edit::CellCancel => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            let current = db.current;
            db.queries[current].editing = None;
        }
        Edit::CellCommit | Edit::SetNull(..) => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            let current = db.current;
            let query = &mut db.queries[current];
            let (row, col, value) = match edit {
                Edit::SetNull(row, col) => (row, col, None),
                _ => match query.editing.take() {
                    Some((row, col, value)) => (row, col, Some(value)),
                    None => return Task::none(),
                },
            };
            query.editing = None;
            let (Some(table), Some(result)) = (query.editable.clone(), query.result.as_ref())
            else {
                return Task::none();
            };
            let Some(original) = result.rows.get(row).cloned() else {
                return Task::none();
            };
            if original.get(col) == Some(&value) {
                return Task::none();
            }
            if db.busy {
                db.status = "Esecuzione…".into();
                return Task::none();
            }
            let headers = result.headers.clone();
            db.status = "Esecuzione…".into();
            let (shared, cancel, info, password) = (
                db.db.clone(),
                db.cancel.clone(),
                db.info.clone(),
                db.password.clone(),
            );
            let sent = value.clone();
            let done_value = value.clone();
            return background(
                move || {
                    with_db(&shared, &cancel, &info, &password, |db| {
                        db.update_cell(&table, &headers, &original, col, sent.as_deref())
                    })
                },
                move |result| {
                    Msg::Db(
                        tab,
                        Edit::Updated(current, row, col, done_value.clone(), result),
                    )
                },
                move || {
                    Msg::Db(
                        tab,
                        Edit::Updated(current, row, col, None, Err("interrotto".into())),
                    )
                },
            );
        }
        Edit::Updated(index, row, col, value, result) => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            match result {
                Ok(()) => {
                    if let Some(cell) = db
                        .queries
                        .get_mut(index)
                        .and_then(|q| q.result.as_mut())
                        .and_then(|r| r.rows.get_mut(row))
                        .and_then(|r| r.get_mut(col))
                    {
                        *cell = value;
                    }
                    db.status = "Riga aggiornata".into();
                    db.error = false;
                }
                Err(error) => {
                    db.status = format!("Modifica non applicata: {error}");
                    db.error = true;
                }
            }
        }
        Edit::Complete => {
            let db = &state.db_tabs[&tab];
            let query = &db.queries[db.current];
            let prefix = word_before_cursor(query);
            let words = completions(&db.schema, &prefix);
            let skip = prefix.chars().count();
            let rest = |word: &str| word.chars().skip(skip).collect::<String>();
            match words.len() {
                0 => {}
                1 => {
                    let text = rest(&words[0]);
                    return update(state, tab, Edit::Insert(text));
                }
                _ => {
                    let items = words
                        .iter()
                        .map(|w| PopupItem::Item(w.clone(), Msg::Db(tab, Edit::Insert(rest(w)))))
                        .collect();
                    return crate::update(state, Msg::PopupOpen(items));
                }
            }
        }
        Edit::Scrolled(x, y, w, h) => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            let current = db.current;
            let query = &mut db.queries[current];
            query.scroll = (x, y);
            query.view = (w, h);
        }
        Edit::AiToggle => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            db.ai_open = !db.ai_open;
            if db.ai_open {
                return operation::focus(AI_ID);
            }
        }
        Edit::AiPrompt(value) => state.db_tabs.get_mut(&tab).expect("scheda").ai_prompt = value,
        Edit::AiGenerate => {
            let db = &state.db_tabs[&tab];
            let question = db.ai_prompt.trim().to_string();
            if question.is_empty() || db.ai_busy {
                return Task::none();
            }
            let mut lines = vec![format!(
                "Database: {} ({})",
                db.info.name,
                match db.info.kind {
                    Kind::Sqlite => "sqlite",
                    Kind::Postgres => "postgresql",
                    Kind::Mysql => "mysql",
                }
            )];
            for item in db.schema.iter().take(50) {
                let columns: Vec<String> = item
                    .columns
                    .iter()
                    .take(30)
                    .map(|(c, k)| format!("{c}({k})"))
                    .collect();
                lines.push(format!("TABLE {}: {}", item.name, columns.join(", ")));
            }
            let system = format!(
                "You are an expert SQL assistant.\nGiven the following database schema, write a SQL query that answers the user's question.\nRespond with ONLY the raw SQL query — no markdown, no code fences, no explanation.\n\nSchema:\n{}",
                lines.join("\n")
            );
            let request = match ai_panel::one_shot(state, &system, &question) {
                Ok(request) => request,
                Err(error) => {
                    let db = state.db_tabs.get_mut(&tab).expect("scheda");
                    db.ai_status = error;
                    return Task::none();
                }
            };
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            db.ai_busy = true;
            db.ai_status = "Generazione SQL in corso…".into();
            return background(
                move || {
                    let text = Arc::new(Mutex::new(String::new()));
                    let sink = text.clone();
                    let cancel = AtomicBool::new(false);
                    ai_panel::stream(&request, &cancel, move |event| {
                        if let ai_panel::Stream::Text(chunk) = event {
                            sink.lock().expect("testo").push_str(&chunk);
                        }
                    })?;
                    let text = text.lock().expect("testo").clone();
                    Ok(text)
                },
                move |result| Msg::Db(tab, Edit::AiDone(result)),
                move || Msg::Db(tab, Edit::AiDone(Err("interrotto".into()))),
            );
        }
        Edit::AiDone(result) => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            db.ai_busy = false;
            match result {
                Ok(text) => {
                    let sql = ai_panel::extract_code_block(&text);
                    let sql = if sql.trim().is_empty() { text } else { sql };
                    let current = db.current;
                    set_sql(&mut db.queries[current], sql.trim());
                    db.ai_status = "SQL generato — rivedilo prima di eseguirlo.".into();
                    return operation::focus(EDITOR_ID);
                }
                Err(error) => db.ai_status = format!("Errore AI: {error}"),
            }
        }
        Edit::ExportOpen(table) => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            let has_rows = db.queries[db.current]
                .result
                .as_ref()
                .is_some_and(|r| !r.headers.is_empty());
            if table.is_none() && !has_rows {
                db.status = "Nessun risultato da esportare. Esegui prima una query che restituisca delle righe.".into();
                db.error = true;
                return Task::none();
            }
            db.export = Some(ExportUi {
                format: 0,
                delimiter: 0,
                encoding: 0,
                header: true,
                rows: if table.is_some() {
                    Rows::All
                } else {
                    Rows::Page
                },
                limit: "1000".into(),
                table,
                path: None,
            });
        }
        Edit::ExportFormat(i) => export_ui(state, tab, |ui| ui.format = i),
        Edit::ExportDelimiter(i) => export_ui(state, tab, |ui| ui.delimiter = i),
        Edit::ExportEncoding(i) => export_ui(state, tab, |ui| ui.encoding = i),
        Edit::ExportHeader(on) => export_ui(state, tab, |ui| ui.header = on),
        Edit::ExportRows(rows) => export_ui(state, tab, |ui| ui.rows = rows),
        Edit::ExportLimit(value) => export_ui(state, tab, |ui| {
            ui.limit = value.chars().filter(char::is_ascii_digit).collect();
        }),
        Edit::ExportCancel => state.db_tabs.get_mut(&tab).expect("scheda").export = None,
        Edit::ExportOk => {
            let db = &state.db_tabs[&tab];
            let Some(ui) = &db.export else {
                return Task::none();
            };
            let ext = FORMATS[ui.format].1;
            let base = ui
                .table
                .clone()
                .unwrap_or_else(|| format!("{}_risultati", db.info.name));
            let name = format!("{base}.{ext}");
            let label = FORMATS[ui.format].0;
            return Task::perform(save_dialog(label, ext, name), move |path| {
                Msg::Db(tab, Edit::ExportPicked(path))
            });
        }
        Edit::ExportPicked(path) => {
            let Some(path) = path else {
                return Task::none();
            };
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            let Some(mut ui) = db.export.take() else {
                return Task::none();
            };
            ui.path = Some(path);
            db.status = "Export in corso…".into();
            db.error = false;
            let kind = db.info.kind;
            let page = db.queries[db.current].result.clone();
            let sql = match &ui.table {
                Some(table) => format!("SELECT * FROM {}", oxi_db::quote_ident(table, kind)),
                None => db.queries[db.current].sql.clone(),
            };
            let (shared, cancel, info, password) = (
                db.db.clone(),
                db.cancel.clone(),
                db.info.clone(),
                db.password.clone(),
            );
            return background(
                move || {
                    let result = match ui.rows {
                        Rows::Page if ui.table.is_none() => {
                            page.ok_or_else(|| "nessun risultato".to_string())?
                        }
                        Rows::First => {
                            let limit: usize = ui.limit.parse().unwrap_or(1000).max(1);
                            with_db(&shared, &cancel, &info, &password, |db| {
                                db.query(&export_limit(&sql, limit), 0, 0)
                            })?
                        }
                        _ => with_db(&shared, &cancel, &info, &password, |db| {
                            db.query(&sql, 0, 0)
                        })?,
                    };
                    write_export(&ui, &result).map(|()| result.rows.len())
                },
                move |result| Msg::Db(tab, Edit::Exported(result)),
                move || Msg::Db(tab, Edit::Exported(Err("interrotto".into()))),
            );
        }
        Edit::Exported(result) => {
            let db = state.db_tabs.get_mut(&tab).expect("scheda");
            match result {
                Ok(n) => {
                    db.status = format!("Esportate {n} righe");
                    db.error = false;
                }
                Err(error) => {
                    db.status = format!("Errore export: {error}");
                    db.error = true;
                }
            }
        }
    }
    Task::none()
}

fn export_ui(state: &mut State, tab: TabId, change: impl FnOnce(&mut ExportUi)) {
    if let Some(ui) = state
        .db_tabs
        .get_mut(&tab)
        .and_then(|db| db.export.as_mut())
    {
        change(ui);
    }
}

fn structure_sql(table: &str, kind: Kind) -> String {
    match kind {
        Kind::Sqlite => format!("PRAGMA table_info({});", oxi_db::quote_ident(table, kind)),
        Kind::Mysql => format!("DESCRIBE {};", oxi_db::quote_ident(table, kind)),
        Kind::Postgres => format!(
            "SELECT column_name, data_type, is_nullable, column_default\nFROM information_schema.columns\nWHERE table_name = {}\nORDER BY ordinal_position;",
            oxi_db::literal(table, kind)
        ),
    }
}

fn export_limit(sql: &str, limit: usize) -> String {
    let inner = sql.trim().trim_end_matches([';', ' ', '\t', '\n', '\r']);
    format!("SELECT * FROM (\n{inner}\n) AS _npq_export LIMIT {limit}")
}

fn cell_text(value: &Option<String>) -> String {
    value.clone().unwrap_or_default()
}

/// Scrive il file dell'esportazione.
pub fn write_export(ui: &ExportUi, result: &QueryResult) -> Result<(), String> {
    let path = ui.path.as_ref().ok_or("nessun file")?;
    let rows: Vec<Vec<String>> = result
        .rows
        .iter()
        .map(|r| r.iter().map(cell_text).collect())
        .collect();
    let header = &result.headers;
    let err = |e: &dyn std::fmt::Display| e.to_string();
    match FORMATS[ui.format].1 {
        "xlsx" | "ods" => {
            let sheet = oxi_spreadsheet::book::Sheet {
                name: "Risultati".into(),
                header: if ui.header {
                    header.clone()
                } else {
                    Vec::new()
                },
                rows,
            };
            let sheets = [sheet];
            if FORMATS[ui.format].1 == "xlsx" {
                oxi_spreadsheet::book::write_xlsx(path, &sheets).map_err(|e| err(&e))
            } else {
                oxi_spreadsheet::book::write_ods(path, &sheets).map_err(|e| err(&e))
            }
        }
        "md" => {
            let text = oxi_spreadsheet::book::to_markdown(header, &rows);
            fs::write(path, text).map_err(|e| err(&e))
        }
        "json" => {
            let list: Vec<serde_json::Map<String, serde_json::Value>> = result
                .rows
                .iter()
                .map(|r| {
                    header
                        .iter()
                        .zip(r)
                        .map(|(h, v)| {
                            (
                                h.clone(),
                                v.clone()
                                    .map_or(serde_json::Value::Null, serde_json::Value::String),
                            )
                        })
                        .collect()
                })
                .collect();
            let text = serde_json::to_string_pretty(&list).map_err(|e| err(&e))?;
            fs::write(path, text).map_err(|e| err(&e))
        }
        format => {
            let delimiter = if format == "tsv" {
                '\t'
            } else {
                DELIMITERS[ui.delimiter].1
            };
            let mut all = Vec::with_capacity(rows.len() + 1);
            if ui.header {
                all.push(header.clone());
            }
            all.extend(rows);
            let text = oxi_spreadsheet::Table {
                delimiter,
                rows: all,
            }
            .to_delimited();
            fs::write(path, encode(&text, ENCODINGS[ui.encoding])).map_err(|e| err(&e))
        }
    }
}

fn encode(text: &str, encoding: &str) -> Vec<u8> {
    match encoding {
        "utf-8-sig" => [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat(),
        "latin-1" => text
            .chars()
            .map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?'))
            .collect(),
        "utf-16" => {
            let mut out = vec![0xFF, 0xFE];
            for unit in text.encode_utf16() {
                out.extend_from_slice(&unit.to_le_bytes());
            }
            out
        }
        _ => text.as_bytes().to_vec(),
    }
}

async fn save_dialog(label: &str, ext: &str, name: String) -> Option<PathBuf> {
    let _ = (label, ext);
    #[cfg(test)]
    return menu_audit::dialog_save(&name);
    #[cfg(not(test))]
    rfd::AsyncFileDialog::new()
        .add_filter(label, &[ext])
        .set_file_name(name)
        .save_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

/// F5 con il fuoco fuori dall'editor (dentro, ci pensa `key_binding`).
pub fn key(
    state: &mut State,
    key: &keyboard::Key,
    modifiers: keyboard::Modifiers,
) -> Option<Task<Msg>> {
    let tab = state.active()?;
    if !state.db_tabs.contains_key(&tab) {
        return None;
    }
    match key {
        keyboard::Key::Named(Named::F5) => Some(update(state, tab, Edit::Run)),
        keyboard::Key::Named(Named::Escape) => {
            let db = &state.db_tabs[&tab];
            if db.queries[db.current].editing.is_some() {
                Some(update(state, tab, Edit::CellCancel))
            } else if db.busy {
                Some(update(state, tab, Edit::Cancel))
            } else {
                None
            }
        }
        keyboard::Key::Character(c) if modifiers.command() && c.as_str() == "t" => {
            Some(update(state, tab, Edit::NewQuery))
        }
        _ => None,
    }
}

// ── Colori SQL ───────────────────────────────────────────────────────────

pub struct SqlHighlighter {
    line: usize,
}

const SQL_WORDS: [&str; 64] = [
    "select",
    "from",
    "where",
    "and",
    "or",
    "not",
    "null",
    "is",
    "in",
    "like",
    "between",
    "order",
    "by",
    "group",
    "having",
    "limit",
    "offset",
    "insert",
    "into",
    "values",
    "update",
    "set",
    "delete",
    "create",
    "table",
    "view",
    "index",
    "drop",
    "alter",
    "join",
    "left",
    "right",
    "inner",
    "outer",
    "full",
    "cross",
    "on",
    "as",
    "distinct",
    "case",
    "when",
    "then",
    "else",
    "end",
    "union",
    "all",
    "exists",
    "asc",
    "desc",
    "with",
    "primary",
    "key",
    "foreign",
    "references",
    "default",
    "unique",
    "begin",
    "commit",
    "rollback",
    "pragma",
    "explain",
    "if",
    "using",
    "returning",
];

impl iced::advanced::text::Highlighter for SqlHighlighter {
    type Settings = ();
    type Highlight = u8;
    type Iterator<'a> = std::vec::IntoIter<(std::ops::Range<usize>, u8)>;

    fn new(_: &()) -> Self {
        Self { line: 0 }
    }

    fn update(&mut self, _: &()) {
        self.line = 0;
    }

    fn change_line(&mut self, line: usize) {
        self.line = self.line.min(line);
    }

    fn highlight_line(&mut self, line: &str) -> Self::Iterator<'_> {
        self.line += 1;
        sql_spans(line).into_iter()
    }

    fn current_line(&self) -> usize {
        self.line
    }
}

/// Intervalli colorati di una riga: 0 parola chiave, 1 stringa,
/// 2 commento, 3 numero.
pub fn sql_spans(line: &str) -> Vec<(std::ops::Range<usize>, u8)> {
    let bytes = line.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'-' && bytes.get(i + 1) == Some(&b'-') {
            spans.push((i..bytes.len(), 2));
            break;
        }
        if b == b'\'' || b == b'"' || b == b'`' {
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i] != b {
                i += 1;
            }
            i = (i + 1).min(bytes.len());
            if b == b'\'' {
                spans.push((start..i, 1));
            }
            continue;
        }
        if b.is_ascii_digit() && (i == 0 || !is_word(bytes[i - 1])) {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            spans.push((start..i, 3));
            continue;
        }
        if is_word(b) {
            let start = i;
            while i < bytes.len() && is_word(bytes[i]) {
                i += 1;
            }
            let word = line[start..i].to_ascii_lowercase();
            if SQL_WORDS.contains(&word.as_str()) {
                spans.push((start..i, 0));
            }
            continue;
        }
        i += 1;
    }
    spans
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}

fn sql_format(kind: &u8, theme: &Theme) -> iced::advanced::text::highlighter::Format<iced::Font> {
    let dark = theme.extended_palette().is_dark;
    let color = match (kind, dark) {
        (0, true) => Color::from_rgb8(0x6c, 0xa8, 0xe8),
        (0, false) => Color::from_rgb8(0x1f, 0x5f, 0xb0),
        (1, true) => Color::from_rgb8(0xd8, 0x9a, 0x6a),
        (1, false) => Color::from_rgb8(0xa3, 0x4e, 0x12),
        (2, _) => Color::from_rgb8(0x80, 0x88, 0x80),
        (_, true) => Color::from_rgb8(0x8c, 0xc8, 0x8c),
        (_, false) => Color::from_rgb8(0x1e, 0x7a, 0x3e),
    };
    iced::advanced::text::highlighter::Format {
        color: Some(color),
        font: if *kind == 0 {
            Some(iced::Font {
                weight: iced::font::Weight::Bold,
                ..iced::Font::MONOSPACE
            })
        } else {
            None
        },
    }
}

// ── Vista ────────────────────────────────────────────────────────────────

fn small<'a>(c: Chrome, label: impl Into<String>, msg: Option<Msg>) -> Element<'a, Msg> {
    let mut b = iced::widget::button(text(label.into()).size(12))
        .padding(Padding::from([3.0, 8.0]))
        .style(chrome_button_style(c, 4.0));
    if let Some(msg) = msg {
        b = b.on_press(msg);
    }
    b.into()
}

fn cell_style(c: Chrome, selected: bool, head: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if selected {
            Color { a: 0.35, ..ACCENT }
        } else if head {
            c.panel
        } else {
            Color::TRANSPARENT
        })),
        border: Border {
            color: if selected {
                ACCENT
            } else {
                Color { a: 0.5, ..c.border }
            },
            width: if selected { 1.5 } else { 0.5 },
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

fn column_widths(result: &QueryResult) -> Vec<f32> {
    result
        .headers
        .iter()
        .enumerate()
        .map(|(col, name)| {
            let longest = result
                .rows
                .iter()
                .take(200)
                .map(|r| {
                    r.get(col)
                        .and_then(|v| v.as_deref())
                        .map_or(4, |v| v.lines().next().unwrap_or("").chars().count())
                })
                .max()
                .unwrap_or(0)
                .max(name.chars().count());
            (longest as f32 * 7.2 + 16.0).clamp(60.0, 320.0)
        })
        .collect()
}

pub fn view<'a>(state: &'a State, tab: TabId, db: &'a DbTab) -> Element<'a, Msg> {
    let c = chrome(state);
    let msg = move |edit: Edit| Msg::Db(tab, edit);
    // Barra della connessione.
    let mut top = row![
        text(format!("{}  ·  {}", db.info.name, db.info.kind))
            .size(13)
            .color(c.text),
        small(c, "⟳ Aggiorna schema", Some(msg(Edit::Refresh))),
        small(c, "+ Query", Some(msg(Edit::NewQuery))),
        small(
            c,
            if db.ai_open {
                "Generazione query AI ✓"
            } else {
                "Generazione query AI"
            },
            Some(msg(Edit::AiToggle)),
        ),
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center);
    top = top.push(Space::new().width(Length::Fill)).push(
        text(db.status.clone())
            .size(12)
            .color(if db.error { RED } else { c.text_dim }),
    );

    // Albero dello schema.
    let filter = db.filter.to_lowercase();
    let mut tree = column![].spacing(1);
    for item in db
        .schema
        .iter()
        .filter(|item| filter.is_empty() || item.name.to_lowercase().contains(&filter))
    {
        let open = db.expanded.contains(&item.name);
        let arrow = if open { "▾" } else { "▸" };
        let kind = if item.kind == "view" { "vista" } else { "" };
        tree = tree.push(
            mouse_area(
                container(
                    row![
                        text(arrow).size(12).color(c.text_dim),
                        text(item.name.clone()).size(12).color(c.text),
                        text(kind).size(11).color(c.text_dim),
                    ]
                    .spacing(5),
                )
                .width(Length::Fill)
                .padding(Padding::from([2.0, 4.0])),
            )
            .on_press(msg(Edit::Toggle(item.name.clone())))
            .on_double_click(msg(Edit::Insert(item.name.clone())))
            .on_right_press(msg(Edit::TableMenu(item.name.clone()))),
        );
        if open {
            for (name, kind) in &item.columns {
                tree = tree.push(
                    mouse_area(
                        container(
                            row![
                                text(name.clone()).size(12).color(c.text),
                                text(kind.clone()).size(11).color(c.text_dim),
                            ]
                            .spacing(6),
                        )
                        .width(Length::Fill)
                        .padding(Padding {
                            top: 1.0,
                            bottom: 1.0,
                            left: 22.0,
                            right: 4.0,
                        }),
                    )
                    .on_double_click(msg(Edit::Insert(name.clone()))),
                );
            }
        }
    }
    let side = container(
        column![
            text_input("Filtra oggetti…", &db.filter)
                .on_input(move |v| Msg::Db(tab, Edit::Filter(v)))
                .size(12)
                .style(qt_line_edit_style(c)),
            scrollable(tree).height(Length::Fill),
        ]
        .spacing(6),
    )
    .width(Length::Fixed(240.0))
    .height(Length::Fill)
    .padding(6);

    // Schede di query.
    let mut tabs = row![].spacing(2);
    for (index, query) in db.queries.iter().enumerate() {
        let active = index == db.current;
        let mut label = row![text(query.title.clone()).size(12).color(if active {
            c.text
        } else {
            c.text_dim
        })]
        .spacing(6)
        .align_y(iced::Alignment::Center);
        if db.queries.len() > 1 {
            label = label.push(
                mouse_area(text("×").size(12).color(c.text_dim))
                    .on_press(msg(Edit::CloseQuery(index))),
            );
        }
        tabs = tabs.push(
            mouse_area(
                container(label)
                    .padding(Padding::from([4.0, 10.0]))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(if active {
                            c.panel
                        } else {
                            Color::TRANSPARENT
                        })),
                        border: Border {
                            color: if active { ACCENT } else { c.border },
                            width: if active { 1.0 } else { 0.5 },
                            radius: 3.0.into(),
                        },
                        ..Default::default()
                    }),
            )
            .on_press(msg(Edit::Select(index))),
        );
    }
    let query = &db.queries[db.current];
    let tools = row![
        small(c, "▶ Esegui", (!db.busy).then(|| msg(Edit::Run))),
        small(c, "✕ Annulla", db.busy.then(|| msg(Edit::Cancel))),
        small(c, "Pulisci", Some(msg(Edit::Clear))),
        small(c, "Esporta…", Some(msg(Edit::ExportOpen(None)))),
        small(c, "Cronologia", Some(msg(Edit::History))),
        Space::new().width(Length::Fill),
        text("F5 = esegui  |  Ctrl+Invio = esegui selezione  |  Ctrl+Spazio = completa")
            .size(10)
            .color(c.text_dim),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center);
    let editor = text_editor(&query.editor)
        .id(EDITOR_ID)
        .placeholder("Scrivi qui la query SQL… (F5 o Ctrl+Invio per eseguire)")
        .on_action(move |action| Msg::Db(tab, Edit::Editor(action)))
        .key_binding(move |press| {
            let key = press.key.as_ref();
            match key {
                keyboard::Key::Named(Named::F5) => {
                    return Some(text_editor::Binding::Custom(Msg::Db(tab, Edit::Run)));
                }
                keyboard::Key::Named(Named::Enter) if press.modifiers.command() => {
                    return Some(text_editor::Binding::Custom(Msg::Db(
                        tab,
                        Edit::RunSelection,
                    )));
                }
                keyboard::Key::Named(Named::Space) if press.modifiers.command() => {
                    return Some(text_editor::Binding::Custom(Msg::Db(tab, Edit::Complete)));
                }
                keyboard::Key::Named(Named::Tab) => {
                    return Some(text_editor::Binding::Insert('\t'));
                }
                _ => {}
            }
            text_editor::Binding::from_key_press(press)
        })
        .font(iced::Font::MONOSPACE)
        .size(13)
        .height(Length::Fixed(170.0))
        .highlight_with::<SqlHighlighter>((), sql_format);
    let mut right = column![tabs, tools, editor].spacing(5);
    if db.ai_open {
        let mut ai = row![
            text_input(
                "Es. «Mostra i 10 clienti con più ordini nell'ultimo mese»",
                &db.ai_prompt,
            )
            .id(AI_ID)
            .on_input(move |v| Msg::Db(tab, Edit::AiPrompt(v)))
            .on_submit(msg(Edit::AiGenerate))
            .size(12)
            .style(qt_line_edit_style(c)),
            small(
                c,
                "Genera SQL",
                (!db.ai_busy).then(|| msg(Edit::AiGenerate))
            ),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center);
        ai = ai.push(
            text(ai_panel::current_model(state))
                .size(11)
                .color(c.text_dim),
        );
        right = right.push(ai);
        if !db.ai_status.is_empty() {
            right = right.push(text(db.ai_status.clone()).size(11).color(c.text_dim));
        }
    }
    right = right.push(results(c, tab, db, query));
    if let Some(result) = &query.result
        && !result.headers.is_empty()
    {
        let shown = if result.rows.is_empty() {
            "Nessuna riga".to_string()
        } else {
            format!(
                "Righe {}–{}{}",
                query.offset + 1,
                query.offset + result.rows.len(),
                if result.has_more { " (altre…)" } else { "" }
            )
        };
        let mut pager = row![
            small(
                c,
                "◀",
                (query.offset > 0 && !db.busy).then(|| msg(Edit::Prev))
            ),
            text(shown).size(12).color(c.text),
            small(
                c,
                "▶",
                (result.has_more && !db.busy).then(|| msg(Edit::Next))
            ),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center);
        if query.editable.is_some() {
            pager = pager.push(Space::new().width(Length::Fill)).push(
                text("Doppio clic su una cella per modificarla: verrà generato e applicato un UPDATE.")
                    .size(11)
                    .color(c.text_dim),
            );
        }
        right = right.push(pager);
    }
    let body = row![
        side,
        container(right.height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(6)
    ];
    let page = column![
        container(top).padding(Padding::from([4.0, 8.0])),
        body.height(Length::Fill)
    ];
    let base: Element<'a, Msg> = container(page)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c.panel_alt)),
            ..Default::default()
        })
        .into();
    match &db.export {
        Some(ui) => iced::widget::stack![base, export_overlay(state, tab, ui)].into(),
        None => base,
    }
}

fn results<'a>(c: Chrome, tab: TabId, db: &'a DbTab, query: &'a Query) -> Element<'a, Msg> {
    if !query.error.is_empty() {
        return container(
            scrollable(text(query.error.clone()).size(12).color(RED)).height(Length::Fill),
        )
        .padding(8)
        .height(Length::Fill)
        .into();
    }
    let Some(result) = &query.result else {
        let hint = if db.busy {
            "Esecuzione…"
        } else {
            "I risultati appariranno qui dopo l'esecuzione della query."
        };
        return container(text(hint).size(12).color(c.text_dim))
            .center(Length::Fill)
            .into();
    };
    if result.headers.is_empty() {
        let line = match result.affected {
            Some(n) => format!("Query eseguita: {n} righe interessate."),
            None => "Query eseguita.".to_string(),
        };
        return container(text(line).size(12).color(c.text))
            .center(Length::Fill)
            .into();
    }
    let widths = column_widths(result);
    let total: f32 = NUM_W + widths.iter().sum::<f32>();
    let first = (query.scroll.1 / ROW_H).floor() as usize;
    let count =
        ((query.view.1 / ROW_H).ceil() as usize + 2).min(result.rows.len().saturating_sub(first));
    let mut head = row![
        container(text(""))
            .width(Length::Fixed(NUM_W))
            .height(Length::Fixed(HEAD_H))
            .style(cell_style(c, false, true))
    ];
    for (col, name) in result.headers.iter().enumerate() {
        head = head.push(
            container(text(name.clone()).size(12).color(c.text))
                .width(Length::Fixed(widths[col]))
                .height(Length::Fixed(HEAD_H))
                .padding(Padding::from([4.0, 6.0]))
                .clip(true)
                .style(cell_style(c, false, true)),
        );
    }
    // Intestazione sempre in cima: lo spazio sopra segue lo scorrimento e le
    // righe avanzano a scatti di una riga.
    // Altezza fissa con una riga in più: in fondo l'intestazione resta intera.
    let full = HEAD_H + result.rows.len() as f32 * ROW_H + ROW_H;
    let top = query.scroll.1.clamp(0.0, full);
    let mut lines = column![Space::new().height(Length::Fixed(top)), head];
    for row_index in first..first + count {
        let data = &result.rows[row_index];
        let mut line = row![
            container(
                text((query.offset + row_index + 1).to_string())
                    .size(11)
                    .color(c.text_dim)
            )
            .width(Length::Fixed(NUM_W))
            .height(Length::Fixed(ROW_H))
            .padding(Padding::from([3.0, 6.0]))
            .style(cell_style(c, false, true))
        ];
        for (col, value) in data.iter().enumerate() {
            let selected = query.selected == Some((row_index, col));
            let editing = query
                .editing
                .as_ref()
                .filter(|(r, cc, _)| (*r, *cc) == (row_index, col));
            let width = widths.get(col).copied().unwrap_or(120.0);
            let cell: Element<'a, Msg> = if let Some((_, _, value)) = editing {
                text_input("", value)
                    .id(CELL_ID)
                    .on_input(move |v| Msg::Db(tab, Edit::CellInput(v)))
                    .on_submit(Msg::Db(tab, Edit::CellCommit))
                    .size(12)
                    .padding(Padding::from([2.0, 4.0]))
                    .width(Length::Fixed(width))
                    .style(qt_line_edit_style(c))
                    .into()
            } else {
                let (shown, color) = match value {
                    Some(v) => (v.lines().next().unwrap_or("").to_string(), c.text),
                    None => ("NULL".to_string(), c.text_dim),
                };
                let numeric = value
                    .as_deref()
                    .is_some_and(|v| !v.is_empty() && v.parse::<f64>().is_ok());
                let mut label = text(shown).size(12).color(color);
                if numeric {
                    label = label
                        .width(Length::Fill)
                        .align_x(iced::alignment::Horizontal::Right);
                }
                mouse_area(
                    container(label)
                        .width(Length::Fixed(width))
                        .height(Length::Fixed(ROW_H))
                        .padding(Padding::from([3.0, 6.0]))
                        .clip(true)
                        .style(cell_style(c, selected, false)),
                )
                .on_press(Msg::Db(tab, Edit::Cell(row_index, col)))
                .on_double_click(Msg::Db(tab, Edit::CellOpen(row_index, col)))
                .on_right_press(Msg::Db(tab, Edit::CellMenu(row_index, col)))
                .into()
            };
            line = line.push(cell);
        }
        lines = lines.push(line);
    }
    let rest = (full - top - HEAD_H - count as f32 * ROW_H).max(0.0);
    lines = lines.push(Space::new().height(Length::Fixed(rest)));
    scrollable(container(lines).width(Length::Fixed(total)))
        .id(GRID_ID)
        .direction(iced::widget::scrollable::Direction::Both {
            vertical: iced::widget::scrollable::Scrollbar::default(),
            horizontal: iced::widget::scrollable::Scrollbar::default(),
        })
        .on_scroll(move |viewport| {
            let offset = viewport.absolute_offset();
            let bounds = viewport.bounds();
            Msg::Db(
                tab,
                Edit::Scrolled(offset.x, offset.y, bounds.width, bounds.height),
            )
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn export_overlay<'a>(state: &'a State, tab: TabId, ui: &'a ExportUi) -> Element<'a, Msg> {
    let c = chrome(state);
    let msg = move |edit: Edit| Msg::Db(tab, edit);
    let label = |s: &'static str| text(s).size(12).color(c.text).width(Length::Fixed(120.0));
    let names: Vec<&'static str> = FORMATS.iter().map(|(n, _)| *n).collect();
    let delimiters: Vec<&'static str> = DELIMITERS.iter().map(|(n, _)| *n).collect();
    let text_format = matches!(FORMATS[ui.format].1, "csv" | "tsv");
    let rows_count = state.db_tabs[&tab].queries[state.db_tabs[&tab].current]
        .result
        .as_ref()
        .map_or(0, |r| r.rows.len());
    let mut form = column![
        text("Esporta risultati").size(16).color(c.text),
        row![
            label("Formato:"),
            iced::widget::pick_list(names.clone(), Some(names[ui.format]), move |v| {
                Msg::Db(
                    tab,
                    Edit::ExportFormat(FORMATS.iter().position(|(n, _)| *n == v).unwrap_or(0)),
                )
            })
            .text_size(12)
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center),
    ]
    .spacing(10);
    if text_format {
        if FORMATS[ui.format].1 == "csv" {
            form = form.push(
                row![
                    label("Separatore:"),
                    iced::widget::pick_list(
                        delimiters.clone(),
                        Some(delimiters[ui.delimiter]),
                        move |v| Msg::Db(
                            tab,
                            Edit::ExportDelimiter(
                                DELIMITERS.iter().position(|(n, _)| *n == v).unwrap_or(0)
                            )
                        )
                    )
                    .text_size(12)
                ]
                .spacing(6)
                .align_y(iced::Alignment::Center),
            );
        }
        form = form.push(
            row![
                label("Codifica:"),
                iced::widget::pick_list(ENCODINGS, Some(ENCODINGS[ui.encoding]), move |v| {
                    Msg::Db(
                        tab,
                        Edit::ExportEncoding(ENCODINGS.iter().position(|n| *n == v).unwrap_or(0)),
                    )
                })
                .text_size(12)
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center),
        );
    }
    form = form.push(
        iced::widget::checkbox(ui.header)
            .label(crate::i18n::tr("Includi riga di intestazione"))
            .on_toggle(move |on| Msg::Db(tab, Edit::ExportHeader(on)))
            .size(14)
            .text_size(12),
    );
    form = form.push(text("Righe da esportare").size(13).color(c.text));
    if ui.table.is_none() {
        form = form.push(
            iced::widget::radio(
                crate::i18n::tr(format!("Pagina corrente  ({rows_count} righe)")).into_owned(),
                Rows::Page,
                Some(ui.rows),
                move |r| Msg::Db(tab, Edit::ExportRows(r)),
            )
            .size(14)
            .text_size(12),
        );
    }
    form = form
        .push(
            iced::widget::radio(
                crate::i18n::tr(if ui.table.is_some() {
                    "Tutte le righe della tabella"
                } else {
                    "Tutte le righe (ri-esegue la query senza limite)"
                })
                .into_owned(),
                Rows::All,
                Some(ui.rows),
                move |r| Msg::Db(tab, Edit::ExportRows(r)),
            )
            .size(14)
            .text_size(12),
        )
        .push(
            row![
                iced::widget::radio(
                    crate::i18n::tr("Prime N righe:").into_owned(),
                    Rows::First,
                    Some(ui.rows),
                    move |r| { Msg::Db(tab, Edit::ExportRows(r)) },
                )
                .size(14)
                .text_size(12),
                text_input("1000", &ui.limit)
                    .on_input(move |v| Msg::Db(tab, Edit::ExportLimit(v)))
                    .size(12)
                    .width(Length::Fixed(90.0))
                    .style(qt_line_edit_style(c)),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        )
        .push(settings_divider(c))
        .push(
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "OK", msg(Edit::ExportOk)),
                settings_button(c, "Annulla", msg(Edit::ExportCancel)),
            ]
            .spacing(8),
        );
    sheet_tab::dialog(
        c,
        state.settings.is_dark(),
        form.into(),
        msg(Edit::ExportCancel),
        440.0,
    )
}

// ── Dialoghi del menu ────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct ConnectUi {
    pub info: ConnInfo,
    pub port: String,
    pub password: String,
    /// Occhio della password: solo presentazione, mai il valore salvato.
    pub show_password: bool,
    /// «Salva password nel file segreti»: vedi [`password_to_store`].
    pub save_password: bool,
    pub test: String,
    pub test_ok: Option<bool>,
    /// Modalità URL del dialogo (stile DBeaver): il campo URL è la
    /// fonte quando è attivo, Host/Porta/Database si aggiornano da lì.
    pub by_url: bool,
    pub url: String,
    test_generation: u64,
    /// Nome originale quando si modifica una connessione salvata.
    pub editing: Option<String>,
    pub error: String,
}

#[derive(Debug, Clone)]
pub enum Dialog {
    Connect(Box<ConnectUi>),
    Saved {
        selected: Option<usize>,
        confirm: Option<usize>,
    },
    Drivers,
}

#[derive(Debug, Clone)]
pub enum ConnEdit {
    New,
    Saved,
    Drivers,
    Field(u8, String),
    Url(String),
    ByUrl(bool),
    Kind(Kind),
    SslMode(SslMode),
    TogglePasswordVisibility,
    SavePassword(bool),
    Browse,
    Browsed(Option<PathBuf>),
    Test,
    Tested(u64, Result<(), String>),
    Ok,
    Close,
    Pick(usize),
    Connect(usize),
    Edit(usize),
    Delete(usize),
    DeleteYes,
    DeleteNo,
}

fn connect_ui(info: ConnInfo, password: String, editing: Option<String>) -> ConnectUi {
    let port = if info.kind == Kind::Sqlite {
        String::new()
    } else if info.port == 0 {
        info.kind.default_port().to_string()
    } else {
        info.port.to_string()
    };
    let url = composed_url(&info, &port);
    ConnectUi {
        port,
        by_url: false,
        url,
        info,
        password,
        // Default storici: password nascosta ma salvabile (come prima,
        // dove il salvataggio avveniva sempre con password non vuota).
        show_password: false,
        save_password: true,
        test: String::new(),
        test_ok: None,
        test_generation: 0,
        editing,
        error: String::new(),
    }
}

/// URL di connessione composta dai campi (stile DBeaver:
/// `schema://host:porta/database`, mai la password).
fn composed_url(info: &ConnInfo, port: &str) -> String {
    match info.kind {
        Kind::Sqlite => {
            let path = info.sqlite_path.trim();
            if path.is_empty() {
                "sqlite:// (file del database non indicato)".to_string()
            } else {
                path.to_string()
            }
        }
        kind => {
            let scheme = if kind == Kind::Postgres {
                "postgresql"
            } else {
                "mysql"
            };
            let host = {
                let host = info.host.trim();
                if host.is_empty() { "localhost" } else { host }
            };
            let port = port
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|port| *port > 0)
                .unwrap_or_else(|| u32::from(kind.default_port()));
            let database = info.database.trim().trim_start_matches('/');
            let base = if database.is_empty() {
                format!("{scheme}://{host}:{port}")
            } else {
                format!("{scheme}://{host}:{port}/{database}")
            };
            if kind != Kind::Sqlite && info.sslmode != SslMode::Prefer {
                format!("{base}?sslmode={}", info.sslmode.as_query())
            } else {
                base
            }
        }
    }
}

/// Anteprima live dell'indirizzo di connessione dai campi correnti.
pub(crate) fn preview_url(ui: &ConnectUi) -> String {
    composed_url(&ui.info, &ui.port)
}

/// Analizza un URL stile DBeaver (`postgresql://host:porta/db`,
/// userinfo ignorato) in `(host, porta, database, sslmode)`: di una
/// eventuale query conta solo `sslmode=` (PostgreSQL).
fn parse_conn_url(kind: Kind, url: &str) -> Option<(String, String, String, Option<SslMode>)> {
    let trimmed = url.trim();
    let sslmode = trimmed
        .split_once('?')
        .map(|(_, query)| query.split(['&', '#']).next().unwrap_or_default())
        .and_then(|pairs| {
            pairs.split('&').find_map(|pair| {
                let (key, value) = pair.split_once('=')?;
                (key == "sslmode").then(|| SslMode::parse(value)).flatten()
            })
        });
    let rest = trimmed;
    let rest = rest
        .split_once("://")
        .map_or(rest, |(_, authority)| authority);
    let rest = rest.split(['?', '#']).next().unwrap_or(rest);
    let (authority, database) = match rest.split_once('/') {
        Some((authority, database)) => (authority, database.trim_start_matches('/')),
        None => (rest, ""),
    };
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    let (host, port) = match host_port.rsplit_once(':') {
        Some((host, port))
            if port
                .parse::<u32>()
                .is_ok_and(|port| (1..=65535).contains(&port)) =>
        {
            (host, port.to_string())
        }
        _ => (host_port, kind.default_port().to_string()),
    };
    if host.is_empty() {
        return None;
    }
    Some((host.to_string(), port, database.to_string(), sslmode))
}

/// Errore inline di un campo (`ConnEdit::Field` 0..=6), per-tipo: gli
/// obbligatori sono nome; file per SQLite; host/porta/database/utente
/// per PostgreSQL/MySQL. La password non è mai obbligatoria.
fn field_error(ui: &ConnectUi, index: u8) -> Option<&'static str> {
    let empty = |value: &str| value.trim().is_empty();
    match index {
        0 if empty(&ui.info.name) => Some("Obbligatorio: inserisci un nome per la connessione."),
        1 if ui.info.kind == Kind::Sqlite && empty(&ui.info.sqlite_path) => {
            Some("Obbligatorio per SQLite: indica il file del database.")
        }
        2 if ui.info.kind != Kind::Sqlite && empty(&ui.info.host) => {
            Some("Obbligatorio: inserisci l'host del server.")
        }
        3 if ui.info.kind != Kind::Sqlite => {
            let valid = ui
                .port
                .trim()
                .parse::<u32>()
                .is_ok_and(|port| (1..=65535).contains(&port));
            (!valid).then_some("Porta non valida: un numero da 1 a 65535.")
        }
        4 if ui.info.kind != Kind::Sqlite && empty(&ui.info.database) => {
            Some("Obbligatorio: inserisci il nome del database.")
        }
        5 if ui.info.kind != Kind::Sqlite && empty(&ui.info.username) => {
            Some("Obbligatorio: inserisci l'utente del database.")
        }
        _ => None,
    }
}

/// Scelta sulla password all'OK, coerente col toggle «Salva password»:
/// - selezionata: salva ciò che sta nel campo (storico: non vuota salva,
///   vuota rimuove il segreto salvato);
/// - deselezionata: non salva la password digitata; rimuove il segreto
///   salvato solo in modifica con campo vuoto (nessuna password nuova),
///   altrimenti lo conserva (una password già salvata e ancora nel campo
///   resta salvata: deselezionare serve a non aggiungere/aggiornare
///   segreti, non a cancellare d'improvviso quello esistente).
///   `None` = non toccare il segreto salvato.
fn password_to_store(ui: &ConnectUi) -> Option<String> {
    if ui.save_password {
        Some(ui.password.clone())
    } else if ui.editing.is_some() && ui.password.is_empty() {
        Some(String::new())
    } else {
        None
    }
}

fn filled(ui: &ConnectUi) -> ConnInfo {
    let mut info = ui.info.clone();
    info.name = info.name.trim().to_string();
    info.port = ui.port.trim().parse().unwrap_or(info.kind.default_port());
    info
}

pub fn dialog_update(state: &mut State, edit: ConnEdit) -> Task<Msg> {
    match edit {
        ConnEdit::New => {
            state.db_dialog = Some(Dialog::Connect(Box::new(connect_ui(
                ConnInfo::default(),
                String::new(),
                None,
            ))));
            return operation::focus(NAME_ID);
        }
        ConnEdit::Saved => {
            let any = !saved(state).is_empty();
            state.db_dialog = Some(Dialog::Saved {
                selected: any.then_some(0),
                confirm: None,
            });
        }
        ConnEdit::Drivers => state.db_dialog = Some(Dialog::Drivers),
        ConnEdit::Close => state.db_dialog = None,
        ConnEdit::Field(index, value) => {
            if let Some(Dialog::Connect(ui)) = &mut state.db_dialog {
                match index {
                    0 => ui.info.name = value,
                    1 => ui.info.sqlite_path = value,
                    2 => ui.info.host = value,
                    3 => ui.port = value.chars().filter(char::is_ascii_digit).collect(),
                    4 => ui.info.database = value,
                    5 => ui.info.username = value,
                    7 => ui.info.ssl_root_cert = value,
                    8 => ui.info.ssl_client_cert = value,
                    9 => ui.info.ssl_client_key = value,
                    _ => ui.password = value,
                }
                if matches!(index, 2..=4) && !ui.by_url {
                    ui.url = preview_url(ui);
                }
                ui.error.clear();
            }
        }
        ConnEdit::Url(value) => {
            if let Some(Dialog::Connect(ui)) = &mut state.db_dialog {
                ui.url = value;
                if let Some((host, port, database, sslmode)) =
                    parse_conn_url(ui.info.kind, &ui.url.clone())
                {
                    ui.info.host = host;
                    ui.port = port;
                    ui.info.database = database;
                    if let Some(mode) = sslmode {
                        ui.info.sslmode = mode;
                    }
                }
                ui.error.clear();
            }
        }
        ConnEdit::ByUrl(on) => {
            if let Some(Dialog::Connect(ui)) = &mut state.db_dialog {
                ui.by_url = on;
                if !on {
                    ui.url = preview_url(ui);
                }
            }
        }
        ConnEdit::Kind(kind) => {
            if let Some(Dialog::Connect(ui)) = &mut state.db_dialog {
                let default = ui.info.kind.default_port().to_string();
                ui.info.kind = kind;
                if ui.port.is_empty() || ui.port == default {
                    ui.port = if kind == Kind::Sqlite {
                        String::new()
                    } else {
                        kind.default_port().to_string()
                    };
                }
                ui.test.clear();
                ui.test_ok = None;
                ui.error.clear();
                if !ui.by_url {
                    ui.url = preview_url(ui);
                }
            }
        }
        ConnEdit::SslMode(mode) => {
            if let Some(Dialog::Connect(ui)) = &mut state.db_dialog {
                ui.info.sslmode = mode;
                ui.test.clear();
                ui.test_ok = None;
                ui.error.clear();
                if !ui.by_url {
                    ui.url = preview_url(ui);
                }
            }
        }
        ConnEdit::TogglePasswordVisibility => {
            if let Some(Dialog::Connect(ui)) = &mut state.db_dialog {
                // Solo presentazione: il valore della password non cambia.
                ui.show_password = !ui.show_password;
            }
        }
        ConnEdit::SavePassword(save) => {
            if let Some(Dialog::Connect(ui)) = &mut state.db_dialog {
                ui.save_password = save;
            }
        }
        ConnEdit::Browse => {
            return Task::perform(browse_sqlite(), |path| Msg::DbConn(ConnEdit::Browsed(path)));
        }
        ConnEdit::Browsed(path) => {
            if let (Some(path), Some(Dialog::Connect(ui))) = (path, &mut state.db_dialog) {
                ui.info.sqlite_path = path.display().to_string();
                if ui.info.name.trim().is_empty() {
                    ui.info.name = path
                        .file_stem()
                        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
                }
            }
        }
        ConnEdit::Test => {
            let Some(Dialog::Connect(ui)) = &mut state.db_dialog else {
                return Task::none();
            };
            ui.test_generation += 1;
            ui.test = "Esecuzione…".into();
            ui.test_ok = None;
            let generation = ui.test_generation;
            let info = filled(ui);
            if info.kind == Kind::Sqlite && !Path::new(info.sqlite_path.trim()).is_file() {
                ui.test = "✗ File non trovato (con OK verrà creato un database nuovo)".into();
                ui.test_ok = Some(false);
                return Task::none();
            }
            let password = ui.password.clone();
            return background(
                move || Db::open(&info, &password).and_then(|(mut db, _)| db.tables().map(|_| ())),
                move |result| Msg::DbConn(ConnEdit::Tested(generation, result)),
                move || Msg::DbConn(ConnEdit::Tested(generation, Err("interrotto".into()))),
            );
        }
        ConnEdit::Tested(generation, result) => {
            if let Some(Dialog::Connect(ui)) = &mut state.db_dialog
                && ui.test_generation == generation
            {
                match result {
                    Ok(()) => {
                        ui.test = "✓ Connessione riuscita".into();
                        ui.test_ok = Some(true);
                    }
                    Err(error) => {
                        ui.test = format!("✗ Connessione fallita: {error}");
                        ui.test_ok = Some(false);
                    }
                }
            }
        }
        ConnEdit::Ok => {
            let Some(Dialog::Connect(ui)) = &mut state.db_dialog else {
                return Task::none();
            };
            if ui.info.name.trim().is_empty() {
                ui.error = "Inserisci un nome per la connessione.".into();
                return operation::focus(NAME_ID);
            }
            if ui.info.kind == Kind::Sqlite && ui.info.sqlite_path.trim().is_empty() {
                ui.error = "Indica il file del database SQLite.".into();
                return Task::none();
            }
            if ui.info.kind != Kind::Sqlite {
                // Validazione inline per campo (field_error), con errore
                // generale: stessi testi, mostrati anche sotto i campi.
                if ui.info.host.trim().is_empty() {
                    ui.error = "Inserisci l'host del server.".into();
                    return Task::none();
                }
                if field_error(ui, 3).is_some() {
                    ui.error = "Porta non valida: un numero da 1 a 65535.".into();
                    return Task::none();
                }
                if ui.info.database.trim().is_empty() {
                    ui.error = "Inserisci il nome del database.".into();
                    return Task::none();
                }
                if ui.info.username.trim().is_empty() {
                    ui.error = "Inserisci l'utente del database.".into();
                    return Task::none();
                }
            }
            let info = filled(ui);
            let password = ui.password.clone();
            let editing = ui.editing.clone();
            let password_store = password_to_store(ui);
            add_saved_choice(state, &info, password_store.as_deref(), editing.as_deref());
            state.db_dialog = None;
            if editing.is_some() {
                // Modifica dall'elenco: si torna all'elenco.
                let index = saved(state).iter().position(|c| c.name == info.name);
                state.db_dialog = Some(Dialog::Saved {
                    selected: index,
                    confirm: None,
                });
                return Task::none();
            }
            return open_connection(state, info, password);
        }
        ConnEdit::Pick(index) => {
            if let Some(Dialog::Saved { selected, .. }) = &mut state.db_dialog {
                *selected = Some(index);
            }
        }
        ConnEdit::Connect(index) => {
            let Some(info) = saved(state).get(index).cloned() else {
                return Task::none();
            };
            let password = password(state, &info.name);
            state.db_dialog = None;
            return open_connection(state, info, password);
        }
        ConnEdit::Edit(index) => {
            let Some(info) = saved(state).get(index).cloned() else {
                return Task::none();
            };
            let password = password(state, &info.name);
            let name = info.name.clone();
            state.db_dialog = Some(Dialog::Connect(Box::new(connect_ui(
                info,
                password,
                Some(name),
            ))));
            return operation::focus(NAME_ID);
        }
        ConnEdit::Delete(index) => {
            if let Some(Dialog::Saved { confirm, .. }) = &mut state.db_dialog {
                *confirm = Some(index);
            }
        }
        ConnEdit::DeleteNo => {
            if let Some(Dialog::Saved { confirm, .. }) = &mut state.db_dialog {
                *confirm = None;
            }
        }
        ConnEdit::DeleteYes => {
            let Some(Dialog::Saved {
                confirm: Some(index),
                ..
            }) = state.db_dialog.clone()
            else {
                return Task::none();
            };
            if let Some(info) = saved(state).get(index).cloned() {
                remove_saved(state, &info.name);
            }
            let any = !saved(state).is_empty();
            state.db_dialog = Some(Dialog::Saved {
                selected: any.then_some(0),
                confirm: None,
            });
        }
    }
    Task::none()
}

async fn browse_sqlite() -> Option<PathBuf> {
    #[cfg(test)]
    return None;
    #[cfg(not(test))]
    rfd::AsyncFileDialog::new()
        .set_title("Seleziona database SQLite")
        .add_filter("Database SQLite", &["db", "sqlite", "sqlite3"])
        .add_filter("Tutti i file", &["*"])
        .pick_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

pub fn dialog_overlay(state: &State) -> Element<'_, Msg> {
    let Some(dialog) = &state.db_dialog else {
        return Space::new().into();
    };
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let close = Msg::DbConn(ConnEdit::Close);
    match dialog {
        Dialog::Connect(ui) => sheet_tab::dialog(c, dark, connect_form(c, ui), close, 520.0),
        Dialog::Saved { selected, confirm } => {
            let list = saved(state);
            let mut table = column![
                row![
                    text("Nome")
                        .size(12)
                        .color(c.text_dim)
                        .width(Length::Fixed(150.0)),
                    text("Tipo")
                        .size(12)
                        .color(c.text_dim)
                        .width(Length::Fixed(120.0)),
                    text("Host / File").size(12).color(c.text_dim),
                ]
                .spacing(6)
            ]
            .spacing(2);
            if list.is_empty() {
                table = table.push(
                    text("Nessuna connessione salvata.")
                        .size(12)
                        .color(c.text_dim),
                );
            }
            for (index, info) in list.iter().enumerate() {
                let active = *selected == Some(index);
                table = table.push(
                    mouse_area(
                        container(
                            row![
                                text(info.name.clone())
                                    .size(12)
                                    .color(c.text)
                                    .width(Length::Fixed(150.0)),
                                text(info.kind.to_string())
                                    .size(12)
                                    .color(c.text)
                                    .width(Length::Fixed(120.0)),
                                text(info.place()).size(12).color(c.text_dim),
                            ]
                            .spacing(6),
                        )
                        .width(Length::Fill)
                        .padding(Padding::from([3.0, 4.0]))
                        .clip(true)
                        .style(move |_| container::Style {
                            background: active
                                .then_some(Background::Color(Color { a: 0.3, ..ACCENT })),
                            ..Default::default()
                        }),
                    )
                    .on_press(Msg::DbConn(ConnEdit::Pick(index)))
                    .on_double_click(Msg::DbConn(ConnEdit::Connect(index))),
                );
            }
            let pick = |make: fn(usize) -> ConnEdit| selected.map(|i| Msg::DbConn(make(i)));
            let mut form = column![
                text("Connessioni salvate").size(16).color(c.text),
                container(scrollable(table).height(Length::Fixed(220.0)))
                    .padding(4)
                    .style(move |_| container::Style {
                        border: Border {
                            color: c.border,
                            width: 1.0,
                            radius: 3.0.into(),
                        },
                        ..Default::default()
                    }),
            ]
            .spacing(10);
            if let Some(index) = confirm
                && let Some(info) = list.get(*index)
            {
                form = form.push(
                    row![
                        text(format!("Eliminare la connessione \"{}\"?", info.name))
                            .size(12)
                            .color(c.text),
                        Space::new().width(Length::Fill),
                        settings_button(c, "Sì", Msg::DbConn(ConnEdit::DeleteYes)),
                        settings_button(c, "No", Msg::DbConn(ConnEdit::DeleteNo)),
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                );
            }
            form = form.push(
                row![
                    small(c, "Connetti", pick(ConnEdit::Connect)),
                    small(c, "Modifica", pick(ConnEdit::Edit)),
                    small(c, "Elimina", pick(ConnEdit::Delete)),
                    small(c, "+ Nuova…", Some(Msg::DbConn(ConnEdit::New))),
                    Space::new().width(Length::Fill),
                    settings_button(c, "Chiudi", Msg::DbConn(ConnEdit::Close)),
                ]
                .spacing(6)
                .align_y(iced::Alignment::Center),
            );
            sheet_tab::dialog(c, dark, form.into(), close, 620.0)
        }
        Dialog::Drivers => {
            let mut table = column![
                row![
                    text("Database")
                        .size(12)
                        .color(c.text_dim)
                        .width(Length::Fixed(160.0)),
                    text("Driver")
                        .size(12)
                        .color(c.text_dim)
                        .width(Length::Fixed(200.0)),
                    text("Stato").size(12).color(c.text_dim),
                ]
                .spacing(6)
            ]
            .spacing(4);
            for kind in Kind::ALL {
                table = table.push(
                    row![
                        text(kind.to_string())
                            .size(12)
                            .color(c.text)
                            .width(Length::Fixed(160.0)),
                        text(kind.crate_name())
                            .size(12)
                            .color(c.text)
                            .width(Length::Fixed(200.0)),
                        text("Integrato").size(12).color(GREEN),
                    ]
                    .spacing(6),
                );
            }
            table = table.push(
                row![
                    text("Oracle")
                        .size(12)
                        .color(c.text)
                        .width(Length::Fixed(160.0)),
                    text("—").size(12).color(c.text).width(Length::Fixed(200.0)),
                    text("Non supportato (richiede l'Instant Client proprietario)")
                        .size(12)
                        .color(c.text_dim),
                ]
                .spacing(6),
            );
            let form = column![
                text("Gestione driver").size(16).color(c.text),
                text("I driver dei database sono compilati dentro OxiPad: non c'è niente da installare.")
                    .size(12)
                    .color(c.text),
                table,
                row![
                    Space::new().width(Length::Fill),
                    settings_button(c, "Chiudi", Msg::DbConn(ConnEdit::Close)),
                ],
            ]
            .spacing(12);
            sheet_tab::dialog(c, dark, form.into(), close, 640.0)
        }
    }
}

/// Tooltip informativo (pattern di `toolbars`/`menu_view`): Bottom,
/// ritardo 500 ms, box da `menu_view::tooltip_box`.
fn tip_wrap<'a>(c: Chrome, elem: Element<'a, Msg>, tip: &str) -> Element<'a, Msg> {
    iced::widget::tooltip(
        elem,
        crate::menu_view::tooltip_box(tip, c.panel_alt, c.border, c.text),
        iced::widget::tooltip::Position::Bottom,
    )
    .delay(std::time::Duration::from_millis(500))
    .gap(4)
    .into()
}

fn connect_form(c: Chrome, ui: &ConnectUi) -> Element<'_, Msg> {
    // Sezioni in stile DBeaver, solo con capacità reali di ConnInfo:
    // niente SSH/tunnel/timeout (il backend non li supporta); SSL/TLS
    // c'è per PostgreSQL (sslmode) e MySQL (sslmode + CA/identità client
    // via SslOpts rustls in oxi-db).
    let section = |title: &'static str| {
        text(title)
            .size(13)
            .font(iced::Font {
                weight: iced::font::Weight::Bold,
                ..iced::Font::DEFAULT
            })
            .color(c.text)
    };
    let label = |title: &'static str| {
        text(title)
            .size(12)
            .color(c.text)
            .width(Length::Fixed(130.0))
    };
    // Validazione inline: sotto il campo, dopo un OK fallito (errore
    // generale presente) o per la porta non valida già digitata.
    let field =
        |label_text: &'static str, value: &str, index: u8, placeholder: &str| -> Element<'_, Msg> {
            let mut input = text_input(placeholder, value)
                .on_input(move |v| Msg::DbConn(ConnEdit::Field(index, v)))
                .secure(index == 6 && !ui.show_password)
                .size(12)
                .style(qt_line_edit_style(c));
            if index == 0 {
                input = input.id(NAME_ID);
            }
            let row = row![label(label_text), input]
                .spacing(6)
                .align_y(iced::Alignment::Center);
            let error = field_error(ui, index);
            let show_error = error.is_some() && (!ui.error.is_empty() || index == 3);
            if show_error {
                column![
                    row,
                    row![
                        Space::new().width(Length::Fixed(136.0)),
                        text(error.unwrap()).size(11).color(RED),
                    ]
                    .spacing(6),
                ]
                .spacing(2)
                .into()
            } else {
                row.into()
            }
        };
    let (driver_chip, driver_bg) = match ui.info.kind {
        Kind::Postgres => ("PostgreSQL", Color::from_rgb8(0x33, 0x67, 0x91)),
        Kind::Mysql => ("MySQL", Color::from_rgb8(0x00, 0x75, 0x8f)),
        Kind::Sqlite => ("SQLite", Color::from_rgb8(0x0f, 0x7a, 0xa8)),
    };
    let mut form = column![
        row![
            column![
                text("Impostazioni connessione")
                    .size(16)
                    .font(iced::Font {
                        weight: iced::font::Weight::Bold,
                        ..iced::Font::DEFAULT
                    })
                    .color(c.text),
                text(format!("{} parametri di connessione", ui.info.kind))
                    .size(12)
                    .color(c.text_dim),
            ]
            .spacing(2),
            Space::new().width(Length::Fill),
            tip_wrap(
                c,
                container(text(driver_chip).size(13).color(Color::WHITE))
                    .padding(Padding::from([5.0, 12.0]))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(driver_bg)),
                        border: Border {
                            radius: 6.0.into(),
                            ..Border::default()
                        },
                        ..Default::default()
                    })
                    .into(),
                &format!(
                    "Driver {driver_chip} integrato: è già compilato dentro OxiPad, non va installato né configurato a parte. Questa targhetta conferma solo il motore dei parametri correnti; per cambiarlo usa il campo «Tipo» qui sotto."
                ),
            ),
        ]
        .spacing(8)
        .align_y(iced::alignment::Vertical::Center),
        section("Generale"),
        field("Nome connessione:", &ui.info.name, 0, "es. Il mio server"),
        row![
            label("Tipo:"),
            iced::widget::pick_list(Kind::ALL, Some(ui.info.kind), |k| Msg::DbConn(
                ConnEdit::Kind(k)
            ))
            .text_size(12),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center),
        section("Server"),
    ]
    .spacing(8);
    if ui.info.kind == Kind::Sqlite {
        form = form.push(
            row![
                label("File database:"),
                text_input("Percorso del file .db/.sqlite…", &ui.info.sqlite_path)
                    .on_input(|v| Msg::DbConn(ConnEdit::Field(1, v)))
                    .size(12)
                    .style(qt_line_edit_style(c)),
                tip_wrap(
                    c,
                    small(c, "Sfoglia…", Some(Msg::DbConn(ConnEdit::Browse))),
                    "Apre il selettore file per puntare al file del database SQLite: la scelta riempie il campo «File database» e, se il nome connessione è vuoto, lo propone dal nome del file. Annullare la scelta lascia il campo invariato.",
                ),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center),
        );
        if !ui.error.is_empty()
            && let Some(error) = field_error(ui, 1)
        {
            form = form.push(
                row![
                    Space::new().width(Length::Fixed(136.0)),
                    text(error).size(11).color(RED),
                ]
                .spacing(6),
            );
        }
    } else {
        let port_placeholder = ui.info.kind.default_port().to_string();
        let scheme = if ui.info.kind == Kind::Postgres {
            "postgresql"
        } else {
            "mysql"
        };
        let url_placeholder = format!("{scheme}://host:porta/database");
        form = form
            .push(
                row![
                    label("Connect by:"),
                    tip_wrap(
                        c,
                        dynamic_button(
                            c,
                            if ui.by_url { "○ Host" } else { "● Host" },
                            Msg::DbConn(ConnEdit::ByUrl(false)),
                        ),
                        "Parametri da compilare a mano: Host, Porta e Database stanno in campi separati e l'URL qui sopra si aggiorna da essi a ogni modifica. Sceglila quando il provider fornisce i valori uno per uno, non una stringa pronta.",
                    ),
                    tip_wrap(
                        c,
                        dynamic_button(
                            c,
                            if ui.by_url { "● URL" } else { "○ URL" },
                            Msg::DbConn(ConnEdit::ByUrl(true)),
                        ),
                        "Scrivi o incolla l'URL completo (schema://host:porta/database): Host, Porta e Database si aggiornano dall'URL a ogni modifica valida. Utile quando il provider dà la stringa pronta; la password resta nel suo campo, fuori dall'URL.",
                    ),
                ]
                .spacing(8)
                .align_y(iced::alignment::Vertical::Center),
            )
            .push(
                row![
                    label("URL:"),
                    text_input(&url_placeholder, &ui.url)
                    .on_input(|v| Msg::DbConn(ConnEdit::Url(v)))
                    .size(12)
                    .style(qt_line_edit_style(c))
                    .width(Length::Fill),
                ]
                .spacing(6)
                .align_y(iced::alignment::Vertical::Center),
            )
            .push(
                row![
                    label("Host:"),
                    text_input("es. localhost (obbligatorio)", &ui.info.host)
                        .on_input(|v| Msg::DbConn(ConnEdit::Field(2, v)))
                        .size(12)
                        .style(qt_line_edit_style(c))
                        .width(Length::Fill),
                    text("Porta:")
                        .size(12)
                        .color(c.text)
                        .width(Length::Fixed(44.0)),
                    text_input(&port_placeholder, &ui.port)
                        .on_input(|v| Msg::DbConn(ConnEdit::Field(3, v)))
                        .size(12)
                        .style(qt_line_edit_style(c))
                        .width(Length::Fixed(76.0)),
                ]
                .spacing(6)
                .align_y(iced::alignment::Vertical::Center),
            );
        if !ui.error.is_empty()
            && let Some(error) = field_error(ui, 3)
        {
            form = form.push(
                row![
                    Space::new().width(Length::Fixed(136.0)),
                    text(error).size(11).color(RED),
                ]
                .spacing(6),
            );
        }
        form = form
            .push(field(
                "Database:",
                &ui.info.database,
                4,
                "es. mio_database (obbligatorio)",
            ))
            .push(section("Autenticazione"))
            .push(field(
                "Utente:",
                &ui.info.username,
                5,
                "es. postgres (obbligatorio)",
            ));
        // Password con occhio: la visibilità è solo presentazione.
        let password_input = text_input("vuota = nessuna password / già salvata", &ui.password)
            .on_input(|v| Msg::DbConn(ConnEdit::Field(6, v)))
            .secure(!ui.show_password)
            .size(12)
            .style(qt_line_edit_style(c));
        form = form.push(
            row![
                label("Password:"),
                password_input,
                tip_wrap(
                    c,
                    small(
                        c,
                        if ui.show_password {
                            "Nascondi"
                        } else {
                            "Mostra"
                        },
                        Some(Msg::DbConn(ConnEdit::TogglePasswordVisibility)),
                    ),
                    if ui.show_password {
                        "Riporta la password ai puntini: cambia solo la visualizzazione nel campo, non il valore. Da usare prima di condividere lo schermo o fare uno screenshot del dialogo."
                    } else {
                        "Mostra in chiaro la password digitata, per accorgersi di un errore di battitura: cambia solo la visualizzazione, non il valore salvato né quello usato per connettersi."
                    },
                ),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center),
        );
        form = form.push(
            row![
                Space::new().width(Length::Fixed(136.0)),
                iced::widget::checkbox(ui.save_password)
                    .label("Salva password nel file segreti")
                    .on_toggle(|save| Msg::DbConn(ConnEdit::SavePassword(save)))
                    .size(14)
                    .text_size(12),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center),
        );
    }
    if ui.info.kind != Kind::Sqlite {
        form = form.push(section("SSL / TLS")).push(
            row![
                label("SSL mode:"),
                iced::widget::pick_list(SslMode::ALL, Some(ui.info.sslmode), |mode| Msg::DbConn(
                    ConnEdit::SslMode(mode)
                ),)
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center),
        );
        if ui.info.kind == Kind::Mysql {
            form = form
                .push(field(
                    "Certificato CA:",
                    &ui.info.ssl_root_cert,
                    7,
                    "PEM/DER (facoltativo)",
                ))
                .push(field(
                    "Certificato client:",
                    &ui.info.ssl_client_cert,
                    8,
                    "PEM/DER (facoltativo)",
                ))
                .push(field(
                    "Chiave client:",
                    &ui.info.ssl_client_key,
                    9,
                    "chiave privata (facoltativo)",
                ));
        }
    }
    if !ui.error.is_empty() {
        form = form.push(text(ui.error.clone()).size(12).color(RED));
    }
    form = form
        .push(
            text(format!("Nome driver:  {}", ui.info.kind))
                .size(11)
                .color(c.text_dim),
        )
        .push(settings_divider(c))
        .push(
            row![
                tip_wrap(
                    c,
                    settings_button(c, "Testa connessione", Msg::DbConn(ConnEdit::Test)),
                    "Prova ad aprire il database con i parametri correnti e mostra l'esito (o l'errore) accanto al pulsante, senza salvare la connessione né aprire una scheda. Usalo prima di «Fine» per distinguere un problema di indirizzo/credenziali da un dialogo compilato bene.",
                ),
                text(ui.test.clone()).size(11).color(match ui.test_ok {
                    Some(true) => GREEN,
                    Some(false) => RED,
                    None => c.text_dim,
                }),
                Space::new().width(Length::Fill),
                settings_button(c, "Annulla", Msg::DbConn(ConnEdit::Close)),
                iced::widget::button(
                    text("Fine")
                        .size(13)
                        .font(iced::Font {
                            weight: iced::font::Weight::Medium,
                            ..iced::Font::DEFAULT
                        })
                        .color(Color::WHITE)
                )
                .on_press(Msg::DbConn(ConnEdit::Ok))
                .padding(Padding::from([7.0, 18.0]))
                .style(move |theme, status| {
                    let mut style = chrome_button_style(c, 5.0)(theme, status);
                    style.background =
                        Some(Background::Color(Color::from_rgb8(0x0b, 0x6b, 0xcb)));
                    style.text_color = Color::WHITE;
                    style
                }),
            ]
            .spacing(8)
            .align_y(iced::alignment::Vertical::Center),
        );
    form.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu_audit::{Doc, Env, fresh};

    fn sqlite_file(path: &Path) -> PathBuf {
        let path = path.to_path_buf();
        let _ = fs::remove_file(&path);
        let conn = Db::open(
            &ConnInfo {
                name: "x".into(),
                sqlite_path: path.display().to_string(),
                ..ConnInfo::default()
            },
            "",
        )
        .unwrap()
        .0;
        let mut conn = conn;
        conn.query(
            "CREATE TABLE clienti (id INTEGER, nome TEXT, citta TEXT); \
             INSERT INTO clienti VALUES (1,'Anna','Roma'),(2,'Bruno',NULL);",
            0,
            0,
        )
        .unwrap();
        path
    }

    #[test]
    fn connection_dialog_saves_and_opens_a_tab_with_its_schema() {
        let env = Env::new("db-dialog");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let path = sqlite_file(&env.file("prova.db"));
        let _ = dialog_update(&mut state, ConnEdit::New);
        let _ = dialog_update(&mut state, ConnEdit::Ok);
        let Some(Dialog::Connect(ui)) = &state.db_dialog else {
            panic!("dialogo");
        };
        assert_eq!(ui.error, "Inserisci un nome per la connessione.");
        let _ = dialog_update(&mut state, ConnEdit::Field(0, "Clienti".into()));
        let _ = dialog_update(&mut state, ConnEdit::Field(1, path.display().to_string()));
        let _ = dialog_update(&mut state, ConnEdit::Ok);
        assert!(state.db_dialog.is_none());
        assert_eq!(saved(&state)[0].name, "Clienti");
        let tab = state.active().unwrap();
        assert!(state.db_tabs.contains_key(&tab));
        assert!(
            !state.documents.contains_key(&tab),
            "niente editor di testo"
        );
        assert_eq!(super::super::tab_title(&state, tab), "Clienti");
        // Lo schema, come lo caricherebbe il thread.
        let db = &state.db_tabs[&tab];
        let schema = with_db(&db.db, &db.cancel, &db.info, &db.password, load_schema);
        let _ = update(&mut state, tab, Edit::Connected(schema));
        let db = &state.db_tabs[&tab];
        assert!(db.connected);
        assert_eq!(db.schema[0].name, "clienti");
        assert_eq!(db.schema[0].columns.len(), 3);
        assert_eq!(db.status, "1 oggetti (tabelle + viste)");
        // Riaprire la stessa connessione riattiva la scheda.
        let _ = dialog_update(&mut state, ConnEdit::Saved);
        let _ = dialog_update(&mut state, ConnEdit::Connect(0));
        assert_eq!(state.db_tabs.len(), 1);
    }

    #[test]
    fn query_results_paging_editing_history_and_export() {
        let env = Env::new("db-query");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let path = sqlite_file(&env.file("prova.db"));
        let info = ConnInfo {
            name: "prova".into(),
            sqlite_path: path.display().to_string(),
            ..ConnInfo::default()
        };
        let _ = open_connection(&mut state, info, String::new());
        let tab = state.active().unwrap();
        let exec = |state: &mut State, sql: &str, offset: usize| {
            let db = state.db_tabs.get_mut(&tab).unwrap();
            db.busy = true;
            db.generation += 1;
            db.queries[db.current].sql = sql.to_string();
            db.queries[db.current].offset = offset;
            let generation = db.generation;
            let result = with_db(&db.db, &db.cancel, &db.info, &db.password, |d| {
                d.query(sql, PAGE_SIZE, offset)
            });
            let _ = update(state, tab, Edit::Done(generation, result));
        };
        exec(
            &mut state,
            "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x+1 FROM n WHERE x < 250) \
             INSERT INTO clienti SELECT x + 10, 'c' || x, NULL FROM n",
            0,
        );
        assert!(state.db_tabs[&tab].status.contains("250 righe interessate"));
        exec(&mut state, "SELECT * FROM clienti ORDER BY id", 0);
        let db = &state.db_tabs[&tab];
        let q = &db.queries[0];
        let result = q.result.as_ref().unwrap();
        assert_eq!(result.rows.len(), PAGE_SIZE);
        assert!(result.has_more);
        assert_eq!(q.editable.as_deref(), Some("clienti"));
        assert!(
            db.status.starts_with("Righe 1–100 (altre…)"),
            "{}",
            db.status
        );
        exec(&mut state, "SELECT * FROM clienti ORDER BY id", 200);
        let q = &state.db_tabs[&tab].queries[0];
        assert_eq!(q.result.as_ref().unwrap().rows.len(), 52);
        assert!(!q.result.as_ref().unwrap().has_more);
        exec(&mut state, "SELECT * FROM clienti ORDER BY id", 0);
        // Modifica di una cella: UPDATE con i valori originali.
        let _ = update(&mut state, tab, Edit::CellOpen(1, 2));
        let _ = update(&mut state, tab, Edit::CellInput("Milano".into()));
        let db = &state.db_tabs[&tab];
        let q = &db.queries[0];
        let (row, col, value) = q.editing.clone().unwrap();
        let result = q.result.as_ref().unwrap();
        let outcome = with_db(&db.db, &db.cancel, &db.info, &db.password, |d| {
            d.update_cell(
                "clienti",
                &result.headers,
                &result.rows[row],
                col,
                Some(&value),
            )
        });
        let _ = update(
            &mut state,
            tab,
            Edit::Updated(0, row, col, Some(value), outcome),
        );
        let db = &state.db_tabs[&tab];
        assert_eq!(db.status, "Riga aggiornata");
        assert_eq!(
            db.queries[0].result.as_ref().unwrap().rows[1][2].as_deref(),
            Some("Milano")
        );
        // Errore SQL mostrato nella scheda.
        exec(&mut state, "SELEC 1", 0);
        let db = &state.db_tabs[&tab];
        assert!(db.error);
        assert!(
            db.queries[0].error.contains("syntax"),
            "{}",
            db.queries[0].error
        );
        // Cronologia.
        history_add(&mut state, "SELECT 1");
        history_add(&mut state, "SELECT 2");
        history_add(&mut state, "SELECT 1");
        assert_eq!(history(&state), vec!["SELECT 1", "SELECT 2"]);
        // Esportazione CSV e JSON.
        exec(
            &mut state,
            "SELECT id, nome, citta FROM clienti WHERE id IN (1, 11) ORDER BY id",
            0,
        );
        let result = state.db_tabs[&tab].queries[0].result.clone().unwrap();
        let mut ui = ExportUi {
            format: 0,
            delimiter: 1,
            encoding: 1,
            header: true,
            rows: Rows::Page,
            limit: "10".into(),
            table: None,
            path: Some(env.file("r.csv")),
        };
        write_export(&ui, &result).unwrap();
        let bytes = fs::read(env.file("r.csv")).unwrap();
        assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF], "utf-8-sig");
        assert_eq!(
            String::from_utf8_lossy(&bytes[3..]).replace("\r\n", "\n"),
            "id;nome;citta\n1;Anna;Roma\n11;c1;\n"
        );
        ui.format = 5;
        ui.path = Some(env.file("r.json"));
        write_export(&ui, &result).unwrap();
        let json: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(env.file("r.json")).unwrap()).unwrap();
        assert_eq!(json[1]["citta"], serde_json::Value::Null);
        ui.format = 2;
        ui.path = Some(env.file("r.xlsx"));
        write_export(&ui, &result).unwrap();
        let back = oxi_spreadsheet::book::read_sheet(&env.file("r.xlsx"), None).unwrap();
        assert_eq!(back.rows[0], vec!["id", "nome", "citta"]);
        assert_eq!(back.rows[2][1], "c1");
    }

    #[test]
    fn completion_and_sql_colours() {
        let schema = vec![SchemaItem {
            name: "clienti".into(),
            kind: "table".into(),
            columns: vec![("citta".into(), "TEXT".into())],
        }];
        assert_eq!(completions(&schema, "cl"), vec!["clienti"]);
        assert_eq!(completions(&schema, "ci"), vec!["citta"]);
        assert!(completions(&schema, "SEL").contains(&"SELECT".to_string()));
        let spans = sql_spans("select nome, 'a b' from t where x = 10 -- nota");
        let kinds: Vec<u8> = spans.iter().map(|(_, k)| *k).collect();
        assert_eq!(kinds, vec![0, 1, 0, 0, 3, 2]);
        assert_eq!(encode("è€", "latin-1"), vec![0xE8, b'?']);
        assert_eq!(&encode("a", "utf-16"), &[0xFF, 0xFE, b'a', 0]);
    }

    #[test]
    fn connection_preview_covers_the_three_kinds() {
        // SQLite: il percorso del file, così com'è.
        let sqlite = connect_ui(
            ConnInfo {
                sqlite_path: "/tmp/esempio/prova.db".into(),
                ..ConnInfo::default()
            },
            String::new(),
            None,
        );
        assert_eq!(preview_url(&sqlite), "/tmp/esempio/prova.db");
        // PostgreSQL: schema://host:porta/database (porta digitata).
        let postgres = connect_ui(
            ConnInfo {
                kind: Kind::Postgres,
                host: "db.esempio.it".into(),
                port: 5433,
                database: "clienti".into(),
                ..ConnInfo::default()
            },
            "segreta".into(),
            None,
        );
        assert_eq!(
            preview_url(&postgres),
            "postgresql://db.esempio.it:5433/clienti"
        );
        assert!(
            !preview_url(&postgres).contains("segreta"),
            "la password non sta mai nell'anteprima"
        );
        // MySQL: porta di default del tipo quando non digitata.
        let mysql = connect_ui(
            ConnInfo {
                kind: Kind::Mysql,
                host: "localhost".into(),
                database: "app".into(),
                ..ConnInfo::default()
            },
            String::new(),
            None,
        );
        assert_eq!(preview_url(&mysql), "mysql://localhost:3306/app");
    }

    #[test]
    fn sslmode_round_trips_through_url_and_dialog() {
        // Require entra nella URL composta; Prefer (default) no.
        let mut info = ConnInfo {
            kind: Kind::Postgres,
            host: "db.esempio.it".into(),
            port: 5432,
            database: "clienti".into(),
            ..ConnInfo::default()
        };
        assert_eq!(info.sslmode, SslMode::Prefer);
        let ui = connect_ui(info.clone(), String::new(), None);
        assert_eq!(preview_url(&ui), "postgresql://db.esempio.it:5432/clienti");
        info.sslmode = SslMode::Require;
        let ui = connect_ui(info, String::new(), None);
        assert_eq!(
            preview_url(&ui),
            "postgresql://db.esempio.it:5432/clienti?sslmode=require"
        );
        // L'URL incollata aggiorna il campo dal parsing.
        let env = Env::new("db-sslmode-url");
        let (mut state, _) = fresh(&env, 8, Doc::Md);
        let _ = dialog_update(&mut state, ConnEdit::New);
        let _ = dialog_update(&mut state, ConnEdit::Kind(Kind::Postgres));
        let _ = dialog_update(
            &mut state,
            ConnEdit::Url("postgresql://db.esempio.it:5433/clienti?sslmode=require".into()),
        );
        let Some(Dialog::Connect(ui)) = &state.db_dialog else {
            panic!("dialogo connessione assente");
        };
        assert_eq!(ui.info.sslmode, SslMode::Require);
        assert_eq!(ui.info.host, "db.esempio.it");
        assert_eq!(ui.port, "5433");
        // La scelta dal selettore torna indietro alla preferenza.
        let _ = dialog_update(&mut state, ConnEdit::SslMode(SslMode::Prefer));
        let Some(Dialog::Connect(ui)) = &state.db_dialog else {
            panic!("dialogo connessione assente");
        };
        assert_eq!(ui.info.sslmode, SslMode::Prefer);
        // MySQL: stessa URL con sslmode; i campi certificato viaggiano
        // negli indici 7..=9 e restano in `ConnInfo` salvata.
        let mysql_info = ConnInfo {
            kind: Kind::Mysql,
            host: "db.esempio.it".into(),
            port: 3306,
            database: "clienti".into(),
            sslmode: SslMode::Require,
            ..ConnInfo::default()
        };
        let ui = connect_ui(mysql_info, String::new(), None);
        assert_eq!(
            preview_url(&ui),
            "mysql://db.esempio.it:3306/clienti?sslmode=require"
        );
        let _ = dialog_update(&mut state, ConnEdit::Kind(Kind::Mysql));
        let _ = dialog_update(&mut state, ConnEdit::Field(7, "/tmp/ca.pem".into()));
        let _ = dialog_update(&mut state, ConnEdit::Field(8, "/tmp/client.pem".into()));
        let _ = dialog_update(&mut state, ConnEdit::Field(9, "/tmp/client-key.pem".into()));
        let Some(Dialog::Connect(ui)) = &state.db_dialog else {
            panic!("dialogo connessione assente");
        };
        assert_eq!(ui.info.kind, Kind::Mysql);
        assert_eq!(ui.info.ssl_root_cert, "/tmp/ca.pem");
        assert_eq!(ui.info.ssl_client_cert, "/tmp/client.pem");
        assert_eq!(ui.info.ssl_client_key, "/tmp/client-key.pem");
        // JSON salvato vecchio (senza i campi certificato): default vuoti.
        state.settings.set_string(
            "db/connections",
            r#"[{"name":"vecchia","type":"mysql","host":"h","port":3306,"database":"d","username":"u"}]"#,
        );
        let salvate = saved(&state);
        assert_eq!(salvate.len(), 1);
        assert_eq!(salvate[0].sslmode, SslMode::Prefer);
        assert!(salvate[0].ssl_root_cert.is_empty());
        let _ = fs::remove_dir_all(&env.root);
    }

    #[test]
    fn changing_kind_prefills_the_default_port() {
        let env = Env::new("db-kind-port");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let _ = dialog_update(&mut state, ConnEdit::New); // SQLite, porta vuota
        let _ = dialog_update(&mut state, ConnEdit::Kind(Kind::Postgres));
        let Some(Dialog::Connect(ui)) = &state.db_dialog else {
            panic!("dialogo");
        };
        assert_eq!(ui.port, "5432");
        let _ = dialog_update(&mut state, ConnEdit::Kind(Kind::Mysql));
        let Some(Dialog::Connect(ui)) = &state.db_dialog else {
            panic!("dialogo");
        };
        assert_eq!(ui.port, "3306");
        // Una porta personalizzata non viene sovrascritta dal cambio tipo.
        let _ = dialog_update(&mut state, ConnEdit::Field(3, "1234".into()));
        let _ = dialog_update(&mut state, ConnEdit::Kind(Kind::Postgres));
        let Some(Dialog::Connect(ui)) = &state.db_dialog else {
            panic!("dialogo");
        };
        assert_eq!(ui.port, "1234");
    }

    #[test]
    fn password_visibility_toggle_does_not_change_the_value() {
        let env = Env::new("db-password-toggle");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let _ = dialog_update(&mut state, ConnEdit::New);
        let _ = dialog_update(&mut state, ConnEdit::Kind(Kind::Postgres));
        let _ = dialog_update(&mut state, ConnEdit::Field(6, "segreta".into()));
        let _ = dialog_update(&mut state, ConnEdit::TogglePasswordVisibility);
        let Some(Dialog::Connect(ui)) = &state.db_dialog else {
            panic!("dialogo");
        };
        assert!(ui.show_password);
        assert_eq!(ui.password, "segreta");
        assert_eq!(password_to_store(ui).as_deref(), Some("segreta"));
        let _ = dialog_update(&mut state, ConnEdit::TogglePasswordVisibility);
        let Some(Dialog::Connect(ui)) = &state.db_dialog else {
            panic!("dialogo");
        };
        assert!(!ui.show_password);
        assert_eq!(ui.password, "segreta");
        // Checkbox «salva» spenta: con password nel campo non salva la
        // nuova e non cancella quella già salvata (None = non toccare).
        let _ = dialog_update(&mut state, ConnEdit::SavePassword(false));
        let Some(Dialog::Connect(ui)) = &state.db_dialog else {
            panic!("dialogo");
        };
        assert_eq!(password_to_store(ui), None);
    }
}
