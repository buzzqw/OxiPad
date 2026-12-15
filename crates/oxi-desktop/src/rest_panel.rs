//! REST Client (P-12), come `plugins/rest_client_plugin.py` dell'upstream:
//! scheda «REST» del pannello in basso (Plugin › REST Client) con la
//! raccolta a cartelle e la cronologia a sinistra; barra «+ Nuova»,
//! «Wizard», «Importa cURL», «Salva»/«Carica» (.http), «Ambienti»
//! (`{{VAR}}`), «▶ Runner», «Snippets»; metodo, URL, Invia/Stop, timeout,
//! SSL verify, Redirect; schede Params / Auth / Body / Headers /
//! Pre-request; risposta con stato, tempo e dimensione, Pretty/Raw e
//! schede Body / Headers / Cookies / Raw / Tests; Copia, Apri in editor,
//! Inserisci nel cursore, Salva.
//!
//! Meglio di upstream: richiesta e risposta affiancate (il pannello è
//! largo e basso), la bozza in corso si ritrova alla riapertura, i segreti
//! (valori di autenticazione, header e variabili sensibili) vanno nel file
//! segreti 0600 invece che nei dati del plugin, JSON colorato nel corpo
//! della richiesta e della risposta, il Runner mostra i risultati mentre
//! procede.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use iced::widget::{column, row, text_editor};
use oxi_rest::{Auth, Body, Data, Entry, Env, Pair, Request, Response};

use super::*;

pub const TAB: usize = 5;
pub const PANEL: u8 = 16;
const MIN_HEIGHT: u16 = 400;
/// Oltre questa dimensione la risposta non si formatta né si mostra intera.
const SHOW_LIMIT: usize = 4 * 1024 * 1024;
const ACCENT: Color = Color::from_rgb(0.19, 0.55, 0.78);
const RED: Color = Color::from_rgb(0.88, 0.31, 0.31);
const GREEN: Color = Color::from_rgb(0.25, 0.65, 0.35);
const ORANGE: Color = Color::from_rgb(0.90, 0.60, 0.20);
const NAMING_ID: &str = "oxipad-rest-naming";
const URL_ID: &str = "oxipad-rest-url";

/// Voce selezionata nella raccolta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sel {
    /// Richiesta o cartella al primo livello.
    Top(usize),
    /// Richiesta dentro una cartella.
    In(usize, usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Params,
    Headers,
    Files,
    EnvVars,
}

#[derive(Debug, Clone)]
pub enum PairField {
    Key(String),
    Value(String),
    Enabled(bool),
    Remove,
}

/// Evento del Runner.
#[derive(Debug, Clone)]
pub enum RunEvent {
    Line(String, Option<bool>),
    End,
}

#[derive(Debug, Clone)]
pub enum Edit {
    Open,
    Name(String),
    Method(String),
    Url(String),
    Timeout(String),
    Ssl(bool),
    Redirect(bool),
    Send,
    Stop,
    Done(u64, Box<Result<Response, String>>),
    ReqTab(u8),
    RespTab(u8),
    Pretty(bool),
    ShowSecret(bool),
    Pair(List, usize, PairField),
    PairAdd(List),
    Auth(Auth),
    AuthValue(String),
    AuthHeader(String),
    OAuth(u8, String),
    BodyType(Body),
    BodyAction(text_editor::Action),
    FormatBody,
    PreAction(text_editor::Action),
    TestsAction(text_editor::Action),
    RespAction(text_editor::Action),
    Env(String),
    New,
    Wizard,
    ImportCurl,
    SaveHttp,
    LoadHttp,
    HttpLoaded(Option<(PathBuf, Result<String, String>)>),
    HttpSaved(Option<(PathBuf, Result<(), String>)>),
    Envs,
    Runner,
    Snippets,
    SaveToCollection,
    NewFolder,
    Select(Sel),
    TreeMenu(Sel),
    Rename(Sel),
    MoveTo(Sel, Option<usize>),
    Delete(Sel),
    NamingInput(String),
    NamingOk,
    NamingCancel,
    HistoryLoad(usize),
    HistoryMenu(usize),
    HistoryRemove(usize),
    HistoryClear,
    Copy,
    OpenInEditor,
    InsertAtCursor,
    SaveResponse,
    ResponseSaved(Option<(PathBuf, Result<(), String>)>),
    // Dialoghi
    Close,
    CurlAction(text_editor::Action),
    CurlOk,
    EnvPick(usize),
    EnvAdd,
    EnvRemove,
    EnvName(String),
    EnvOk,
    SnippetLang(usize),
    SnippetAction(text_editor::Action),
    SnippetCopy,
    SnippetInsert,
    WizardStep(u8),
    WizardTemplate,
    WizardOk,
    RunnerCheck(usize, bool),
    RunnerEnv(String),
    RunnerDelay(String),
    RunnerRun,
    RunnerStop,
    RunnerEvent(RunEvent),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Naming {
    NewFolder,
    Rename(Sel),
}

pub struct RunnerUi {
    pub checked: Vec<bool>,
    pub env: String,
    pub delay: String,
    pub lines: Vec<(String, Option<bool>)>,
    pub running: Option<Arc<AtomicBool>>,
}

pub enum Dialog {
    Curl {
        editor: text_editor::Content,
        error: String,
    },
    Envs {
        envs: Vec<Env>,
        selected: usize,
        error: String,
    },
    Snippets {
        lang: usize,
        all: [(&'static str, String); 3],
        editor: text_editor::Content,
    },
    /// Wizard: modifica la richiesta corrente passo per passo; «Annulla»
    /// rimette quella di prima.
    Wizard {
        step: u8,
        before: Box<Request>,
    },
    Runner(RunnerUi),
}

pub struct Rest {
    pub loaded: bool,
    pub data: Data,
    pub req: Request,
    /// Id della richiesta della raccolta caricata (per «Salva» che aggiorna).
    pub source: Option<String>,
    pub timeout: String,
    pub req_tab: u8,
    pub resp_tab: u8,
    pub pretty: bool,
    pub show_secret: bool,
    pub body: text_editor::Content,
    pub pre: text_editor::Content,
    pub tests: text_editor::Content,
    pub view: text_editor::Content,
    pub response: Option<Response>,
    pub results: Vec<(String, bool)>,
    pub tests_error: String,
    pub last_body: String,
    pub status: String,
    pub error: String,
    pub running: Option<u64>,
    generation: u64,
    pub selected: Option<Sel>,
    pub folded: HashSet<String>,
    pub naming: Option<(Naming, String)>,
    pub dialog: Option<Dialog>,
}

impl Default for Rest {
    fn default() -> Self {
        Self {
            loaded: false,
            data: Data::default(),
            req: Request::default(),
            source: None,
            timeout: "30".into(),
            req_tab: 0,
            resp_tab: 0,
            pretty: true,
            show_secret: false,
            body: text_editor::Content::new(),
            pre: text_editor::Content::new(),
            tests: text_editor::Content::new(),
            view: text_editor::Content::new(),
            response: None,
            results: Vec::new(),
            tests_error: String::new(),
            last_body: String::new(),
            status: String::new(),
            error: String::new(),
            running: None,
            generation: 0,
            selected: None,
            folded: HashSet::new(),
            naming: None,
            dialog: None,
        }
    }
}

impl std::fmt::Debug for Rest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Rest")
            .field("req", &self.req.name)
            .field("running", &self.running)
            .finish_non_exhaustive()
    }
}

// ── Dati ─────────────────────────────────────────────────────────────────

fn ensure_loaded(state: &mut State) {
    if state.rest.loaded {
        return;
    }
    let rest = &mut state.rest;
    rest.loaded = true;
    let text = state.settings.get_string("rest/data");
    if let Ok(mut data) = serde_json::from_str::<Data>(&text) {
        let secrets: std::collections::BTreeMap<String, String> =
            serde_json::from_str(&state.settings.secret("rest/secrets")).unwrap_or_default();
        data.restore_secrets(&secrets);
        if data.envs.is_empty() {
            data.envs.push(Env::named("dev"));
        }
        rest.data = data;
    }
    if let Some(draft) = rest.data.draft.take() {
        load_request(rest, draft, None);
    } else {
        load_request(rest, Request::default(), None);
    }
    if rest.status.is_empty() {
        rest.status = "Pronto".into();
    }
}

/// Scrive i dati (senza segreti) e i segreti a parte.
fn save(state: &mut State) {
    collect(&mut state.rest);
    let mut data = state.rest.data.clone();
    data.draft = Some(state.rest.req.clone());
    let secrets = data.split_secrets();
    state.settings.set_string(
        "rest/data",
        &serde_json::to_string(&data).unwrap_or_else(|_| "{}".into()),
    );
    state.settings.set_secret(
        "rest/secrets",
        &serde_json::to_string(&secrets).unwrap_or_default(),
    );
}

/// Copia nel modello i testi degli editor.
fn collect(rest: &mut Rest) {
    rest.req.body = trimmed(&rest.body);
    rest.req.pre_script = trimmed(&rest.pre);
    rest.req.post_tests = trimmed(&rest.tests);
    if let Ok(timeout) = rest.timeout.trim().parse::<u32>() {
        rest.req.timeout = timeout.clamp(1, 300);
    }
}

fn trimmed(content: &text_editor::Content) -> String {
    let text = content.text();
    text.trim_end_matches('\n').to_string()
}

fn load_request(rest: &mut Rest, request: Request, source: Option<String>) {
    rest.body = text_editor::Content::with_text(&request.body);
    rest.pre = text_editor::Content::with_text(&request.pre_script);
    rest.tests = text_editor::Content::with_text(&request.post_tests);
    rest.timeout = request.timeout.to_string();
    rest.req = request;
    rest.source = source;
    rest.error.clear();
}

fn get(data: &Data, sel: Sel) -> Option<&Request> {
    match (sel, data.collection.get(sel_top(sel))?) {
        (Sel::Top(_), Entry::Request(r)) => Some(r),
        (Sel::In(_, j), Entry::Folder { requests, .. }) => requests.get(j),
        _ => None,
    }
}

fn sel_top(sel: Sel) -> usize {
    match sel {
        Sel::Top(i) | Sel::In(i, _) => i,
    }
}

fn find_source<'a>(data: &'a mut Data, id: &str) -> Option<&'a mut Request> {
    data.collection.iter_mut().find_map(|entry| match entry {
        Entry::Request(r) if r.id == id => Some(r),
        Entry::Folder { requests, .. } => requests.iter_mut().find(|r| r.id == id),
        _ => None,
    })
}

fn folders(data: &Data) -> Vec<(usize, String)> {
    data.collection
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match e {
            Entry::Folder { name, .. } => Some((i, name.clone())),
            Entry::Request(_) => None,
        })
        .collect()
}

/// Tutte le richieste della raccolta, nell'ordine dell'albero.
fn flat(data: &Data) -> Vec<&Request> {
    data.collection
        .iter()
        .flat_map(|entry| match entry {
            Entry::Request(r) => vec![r],
            Entry::Folder { requests, .. } => requests.iter().collect(),
        })
        .collect()
}

fn human_size(size: usize) -> String {
    if size < 1024 {
        format!("{size} B")
    } else if size < 1024 * 1024 {
        format!("{:.1} KB", size as f64 / 1024.0)
    } else {
        format!("{:.1} MB", size as f64 / 1024.0 / 1024.0)
    }
}

fn status_color(status: u16) -> Color {
    match status {
        200..=299 => GREEN,
        300..=399 => ACCENT,
        400..=499 => ORANGE,
        _ => RED,
    }
}

fn method_color(method: &str) -> Color {
    match method {
        "GET" => GREEN,
        "POST" => ORANGE,
        "PUT" | "PATCH" => ACCENT,
        "DELETE" => RED,
        _ => Color::from_rgb(0.6, 0.5, 0.8),
    }
}

/// Testo da mostrare nella vista della risposta (scheda Body o Raw).
fn shown_text(rest: &Rest) -> String {
    let Some(response) = &rest.response else {
        return String::new();
    };
    let mut text = if rest.resp_tab == 3 {
        response.raw()
    } else if rest.pretty && response.body.len() <= SHOW_LIMIT {
        response.pretty()
    } else {
        response.body.clone()
    };
    if text.len() > SHOW_LIMIT {
        let mut cut = SHOW_LIMIT;
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        text.truncate(cut);
        text.push_str("\n\n[… mostrati i primi 4 MB: usa «Salva» o «Apri in editor» per tutto]");
    }
    text
}

fn refresh_view(rest: &mut Rest) {
    rest.view = text_editor::Content::with_text(&shown_text(rest));
}

fn sync_params(rest: &mut Rest) {
    let disabled: Vec<Pair> = rest
        .req
        .params
        .iter()
        .filter(|p| !p.enabled)
        .cloned()
        .collect();
    rest.req.params = oxi_rest::params_of(&rest.req.url);
    rest.req.params.extend(disabled);
}

fn list_mut(rest: &mut Rest, list: List) -> Option<&mut Vec<Pair>> {
    match list {
        List::Params => Some(&mut rest.req.params),
        List::Headers => Some(&mut rest.req.headers),
        List::Files => Some(&mut rest.req.files),
        List::EnvVars => match &mut rest.dialog {
            Some(Dialog::Envs { envs, selected, .. }) => {
                envs.get_mut(*selected).map(|env| &mut env.variables)
            }
            _ => None,
        },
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

async fn open_dialog() -> Option<PathBuf> {
    #[cfg(test)]
    return menu_audit::dialog_open().into_iter().next();
    #[cfg(not(test))]
    rfd::AsyncFileDialog::new()
        .add_filter("HTTP", &["http", "rest"])
        .add_filter("Tutti i file", &["*"])
        .pick_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

// ── Apertura ─────────────────────────────────────────────────────────────

/// Plugin › REST Client: apre (o chiude) la scheda nel pannello in basso.
pub fn toggle(state: &mut State) -> Task<Msg> {
    if state.panels.panel_open(PANEL) {
        state.panels.set_panel(PANEL, false);
        if !state.panels.has_dock_layout() && state.panels.bottom_tab == TAB {
            state.panels.bottom_open = false;
        }
        state.set_editor_keyboard(true);
        return Task::none();
    }
    open(state)
}

/// Un clic dentro la scheda REST le dà la tastiera (i campi di testo
/// catturano il clic, quindi lo si riconosce dalla posizione); un clic
/// nell'editor la restituisce all'editor.
pub fn pointer_release(state: &mut State) {
    if !state.panels.bottom_open || state.panels.bottom_tab != TAB || state.dialog_open() {
        return;
    }
    // Barra di stato (~26 px) sotto al pannello.
    let bottom = state.window_size.1 - 26.0;
    let top = bottom - f32::from(state.panels.bottom_height.max(120));
    let y = state.pointer_pos.1;
    if y > top && y < bottom && state.editor_keyboard {
        state.set_editor_keyboard(false);
    }
}

fn open(state: &mut State) -> Task<Msg> {
    ensure_loaded(state);
    state.set_editor_keyboard(false);
    ensure_dock_layout(state);
    state.panels.activate_panel(PANEL);
    state.panels.bottom_height = state.panels.bottom_height.max(MIN_HEIGHT);
    state.terminal_focused = false;
    operation::focus(URL_ID)
}

// ── Invio ────────────────────────────────────────────────────────────────

fn send(state: &mut State) -> Task<Msg> {
    collect(&mut state.rest);
    let rest = &mut state.rest;
    if rest.running.is_some() {
        return Task::none();
    }
    if rest.req.url.trim().is_empty() {
        rest.error = "Inserisci un URL prima di inviare.".into();
        return Task::none();
    }
    let mut env = rest.data.env(&rest.data.current_env);
    match oxi_rest::pre_request_variables(&rest.req.pre_script, &rest.last_body) {
        Ok(vars) => {
            for (name, value) in vars {
                env.set(&name, &value);
            }
        }
        Err(e) => {
            rest.error = format!("Dichiarazione pre-request non valida: {e}");
            rest.req_tab = 4;
            return Task::none();
        }
    }
    rest.error.clear();
    rest.generation += 1;
    let generation = rest.generation;
    rest.running = Some(generation);
    rest.status = "⏳ In attesa...".into();
    // Cronologia: in testa, senza doppioni identici.
    let mut entry = rest.req.clone();
    entry.id = oxi_rest::new_id();
    rest.data.history.retain(|h| {
        (h.method.as_str(), h.url.as_str(), h.body.as_str())
            != (
                entry.method.as_str(),
                entry.url.as_str(),
                entry.body.as_str(),
            )
    });
    rest.data.history.insert(0, entry);
    rest.data.history.truncate(oxi_rest::HISTORY_MAX);
    let request = rest.req.clone();
    save(state);
    let (sender, receiver) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = sender.send(oxi_rest::send(&request, &env));
    });
    Task::perform(receiver, move |result| {
        Msg::Rest(Edit::Done(
            generation,
            Box::new(result.unwrap_or_else(|_| Err("richiesta interrotta".into()))),
        ))
    })
}

fn received(state: &mut State, generation: u64, result: Result<Response, String>) {
    let rest = &mut state.rest;
    if rest.running != Some(generation) {
        return;
    }
    rest.running = None;
    match result {
        Ok(response) => {
            rest.status = format!(
                "{} {} · {} ms · {}{}",
                response.status,
                response.status_text,
                response.elapsed.as_millis(),
                human_size(response.bytes),
                if response.truncated {
                    " (troncata a 50 MB)"
                } else {
                    ""
                }
            );
            rest.last_body = response.body.clone();
            match oxi_rest::run_tests(&rest.req.post_tests, &response) {
                Ok(results) => {
                    rest.tests_error.clear();
                    if !results.is_empty() {
                        let ok = results.iter().filter(|(_, ok)| *ok).count();
                        rest.status
                            .push_str(&format!(" · test {ok}/{} superati", results.len()));
                    }
                    rest.results = results;
                }
                Err(e) => {
                    rest.results.clear();
                    rest.tests_error = e;
                }
            }
            rest.response = Some(response);
            if rest.resp_tab != 3 {
                rest.resp_tab = 0;
            }
            refresh_view(rest);
        }
        Err(error) => {
            rest.status = "✗ Errore".into();
            rest.error = error;
        }
    }
}

// ── Runner ───────────────────────────────────────────────────────────────

fn run_collection(state: &mut State) -> Task<Msg> {
    collect(&mut state.rest);
    let rest = &mut state.rest;
    let Some(Dialog::Runner(ui)) = &mut rest.dialog else {
        return Task::none();
    };
    if ui.running.is_some() {
        return Task::none();
    }
    let requests: Vec<Request> = flat(&rest.data)
        .into_iter()
        .zip(&ui.checked)
        .filter(|(_, on)| **on)
        .map(|(r, _)| r.clone())
        .collect();
    if requests.is_empty() {
        ui.lines = vec![("Nessuna richiesta selezionata.".into(), None)];
        return Task::none();
    }
    let env = rest.data.env(&ui.env);
    let delay = ui.delay.trim().parse::<u64>().unwrap_or(0).min(60_000);
    let stop = Arc::new(AtomicBool::new(false));
    ui.running = Some(stop.clone());
    ui.lines.clear();
    let (sender, receiver) = futures::channel::mpsc::unbounded();
    std::thread::spawn(move || {
        let mut env = env;
        let mut last = String::new();
        let (mut passed, mut failed) = (0, 0);
        for (i, request) in requests.iter().enumerate() {
            if stop.load(Ordering::Relaxed) {
                let _ = sender.unbounded_send(RunEvent::Line("■ Interrotto.".into(), None));
                break;
            }
            if i > 0 && delay > 0 {
                std::thread::sleep(std::time::Duration::from_millis(delay));
            }
            match oxi_rest::pre_request_variables(&request.pre_script, &last) {
                Ok(vars) => {
                    for (name, value) in vars {
                        env.set(&name, &value);
                    }
                }
                Err(e) => {
                    failed += 1;
                    let _ = sender.unbounded_send(RunEvent::Line(
                        format!("✗ {} — pre-request: {e}", request.name),
                        Some(false),
                    ));
                    continue;
                }
            }
            let line = match oxi_rest::send(request, &env) {
                Ok(response) => {
                    last = response.body.clone();
                    let tests = oxi_rest::run_tests(&request.post_tests, &response);
                    let (ok, note) = match &tests {
                        Ok(results) if results.is_empty() => (response.status < 400, String::new()),
                        Ok(results) => {
                            let good = results.iter().filter(|(_, ok)| *ok).count();
                            (
                                good == results.len(),
                                format!(" · test {good}/{}", results.len()),
                            )
                        }
                        Err(e) => (false, format!(" · test: {e}")),
                    };
                    if ok {
                        passed += 1;
                    } else {
                        failed += 1;
                    }
                    (
                        format!(
                            "{} {} {} {} — {} ms{note}",
                            if ok { "✓" } else { "✗" },
                            response.status,
                            request.method,
                            request.name,
                            response.elapsed.as_millis()
                        ),
                        Some(ok),
                    )
                }
                Err(e) => {
                    failed += 1;
                    (
                        format!("✗ {} {} — {e}", request.method, request.name),
                        Some(false),
                    )
                }
            };
            let _ = sender.unbounded_send(RunEvent::Line(line.0, line.1));
        }
        let _ = sender.unbounded_send(RunEvent::Line(
            format!("Completato: {passed} riuscite, {failed} fallite."),
            None,
        ));
        let _ = sender.unbounded_send(RunEvent::End);
    });
    Task::run(receiver, |event| Msg::Rest(Edit::RunnerEvent(event)))
}

// ── Aggiornamento ────────────────────────────────────────────────────────

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    ensure_loaded(state);
    let rest = &mut state.rest;
    match edit {
        Edit::Open => return open(state),
        Edit::Name(v) => rest.req.name = v,
        Edit::Method(v) => rest.req.method = v,
        Edit::Url(v) => {
            rest.req.url = v;
            sync_params(rest);
        }
        Edit::Timeout(v) => {
            rest.timeout = v.chars().filter(char::is_ascii_digit).take(3).collect();
        }
        Edit::Ssl(on) => rest.req.verify_ssl = on,
        Edit::Redirect(on) => rest.req.allow_redirects = on,
        Edit::Send => return send(state),
        Edit::Stop => {
            if rest.running.take().is_some() {
                rest.status = "⚠ Richiesta annullata".into();
            }
        }
        Edit::Done(generation, result) => received(state, generation, *result),
        Edit::ReqTab(i) => rest.req_tab = i.min(4),
        Edit::RespTab(i) => {
            let before = rest.resp_tab;
            rest.resp_tab = i.min(4);
            if (before == 3) != (rest.resp_tab == 3) && matches!(rest.resp_tab, 0 | 3) {
                refresh_view(rest);
            }
        }
        Edit::Pretty(on) => {
            rest.pretty = on;
            refresh_view(rest);
        }
        Edit::ShowSecret(on) => rest.show_secret = on,
        Edit::Pair(list, index, field) => {
            let Some(items) = list_mut(rest, list) else {
                return Task::none();
            };
            if let Some(pair) = items.get_mut(index) {
                match field {
                    PairField::Key(v) => pair.key = v,
                    PairField::Value(v) => pair.value = v,
                    PairField::Enabled(on) => pair.enabled = on,
                    PairField::Remove => {
                        items.remove(index);
                    }
                }
            }
            if list == List::Params {
                rest.req.url = oxi_rest::with_params(&rest.req.url, &rest.req.params);
            }
        }
        Edit::PairAdd(list) => {
            if let Some(items) = list_mut(rest, list) {
                items.push(Pair::default());
            }
        }
        Edit::Auth(v) => rest.req.auth = v,
        Edit::AuthValue(v) => rest.req.auth_value = v,
        Edit::AuthHeader(v) => rest.req.auth_header = v,
        Edit::OAuth(field, v) => match field {
            0 => rest.req.oauth2_token_url = v,
            1 => rest.req.oauth2_client_id = v,
            2 => rest.req.oauth2_client_secret = v,
            _ => rest.req.oauth2_scope = v,
        },
        Edit::BodyType(v) => rest.req.body_type = v,
        Edit::BodyAction(action) => rest.body.perform(action),
        Edit::FormatBody => {
            let text = rest.body.text();
            let pretty = oxi_rest::pretty(text.trim(), "");
            if pretty == text.trim() && !text.trim().is_empty() {
                let valid = serde_json::from_str::<serde_json::Value>(text.trim()).is_ok();
                if !valid {
                    rest.error =
                        "Non è possibile formattare il testo (non è JSON/XML valido).".into();
                }
            } else {
                rest.body = text_editor::Content::with_text(&pretty);
                rest.error.clear();
            }
        }
        Edit::PreAction(action) => rest.pre.perform(action),
        Edit::TestsAction(action) => rest.tests.perform(action),
        Edit::RespAction(action) => {
            // Sola lettura: selezione e movimento sì, modifiche no.
            if !action.is_edit() {
                rest.view.perform(action);
            }
        }
        Edit::Env(name) => {
            rest.data.current_env = name;
            save(state);
        }
        Edit::New => {
            collect(rest);
            load_request(rest, Request::default(), None);
            rest.selected = None;
            save(state);
            return operation::focus(URL_ID);
        }
        Edit::Wizard => {
            collect(rest);
            let before = Box::new(rest.req.clone());
            load_request(rest, Request::default(), None);
            rest.dialog = Some(Dialog::Wizard { step: 0, before });
        }
        Edit::ImportCurl => {
            rest.dialog = Some(Dialog::Curl {
                editor: text_editor::Content::new(),
                error: String::new(),
            });
        }
        Edit::SaveHttp => {
            let requests: Vec<Request> = flat(&rest.data).into_iter().cloned().collect();
            if requests.is_empty() {
                rest.status = "La raccolta è vuota.".into();
                return Task::none();
            }
            let text = oxi_rest::to_http_file(&requests);
            return Task::perform(
                async move {
                    let path = save_dialog("HTTP", "http", "collection.http".into()).await?;
                    let result = std::fs::write(&path, text).map_err(|e| e.to_string());
                    Some((path, result))
                },
                |result| Msg::Rest(Edit::HttpSaved(result)),
            );
        }
        Edit::HttpSaved(result) => match result {
            Some((path, Ok(()))) => rest.status = format!("Salvato: {}", path.display()),
            Some((_, Err(e))) => rest.error = e,
            None => {}
        },
        Edit::LoadHttp => {
            return Task::perform(
                async move {
                    let path = open_dialog().await?;
                    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string());
                    Some((path, text))
                },
                |result| Msg::Rest(Edit::HttpLoaded(result)),
            );
        }
        Edit::HttpLoaded(result) => match result {
            Some((path, Ok(text))) => {
                let requests = oxi_rest::parse_http(&text);
                if requests.is_empty() {
                    rest.error = format!("Nessuna richiesta in {}", path.display());
                } else {
                    let name = path
                        .file_stem()
                        .map_or_else(|| "Importate".into(), |s| s.to_string_lossy().into_owned());
                    let count = requests.len();
                    rest.data.collection.push(Entry::Folder { name, requests });
                    rest.status = format!("Caricato: {count} richieste da {}", path.display());
                    save(state);
                }
            }
            Some((_, Err(e))) => rest.error = e,
            None => {}
        },
        Edit::Envs => {
            let selected = rest
                .data
                .envs
                .iter()
                .position(|e| e.name == rest.data.current_env)
                .unwrap_or(0);
            rest.dialog = Some(Dialog::Envs {
                envs: rest.data.envs.clone(),
                selected,
                error: String::new(),
            });
        }
        Edit::Runner => {
            let count = flat(&rest.data).len();
            rest.dialog = Some(Dialog::Runner(RunnerUi {
                checked: vec![true; count],
                env: rest.data.current_env.clone(),
                delay: "0".into(),
                lines: Vec::new(),
                running: None,
            }));
        }
        Edit::Snippets => {
            collect(rest);
            let env = rest.data.env(&rest.data.current_env);
            let all = oxi_rest::snippets(&rest.req, &env);
            let editor = text_editor::Content::with_text(&all[0].1);
            rest.dialog = Some(Dialog::Snippets {
                lang: 0,
                all,
                editor,
            });
        }
        Edit::SaveToCollection => {
            collect(rest);
            if rest.req.name.trim().is_empty() {
                rest.req.name = format!(
                    "{} {}",
                    rest.req.method,
                    rest.req.url.split('?').next().unwrap_or("")
                );
            }
            let request = rest.req.clone();
            let updated = rest
                .source
                .clone()
                .and_then(|id| find_source(&mut rest.data, &id))
                .map(|slot| *slot = request.clone())
                .is_some();
            if updated {
                rest.status = format!("Aggiornata «{}» nella raccolta", request.name);
            } else {
                let mut request = request;
                request.id = oxi_rest::new_id();
                rest.source = Some(request.id.clone());
                rest.req.id = request.id.clone();
                let name = request.name.clone();
                // Nella cartella selezionata, se c'è.
                let folder = rest
                    .selected
                    .map(sel_top)
                    .filter(|&i| matches!(rest.data.collection.get(i), Some(Entry::Folder { .. })));
                match folder.and_then(|i| rest.data.collection.get_mut(i)) {
                    Some(Entry::Folder { requests, .. }) => requests.push(request),
                    _ => rest.data.collection.push(Entry::Request(request)),
                }
                rest.status = format!("«{name}» aggiunta alla raccolta");
            }
            save(state);
        }
        Edit::NewFolder => {
            rest.naming = Some((Naming::NewFolder, String::new()));
            return operation::focus(NAMING_ID);
        }
        Edit::Select(sel) => {
            rest.selected = Some(sel);
            match (sel, rest.data.collection.get(sel_top(sel))) {
                (Sel::Top(_), Some(Entry::Folder { name, .. })) => {
                    let name = name.clone();
                    if !rest.folded.remove(&name) {
                        rest.folded.insert(name);
                    }
                }
                _ => {
                    if let Some(request) = get(&rest.data, sel).cloned() {
                        collect(rest);
                        let id = request.id.clone();
                        load_request(rest, request, Some(id));
                        save(state);
                    }
                }
            }
        }
        Edit::TreeMenu(sel) => {
            rest.selected = Some(sel);
            let msg = |edit: Edit| Msg::Rest(edit);
            let mut items = vec![PopupItem::Item("Rinomina".into(), msg(Edit::Rename(sel)))];
            if get(&rest.data, sel).is_some() {
                let targets = folders(&rest.data);
                if matches!(sel, Sel::In(..)) {
                    items.push(PopupItem::Item(
                        "Sposta al primo livello".into(),
                        msg(Edit::MoveTo(sel, None)),
                    ));
                }
                for (i, name) in targets {
                    if !matches!(sel, Sel::In(f, _) if f == i) {
                        items.push(PopupItem::Item(
                            format!("Sposta in «{name}»"),
                            msg(Edit::MoveTo(sel, Some(i))),
                        ));
                    }
                }
            }
            items.push(PopupItem::Sep);
            items.push(PopupItem::Item("Elimina".into(), msg(Edit::Delete(sel))));
            return crate::update(state, Msg::PopupOpen(items));
        }
        Edit::Rename(sel) => {
            let current = match (sel, rest.data.collection.get(sel_top(sel))) {
                (Sel::Top(_), Some(Entry::Folder { name, .. })) => name.clone(),
                _ => get(&rest.data, sel)
                    .map(|r| r.name.clone())
                    .unwrap_or_default(),
            };
            rest.naming = Some((Naming::Rename(sel), current));
            return operation::focus(NAMING_ID);
        }
        Edit::MoveTo(sel, target) => {
            let request = match sel {
                Sel::Top(i) => match rest.data.collection.get(i) {
                    Some(Entry::Request(_)) => match rest.data.collection.remove(i) {
                        Entry::Request(r) => Some((r, i)),
                        Entry::Folder { .. } => None,
                    },
                    _ => None,
                },
                Sel::In(i, j) => match rest.data.collection.get_mut(i) {
                    Some(Entry::Folder { requests, .. }) if j < requests.len() => {
                        Some((requests.remove(j), usize::MAX))
                    }
                    _ => None,
                },
            };
            if let Some((request, removed_at)) = request {
                let target = target.map(|t| if t > removed_at { t - 1 } else { t });
                match target.and_then(|t| rest.data.collection.get_mut(t)) {
                    Some(Entry::Folder { requests, .. }) => requests.push(request),
                    _ => rest.data.collection.push(Entry::Request(request)),
                }
                rest.selected = None;
                save(state);
            }
        }
        Edit::Delete(sel) => {
            match sel {
                Sel::Top(i) if i < rest.data.collection.len() => {
                    rest.data.collection.remove(i);
                }
                Sel::In(i, j) => {
                    if let Some(Entry::Folder { requests, .. }) = rest.data.collection.get_mut(i)
                        && j < requests.len()
                    {
                        requests.remove(j);
                    }
                }
                _ => {}
            }
            rest.selected = None;
            save(state);
        }
        Edit::NamingInput(v) => {
            if let Some((_, value)) = &mut rest.naming {
                *value = v;
            }
        }
        Edit::NamingOk => {
            let Some((naming, value)) = rest.naming.take() else {
                return Task::none();
            };
            let value = value.trim().to_string();
            if value.is_empty() {
                return Task::none();
            }
            match naming {
                Naming::NewFolder => rest.data.collection.push(Entry::Folder {
                    name: value,
                    requests: Vec::new(),
                }),
                Naming::Rename(sel) => match (sel, rest.data.collection.get_mut(sel_top(sel))) {
                    (Sel::Top(_), Some(Entry::Folder { name, .. })) => *name = value,
                    (Sel::Top(_), Some(Entry::Request(r))) => {
                        if rest.source.as_deref() == Some(r.id.as_str()) {
                            rest.req.name.clone_from(&value);
                        }
                        r.name = value;
                    }
                    (Sel::In(_, j), Some(Entry::Folder { requests, .. })) => {
                        if let Some(r) = requests.get_mut(j) {
                            if rest.source.as_deref() == Some(r.id.as_str()) {
                                rest.req.name.clone_from(&value);
                            }
                            r.name = value;
                        }
                    }
                    _ => {}
                },
            }
            save(state);
        }
        Edit::NamingCancel => rest.naming = None,
        Edit::HistoryLoad(i) => {
            if let Some(request) = rest.data.history.get(i).cloned() {
                collect(rest);
                load_request(rest, request, None);
                rest.selected = None;
                save(state);
            }
        }
        Edit::HistoryMenu(i) => {
            let items = vec![
                PopupItem::Item("Carica".into(), Msg::Rest(Edit::HistoryLoad(i))),
                PopupItem::Item("Rimuovi".into(), Msg::Rest(Edit::HistoryRemove(i))),
                PopupItem::Sep,
                PopupItem::Item("Svuota cronologia".into(), Msg::Rest(Edit::HistoryClear)),
            ];
            return crate::update(state, Msg::PopupOpen(items));
        }
        Edit::HistoryRemove(i) => {
            if i < rest.data.history.len() {
                rest.data.history.remove(i);
                save(state);
            }
        }
        Edit::HistoryClear => {
            rest.data.history.clear();
            save(state);
        }
        Edit::Copy => {
            if let Some(response) = &rest.response {
                rest.status = "✓ Risposta copiata negli appunti".into();
                return iced::clipboard::write(if rest.pretty {
                    response.pretty()
                } else {
                    response.body.clone()
                });
            }
        }
        Edit::OpenInEditor => {
            let Some(response) = &rest.response else {
                rest.error = "Nessuna risposta da aprire.".into();
                return Task::none();
            };
            let body = response.pretty();
            let kind = if response.content_type.contains("json")
                || serde_json::from_str::<serde_json::Value>(&response.body).is_ok()
            {
                "risposta.json"
            } else if response.content_type.contains("html") {
                "risposta.html"
            } else if response.content_type.contains("xml") {
                "risposta.xml"
            } else {
                "risposta.txt"
            };
            state.model.apply(Command::NewUntitled);
            state.insert_empty_tab();
            if let Some(editor) = state.active_editor_mut() {
                editor.insert(&body);
                editor.set_highlight_mode(HighlightMode::for_path(kind));
            }
        }
        Edit::InsertAtCursor => {
            let Some(body) = rest.response.as_ref().map(|r| r.body.clone()) else {
                rest.error = "Nessuna risposta da inserire.".into();
                return Task::none();
            };
            match state.active_editor_mut() {
                Some(editor) => {
                    editor.insert(&body);
                    state.status = "Risposta inserita nel documento".into();
                }
                None => state.rest.error = "Nessun documento aperto.".into(),
            }
        }
        Edit::SaveResponse => {
            let Some(response) = &rest.response else {
                rest.error = "Nessuna risposta da salvare.".into();
                return Task::none();
            };
            let (name, ext) = if response.content_type.contains("json") {
                ("risposta.json", "json")
            } else if response.content_type.contains("xml") {
                ("risposta.xml", "xml")
            } else if response.content_type.contains("html") {
                ("risposta.html", "html")
            } else {
                ("risposta.txt", "txt")
            };
            let body = response.body.clone();
            return Task::perform(
                async move {
                    let path = save_dialog("Risposta", ext, name.into()).await?;
                    let result = std::fs::write(&path, body).map_err(|e| e.to_string());
                    Some((path, result))
                },
                |result| Msg::Rest(Edit::ResponseSaved(result)),
            );
        }
        Edit::ResponseSaved(result) => match result {
            Some((path, Ok(()))) => rest.status = format!("Risposta salvata: {}", path.display()),
            Some((_, Err(e))) => rest.error = e,
            None => {}
        },
        // ── Dialoghi ──
        Edit::Close => match rest.dialog.take() {
            Some(Dialog::Wizard { before, .. }) => {
                let id = rest.source.clone();
                load_request(rest, *before, id);
            }
            Some(Dialog::Runner(ui)) => {
                if let Some(stop) = ui.running {
                    stop.store(true, Ordering::Relaxed);
                }
            }
            _ => {}
        },
        Edit::CurlAction(action) => {
            if let Some(Dialog::Curl { editor, .. }) = &mut rest.dialog {
                editor.perform(action);
            }
        }
        Edit::CurlOk => {
            if let Some(Dialog::Curl { editor, error }) = &mut rest.dialog {
                match oxi_rest::from_curl(&editor.text()) {
                    Ok(request) => {
                        rest.dialog = None;
                        load_request(rest, request, None);
                        rest.status = "cURL importato".into();
                        save(state);
                    }
                    Err(e) => *error = e,
                }
            }
        }
        Edit::EnvPick(i) => {
            if let Some(Dialog::Envs { selected, .. }) = &mut rest.dialog {
                *selected = i;
            }
        }
        Edit::EnvAdd => {
            if let Some(Dialog::Envs { envs, selected, .. }) = &mut rest.dialog {
                let mut n = envs.len() + 1;
                while envs.iter().any(|e| e.name == format!("env{n}")) {
                    n += 1;
                }
                envs.push(Env::named(&format!("env{n}")));
                *selected = envs.len() - 1;
            }
        }
        Edit::EnvRemove => {
            if let Some(Dialog::Envs {
                envs,
                selected,
                error,
            }) = &mut rest.dialog
            {
                if envs.len() <= 1 {
                    *error = "Deve esistere almeno un ambiente.".into();
                } else {
                    envs.remove(*selected);
                    *selected = (*selected).min(envs.len() - 1);
                }
            }
        }
        Edit::EnvName(v) => {
            if let Some(Dialog::Envs { envs, selected, .. }) = &mut rest.dialog
                && let Some(env) = envs.get_mut(*selected)
            {
                env.name = v;
            }
        }
        Edit::EnvOk => {
            if let Some(Dialog::Envs { envs, error, .. }) = &mut rest.dialog {
                let mut names = HashSet::new();
                if envs
                    .iter()
                    .any(|e| e.name.trim().is_empty() || !names.insert(e.name.trim().to_string()))
                {
                    *error = "Ogni ambiente deve avere un nome diverso.".into();
                    return Task::none();
                }
                let mut envs = std::mem::take(envs);
                for env in &mut envs {
                    env.name = env.name.trim().to_string();
                    env.variables.retain(|v| !v.key.trim().is_empty());
                }
                if !envs.iter().any(|e| e.name == rest.data.current_env) {
                    rest.data.current_env = envs[0].name.clone();
                }
                rest.data.envs = envs;
                rest.dialog = None;
                save(state);
            }
        }
        Edit::SnippetLang(i) => {
            if let Some(Dialog::Snippets { lang, all, editor }) = &mut rest.dialog {
                *lang = i.min(2);
                *editor = text_editor::Content::with_text(&all[*lang].1);
            }
        }
        Edit::SnippetAction(action) => {
            if let Some(Dialog::Snippets { editor, .. }) = &mut rest.dialog
                && !action.is_edit()
            {
                editor.perform(action);
            }
        }
        Edit::SnippetCopy => {
            if let Some(Dialog::Snippets { lang, all, .. }) = &rest.dialog {
                let text = all[*lang].1.clone();
                rest.status = format!("Snippet {} copiato", all[*lang].0);
                return iced::clipboard::write(text);
            }
        }
        Edit::SnippetInsert => {
            if let Some(Dialog::Snippets { lang, all, .. }) = &rest.dialog {
                let text = all[*lang].1.clone();
                rest.dialog = None;
                if let Some(editor) = state.active_editor_mut() {
                    editor.insert(&text);
                }
            }
        }
        Edit::WizardStep(step) => {
            if let Some(Dialog::Wizard { step: current, .. }) = &mut rest.dialog {
                *current = step.min(3);
            }
        }
        Edit::WizardTemplate => {
            rest.req.body_type = Body::Json;
            rest.body = text_editor::Content::with_text("{\n  \"chiave\": \"valore\"\n}");
        }
        Edit::WizardOk => {
            rest.dialog = None;
            if rest.req.name.trim().is_empty() || rest.req.name == "Nuova richiesta" {
                rest.req.name = format!(
                    "{} {}",
                    rest.req.method,
                    rest.req.url.split('?').next().unwrap_or("")
                );
            }
            save(state);
        }
        Edit::RunnerCheck(i, on) => {
            if let Some(Dialog::Runner(ui)) = &mut rest.dialog
                && let Some(slot) = ui.checked.get_mut(i)
            {
                *slot = on;
            }
        }
        Edit::RunnerEnv(v) => {
            if let Some(Dialog::Runner(ui)) = &mut rest.dialog {
                ui.env = v;
            }
        }
        Edit::RunnerDelay(v) => {
            if let Some(Dialog::Runner(ui)) = &mut rest.dialog {
                ui.delay = v.chars().filter(char::is_ascii_digit).take(5).collect();
            }
        }
        Edit::RunnerRun => return run_collection(state),
        Edit::RunnerStop => {
            if let Some(Dialog::Runner(ui)) = &mut rest.dialog
                && let Some(stop) = &ui.running
            {
                stop.store(true, Ordering::Relaxed);
            }
        }
        Edit::RunnerEvent(event) => {
            if let Some(Dialog::Runner(ui)) = &mut rest.dialog {
                match event {
                    RunEvent::Line(line, ok) => ui.lines.push((line, ok)),
                    RunEvent::End => ui.running = None,
                }
            }
        }
    }
    Task::none()
}

// ── Colori JSON ──────────────────────────────────────────────────────────

pub struct JsonHighlighter {
    line: usize,
}

impl iced::advanced::text::Highlighter for JsonHighlighter {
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
        json_spans(line).into_iter()
    }

    fn current_line(&self) -> usize {
        self.line
    }
}

/// Intervalli colorati di una riga JSON: 0 chiave, 1 stringa, 2 numero,
/// 3 true/false/null, 4 variabile `{{VAR}}`.
pub fn json_spans(line: &str) -> Vec<(std::ops::Range<usize>, u8)> {
    let bytes = line.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'{'
            && bytes.get(i + 1) == Some(&b'{')
            && let Some(end) = line[i + 2..].find("}}")
        {
            spans.push((i..i + 2 + end + 2, 4));
            i += end + 4;
            continue;
        }
        if b == b'"' {
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i] != b'"' {
                if bytes[i] == b'\\' {
                    i += 1;
                }
                i += 1;
            }
            i = (i + 1).min(bytes.len());
            let rest = line[i..].trim_start();
            spans.push((start..i, if rest.starts_with(':') { 0 } else { 1 }));
            continue;
        }
        if (b.is_ascii_digit() || b == b'-') && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) {
            let start = i;
            i += 1;
            while i < bytes.len()
                && (bytes[i].is_ascii_digit()
                    || matches!(bytes[i], b'.' | b'e' | b'E' | b'+' | b'-'))
            {
                i += 1;
            }
            spans.push((start..i, 2));
            continue;
        }
        if b.is_ascii_alphabetic() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                i += 1;
            }
            if matches!(&line[start..i], "true" | "false" | "null") {
                spans.push((start..i, 3));
            }
            continue;
        }
        i += 1;
    }
    spans
}

fn json_format(kind: &u8, theme: &Theme) -> iced::advanced::text::highlighter::Format<iced::Font> {
    let dark = theme.extended_palette().is_dark;
    let color = match (kind, dark) {
        (0, true) => Color::from_rgb8(0x9c, 0xdc, 0xfe),
        (0, false) => Color::from_rgb8(0x00, 0x45, 0x9a),
        (1, true) => Color::from_rgb8(0xce, 0x91, 0x78),
        (1, false) => Color::from_rgb8(0xa3, 0x15, 0x15),
        (2, true) => Color::from_rgb8(0xb5, 0xce, 0xa8),
        (2, false) => Color::from_rgb8(0x09, 0x86, 0x58),
        (3, true) => Color::from_rgb8(0x56, 0x9c, 0xd6),
        (3, false) => Color::from_rgb8(0x00, 0x00, 0xff),
        (_, true) => Color::from_rgb8(0xe5, 0xc0, 0x7b),
        (_, false) => Color::from_rgb8(0x9a, 0x60, 0x00),
    };
    iced::advanced::text::highlighter::Format {
        color: Some(color),
        font: None,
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

fn tab_button<'a>(c: Chrome, label: impl Into<String>, active: bool, msg: Msg) -> Element<'a, Msg> {
    iced::widget::button(text(label.into()).size(12).color(if active {
        c.text
    } else {
        c.text_dim
    }))
    .padding(Padding::from([4.0, 10.0]))
    .on_press(msg)
    .style(move |_, status| iced::widget::button::Style {
        background: Some(Background::Color(if active {
            c.tab_active
        } else if matches!(status, iced::widget::button::Status::Hovered) {
            c.panel_alt
        } else {
            Color::TRANSPARENT
        })),
        text_color: c.text,
        border: Border {
            color: if active { ACCENT } else { Color::TRANSPARENT },
            width: if active { 1.0 } else { 0.0 },
            radius: 3.0.into(),
        },
        ..Default::default()
    })
    .into()
}

fn input<'a>(
    c: Chrome,
    placeholder: &str,
    value: &str,
    on: impl Fn(String) -> Edit + 'a,
) -> iced::widget::TextInput<'a, Msg> {
    text_input(placeholder, value)
        .on_input(move |v| Msg::Rest(on(v)))
        .size(12)
        .style(qt_line_edit_style(c))
}

fn label<'a>(c: Chrome, value: impl Into<String>) -> Element<'a, Msg> {
    text(value.into()).size(12).color(c.text_dim).into()
}

fn pairs<'a>(
    c: Chrome,
    list: List,
    items: &'a [Pair],
    key_hint: &'static str,
    value_hint: &'static str,
    show_secret: bool,
    add: &'static str,
) -> Element<'a, Msg> {
    let mut col = column![].spacing(3);
    for (i, pair) in items.iter().enumerate() {
        col = col.push(
            row![
                iced::widget::checkbox(pair.enabled)
                    .on_toggle(move |on| Msg::Rest(Edit::Pair(list, i, PairField::Enabled(on))))
                    .size(14),
                input(c, key_hint, &pair.key, move |v| Edit::Pair(
                    list,
                    i,
                    PairField::Key(v)
                ))
                .width(Length::FillPortion(2)),
                input(c, value_hint, &pair.value, move |v| Edit::Pair(
                    list,
                    i,
                    PairField::Value(v)
                ))
                .secure(oxi_rest::is_sensitive(&pair.key) && !show_secret)
                .width(Length::FillPortion(3)),
                small(
                    c,
                    "✕",
                    Some(Msg::Rest(Edit::Pair(list, i, PairField::Remove)))
                ),
            ]
            .spacing(4)
            .align_y(iced::Alignment::Center),
        );
    }
    col = col.push(row![small(c, add, Some(Msg::Rest(Edit::PairAdd(list))))]);
    scrollable(col.padding(Padding::ZERO.right(10.0)))
        .height(Length::Fill)
        .into()
}

fn editor<'a>(
    content: &'a text_editor::Content,
    placeholder: &'static str,
    on: fn(text_editor::Action) -> Edit,
    json: bool,
) -> Element<'a, Msg> {
    let e = text_editor(content)
        .placeholder(placeholder)
        .on_action(move |a| Msg::Rest(on(a)))
        .key_binding(|press| match press.key.as_ref() {
            keyboard::Key::Named(Named::Tab) => Some(text_editor::Binding::Insert('\t')),
            keyboard::Key::Named(Named::Enter) if press.modifiers.command() => {
                Some(text_editor::Binding::Custom(Msg::Rest(Edit::Send)))
            }
            _ => text_editor::Binding::from_key_press(press),
        })
        .font(iced::Font::MONOSPACE)
        .size(12)
        .height(Length::Fill);
    if json {
        e.highlight_with::<JsonHighlighter>((), json_format).into()
    } else {
        e.into()
    }
}

fn sidebar(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let rest = &state.rest;
    let item = |label: Element<'static, Msg>, selected: bool, indent: f32, sel: Msg, menu: Msg| {
        mouse_area(
            container(label)
                .padding(Padding::from([2.0, 4.0]).left(4.0 + indent))
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: selected.then_some(Background::Color(Color { a: 0.3, ..ACCENT })),
                    border: Border {
                        radius: 3.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
        )
        .on_press(sel)
        .on_right_press(menu)
    };
    let request_label = |r: &Request| -> Element<'static, Msg> {
        row![
            text(r.method.clone())
                .size(10)
                .color(method_color(&r.method))
                .width(Length::Fixed(44.0))
                .font(iced::Font::MONOSPACE),
            text(r.name.clone()).size(12).color(c.text),
        ]
        .spacing(4)
        .align_y(iced::Alignment::Center)
        .into()
    };
    let mut tree = column![].spacing(1);
    for (i, entry) in rest.data.collection.iter().enumerate() {
        match entry {
            Entry::Request(r) => {
                let sel = Sel::Top(i);
                tree = tree.push(item(
                    request_label(r),
                    rest.selected == Some(sel),
                    0.0,
                    Msg::Rest(Edit::Select(sel)),
                    Msg::Rest(Edit::TreeMenu(sel)),
                ));
            }
            Entry::Folder { name, requests } => {
                let sel = Sel::Top(i);
                let folded = rest.folded.contains(name);
                tree = tree.push(item(
                    text(format!("{} 📁 {name}", if folded { "▸" } else { "▾" }))
                        .size(12)
                        .color(c.text)
                        .into(),
                    rest.selected == Some(sel),
                    0.0,
                    Msg::Rest(Edit::Select(sel)),
                    Msg::Rest(Edit::TreeMenu(sel)),
                ));
                if !folded {
                    for (j, r) in requests.iter().enumerate() {
                        let sel = Sel::In(i, j);
                        tree = tree.push(item(
                            request_label(r),
                            rest.selected == Some(sel),
                            14.0,
                            Msg::Rest(Edit::Select(sel)),
                            Msg::Rest(Edit::TreeMenu(sel)),
                        ));
                    }
                }
            }
        }
    }
    if rest.data.collection.is_empty() {
        tree = tree.push(label(c, "Vuota: «+» salva la richiesta corrente"));
    }
    let mut history = column![].spacing(1);
    for (i, r) in rest.data.history.iter().enumerate() {
        history = history.push(
            mouse_area(
                container(
                    row![
                        text(r.method.clone())
                            .size(10)
                            .color(method_color(&r.method))
                            .width(Length::Fixed(44.0))
                            .font(iced::Font::MONOSPACE),
                        text(r.url.clone()).size(11).color(c.text_dim),
                    ]
                    .spacing(4),
                )
                .padding(Padding::from([1.0, 8.0]))
                .width(Length::Fill),
            )
            .on_press(Msg::Rest(Edit::HistoryLoad(i)))
            .on_right_press(Msg::Rest(Edit::HistoryMenu(i))),
        );
    }
    let mut col = column![
        row![
            text("Collection").size(12).color(c.text),
            Space::new().width(Length::Fill),
            small(c, "+dir", Some(Msg::Rest(Edit::NewFolder))),
            small(c, "+", Some(Msg::Rest(Edit::SaveToCollection))),
        ]
        .spacing(3)
        .align_y(iced::Alignment::Center),
    ]
    .spacing(4);
    if let Some((naming, value)) = &rest.naming {
        col = col.push(
            row![
                text_input(
                    if *naming == Naming::NewFolder {
                        "Nuova cartella"
                    } else {
                        "Nuovo nome"
                    },
                    value
                )
                .id(NAMING_ID)
                .on_input(|v| Msg::Rest(Edit::NamingInput(v)))
                .on_submit(Msg::Rest(Edit::NamingOk))
                .size(12)
                .style(qt_line_edit_style(c)),
                small(c, "OK", Some(Msg::Rest(Edit::NamingOk))),
                small(c, "✕", Some(Msg::Rest(Edit::NamingCancel))),
            ]
            .spacing(3),
        );
    }
    col = col
        .push(scrollable(tree).height(Length::FillPortion(3)))
        .push(
            row![
                text("Cronologia").size(12).color(c.text),
                Space::new().width(Length::Fill),
                small(
                    c,
                    "Svuota",
                    (!rest.data.history.is_empty()).then_some(Msg::Rest(Edit::HistoryClear))
                ),
            ]
            .align_y(iced::Alignment::Center),
        )
        .push(scrollable(history).height(Length::FillPortion(2)));
    container(col)
        .width(Length::Fixed(220.0))
        .height(Length::Fill)
        .padding(6)
        .style(move |_| container::Style {
            background: Some(Background::Color(c.panel_alt)),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn request_area(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let rest = &state.rest;
    let r = &rest.req;
    let tabs = row![
        tab_button(c, "Params", rest.req_tab == 0, Msg::Rest(Edit::ReqTab(0))),
        tab_button(c, "Auth", rest.req_tab == 1, Msg::Rest(Edit::ReqTab(1))),
        tab_button(c, "Body", rest.req_tab == 2, Msg::Rest(Edit::ReqTab(2))),
        tab_button(c, "Headers", rest.req_tab == 3, Msg::Rest(Edit::ReqTab(3))),
        tab_button(
            c,
            "Pre-request",
            rest.req_tab == 4,
            Msg::Rest(Edit::ReqTab(4))
        ),
    ]
    .spacing(2);
    let body: Element<'_, Msg> = match rest.req_tab {
        0 => pairs(
            c,
            List::Params,
            &r.params,
            "Chiave",
            "Valore",
            true,
            "+ Parametro",
        ),
        1 => {
            let mut col = column![
                row![
                    label(c, "Autenticazione"),
                    iced::widget::pick_list(
                        Auth::ALL.map(crate::i18n::Tr),
                        Some(crate::i18n::Tr(r.auth)),
                        |crate::i18n::Tr(v)| Msg::Rest(Edit::Auth(v))
                    )
                    .text_size(12),
                    Space::new().width(Length::Fill),
                    iced::widget::checkbox(rest.show_secret)
                        .label(crate::i18n::tr("Mostra valore"))
                        .on_toggle(|on| Msg::Rest(Edit::ShowSecret(on)))
                        .size(14)
                        .text_size(12),
                ]
                .spacing(6)
                .align_y(iced::Alignment::Center),
            ]
            .spacing(6);
            match r.auth {
                Auth::None => {
                    col = col.push(label(c, "Nessuna autenticazione."));
                }
                Auth::Bearer | Auth::Basic | Auth::ApiKey => {
                    let hint = match r.auth {
                        Auth::Bearer => "Token (anche {{TOKEN}})",
                        Auth::Basic => "utente:password",
                        _ => "Valore della chiave",
                    };
                    col = col.push(
                        input(c, hint, &r.auth_value, Edit::AuthValue).secure(!rest.show_secret),
                    );
                    if r.auth == Auth::ApiKey {
                        col = col.push(
                            row![
                                label(c, "Nome header"),
                                input(c, "X-Api-Key", &r.auth_header, Edit::AuthHeader),
                            ]
                            .spacing(6)
                            .align_y(iced::Alignment::Center),
                        );
                    }
                }
                Auth::OAuth2 => {
                    let show = rest.show_secret;
                    let field = |name: &'static str, hint: &'static str, value: &'_ str, i: u8| {
                        form_row(
                            c,
                            name,
                            90.0,
                            input(c, hint, value, move |v| Edit::OAuth(i, v))
                                .secure(i == 2 && !show)
                                .into(),
                        )
                    };
                    col = col
                        .push(field(
                            "Token URL",
                            "https://auth.esempio.com/oauth/token",
                            &r.oauth2_token_url,
                            0,
                        ))
                        .push(field("Client ID", "", &r.oauth2_client_id, 1))
                        .push(field("Client Secret", "", &r.oauth2_client_secret, 2))
                        .push(field("Scope", "read write (opzionale)", &r.oauth2_scope, 3))
                        .push(label(
                            c,
                            "Grant client_credentials: il token si chiede a ogni invio.",
                        ));
                }
            }
            col.into()
        }
        2 => {
            let mut col = column![
                row![
                    label(c, "Tipo body:"),
                    iced::widget::pick_list(
                        Body::ALL.map(crate::i18n::Tr),
                        Some(crate::i18n::Tr(r.body_type)),
                        |crate::i18n::Tr(v)| Msg::Rest(Edit::BodyType(v))
                    )
                    .text_size(12),
                    Space::new().width(Length::Fill),
                    small(c, "Formatta", Some(Msg::Rest(Edit::FormatBody))),
                ]
                .spacing(6)
                .align_y(iced::Alignment::Center),
            ]
            .spacing(5);
            if r.body_type == Body::None {
                col = col.push(label(c, "Nessun body."));
            } else {
                let hint = match r.body_type {
                    Body::Form | Body::Multipart => "chiave=valore (una per riga)",
                    _ => "Corpo della richiesta (anche {{VAR}})",
                };
                col = col.push(editor(
                    &rest.body,
                    hint,
                    Edit::BodyAction,
                    matches!(r.body_type, Body::Json),
                ));
                if r.body_type == Body::Multipart {
                    col = col.push(label(c, "File upload (per multipart): campo → percorso"));
                    col = col.push(
                        container(pairs(
                            c,
                            List::Files,
                            &r.files,
                            "campo",
                            "/percorso/del/file",
                            true,
                            "+ File",
                        ))
                        .height(Length::Fixed(90.0)),
                    );
                }
            }
            col.into()
        }
        3 => pairs(
            c,
            List::Headers,
            &r.headers,
            "Header",
            "Valore",
            rest.show_secret,
            "+ Header",
        ),
        _ => column![
            label(
                c,
                "Dichiarazione JSON eseguita prima dell'invio (nessun codice):"
            ),
            label(
                c,
                "{\"TOKEN\": {\"from\": \"response.json.access_token\"}, \"ID\": 42}"
            ),
            editor(&rest.pre, "{}", Edit::PreAction, true),
        ]
        .spacing(4)
        .into(),
    };
    column![
        tabs,
        container(body)
            .height(Length::Fill)
            .padding(Padding::from([4.0, 0.0]))
    ]
    .spacing(4)
    .width(Length::FillPortion(1))
    .into()
}

fn table<'a>(c: Chrome, rows: Vec<Vec<String>>, widths: &[f32]) -> Element<'a, Msg> {
    let mut col = column![].spacing(2);
    for (n, cells) in rows.into_iter().enumerate() {
        let mut line = row![].spacing(8);
        for (k, cell) in cells.into_iter().enumerate() {
            let w = widths.get(k).copied().unwrap_or(0.0);
            let t = text(cell)
                .size(12)
                .font(iced::Font::MONOSPACE)
                .color(if n == 0 { c.text_dim } else { c.text });
            line = line.push(if w > 0.0 {
                t.width(Length::Fixed(w))
            } else {
                t.width(Length::Fill)
            });
        }
        col = col.push(line);
    }
    scrollable(col).height(Length::Fill).into()
}

fn form_row<'a>(
    c: Chrome,
    name: &'static str,
    width: f32,
    widget: Element<'a, Msg>,
) -> Element<'a, Msg> {
    row![
        text(name)
            .size(12)
            .color(c.text_dim)
            .width(Length::Fixed(width)),
        widget
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center)
    .into()
}

fn response_area(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let rest = &state.rest;
    let badge: Element<'_, Msg> = match (&rest.response, rest.running) {
        (_, Some(_)) => label(c, "⏳ In attesa..."),
        (Some(response), None) => row![
            container(
                text(format!("{} {}", response.status, response.status_text))
                    .size(12)
                    .color(Color::WHITE)
            )
            .padding(Padding::from([2.0, 8.0]))
            .style(move |_| container::Style {
                background: Some(Background::Color(status_color(response.status))),
                border: Border {
                    radius: 3.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
            label(c, format!("{} ms", response.elapsed.as_millis())),
            label(c, human_size(response.bytes)),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center)
        .into(),
        (None, None) => label(c, "Risposta"),
    };
    let header = row![
        badge,
        Space::new().width(Length::Fill),
        small(
            c,
            "Copia",
            rest.response.as_ref().map(|_| Msg::Rest(Edit::Copy))
        ),
        small(
            c,
            "Apri in editor",
            rest.response
                .as_ref()
                .map(|_| Msg::Rest(Edit::OpenInEditor))
        ),
        small(
            c,
            "Al cursore",
            rest.response
                .as_ref()
                .map(|_| Msg::Rest(Edit::InsertAtCursor))
        ),
        small(
            c,
            "Salva",
            rest.response
                .as_ref()
                .map(|_| Msg::Rest(Edit::SaveResponse))
        ),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center);
    let tests_label = if rest.results.is_empty() {
        "Tests".to_string()
    } else {
        let ok = rest.results.iter().filter(|(_, ok)| *ok).count();
        format!("Tests {ok}/{}", rest.results.len())
    };
    let tabs = row![
        tab_button(c, "Body", rest.resp_tab == 0, Msg::Rest(Edit::RespTab(0))),
        tab_button(
            c,
            "Headers",
            rest.resp_tab == 1,
            Msg::Rest(Edit::RespTab(1))
        ),
        tab_button(
            c,
            "Cookies",
            rest.resp_tab == 2,
            Msg::Rest(Edit::RespTab(2))
        ),
        tab_button(c, "Raw", rest.resp_tab == 3, Msg::Rest(Edit::RespTab(3))),
        tab_button(
            c,
            tests_label,
            rest.resp_tab == 4,
            Msg::Rest(Edit::RespTab(4))
        ),
        Space::new().width(Length::Fill),
        iced::widget::checkbox(rest.pretty)
            .label(crate::i18n::tr("Pretty"))
            .on_toggle(|on| Msg::Rest(Edit::Pretty(on)))
            .size(14)
            .text_size(12),
    ]
    .spacing(2)
    .align_y(iced::Alignment::Center);
    let table = |rows: Vec<Vec<String>>, widths: &[f32]| table(c, rows, widths);
    let body: Element<'_, Msg> = match (&rest.response, rest.resp_tab) {
        (_, 4) => {
            let mut col = column![
                label(
                    c,
                    "Test dopo la risposta (lista JSON: status, body_contains, json_path + equals, max_elapsed_ms):"
                ),
                container(editor(&rest.tests, "[{\"name\": \"OK\", \"status\": 200}]", Edit::TestsAction, true))
                    .height(Length::FillPortion(1)),
            ]
            .spacing(4);
            if !rest.tests_error.is_empty() {
                col = col.push(text(rest.tests_error.clone()).size(12).color(RED));
            }
            let mut results = column![].spacing(2);
            for (name, ok) in &rest.results {
                results = results.push(
                    text(format!("{} {name}", if *ok { "✓" } else { "✗" }))
                        .size(12)
                        .color(if *ok { GREEN } else { RED }),
                );
            }
            col.push(scrollable(results).height(Length::FillPortion(1)))
                .into()
        }
        (None, _) => container(label(
            c,
            "Scrivi l'URL e premi «Invia» (Invio nell'URL, Ctrl+Invio negli editor).",
        ))
        .center(Length::Fill)
        .into(),
        (Some(response), 1) => {
            let mut rows = vec![vec!["Header".to_string(), "Valore".to_string()]];
            rows.extend(
                response
                    .headers
                    .iter()
                    .map(|(k, v)| vec![k.clone(), v.clone()]),
            );
            table(rows, &[200.0])
        }
        (Some(response), 2) => {
            let cookies = response.cookies();
            if cookies.is_empty() {
                label(c, "Nessun cookie (Set-Cookie) nella risposta.")
            } else {
                let mut rows = vec![
                    ["Nome", "Valore", "Dominio", "Percorso"]
                        .map(String::from)
                        .to_vec(),
                ];
                rows.extend(cookies.into_iter().map(|row| row.to_vec()));
                table(rows, &[140.0, 0.0, 160.0, 90.0])
            }
        }
        (Some(response), _) => {
            let json = rest.resp_tab == 0
                && (response.content_type.contains("json")
                    || response.body.trim_start().starts_with(['{', '[']));
            let e = text_editor(&rest.view)
                .on_action(|a| Msg::Rest(Edit::RespAction(a)))
                .font(iced::Font::MONOSPACE)
                .size(12)
                .height(Length::Fill);
            if json && response.body.len() <= SHOW_LIMIT {
                e.highlight_with::<JsonHighlighter>((), json_format).into()
            } else {
                e.into()
            }
        }
    };
    column![header, tabs, container(body).height(Length::Fill)]
        .spacing(4)
        .width(Length::FillPortion(1))
        .into()
}

pub fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let rest = &state.rest;
    if !rest.loaded {
        return container(small(c, "Apri REST Client", Some(Msg::Rest(Edit::Open))))
            .center(Length::Fill)
            .into();
    }
    let r = &rest.req;
    let toolbar = row![
        small(c, "+ Nuova", Some(Msg::Rest(Edit::New))),
        small(c, "Wizard", Some(Msg::Rest(Edit::Wizard))),
        small(c, "Importa cURL", Some(Msg::Rest(Edit::ImportCurl))),
        small(c, "Salva", Some(Msg::Rest(Edit::SaveHttp))),
        small(c, "Carica", Some(Msg::Rest(Edit::LoadHttp))),
        small(c, "Ambienti", Some(Msg::Rest(Edit::Envs))),
        small(c, "▶ Runner", Some(Msg::Rest(Edit::Runner))),
        small(c, "Snippets", Some(Msg::Rest(Edit::Snippets))),
        Space::new().width(Length::Fill),
        label(c, "Ambiente:"),
        iced::widget::pick_list(
            rest.data
                .envs
                .iter()
                .map(|e| e.name.clone())
                .collect::<Vec<_>>(),
            Some(rest.data.current_env.clone()),
            |v| Msg::Rest(Edit::Env(v))
        )
        .text_size(12),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center);
    let name = row![
        input(c, "Nome richiesta (opzionale)", &r.name, Edit::Name),
        small(
            c,
            "Salva nella collection",
            Some(Msg::Rest(Edit::SaveToCollection))
        ),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center);
    let sending = rest.running.is_some();
    let line = row![
        iced::widget::pick_list(
            oxi_rest::METHODS.map(String::from).to_vec(),
            Some(r.method.clone()),
            |v| Msg::Rest(Edit::Method(v))
        )
        .text_size(12)
        .width(Length::Fixed(100.0)),
        input(
            c,
            "https://api.esempio.com/endpoint  oppure  {{base_url}}/path",
            &r.url,
            Edit::Url
        )
        .id(URL_ID)
        .on_submit(Msg::Rest(Edit::Send))
        .font(iced::Font::MONOSPACE),
        iced::widget::button(text("Invia").size(12).color(Color::WHITE))
            .padding(Padding::from([4.0, 16.0]))
            .on_press_maybe((!sending).then_some(Msg::Rest(Edit::Send)))
            .style(move |_, status| iced::widget::button::Style {
                background: Some(Background::Color(match status {
                    iced::widget::button::Status::Disabled => Color { a: 0.4, ..GREEN },
                    iced::widget::button::Status::Hovered => Color::from_rgb(0.3, 0.72, 0.4),
                    _ => GREEN,
                })),
                text_color: Color::WHITE,
                border: Border {
                    radius: 4.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        small(c, "Stop", sending.then_some(Msg::Rest(Edit::Stop))),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center);
    let options = row![
        label(c, "Timeout:"),
        input(c, "30", &rest.timeout, Edit::Timeout).width(Length::Fixed(50.0)),
        label(c, "s"),
        iced::widget::checkbox(r.verify_ssl)
            .label(crate::i18n::tr("SSL verify"))
            .on_toggle(|on| Msg::Rest(Edit::Ssl(on)))
            .size(14)
            .text_size(12),
        iced::widget::checkbox(r.allow_redirects)
            .label(crate::i18n::tr("Redirect"))
            .on_toggle(|on| Msg::Rest(Edit::Redirect(on)))
            .size(14)
            .text_size(12),
        Space::new().width(Length::Fill),
        text(if rest.error.is_empty() {
            rest.status.clone()
        } else {
            rest.error.clone()
        })
        .size(12)
        .color(if rest.error.is_empty() {
            c.text_dim
        } else {
            RED
        }),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);
    let split = row![
        request_area(state),
        container(Space::new().width(Length::Fixed(1.0)).height(Length::Fill)).style(move |_| {
            container::Style {
                background: Some(Background::Color(c.border)),
                ..Default::default()
            }
        }),
        response_area(state),
    ]
    .spacing(8)
    .height(Length::Fill);
    let main = column![toolbar, name, line, options, split]
        .spacing(5)
        .padding(6)
        .width(Length::Fill);
    row![sidebar(state), main].height(Length::Fill).into()
}

// ── Dialoghi ─────────────────────────────────────────────────────────────

pub fn dialog_overlay(state: &State) -> Element<'_, Msg> {
    let Some(dialog) = &state.rest.dialog else {
        return Space::new().into();
    };
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let rest = &state.rest;
    let close = Msg::Rest(Edit::Close);
    let buttons = |ok: Option<(&'static str, Msg)>| {
        let mut r = row![Space::new().width(Length::Fill)].spacing(8);
        if let Some((label, msg)) = ok {
            r = r.push(settings_button(c, label, msg));
        }
        r.push(settings_button(c, "Annulla", Msg::Rest(Edit::Close)))
    };
    let (content, width): (Element<'_, Msg>, f32) = match dialog {
        Dialog::Curl {
            editor: content,
            error,
        } => {
            let mut col = column![
                text("Importa cURL").size(18).color(c.text),
                label(c, "Incolla il comando cURL (Ctrl+V):"),
                container(
                    text_editor(content)
                        .placeholder(
                            "curl -X POST 'https://…' -H 'Content-Type: application/json' -d '{…}'"
                        )
                        .on_action(|a| Msg::Rest(Edit::CurlAction(a)))
                        .font(iced::Font::MONOSPACE)
                        .size(12)
                        .height(Length::Fill)
                )
                .height(Length::Fixed(180.0)),
            ]
            .spacing(8);
            if !error.is_empty() {
                col = col.push(text(error.clone()).size(12).color(RED));
            }
            (
                col.push(settings_divider(c))
                    .push(buttons(Some(("Importa", Msg::Rest(Edit::CurlOk)))))
                    .into(),
                620.0,
            )
        }
        Dialog::Envs {
            envs,
            selected,
            error,
        } => {
            let mut names = column![].spacing(2);
            for (i, env) in envs.iter().enumerate() {
                names = names.push(
                    mouse_area(
                        container(text(env.name.clone()).size(12).color(c.text))
                            .padding(Padding::from([3.0, 6.0]))
                            .width(Length::Fill)
                            .style({
                                let on = i == *selected;
                                move |_| container::Style {
                                    background: on
                                        .then_some(Background::Color(Color { a: 0.3, ..ACCENT })),
                                    ..Default::default()
                                }
                            }),
                    )
                    .on_press(Msg::Rest(Edit::EnvPick(i))),
                );
            }
            let left = column![
                scrollable(names).height(Length::Fill),
                row![
                    small(c, "+ Nuovo", Some(Msg::Rest(Edit::EnvAdd))),
                    small(c, "- Elimina", Some(Msg::Rest(Edit::EnvRemove))),
                ]
                .spacing(4),
            ]
            .spacing(4)
            .width(Length::Fixed(150.0));
            let right: Element<'_, Msg> = match envs.get(*selected) {
                Some(env) => column![
                    row![label(c, "Nome:"), input(c, "", &env.name, Edit::EnvName),]
                        .spacing(6)
                        .align_y(iced::Alignment::Center),
                    label(c, "Variabili d'ambiente (usale come {{NOME}}):"),
                    pairs(
                        c,
                        List::EnvVars,
                        &env.variables,
                        "NOME",
                        "valore",
                        rest.show_secret,
                        "+ Aggiungi variabile"
                    ),
                ]
                .spacing(6)
                .into(),
                None => Space::new().into(),
            };
            let mut col = column![
                text("Variabili d'ambiente").size(18).color(c.text),
                row![left, right].spacing(10).height(Length::Fixed(300.0)),
            ]
            .spacing(8);
            if !error.is_empty() {
                col = col.push(text(error.clone()).size(12).color(RED));
            }
            (
                col.push(settings_divider(c))
                    .push(buttons(Some(("OK", Msg::Rest(Edit::EnvOk)))))
                    .into(),
                700.0,
            )
        }
        Dialog::Snippets {
            lang,
            editor: content,
            ..
        } => {
            let col = column![
                text("Code snippets").size(18).color(c.text),
                row![
                    tab_button(c, "cURL", *lang == 0, Msg::Rest(Edit::SnippetLang(0))),
                    tab_button(c, "Python", *lang == 1, Msg::Rest(Edit::SnippetLang(1))),
                    tab_button(c, "JavaScript", *lang == 2, Msg::Rest(Edit::SnippetLang(2))),
                ]
                .spacing(2),
                container(
                    text_editor(content)
                        .on_action(|a| Msg::Rest(Edit::SnippetAction(a)))
                        .font(iced::Font::MONOSPACE)
                        .size(12)
                        .height(Length::Fill)
                )
                .height(Length::Fixed(260.0)),
                settings_divider(c),
                row![
                    Space::new().width(Length::Fill),
                    settings_button(c, "Copia", Msg::Rest(Edit::SnippetCopy)),
                    settings_button(c, "Inserisci nell'editor", Msg::Rest(Edit::SnippetInsert)),
                    settings_button(c, "Chiudi", Msg::Rest(Edit::Close)),
                ]
                .spacing(8),
            ]
            .spacing(8);
            (col.into(), 680.0)
        }
        Dialog::Wizard { step, .. } => {
            let r = &rest.req;
            let titles = [
                "Passo 1 — Metodo e URL",
                "Passo 2 — Autenticazione",
                "Passo 3 — Body",
                "Passo 4 — Headers aggiuntivi",
            ];
            let field = |name: &'static str, w| form_row(c, name, 150.0, w);
            let page: Element<'_, Msg> = match step {
                0 => column![
                    field("Nome richiesta:", input(c, "", &r.name, Edit::Name).into()),
                    field(
                        "Metodo HTTP:",
                        iced::widget::pick_list(
                            oxi_rest::METHODS.map(String::from).to_vec(),
                            Some(r.method.clone()),
                            |v| Msg::Rest(Edit::Method(v))
                        )
                        .text_size(12)
                        .into()
                    ),
                    field(
                        "URL:",
                        input(c, "https://api.esempio.com/risorsa", &r.url, Edit::Url).into()
                    ),
                    field(
                        "Profilo ambiente:",
                        iced::widget::pick_list(
                            rest.data
                                .envs
                                .iter()
                                .map(|e| e.name.clone())
                                .collect::<Vec<_>>(),
                            Some(rest.data.current_env.clone()),
                            |v| Msg::Rest(Edit::Env(v))
                        )
                        .text_size(12)
                        .into()
                    ),
                ]
                .spacing(8)
                .into(),
                1 => {
                    let mut col = column![field(
                        "Tipo auth:",
                        iced::widget::pick_list(
                            Auth::ALL.map(crate::i18n::Tr),
                            Some(crate::i18n::Tr(r.auth)),
                            |crate::i18n::Tr(v)| Msg::Rest(Edit::Auth(v))
                        )
                        .text_size(12)
                        .into()
                    )]
                    .spacing(8);
                    if matches!(r.auth, Auth::Bearer | Auth::Basic | Auth::ApiKey) {
                        col = col.push(field(
                            "Valore:",
                            input(
                                c,
                                "Token / user:password / API key",
                                &r.auth_value,
                                Edit::AuthValue,
                            )
                            .secure(!rest.show_secret)
                            .into(),
                        ));
                    }
                    if r.auth == Auth::ApiKey {
                        col = col.push(field(
                            "Header name (API Key):",
                            input(c, "X-Api-Key", &r.auth_header, Edit::AuthHeader).into(),
                        ));
                    }
                    if r.auth == Auth::OAuth2 {
                        col = col.push(label(
                            c,
                            "OAuth 2.0: completa Token URL, Client ID e Secret nella scheda Auth.",
                        ));
                    }
                    col.into()
                }
                2 => column![
                    row![
                        label(c, "Tipo body:"),
                        iced::widget::pick_list(
                            Body::ALL.map(crate::i18n::Tr),
                            Some(crate::i18n::Tr(r.body_type)),
                            |crate::i18n::Tr(v)| Msg::Rest(Edit::BodyType(v))
                        )
                        .text_size(12),
                        Space::new().width(Length::Fill),
                        small(
                            c,
                            "Inserisci template JSON",
                            Some(Msg::Rest(Edit::WizardTemplate))
                        ),
                    ]
                    .spacing(6)
                    .align_y(iced::Alignment::Center),
                    container(editor(
                        &rest.body,
                        "",
                        Edit::BodyAction,
                        r.body_type == Body::Json
                    ))
                    .height(Length::Fixed(180.0)),
                ]
                .spacing(8)
                .into(),
                _ => container(pairs(
                    c,
                    List::Headers,
                    &r.headers,
                    "Header",
                    "Valore",
                    rest.show_secret,
                    "+ Aggiungi header",
                ))
                .height(Length::Fixed(200.0))
                .into(),
            };
            let mut nav = row![Space::new().width(Length::Fill)].spacing(8);
            if *step > 0 {
                nav = nav.push(settings_button(
                    c,
                    "‹ Indietro",
                    Msg::Rest(Edit::WizardStep(step - 1)),
                ));
            }
            nav = if *step < 3 {
                nav.push(settings_button(
                    c,
                    "Avanti ›",
                    Msg::Rest(Edit::WizardStep(step + 1)),
                ))
            } else {
                nav.push(settings_button(c, "Fine", Msg::Rest(Edit::WizardOk)))
            };
            nav = nav.push(settings_button(c, "Annulla", Msg::Rest(Edit::Close)));
            let col = column![
                text("Wizard nuova richiesta HTTP").size(18).color(c.text),
                text(titles[usize::from(*step)]).size(13).color(ACCENT),
                container(page).height(Length::Fixed(230.0)),
                settings_divider(c),
                nav,
            ]
            .spacing(8);
            (col.into(), 600.0)
        }
        Dialog::Runner(ui) => {
            let mut list = column![
                row![
                    Space::new().width(Length::Fixed(22.0)),
                    text("Richiesta")
                        .size(11)
                        .color(c.text_dim)
                        .width(Length::Fixed(170.0)),
                    text("Metodo")
                        .size(11)
                        .color(c.text_dim)
                        .width(Length::Fixed(60.0)),
                    text("URL").size(11).color(c.text_dim),
                ]
                .spacing(6)
            ]
            .spacing(2);
            for (i, r) in flat(&rest.data).into_iter().enumerate() {
                list = list.push(
                    row![
                        iced::widget::checkbox(ui.checked.get(i).copied().unwrap_or(false))
                            .on_toggle(move |on| Msg::Rest(Edit::RunnerCheck(i, on)))
                            .size(14),
                        text(r.name.clone())
                            .size(12)
                            .color(c.text)
                            .width(Length::Fixed(170.0)),
                        text(r.method.clone())
                            .size(12)
                            .color(method_color(&r.method))
                            .width(Length::Fixed(60.0)),
                        text(r.url.clone()).size(12).color(c.text_dim),
                    ]
                    .spacing(6)
                    .align_y(iced::Alignment::Center),
                );
            }
            let mut results = column![].spacing(2);
            for (line, ok) in &ui.lines {
                results = results.push(
                    text(line.clone())
                        .size(12)
                        .font(iced::Font::MONOSPACE)
                        .color(match ok {
                            Some(true) => GREEN,
                            Some(false) => RED,
                            None => c.text,
                        }),
                );
            }
            let running = ui.running.is_some();
            let col = column![
                text("Collection Runner").size(18).color(c.text),
                row![
                    label(c, "Profilo ambiente:"),
                    iced::widget::pick_list(
                        rest.data
                            .envs
                            .iter()
                            .map(|e| e.name.clone())
                            .collect::<Vec<_>>(),
                        Some(ui.env.clone()),
                        |v| Msg::Rest(Edit::RunnerEnv(v))
                    )
                    .text_size(12),
                    label(c, "Delay:"),
                    input(c, "0", &ui.delay, Edit::RunnerDelay).width(Length::Fixed(70.0)),
                    label(c, "ms"),
                ]
                .spacing(6)
                .align_y(iced::Alignment::Center),
                container(scrollable(list).height(Length::Fill)).height(Length::Fixed(170.0)),
                row![
                    small(
                        c,
                        "▶ Esegui",
                        (!running).then_some(Msg::Rest(Edit::RunnerRun))
                    ),
                    small(c, "■ Stop", running.then_some(Msg::Rest(Edit::RunnerStop))),
                ]
                .spacing(6),
                container(scrollable(results.width(Length::Fill)).height(Length::Fill))
                    .height(Length::Fixed(150.0))
                    .width(Length::Fill)
                    .padding(4)
                    .style(move |_| container::Style {
                        border: Border {
                            color: c.border,
                            width: 1.0,
                            radius: 3.0.into(),
                        },
                        ..Default::default()
                    }),
                settings_divider(c),
                row![
                    Space::new().width(Length::Fill),
                    settings_button(c, "Chiudi", Msg::Rest(Edit::Close)),
                ],
            ]
            .spacing(8);
            (col.into(), 720.0)
        }
    };
    sheet_tab::dialog(c, dark, content, close, width)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu_audit::{Doc, Env as AuditEnv, fresh};
    use std::io::{BufRead, BufReader, Read as _, Write as _};

    fn serve(count: usize, reply: &'static str) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for _ in 0..count {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut length = 0usize;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line.to_lowercase().starts_with("content-length:") {
                        length = line[15..].trim().parse().unwrap();
                    }
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                stream.write_all(reply.as_bytes()).unwrap();
            }
        });
        address
    }

    fn wait(state: &mut State, generation: u64) {
        // Il test chiama `oxi_rest::send` direttamente: stesso effetto del thread.
        collect(&mut state.rest);
        let env = state.rest.data.env(&state.rest.data.current_env);
        let result = oxi_rest::send(&state.rest.req, &env);
        let _ = update(state, Edit::Done(generation, Box::new(result)));
    }

    #[test]
    fn panel_sends_shows_tests_and_keeps_collection_and_secrets() {
        let env = AuditEnv::new("rest-pannello");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let base = serve(
            2,
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nSet-Cookie: s=1; Path=/\r\nContent-Length: 22\r\n\r\n{\"ok\":true,\"n\":[1,2]}\n",
        );
        let _ = crate::run_action(&mut state, Action::RestClient);
        assert!(state.panels.panel_open(PANEL));
        assert!(state.panels.bottom_height >= MIN_HEIGHT);
        // Ambiente con variabile e segreto.
        let _ = update(&mut state, Edit::Envs);
        let _ = update(&mut state, Edit::PairAdd(List::EnvVars));
        let _ = update(
            &mut state,
            Edit::Pair(List::EnvVars, 0, PairField::Key("base".into())),
        );
        let _ = update(
            &mut state,
            Edit::Pair(List::EnvVars, 0, PairField::Value(base.clone())),
        );
        let _ = update(&mut state, Edit::PairAdd(List::EnvVars));
        let _ = update(
            &mut state,
            Edit::Pair(List::EnvVars, 1, PairField::Key("API_TOKEN".into())),
        );
        let _ = update(
            &mut state,
            Edit::Pair(List::EnvVars, 1, PairField::Value("tok-segreto".into())),
        );
        let _ = update(&mut state, Edit::EnvOk);
        assert!(state.rest.dialog.is_none());

        let _ = update(&mut state, Edit::Url("{{base}}/api?x=1".into()));
        assert_eq!(state.rest.req.params, vec![Pair::new("x", "1")]);
        let _ = update(
            &mut state,
            Edit::Pair(List::Params, 0, PairField::Value("2".into())),
        );
        assert_eq!(state.rest.req.url, "{{base}}/api?x=2");
        let _ = update(&mut state, Edit::Auth(Auth::Bearer));
        let _ = update(&mut state, Edit::AuthValue("{{API_TOKEN}}".into()));
        let _ = update(&mut state, Edit::Name("Lista".into()));
        state.rest.tests = text_editor::Content::with_text(
            r#"[{"name":"200","status":200},{"name":"ok","json_path":"ok","equals":true},{"name":"no","body_contains":"zzz"}]"#,
        );
        let _ = update(&mut state, Edit::Send);
        let generation = state.rest.running.expect("in corso");
        // Il thread vero fa la prima richiesta; qui la seconda con lo stesso stato.
        wait(&mut state, generation);
        let response = state.rest.response.clone().expect("risposta");
        assert_eq!(response.status, 200);
        assert!(
            state.rest.status.contains("test 2/3"),
            "{}",
            state.rest.status
        );
        assert!(state.rest.view.text().contains("\"ok\": true"), "pretty");
        let _ = update(&mut state, Edit::Pretty(false));
        assert!(state.rest.view.text().starts_with("{\"ok\":true"));
        let _ = update(&mut state, Edit::RespTab(3));
        assert!(state.rest.view.text().starts_with("HTTP/1.1 200 OK"));
        assert_eq!(response.cookies()[0][0], "s");
        assert_eq!(state.rest.data.history.len(), 1);

        // Raccolta: cartella, salva, sposta, rinomina.
        let _ = update(&mut state, Edit::NewFolder);
        let _ = update(&mut state, Edit::NamingInput("Utenti".into()));
        let _ = update(&mut state, Edit::NamingOk);
        let _ = update(&mut state, Edit::Select(Sel::Top(0)));
        let _ = update(&mut state, Edit::SaveToCollection);
        match &state.rest.data.collection[0] {
            Entry::Folder { name, requests } => {
                assert_eq!(name, "Utenti");
                assert_eq!(requests[0].name, "Lista");
            }
            other => panic!("{other:?}"),
        }
        let _ = update(&mut state, Edit::MoveTo(Sel::In(0, 0), None));
        assert!(matches!(&state.rest.data.collection[1], Entry::Request(r) if r.name == "Lista"));
        let _ = update(&mut state, Edit::Rename(Sel::Top(1)));
        let _ = update(&mut state, Edit::NamingInput("Elenco".into()));
        let _ = update(&mut state, Edit::NamingOk);
        assert_eq!(
            state.rest.req.name, "Elenco",
            "la richiesta aperta segue il nome"
        );

        // Segreti fuori dai dati, dentro al file segreti; riapertura.
        let stored = state.settings.get_string("rest/data");
        assert!(!stored.contains("tok-segreto"), "{stored}");
        assert!(
            state
                .settings
                .secret("rest/secrets")
                .contains("tok-segreto")
        );
        state.rest = Rest::default();
        let _ = update(&mut state, Edit::Open);
        assert_eq!(state.rest.req.name, "Elenco", "bozza ritrovata");
        assert_eq!(
            state.rest.data.env("dev").get("API_TOKEN"),
            Some("tok-segreto")
        );
        assert_eq!(state.rest.req.auth_value, "{{API_TOKEN}}");

        // Snippet, cURL, Runner.
        let _ = update(&mut state, Edit::Snippets);
        match &state.rest.dialog {
            Some(Dialog::Snippets { all, .. }) => {
                assert!(all[0].1.contains("Authorization: Bearer tok-segreto"));
            }
            _ => panic!("snippet"),
        }
        let _ = update(&mut state, Edit::Close);
        let _ = update(&mut state, Edit::ImportCurl);
        if let Some(Dialog::Curl { editor, .. }) = &mut state.rest.dialog {
            *editor =
                text_editor::Content::with_text("curl -X DELETE https://x.org/a/1 -H 'X-A: b'");
        }
        let _ = update(&mut state, Edit::CurlOk);
        assert_eq!(state.rest.req.method, "DELETE");
        assert_eq!(state.rest.req.headers, vec![Pair::new("X-A", "b")]);
        let _ = update(&mut state, Edit::ImportCurl);
        let _ = update(&mut state, Edit::CurlOk);
        assert!(
            matches!(&state.rest.dialog, Some(Dialog::Curl { error, .. }) if !error.is_empty())
        );
        let _ = update(&mut state, Edit::Close);

        // Apri la risposta in una scheda nuova, con JSON.
        state.rest.response = Some(response);
        let tabs = state.model.snapshot().tabs.len();
        let _ = update(&mut state, Edit::OpenInEditor);
        assert_eq!(state.model.snapshot().tabs.len(), tabs + 1);
        assert!(
            state
                .active_editor()
                .unwrap()
                .text()
                .contains("\"ok\": true")
        );
    }

    #[test]
    fn wizard_cancel_restores_and_http_files_round_trip() {
        let env = AuditEnv::new("rest-wizard");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let _ = update(&mut state, Edit::Open);
        let _ = update(&mut state, Edit::Url("https://prima.org/".into()));
        let _ = update(&mut state, Edit::Wizard);
        assert!(state.rest.req.url.is_empty());
        let _ = update(&mut state, Edit::Url("https://wizard.org/".into()));
        let _ = update(&mut state, Edit::Close);
        assert_eq!(state.rest.req.url, "https://prima.org/");
        let _ = update(&mut state, Edit::Wizard);
        let _ = update(&mut state, Edit::Method("POST".into()));
        let _ = update(&mut state, Edit::Url("https://wizard.org/utenti".into()));
        let _ = update(&mut state, Edit::WizardStep(2));
        let _ = update(&mut state, Edit::WizardTemplate);
        let _ = update(&mut state, Edit::WizardStep(3));
        let _ = update(&mut state, Edit::PairAdd(List::Headers));
        let _ = update(
            &mut state,
            Edit::Pair(List::Headers, 0, PairField::Key("Accept".into())),
        );
        let _ = update(&mut state, Edit::WizardOk);
        assert_eq!(state.rest.req.name, "POST https://wizard.org/utenti");
        assert_eq!(state.rest.req.body_type, Body::Json);
        let _ = update(&mut state, Edit::SaveToCollection);
        let _ = update(&mut state, Edit::FormatBody);
        assert!(state.rest.error.is_empty());

        let file = env.file("raccolta.http");
        let text = oxi_rest::to_http_file(
            &flat(&state.rest.data)
                .into_iter()
                .cloned()
                .collect::<Vec<_>>(),
        );
        std::fs::write(&file, &text).unwrap();
        let _ = update(&mut state, Edit::HttpLoaded(Some((file.clone(), Ok(text)))));
        match state.rest.data.collection.last() {
            Some(Entry::Folder { name, requests }) => {
                assert_eq!(name, "raccolta");
                assert_eq!(requests[0].method, "POST");
                assert!(requests[0].body.contains("\"chiave\""));
            }
            other => panic!("{other:?}"),
        }
        // Runner su un server locale.
        let base = serve(1, "HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n");
        state.rest.data.collection = vec![Entry::Request(Request {
            name: "Ping".into(),
            url: base,
            post_tests: r#"[{"name":"204","status":204}]"#.into(),
            ..Request::default()
        })];
        let _ = update(&mut state, Edit::Runner);
        let _ = update(&mut state, Edit::RunnerDelay("12a".into()));
        let Some(Dialog::Runner(ui)) = &state.rest.dialog else {
            panic!("runner");
        };
        assert_eq!(ui.delay, "12");
        let _ = update(
            &mut state,
            Edit::RunnerEvent(RunEvent::Line("✓ 204 GET Ping".into(), Some(true))),
        );
        let _ = update(&mut state, Edit::RunnerEvent(RunEvent::End));
        let Some(Dialog::Runner(ui)) = &state.rest.dialog else {
            panic!("runner");
        };
        assert_eq!(ui.lines.len(), 1);
        assert!(ui.running.is_none());
    }

    #[test]
    fn json_colours() {
        let spans = json_spans(r#"  "a": "b", "n": -1.5e3, "t": true, "v": "{{X}}""#);
        let kinds: Vec<u8> = spans.iter().map(|(_, k)| *k).collect();
        assert_eq!(kinds, vec![0, 1, 0, 2, 0, 3, 0, 1]);
        assert_eq!(json_spans("{{base}}/x")[0], (0..8, 4));
    }
}
