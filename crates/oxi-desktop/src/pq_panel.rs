//! «Ricerca avanzata» (P-14), come `plugins/search_results_plugin.py` di
//! upstream: scheda «Ricerca» del pannello in basso (Plugin › Ricerca
//! avanzata) con
//! ricerca nel documento (Testo smart AND/NOT, Regex, LIKE SQL; Aa, \b,
//! «+ Accoda», Ricerca auto, Aggiorna risultati automaticamente, Nella
//! selezione; cronologia delle ultime 20; validazione della regex mentre
//! si scrive), ricerca nei file (percorso, glob, Ricorsivo, Nascosti),
//! filtro dei risultati (Grep AND/NOT, Regex, LIKE), albero ricerca →
//! file → riga con ◀ ▶ (F4 / Shift+F4), Espandi, Comprimi, Pulisci;
//! sostituzione del selezionato, di tutti nel documento e in tutti i file
//! dei risultati; menu contestuale con copia di testo, posizione, tutto
//! o CSV.
//!
//! Meglio di upstream: l'albero è virtualizzato (10 000 risultati senza
//! rallentare), l'occorrenza è evidenziata nella riga del risultato, la
//! ricerca nella selezione riporta colonne giuste, «Sostituisci in tutti
//! i file» salta i file aperti con modifiche non salvate invece di
//! sovrascriverle e riallinea quelli aperti; ricerca nei file e
//! sostituzione girano in un thread e si possono fermare.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use iced::widget::{column, row};
use oxi_search::pq::{self, Filter, FilterMode, Hit, Matcher, Mode};
use serde::{Deserialize, Serialize};

use super::*;

pub const TAB: usize = 6;
pub const PANEL: u8 = 17;
const MIN_HEIGHT: u16 = 330;
const ROW_H: f32 = 20.0;
const HISTORY_MAX: usize = 20;
const QUERY_ID: &str = "oxipad-pq-query";
const LIST_ID: &str = "oxipad-pq-list";
const ACCENT: Color = Color::from_rgb(0.19, 0.55, 0.78);
const RED: Color = Color::from_rgb(0.88, 0.31, 0.31);
const GREEN: Color = Color::from_rgb(0.25, 0.65, 0.35);

/// Opzioni ricordate tra una sessione e l'altra.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub history: Vec<String>,
    pub mode: u8,
    pub case: bool,
    pub word: bool,
    pub append: bool,
    pub auto_search: bool,
    pub auto_refresh: bool,
    pub dir: String,
    pub glob: String,
    pub recursive: bool,
    pub hidden: bool,
    pub filter_mode: u8,
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            history: Vec::new(),
            mode: 0,
            case: false,
            word: false,
            append: false,
            auto_search: false,
            auto_refresh: false,
            dir: String::new(),
            glob: String::new(),
            recursive: true,
            hidden: false,
            filter_mode: 0,
        }
    }
}

fn mode_of(i: u8) -> Mode {
    Mode::ALL[usize::from(i).min(2)]
}

fn filter_mode_of(i: u8) -> FilterMode {
    FilterMode::ALL[usize::from(i).min(2)]
}

/// Parametri con cui è stata fatta una ricerca (per evidenziare e
/// sostituire coerentemente anche dopo aver cambiato le opzioni).
#[derive(Debug, Clone)]
pub struct Params {
    pub query: String,
    pub mode: Mode,
    pub case: bool,
    pub word: bool,
}

impl Params {
    fn matcher(&self) -> Result<Matcher, String> {
        Matcher::new(&self.query, self.mode, self.case, self.word)
    }
}

#[derive(Debug, Clone)]
pub struct FileGroup {
    pub path: PathBuf,
    /// Scheda di origine (documento senza nome o aperto).
    pub tab: Option<TabId>,
    pub label: String,
    pub hits: Vec<Hit>,
}

#[derive(Debug, Clone)]
pub struct Group {
    pub id: u64,
    pub params: Params,
    pub from_files: bool,
    pub files: Vec<FileGroup>,
}

impl Group {
    fn total(&self) -> usize {
        self.files.iter().map(|f| f.hits.len()).sum()
    }
}

/// Riga visibile dell'albero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Group(usize),
    File(usize, usize),
    Hit(usize, usize, usize),
}

#[derive(Debug, Clone)]
pub enum Edit {
    Open,
    Query(String),
    Mode(Mode),
    Case(bool),
    Word(bool),
    Append(bool),
    AutoSearch(bool),
    AutoRefresh(bool),
    InSelection(bool),
    Search,
    AutoFire(u64),
    History,
    HistoryPick(String),
    HistoryClear,
    Dir(String),
    Browse,
    Browsed(Option<PathBuf>),
    Glob(String),
    Recursive(bool),
    Hidden(bool),
    SearchFiles,
    StopFiles,
    FilesEvent(u64, FilesMsg),
    Filter(String),
    FilterMode(FilterMode),
    Replace(String),
    ReplaceSelected,
    ReplaceAll,
    ReplaceFiles,
    ReplaceFilesConfirm(bool),
    ReplaceFilesDone(Box<pq::ReplaceOutcome>),
    Prev,
    Next,
    ExpandAll,
    CollapseAll,
    Clear,
    Toggle(Row),
    Activate(Row),
    Menu(Row),
    Copy(u8),
    Scroll(f32, f32),
}

#[derive(Debug, Clone)]
pub enum FilesMsg {
    Batch(Vec<Hit>),
    Progress(usize),
    Done(pq::FilesOutcome),
}

#[derive(Debug, Default)]
pub struct Pq {
    pub loaded: bool,
    pub saved: Saved,
    pub query: String,
    pub in_selection: bool,
    pub regex_error: Option<String>,
    pub filter: String,
    pub replace: String,
    pub groups: Vec<Group>,
    pub collapsed: HashSet<(u64, usize)>,
    pub collapsed_groups: HashSet<u64>,
    pub rows: Vec<Row>,
    pub selected: Option<Row>,
    pub summary: String,
    pub status: String,
    pub scroll: f32,
    pub view_h: f32,
    next_id: u64,
    debounce: u64,
    files_run: Option<(u64, Arc<AtomicBool>)>,
    pub confirm_files: Option<usize>,
    pub replacing: bool,
    /// Ultima ricerca nel documento (per aggiornarla).
    last_doc: Option<u64>,
}

// ── Stato e persistenza ──────────────────────────────────────────────────

fn ensure_loaded(state: &mut State) {
    if state.pq.loaded {
        return;
    }
    state.pq.loaded = true;
    state.pq.saved =
        serde_json::from_str(&state.settings.get_string("pq/state")).unwrap_or_default();
    if state.pq.saved.dir.is_empty() {
        state.pq.saved.dir = find_dock::search_root(state).display().to_string();
    }
    state.pq.summary = "Nessuna ricerca effettuata.".into();
}

fn save(state: &mut State) {
    let text = serde_json::to_string(&state.pq.saved).unwrap_or_default();
    state.settings.set_string("pq/state", &text);
}

fn add_history(state: &mut State, query: &str) {
    let history = &mut state.pq.saved.history;
    history.retain(|q| q != query);
    history.insert(0, query.to_string());
    history.truncate(HISTORY_MAX);
    save(state);
}

fn params(pq: &Pq) -> Params {
    Params {
        query: pq.query.clone(),
        mode: mode_of(pq.saved.mode),
        case: pq.saved.case,
        word: pq.saved.word,
    }
}

fn validate(pq: &mut Pq) {
    pq.regex_error = if mode_of(pq.saved.mode) == Mode::Regex && !pq.query.is_empty() {
        pq::regex_error(&pq.query)
    } else {
        None
    };
}

/// Righe visibili dopo filtro e cartelle chiuse.
fn rebuild(pq: &mut Pq) {
    let filter = Filter::new(&pq.filter, filter_mode_of(pq.saved.filter_mode));
    let mut rows = Vec::new();
    for (g, group) in pq.groups.iter().enumerate() {
        rows.push(Row::Group(g));
        if pq.collapsed_groups.contains(&group.id) {
            continue;
        }
        for (f, file) in group.files.iter().enumerate() {
            let hits: Vec<usize> = file
                .hits
                .iter()
                .enumerate()
                .filter(|(_, hit)| filter.as_ref().is_none_or(|flt| flt.matches(&hit.text)))
                .map(|(h, _)| h)
                .collect();
            if hits.is_empty() {
                continue;
            }
            rows.push(Row::File(g, f));
            if pq.collapsed.contains(&(group.id, f)) {
                continue;
            }
            rows.extend(hits.into_iter().map(|h| Row::Hit(g, f, h)));
        }
    }
    pq.rows = rows;
    if pq.selected.is_some_and(|sel| !pq.rows.contains(&sel)) {
        pq.selected = None;
    }
    pq.summary = summary(pq);
}

fn summary(pq: &Pq) -> String {
    let Some(group) = pq.groups.last() else {
        return "Nessuna ricerca effettuata.".into();
    };
    let total = group.total();
    let files = group.files.len();
    if total == 1 {
        format!("«{}» — 1 occorrenza in 1 file", group.params.query)
    } else {
        format!(
            "«{}» — {total} occorrenze in {files} file",
            group.params.query
        )
    }
}

fn hit(pq: &Pq, row: Row) -> Option<(&Group, &FileGroup, &Hit)> {
    let Row::Hit(g, f, h) = row else {
        return None;
    };
    let group = pq.groups.get(g)?;
    let file = group.files.get(f)?;
    Some((group, file, file.hits.get(h)?))
}

fn file_label(state: &State, path: &Path, tab: Option<TabId>) -> String {
    if path.as_os_str().is_empty() {
        tab.map_or_else(|| "senza nome".into(), |tab| tab_title(state, tab))
    } else {
        path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        )
    }
}

/// Aggiunge (o sostituisce, con `replace`) un gruppo di risultati.
fn add_group(
    state: &mut State,
    params: Params,
    hits: Vec<Hit>,
    from_files: bool,
    tab: Option<TabId>,
    replace: Option<u64>,
) -> u64 {
    let mut files: Vec<FileGroup> = Vec::new();
    for hit in hits {
        match files.last_mut() {
            Some(last) if last.path == hit.file => last.hits.push(hit),
            _ => {
                let label = file_label(state, &hit.file, tab);
                files.push(FileGroup {
                    path: hit.file.clone(),
                    tab,
                    label,
                    hits: vec![hit],
                });
            }
        }
    }
    let pq = &mut state.pq;
    pq.next_id += 1;
    let id = pq.next_id;
    let group = Group {
        id,
        params,
        from_files,
        files,
    };
    match replace.and_then(|old| pq.groups.iter().position(|g| g.id == old)) {
        Some(at) => pq.groups[at] = group,
        None => {
            if !pq.saved.append {
                pq.groups.clear();
                pq.collapsed.clear();
                pq.collapsed_groups.clear();
            }
            pq.groups.push(group);
        }
    }
    rebuild(pq);
    id
}

// ── Ricerca nel documento ────────────────────────────────────────────────

fn search_doc(state: &mut State, refresh: bool) {
    let pq_params = params(&state.pq);
    if pq_params.query.is_empty() {
        return;
    }
    let matcher = match pq_params.matcher() {
        Ok(m) => m,
        Err(e) => {
            state.pq.status = format!("Espressione regolare non valida: {e}");
            return;
        }
    };
    let Some(tab) = state.active() else {
        return;
    };
    let Some(editor) = state.documents.get(&tab) else {
        return;
    };
    let path = active_path(state).unwrap_or_default();
    let text = editor.text();
    let selection = editor.selection();
    let (from, to) = (
        selection.anchor.0.min(selection.head.0) as usize,
        selection.anchor.0.max(selection.head.0) as usize,
    );
    let mut hits = Vec::new();
    if state.pq.in_selection && to > from {
        // Solo la selezione, con colonne rispetto alla riga intera.
        let mut start = text[..from].rfind('\n').map_or(0, |i| i + 1);
        let mut index = text[..from].matches('\n').count();
        while start <= to && start <= text.len() {
            let end = text[start..].find('\n').map_or(text.len(), |i| start + i);
            let line = text[start..end]
                .strip_suffix('\r')
                .unwrap_or(&text[start..end]);
            let lo = from.saturating_sub(start).min(line.len());
            let hi = (to - start).min(line.len());
            if lo <= hi && line.is_char_boundary(lo) && line.is_char_boundary(hi) {
                for col in matcher.columns(&line[lo..hi]) {
                    hits.push(Hit {
                        file: path.clone(),
                        line: index,
                        col: col + lo,
                        text: line.to_string(),
                    });
                }
            }
            if end >= text.len() {
                break;
            }
            start = end + 1;
            index += 1;
        }
    } else {
        let lines = text
            .split('\n')
            .map(|l| l.strip_suffix('\r').unwrap_or(l))
            .enumerate();
        hits = pq::search_lines(&matcher, &path, lines);
    }
    if !refresh {
        add_history(state, &pq_params.query);
    }
    let previous = if refresh { state.pq.last_doc } else { None };
    if hits.is_empty() && !refresh {
        if !state.pq.saved.append {
            state.pq.groups.clear();
            rebuild(&mut state.pq);
        }
        state.pq.summary = format!(
            "Nessun risultato per \"{}\" nel documento corrente.",
            pq_params.query
        );
        highlight(state);
        return;
    }
    let id = add_group(state, pq_params, hits, false, Some(tab), previous);
    state.pq.last_doc = Some(id);
    state.pq.status.clear();
    highlight(state);
}

/// Dopo una modifica del documento («Aggiorna risultati automaticamente»).
pub fn document_changed(state: &mut State) {
    if state.pq.saved.auto_refresh
        && state.pq.last_doc.is_some()
        && !state.pq.query.is_empty()
        && state
            .active_editor()
            .is_some_and(|e| e.buffer().len_bytes() < 2_000_000)
    {
        search_doc(state, true);
    }
}

/// Evidenzia nel documento attivo le occorrenze dei risultati che lo
/// riguardano (come gli indicatori di upstream).
fn highlight(state: &mut State) {
    let Some(tab) = state.active() else {
        return;
    };
    let path = active_path(state);
    let mut wanted: Vec<(Params, Vec<(usize, usize)>)> = Vec::new();
    for group in &state.pq.groups {
        for file in &group.files {
            let same = file.tab == Some(tab)
                || (!file.path.as_os_str().is_empty()
                    && path.as_deref() == Some(file.path.as_path()));
            if same {
                wanted.push((
                    group.params.clone(),
                    file.hits.iter().map(|h| (h.line, h.col)).collect(),
                ));
            }
        }
    }
    let Some(editor) = state.documents.get_mut(&tab) else {
        return;
    };
    let mut ranges = Vec::new();
    for (params, hits) in wanted {
        let Ok(matcher) = params.matcher() else {
            continue;
        };
        for (line, col) in hits.into_iter().take(5000) {
            let text = editor.line_text(line as u64).to_string();
            if let Some((s, e)) = matcher.span_at(&text, col) {
                let base = editor.offset_for(line as u64, 0).0;
                ranges.push((base + s as u64, base + e as u64));
            }
        }
    }
    ranges.sort_unstable();
    ranges.dedup();
    editor.set_find_highlights(ranges);
}

// ── Ricerca nei file ─────────────────────────────────────────────────────

fn search_files(state: &mut State) -> Task<Msg> {
    let pq_params = params(&state.pq);
    let pq = &mut state.pq;
    if pq_params.query.is_empty() {
        pq.status = "Esegui prima una ricerca.".into();
        return Task::none();
    }
    let dir = pq.saved.dir.trim().to_string();
    if dir.is_empty() {
        pq.status = "Inserisci prima un percorso di directory.".into();
        return Task::none();
    }
    let base = PathBuf::from(expand_home(&dir));
    if !base.exists() {
        pq.status = format!("Percorso non trovato: {}", base.display());
        return Task::none();
    }
    let matcher = match pq_params.matcher() {
        Ok(m) => m,
        Err(e) => {
            pq.status = format!("Espressione regolare non valida: {e}");
            return Task::none();
        }
    };
    if let Some((_, stop)) = pq.files_run.take() {
        stop.store(true, Ordering::Relaxed);
    }
    add_history(state, &pq_params.query);
    let id = add_group(state, pq_params, Vec::new(), true, None, None);
    let pq = &mut state.pq;
    let stop = Arc::new(AtomicBool::new(false));
    pq.files_run = Some((id, stop.clone()));
    pq.status = "Ricerca nei file…".into();
    let scope = pq::Scope {
        glob: pq.saved.glob.clone(),
        recursive: pq.saved.recursive,
        hidden: pq.saved.hidden,
    };
    let (sender, receiver) = futures::channel::mpsc::unbounded();
    std::thread::spawn(move || {
        let outcome = pq::search_files(&base, &scope, &matcher, pq::RESULT_LIMIT, &stop, |event| {
            let _ = sender.unbounded_send(match event {
                pq::FilesEvent::Batch(b) => FilesMsg::Batch(b),
                pq::FilesEvent::Progress(n) => FilesMsg::Progress(n),
            });
        });
        let _ = sender.unbounded_send(FilesMsg::Done(outcome));
    });
    Task::run(receiver, move |event| Msg::Pq(Edit::FilesEvent(id, event)))
}

fn expand_home(path: &str) -> String {
    match path.strip_prefix("~/") {
        Some(rest) => std::env::var_os("HOME").map_or_else(
            || path.to_string(),
            |home| format!("{}/{rest}", home.to_string_lossy()),
        ),
        None => path.to_string(),
    }
}

fn files_event(state: &mut State, id: u64, event: FilesMsg) {
    if state
        .pq
        .files_run
        .as_ref()
        .is_none_or(|(run, _)| *run != id)
    {
        return;
    }
    match event {
        FilesMsg::Batch(hits) => {
            let Some(g) = state.pq.groups.iter().position(|g| g.id == id) else {
                return;
            };
            for hit in hits {
                let open_tab = None;
                let label = file_label(state, &hit.file, open_tab);
                let files = &mut state.pq.groups[g].files;
                match files.last_mut() {
                    Some(last) if last.path == hit.file => last.hits.push(hit),
                    _ => files.push(FileGroup {
                        path: hit.file.clone(),
                        tab: None,
                        label,
                        hits: vec![hit],
                    }),
                }
            }
            rebuild(&mut state.pq);
            let total = state.pq.groups[g].total();
            state.pq.status = format!("Ricerca nei file… {total} risultati");
        }
        FilesMsg::Progress(n) => state.pq.status = format!("Ricerca in {n} file…"),
        FilesMsg::Done(outcome) => {
            state.pq.files_run = None;
            let query = state
                .pq
                .groups
                .iter()
                .find(|g| g.id == id)
                .map(|g| g.params.query.clone())
                .unwrap_or_default();
            state.pq.status = if !outcome.error.is_empty() {
                outcome.error
            } else if outcome.files == 0 {
                format!(
                    "Nessun file corrisponde in {} con glob '{}'.",
                    state.pq.saved.dir,
                    if state.pq.saved.glob.is_empty() {
                        "*"
                    } else {
                        &state.pq.saved.glob
                    }
                )
            } else if outcome.results == 0 {
                format!(
                    "Nessun risultato per \"{query}\" in {}.",
                    state.pq.saved.dir
                )
            } else {
                format!(
                    "{} risultati in {} file esaminati{}{}",
                    outcome.results,
                    outcome.files,
                    if outcome.limited {
                        " (limite di 10 000 raggiunto)"
                    } else {
                        ""
                    },
                    if outcome.cancelled {
                        " — fermata"
                    } else {
                        ""
                    }
                )
            };
            rebuild(&mut state.pq);
            highlight(state);
        }
    }
}

// ── Navigazione ──────────────────────────────────────────────────────────

fn activate(state: &mut State, row: Row) {
    let Some((group, file, hit)) = hit(&state.pq, row) else {
        return;
    };
    let params = group.params.clone();
    let (tab, path, line, col) = (file.tab, file.path.clone(), hit.line, hit.col);
    state.pq.selected = Some(row);
    let open = tab.filter(|t| state.documents.contains_key(t));
    let panel_keys = !state.editor_keyboard;
    let target = match open {
        Some(tab) => {
            if state.active() != Some(tab) {
                let _ = crate::update(state, Msg::Tab(tab));
            }
            Some(tab)
        }
        None if !path.as_os_str().is_empty() => {
            if state.open_path_at(path, line as u64 + 1, 1) {
                state.active()
            } else {
                state.pq.status = "File non trovato.".into();
                None
            }
        }
        None => None,
    };
    let Some(tab) = target else {
        return;
    };
    if let Some(editor) = state.documents.get_mut(&tab) {
        let text = editor.line_text(line as u64).to_string();
        let base = editor.offset_for(line as u64, 0).0;
        let (s, e) = params
            .matcher()
            .ok()
            .and_then(|m| m.span_at(&text, col))
            .unwrap_or((col.min(text.len()), col.min(text.len())));
        editor.set_selection(Selection {
            anchor: ByteOffset(base + s as u64),
            head: ByteOffset(base + e as u64),
        });
        editor.ensure_cursor_visible();
    }
    // F4 continua a funzionare: la tastiera resta alla scheda.
    if panel_keys {
        state.set_editor_keyboard(false);
    }
    highlight(state);
}

fn step(state: &mut State, forward: bool) -> Task<Msg> {
    let hits: Vec<Row> = state
        .pq
        .rows
        .iter()
        .copied()
        .filter(|r| matches!(r, Row::Hit(..)))
        .collect();
    if hits.is_empty() {
        return Task::none();
    }
    let current = state
        .pq
        .selected
        .and_then(|s| hits.iter().position(|r| *r == s));
    let next = match (current, forward) {
        (None, true) => 0,
        (None, false) => hits.len() - 1,
        (Some(i), true) => (i + 1) % hits.len(),
        (Some(i), false) => (i + hits.len() - 1) % hits.len(),
    };
    activate(state, hits[next]);
    // L'elenco segue la riga scelta.
    let index = state
        .pq
        .rows
        .iter()
        .position(|r| *r == hits[next])
        .unwrap_or(0);
    let y = index as f32 * ROW_H;
    let pq = &mut state.pq;
    if y < pq.scroll || y + ROW_H > pq.scroll + pq.view_h {
        let max = (pq.rows.len() as f32 * ROW_H - pq.view_h).max(0.0);
        let target = (y - pq.view_h / 2.0).clamp(0.0, max);
        pq.scroll = target;
        return operation::scroll_to(
            LIST_ID,
            iced::widget::scrollable::AbsoluteOffset { x: 0.0, y: target },
        );
    }
    Task::none()
}

// ── Sostituzione ─────────────────────────────────────────────────────────

fn replace_selected(state: &mut State) {
    let Some(row) = state.pq.selected else {
        state.pq.status = "Seleziona prima un risultato nell'elenco.".into();
        return;
    };
    let Some((group, file, hit)) = hit(&state.pq, row) else {
        return;
    };
    let (params, file_tab, path, line, col) = (
        group.params.clone(),
        file.tab,
        file.path.clone(),
        hit.line,
        hit.col,
    );
    let Ok(matcher) = params.matcher() else {
        return;
    };
    let replacement = state.pq.replace.clone();
    // Il file va aperto nell'editor: la modifica si può annullare.
    activate(state, row);
    let Some(tab) = state.active() else {
        return;
    };
    if file_tab.is_some_and(|t| t != tab)
        && !path.as_os_str().is_empty()
        && active_path(state).as_deref() != Some(path.as_path())
    {
        return;
    }
    let mut status = String::new();
    state.edit_tab(tab, |source, _| {
        let starts: Vec<usize> = std::iter::once(0)
            .chain(source.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        let start = *starts.get(line)?;
        let end = source[start..]
            .find('\n')
            .map_or(source.len(), |i| start + i);
        let text = source[start..end]
            .strip_suffix('\r')
            .unwrap_or(&source[start..end]);
        let (s, e) = matcher.span_at(text, col)?;
        match matcher.replace_all(&text[s..e], &replacement) {
            Ok((piece, _)) => {
                let at = start + s + piece.len();
                Some(textops::Edit {
                    start: start + s,
                    end: start + e,
                    text: piece,
                    selection: (at, at),
                })
            }
            Err(err) => {
                status = err;
                None
            }
        }
    });
    if status.is_empty() {
        state.pq.status = "Sostituita 1 occorrenza.".into();
        refresh_after_edit(state, &params, tab);
    } else {
        state.pq.status = status;
    }
}

fn replace_all_doc(state: &mut State) {
    let Some(group) = state.pq.groups.last() else {
        state.pq.status = "Esegui prima una ricerca.".into();
        return;
    };
    let params = group.params.clone();
    let Ok(matcher) = params.matcher() else {
        return;
    };
    let Some(tab) = state.active() else {
        return;
    };
    let replacement = state.pq.replace.clone();
    let mut outcome = Ok(0);
    state.edit_tab(tab, |source, sel| {
        match matcher.replace_all(source, &replacement) {
            Ok((text, count)) if count > 0 => {
                outcome = Ok(count);
                let at = sel.1.min(text.len());
                Some(textops::Edit {
                    start: 0,
                    end: source.len(),
                    text,
                    selection: (at, at),
                })
            }
            Ok(_) => None,
            Err(e) => {
                outcome = Err(e);
                None
            }
        }
    });
    match outcome {
        Ok(0) => state.pq.status = "Nessuna occorrenza nel file corrente.".into(),
        Ok(count) => {
            state.pq.status = format!("Sostituite {count} occorrenze.");
            refresh_after_edit(state, &params, tab);
        }
        Err(e) => state.pq.status = e,
    }
}

/// Dopo una sostituzione nel documento la ricerca si rifà su quel testo.
fn refresh_after_edit(state: &mut State, params: &Params, tab: TabId) {
    let id = state
        .pq
        .groups
        .iter()
        .rev()
        .find(|g| !g.from_files && g.files.iter().any(|f| f.tab == Some(tab)))
        .map(|g| g.id);
    if let Some(id) = id {
        let saved_query = std::mem::replace(&mut state.pq.query, params.query.clone());
        state.pq.last_doc = Some(id);
        search_doc(state, true);
        state.pq.query = saved_query;
    }
    highlight(state);
}

fn result_files(pq: &Pq) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = Vec::new();
    for group in &pq.groups {
        for file in &group.files {
            if !file.path.as_os_str().is_empty() && !files.contains(&file.path) {
                files.push(file.path.clone());
            }
        }
    }
    files
}

fn replace_files(state: &mut State) -> Task<Msg> {
    let Some(group) = state.pq.groups.last() else {
        return Task::none();
    };
    let Ok(matcher) = group.params.matcher() else {
        return Task::none();
    };
    // I file aperti con modifiche non salvate non si toccano.
    let dirty: Vec<PathBuf> = state
        .model
        .snapshot()
        .tabs
        .iter()
        .filter(|t| t.modified)
        .filter_map(|t| t.path.clone())
        .collect();
    let (files, skipped): (Vec<PathBuf>, Vec<PathBuf>) = result_files(&state.pq)
        .into_iter()
        .partition(|p| !dirty.iter().any(|d| same_file_path(d, p)));
    state.pq.confirm_files = None;
    state.pq.replacing = true;
    state.pq.status = format!("Sostituzione in {} file…", files.len());
    let replacement = state.pq.replace.clone();
    let (sender, receiver) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let mut outcome =
            pq::replace_in_files(&files, &matcher, &replacement, &AtomicBool::new(false));
        for path in skipped {
            outcome.errors.push(format!(
                "{}: aperto con modifiche non salvate, saltato",
                path.display()
            ));
        }
        let _ = sender.send(outcome);
    });
    Task::perform(receiver, |r| {
        Msg::Pq(Edit::ReplaceFilesDone(Box::new(r.unwrap_or_default())))
    })
}

// ── Aggiornamento ────────────────────────────────────────────────────────

/// Plugin › Ricerca avanzata: apre (o chiude) la scheda nel pannello in basso.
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

fn open(state: &mut State) -> Task<Msg> {
    ensure_loaded(state);
    ensure_dock_layout(state);
    state.panels.activate_panel(PANEL);
    state.panels.bottom_height = state.panels.bottom_height.max(MIN_HEIGHT);
    state.terminal_focused = false;
    state.set_editor_keyboard(false);
    // Con una selezione su una riga sola, la si cerca.
    if let Some(editor) = state.active_editor() {
        let sel = editor.selection();
        let (a, b) = (
            sel.anchor.0.min(sel.head.0) as usize,
            sel.anchor.0.max(sel.head.0) as usize,
        );
        let picked = editor.text().get(a..b).unwrap_or("");
        if !picked.is_empty() && !picked.contains('\n') && picked.len() < 200 {
            state.pq.query = picked.to_string();
            validate(&mut state.pq);
        }
    }
    operation::focus(QUERY_ID)
}

/// Un clic dentro la scheda le dà la tastiera (vedi `rest_panel`).
pub fn pointer_release(state: &mut State) {
    if !state.panels.bottom_open || state.panels.bottom_tab != TAB || state.dialog_open() {
        return;
    }
    let bottom = state.window_size.1 - 26.0;
    let top = bottom - f32::from(state.panels.bottom_height.max(120));
    let y = state.pointer_pos.1;
    if y > top && y < bottom && state.editor_keyboard {
        state.set_editor_keyboard(false);
    }
}

/// F4 / Shift+F4 con la tastiera nella scheda.
pub fn key(
    state: &mut State,
    key: &keyboard::Key,
    modifiers: keyboard::Modifiers,
) -> Option<Task<Msg>> {
    if state.editor_keyboard || !state.panels.bottom_open || state.panels.bottom_tab != TAB {
        return None;
    }
    match key {
        keyboard::Key::Named(Named::F4) => Some(step(state, !modifiers.shift())),
        _ => None,
    }
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    ensure_loaded(state);
    let pq = &mut state.pq;
    match edit {
        Edit::Open => return open(state),
        Edit::Query(v) => {
            pq.query = v;
            validate(pq);
            if pq.saved.auto_search && !pq.query.is_empty() {
                pq.debounce += 1;
                let generation = pq.debounce;
                return Task::perform(
                    async move {
                        std::thread::sleep(std::time::Duration::from_millis(300));
                    },
                    move |()| Msg::Pq(Edit::AutoFire(generation)),
                );
            }
        }
        Edit::AutoFire(generation) => {
            if generation == pq.debounce && pq.regex_error.is_none() {
                let refresh = pq.last_doc.is_some();
                search_doc(state, refresh);
            }
        }
        Edit::Mode(m) => {
            pq.saved.mode = Mode::ALL.iter().position(|x| *x == m).unwrap_or(0) as u8;
            validate(pq);
            save(state);
        }
        Edit::Case(on) => {
            pq.saved.case = on;
            save(state);
        }
        Edit::Word(on) => {
            pq.saved.word = on;
            save(state);
        }
        Edit::Append(on) => {
            pq.saved.append = on;
            save(state);
        }
        Edit::AutoSearch(on) => {
            pq.saved.auto_search = on;
            save(state);
        }
        Edit::AutoRefresh(on) => {
            pq.saved.auto_refresh = on;
            save(state);
        }
        Edit::InSelection(on) => pq.in_selection = on,
        Edit::Search => {
            if let Some(e) = &pq.regex_error {
                pq.status = format!("Espressione regolare non valida: {e}");
            } else {
                pq.last_doc = None;
                search_doc(state, false);
            }
        }
        Edit::History => {
            let mut items: Vec<PopupItem> = pq
                .saved
                .history
                .iter()
                .map(|q| PopupItem::Item(q.clone(), Msg::Pq(Edit::HistoryPick(q.clone()))))
                .collect();
            if items.is_empty() {
                items.push(PopupItem::Item("(vuoto)".into(), Msg::PanelPress));
            } else {
                items.push(PopupItem::Sep);
                items.push(PopupItem::Item(
                    "Pulisci cronologia".into(),
                    Msg::Pq(Edit::HistoryClear),
                ));
            }
            return crate::update(state, Msg::PopupOpen(items));
        }
        Edit::HistoryPick(q) => {
            pq.query = q;
            validate(pq);
            pq.last_doc = None;
            search_doc(state, false);
        }
        Edit::HistoryClear => {
            pq.saved.history.clear();
            save(state);
        }
        Edit::Dir(v) => {
            pq.saved.dir = v;
            save(state);
        }
        Edit::Browse => {
            let start = PathBuf::from(expand_home(&pq.saved.dir));
            return Task::perform(
                async move {
                    #[cfg(test)]
                    {
                        let _ = start;
                        None
                    }
                    #[cfg(not(test))]
                    rfd::AsyncFileDialog::new()
                        .set_title("Seleziona directory di ricerca")
                        .set_directory(start)
                        .pick_folder()
                        .await
                        .map(|h| h.path().to_path_buf())
                },
                |p| Msg::Pq(Edit::Browsed(p)),
            );
        }
        Edit::Browsed(p) => {
            if let Some(p) = p {
                pq.saved.dir = p.display().to_string();
                save(state);
            }
        }
        Edit::Glob(v) => {
            pq.saved.glob = v;
            save(state);
        }
        Edit::Recursive(on) => {
            pq.saved.recursive = on;
            save(state);
        }
        Edit::Hidden(on) => {
            pq.saved.hidden = on;
            save(state);
        }
        Edit::SearchFiles => {
            if pq.regex_error.is_some() {
                return Task::none();
            }
            return search_files(state);
        }
        Edit::StopFiles => {
            if let Some((_, stop)) = &pq.files_run {
                stop.store(true, Ordering::Relaxed);
            }
        }
        Edit::FilesEvent(id, event) => files_event(state, id, event),
        Edit::Filter(v) => {
            pq.filter = v;
            rebuild(pq);
        }
        Edit::FilterMode(m) => {
            pq.saved.filter_mode = FilterMode::ALL.iter().position(|x| *x == m).unwrap_or(0) as u8;
            rebuild(pq);
            save(state);
        }
        Edit::Replace(v) => pq.replace = v,
        Edit::ReplaceSelected => replace_selected(state),
        Edit::ReplaceAll => replace_all_doc(state),
        Edit::ReplaceFiles => {
            let count = result_files(pq).len();
            if count < 2 {
                pq.status =
                    "Questa azione richiede risultati da più file: usa «Cerca nei file» prima."
                        .into();
            } else {
                pq.confirm_files = Some(count);
            }
        }
        Edit::ReplaceFilesConfirm(yes) => {
            if yes {
                return replace_files(state);
            }
            pq.confirm_files = None;
        }
        Edit::ReplaceFilesDone(outcome) => {
            pq.replacing = false;
            let mut status = format!(
                "Sostituite {} occorrenze in {} file.",
                outcome.count,
                outcome.changed.len()
            );
            if !outcome.errors.is_empty() {
                status.push_str(&format!(
                    " {} saltati: {}",
                    outcome.errors.len(),
                    outcome.errors.join("; ")
                ));
            }
            pq.status = status;
            state.refresh_open_documents();
        }
        Edit::Prev => return step(state, false),
        Edit::Next => return step(state, true),
        Edit::ExpandAll => {
            pq.collapsed.clear();
            pq.collapsed_groups.clear();
            rebuild(pq);
        }
        Edit::CollapseAll => {
            for group in &pq.groups {
                for f in 0..group.files.len() {
                    pq.collapsed.insert((group.id, f));
                }
            }
            rebuild(pq);
        }
        Edit::Clear => {
            if let Some((_, stop)) = pq.files_run.take() {
                stop.store(true, Ordering::Relaxed);
            }
            pq.groups.clear();
            pq.last_doc = None;
            pq.status.clear();
            rebuild(pq);
            if let Some(editor) = state.active_editor_mut() {
                editor.set_find_highlights(Vec::new());
            }
        }
        Edit::Toggle(row) => {
            match row {
                Row::Group(g) => {
                    if let Some(id) = pq.groups.get(g).map(|g| g.id)
                        && !pq.collapsed_groups.remove(&id)
                    {
                        pq.collapsed_groups.insert(id);
                    }
                }
                Row::File(g, f) => {
                    if let Some(id) = pq.groups.get(g).map(|g| g.id)
                        && !pq.collapsed.remove(&(id, f))
                    {
                        pq.collapsed.insert((id, f));
                    }
                }
                Row::Hit(..) => {}
            }
            rebuild(pq);
        }
        Edit::Activate(row) => activate(state, row),
        Edit::Menu(row) => {
            pq.selected = Some(row);
            let m = |e: Edit| Msg::Pq(e);
            let mut items = Vec::new();
            if matches!(row, Row::Hit(..)) {
                items.push(PopupItem::Item(
                    "Vai alla riga".into(),
                    m(Edit::Activate(row)),
                ));
                items.push(PopupItem::Item("Copia testo riga".into(), m(Edit::Copy(0))));
                items.push(PopupItem::Item(
                    "Copia posizione (file:riga)".into(),
                    m(Edit::Copy(1)),
                ));
                items.push(PopupItem::Sep);
            }
            items.push(PopupItem::Item(
                "Copia tutti i risultati".into(),
                m(Edit::Copy(2)),
            ));
            items.push(PopupItem::Item("Copia come CSV".into(), m(Edit::Copy(3))));
            items.push(PopupItem::Sep);
            if matches!(row, Row::Hit(..)) {
                items.push(PopupItem::Item(
                    "Sostituisci questa occorrenza".into(),
                    m(Edit::ReplaceSelected),
                ));
            }
            items.push(PopupItem::Item(
                "Sostituisci tutte le occorrenze".into(),
                m(Edit::ReplaceAll),
            ));
            items.push(PopupItem::Sep);
            items.push(PopupItem::Item(
                "Pulisci tutti i risultati".into(),
                m(Edit::Clear),
            ));
            return crate::update(state, Msg::PopupOpen(items));
        }
        Edit::Copy(kind) => {
            let visible: Vec<(&FileGroup, &Hit)> = pq
                .rows
                .iter()
                .filter_map(|r| hit(pq, *r).map(|(_, f, h)| (f, h)))
                .collect();
            let name = |f: &FileGroup| {
                if f.path.as_os_str().is_empty() {
                    f.label.clone()
                } else {
                    f.path.display().to_string()
                }
            };
            let text = match kind {
                0 => pq
                    .selected
                    .and_then(|r| hit(pq, r))
                    .map(|(_, _, h)| h.text.clone()),
                1 => pq
                    .selected
                    .and_then(|r| hit(pq, r))
                    .map(|(_, f, h)| format!("{}:{}", name(f), h.line + 1)),
                2 => Some(
                    visible
                        .iter()
                        .map(|(f, h)| {
                            format!(
                                "{}:{}:{}: {}",
                                name(f),
                                h.line + 1,
                                h.col + 1,
                                h.text.trim()
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
                _ => {
                    let quote = |s: &str| {
                        if s.contains([',', '"', '\n']) {
                            format!("\"{}\"", s.replace('"', "\"\""))
                        } else {
                            s.to_string()
                        }
                    };
                    let mut out = vec!["file,riga,colonna,testo".to_string()];
                    out.extend(visible.iter().map(|(f, h)| {
                        format!(
                            "{},{},{},{}",
                            quote(&name(f)),
                            h.line + 1,
                            h.col + 1,
                            quote(&h.text)
                        )
                    }));
                    Some(out.join("\n"))
                }
            };
            if let Some(text) = text {
                pq.status = "Copiato negli appunti".into();
                return iced::clipboard::write(text);
            }
        }
        Edit::Scroll(y, h) => {
            pq.scroll = y;
            pq.view_h = h;
        }
    }
    Task::none()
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

fn check<'a>(label: &'static str, on: bool, msg: fn(bool) -> Edit) -> Element<'a, Msg> {
    iced::widget::checkbox(on)
        .label(crate::i18n::tr(label))
        .on_toggle(move |v| Msg::Pq(msg(v)))
        .size(14)
        .text_size(12)
        .into()
}

fn input<'a>(
    c: Chrome,
    hint: &str,
    value: &str,
    on: fn(String) -> Edit,
) -> iced::widget::TextInput<'a, Msg> {
    text_input(hint, value)
        .on_input(move |v| Msg::Pq(on(v)))
        .size(12)
        .style(qt_line_edit_style(c))
}

fn section<'a>(c: Chrome, title: &'static str) -> Element<'a, Msg> {
    text(title).size(12).color(c.text).into()
}

fn row_view<'a>(state: &'a State, c: Chrome, r: Row) -> Element<'a, Msg> {
    let pq = &state.pq;
    let selected = pq.selected == Some(r);
    let content: Element<'a, Msg> = match r {
        Row::Group(g) => {
            let group = &pq.groups[g];
            let open = !pq.collapsed_groups.contains(&group.id);
            text(format!(
                "{} «{}»  ({} occorrenze in {} file)",
                if open { "▾" } else { "▸" },
                group.params.query,
                group.total(),
                group.files.len()
            ))
            .size(12)
            .color(c.text)
            .into()
        }
        Row::File(g, f) => {
            let group = &pq.groups[g];
            let file = &group.files[f];
            let open = !pq.collapsed.contains(&(group.id, f));
            row![
                Space::new().width(Length::Fixed(14.0)),
                text(format!(
                    "{} {}  ({})",
                    if open { "▾" } else { "▸" },
                    file.label,
                    file.hits.len()
                ))
                .size(12)
                .color(c.text),
                text(
                    file.path
                        .parent()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default()
                )
                .size(11)
                .color(c.text_dim),
            ]
            .spacing(8)
            .into()
        }
        Row::Hit(g, f, h) => {
            let group = &pq.groups[g];
            let hit = &group.files[f].hits[h];
            let line = hit.text.as_str();
            let span = group
                .params
                .matcher()
                .ok()
                .and_then(|m| m.span_at(line, hit.col))
                .unwrap_or((hit.col.min(line.len()), hit.col.min(line.len())));
            // Prima dell'occorrenza al massimo 60 caratteri.
            let before = &line[..span.0];
            let before = match before.char_indices().rev().nth(59) {
                Some((i, _)) => format!("…{}", &before[i..]),
                None => before.to_string(),
            };
            let after: String = line[span.1..].chars().take(200).collect();
            row![
                Space::new().width(Length::Fixed(30.0)),
                text(format!("riga {:>5}  col {:<4}", hit.line + 1, hit.col + 1))
                    .size(11)
                    .font(iced::Font::MONOSPACE)
                    .color(c.text_dim),
                text(before.trim_start().to_string())
                    .size(12)
                    .font(iced::Font::MONOSPACE)
                    .color(c.text),
                text(line[span.0..span.1].to_string())
                    .size(12)
                    .font(iced::Font {
                        weight: iced::font::Weight::Bold,
                        ..iced::Font::MONOSPACE
                    })
                    .color(ACCENT),
                text(after)
                    .size(12)
                    .font(iced::Font::MONOSPACE)
                    .color(c.text),
            ]
            .into()
        }
    };
    let press = match r {
        Row::Hit(..) => Msg::Pq(Edit::Activate(r)),
        _ => Msg::Pq(Edit::Toggle(r)),
    };
    mouse_area(
        container(content)
            .height(Length::Fixed(ROW_H))
            .width(Length::Fill)
            .padding(Padding::from([1.0, 4.0]))
            .clip(true)
            .style(move |_| container::Style {
                background: selected.then_some(Background::Color(Color { a: 0.3, ..ACCENT })),
                ..Default::default()
            }),
    )
    .on_press(press)
    .on_right_press(Msg::Pq(Edit::Menu(r)))
    .into()
}

fn tree(state: &State, c: Chrome) -> Element<'_, Msg> {
    let pq = &state.pq;
    let total = pq.rows.len();
    let first = ((pq.scroll / ROW_H).floor() as usize).min(total);
    let shown = ((pq.view_h.max(400.0) / ROW_H).ceil() as usize + 2).min(total - first);
    let mut col = column![Space::new().height(Length::Fixed(first as f32 * ROW_H))];
    for r in &pq.rows[first..first + shown] {
        col = col.push(row_view(state, c, *r));
    }
    col = col.push(Space::new().height(Length::Fixed((total - first - shown) as f32 * ROW_H)));
    scrollable(col.width(Length::Fill))
        .id(LIST_ID)
        .on_scroll(|v| Msg::Pq(Edit::Scroll(v.absolute_offset().y, v.bounds().height)))
        .height(Length::Fill)
        .into()
}

pub fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let pq = &state.pq;
    if !pq.loaded {
        return container(small(c, "Apri ricerca avanzata", Some(Msg::Pq(Edit::Open))))
            .center(Length::Fill)
            .into();
    }
    let s = &pq.saved;
    let indicator: Element<'_, Msg> = match (&pq.regex_error, mode_of(s.mode)) {
        (Some(e), _) => text(format!("✗ {}", e.chars().take(40).collect::<String>()))
            .size(11)
            .color(RED)
            .into(),
        (None, Mode::Regex) if !pq.query.is_empty() => text("✓").size(13).color(GREEN).into(),
        _ => Space::new().width(Length::Fixed(10.0)).into(),
    };
    let searching = pq.files_run.is_some();
    let left = column![
        section(c, "Cerca nel documento"),
        row![
            small(c, "▾", Some(Msg::Pq(Edit::History))),
            input(c, "Cerca nel documento aperto…", &pq.query, Edit::Query)
                .id(QUERY_ID)
                .on_submit(Msg::Pq(Edit::Search)),
            indicator,
        ]
        .spacing(4)
        .align_y(iced::Alignment::Center),
        row![
            iced::widget::pick_list(
                Mode::ALL.map(crate::i18n::Tr),
                Some(crate::i18n::Tr(mode_of(s.mode))),
                |crate::i18n::Tr(m)| Msg::Pq(Edit::Mode(m)),
            )
            .text_size(12),
            check("Aa", s.case, Edit::Case),
            check("\\b", s.word, Edit::Word),
            Space::new().width(Length::Fill),
            small(c, "Cerca", Some(Msg::Pq(Edit::Search))),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center),
        row![
            check("+ Accoda", s.append, Edit::Append),
            check("Ricerca auto", s.auto_search, Edit::AutoSearch),
            check("Nella selezione", pq.in_selection, Edit::InSelection),
        ]
        .spacing(10),
        check(
            "Aggiorna risultati automaticamente",
            s.auto_refresh,
            Edit::AutoRefresh
        ),
        section(c, "Cerca nei file"),
        row![
            input(c, "Percorso directory…", &s.dir, Edit::Dir),
            small(c, "…", Some(Msg::Pq(Edit::Browse))),
        ]
        .spacing(4),
        row![
            input(c, "*.py", &s.glob, Edit::Glob).width(Length::Fixed(110.0)),
            check("Ricorsivo", s.recursive, Edit::Recursive),
            check("Nascosti", s.hidden, Edit::Hidden),
            Space::new().width(Length::Fill),
            if searching {
                small(c, "■ Stop", Some(Msg::Pq(Edit::StopFiles)))
            } else {
                small(c, "Cerca nei file", Some(Msg::Pq(Edit::SearchFiles)))
            },
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center),
        section(c, "Filtra nei risultati"),
        row![
            input(c, "Filtra risultati…", &pq.filter, Edit::Filter),
            iced::widget::pick_list(
                FilterMode::ALL.map(crate::i18n::Tr),
                Some(crate::i18n::Tr(filter_mode_of(s.filter_mode))),
                |crate::i18n::Tr(m)| { Msg::Pq(Edit::FilterMode(m)) }
            )
            .text_size(12),
        ]
        .spacing(4)
        .align_y(iced::Alignment::Center),
    ]
    .spacing(6)
    .width(Length::Fixed(400.0));
    let left = scrollable(left.padding(Padding::ZERO.right(10.0))).height(Length::Fill);
    let has_results = pq.rows.iter().any(|r| matches!(r, Row::Hit(..)));
    let toolbar = row![
        small(c, "◀", has_results.then_some(Msg::Pq(Edit::Prev))),
        small(c, "▶", has_results.then_some(Msg::Pq(Edit::Next))),
        small(c, "Espandi tutto", Some(Msg::Pq(Edit::ExpandAll))),
        small(c, "Comprimi tutto", Some(Msg::Pq(Edit::CollapseAll))),
        small(c, "Pulisci", Some(Msg::Pq(Edit::Clear))),
        text(pq.summary.clone()).size(12).color(c.text),
        Space::new().width(Length::Fill),
        text(pq.status.clone()).size(12).color(c.text_dim),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center);
    let multi = result_files(pq).len() > 1;
    let mut replace = row![
        text("Sostituisci con:").size(12).color(c.text_dim),
        input(c, "Testo sostituzione…", &pq.replace, Edit::Replace).width(Length::Fixed(220.0)),
        small(
            c,
            "Sostituisci selezionato",
            pq.selected
                .filter(|r| matches!(r, Row::Hit(..)))
                .map(|_| Msg::Pq(Edit::ReplaceSelected))
        ),
        small(
            c,
            "Sostituisci tutti",
            has_results.then_some(Msg::Pq(Edit::ReplaceAll))
        ),
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center);
    if let Some(count) = pq.confirm_files {
        replace = replace
            .push(
                text(format!(
                    "Sostituire in {count} file? Verranno SCRITTI su disco."
                ))
                .size(12)
                .color(RED),
            )
            .push(small(
                c,
                "Sì",
                Some(Msg::Pq(Edit::ReplaceFilesConfirm(true))),
            ))
            .push(small(
                c,
                "No",
                Some(Msg::Pq(Edit::ReplaceFilesConfirm(false))),
            ));
    } else if multi {
        replace = replace.push(small(
            c,
            "Sostituisci in tutti i file",
            (!pq.replacing).then_some(Msg::Pq(Edit::ReplaceFiles)),
        ));
    }
    let right = column![
        toolbar,
        container(tree(state, c))
            .height(Length::Fill)
            .style(move |_| container::Style {
                border: Border {
                    color: c.border,
                    width: 1.0,
                    radius: 3.0.into(),
                },
                ..Default::default()
            }),
        replace,
    ]
    .spacing(5)
    .width(Length::Fill);
    row![left, right]
        .spacing(8)
        .padding(6)
        .height(Length::Fill)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu_audit::{Doc, Env, fresh};

    fn set_text(state: &mut State, text: &str) {
        let tab = state.active().unwrap();
        state.edit_tab(tab, |source, _| {
            Some(textops::Edit {
                start: 0,
                end: source.len(),
                text: text.to_string(),
                selection: (0, 0),
            })
        });
    }

    #[test]
    fn document_search_filter_navigation_and_replace() {
        let env = Env::new("pq-documento");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        set_text(&mut state, "alfa beta\ngamma\nalfa gamma\nbeta alfa alfa\n");
        let _ = crate::run_action(&mut state, Action::CercaPq);
        assert!(state.panels.panel_open(PANEL));
        let _ = update(&mut state, Edit::Query("alfa -gamma".into()));
        let _ = update(&mut state, Edit::Search);
        let lines: Vec<usize> = state.pq.groups[0].files[0]
            .hits
            .iter()
            .map(|h| h.line)
            .collect();
        assert_eq!(lines, vec![0, 3], "AND/NOT per riga");
        assert!(
            state.pq.summary.contains("2 occorrenze in 1 file"),
            "{}",
            state.pq.summary
        );
        assert_eq!(state.pq.saved.history, vec!["alfa -gamma"]);
        // Regex: ogni occorrenza; indicatore di validità.
        let _ = update(&mut state, Edit::Mode(Mode::Regex));
        let _ = update(&mut state, Edit::Query("al(fa".into()));
        assert!(state.pq.regex_error.is_some());
        let _ = update(&mut state, Edit::Query("al(fa)".into()));
        assert!(state.pq.regex_error.is_none());
        let _ = update(&mut state, Edit::Search);
        assert_eq!(state.pq.groups[0].total(), 4);
        let highlights = state.active_editor().unwrap().find_highlights().to_vec();
        assert_eq!(highlights.len(), 4);
        assert_eq!(highlights[0], (0, 4));
        // Filtro grep.
        let _ = update(&mut state, Edit::Filter("beta".into()));
        let hits = state
            .pq
            .rows
            .iter()
            .filter(|r| matches!(r, Row::Hit(..)))
            .count();
        assert_eq!(hits, 3, "righe 1 e 4 (due occorrenze)");
        let _ = update(&mut state, Edit::Filter(String::new()));
        // F4: avanti e indietro, con la selezione sull'occorrenza.
        state.set_editor_keyboard(false);
        let _ = key(
            &mut state,
            &keyboard::Key::Named(Named::F4),
            keyboard::Modifiers::empty(),
        );
        let _ = key(
            &mut state,
            &keyboard::Key::Named(Named::F4),
            keyboard::Modifiers::empty(),
        );
        let sel = state.active_editor().unwrap().selection();
        assert_eq!((sel.anchor.0, sel.head.0), (16, 20), "seconda occorrenza");
        let _ = update(&mut state, Edit::Prev);
        let sel = state.active_editor().unwrap().selection();
        assert_eq!((sel.anchor.0, sel.head.0), (0, 4));
        // Sostituisci il selezionato con un gruppo, poi tutti.
        let _ = update(&mut state, Edit::Replace(r"[\1]".into()));
        let _ = update(&mut state, Edit::ReplaceSelected);
        assert!(
            state
                .active_editor()
                .unwrap()
                .text()
                .starts_with("[fa] beta")
        );
        assert_eq!(state.pq.groups[0].total(), 3, "risultati aggiornati");
        let _ = update(&mut state, Edit::ReplaceAll);
        assert_eq!(
            state.active_editor().unwrap().text(),
            "[fa] beta\ngamma\n[fa] gamma\nbeta [fa] [fa]\n"
        );
        // Nella selezione: colonne della riga intera.
        let _ = update(&mut state, Edit::Mode(Mode::Text));
        let tab = state.active().unwrap();
        state
            .documents
            .get_mut(&tab)
            .unwrap()
            .set_selection(Selection {
                anchor: ByteOffset(36),
                head: ByteOffset(41),
            });
        let _ = update(&mut state, Edit::InSelection(true));
        let _ = update(&mut state, Edit::Query("[fa]".into()));
        let _ = update(&mut state, Edit::Search);
        let cols: Vec<(usize, usize)> = state.pq.groups[0].files[0]
            .hits
            .iter()
            .map(|h| (h.line, h.col))
            .collect();
        assert_eq!(
            cols,
            vec![(3, 10)],
            "solo nella selezione, una per riga in modalità testo"
        );
        // Copia CSV e Pulisci.
        let _ = update(&mut state, Edit::Copy(3));
        let _ = update(&mut state, Edit::Clear);
        assert!(state.pq.rows.is_empty());
        assert!(state.active_editor().unwrap().find_highlights().is_empty());
    }

    #[test]
    fn files_search_and_replace_in_all_files() {
        let env = Env::new("pq-file");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let dir = env.file("albero");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.txt"), "uno ciao\n").unwrap();
        std::fs::write(dir.join("sub/b.txt"), "ciao ciao\n").unwrap();
        std::fs::write(dir.join("c.md"), "ciao\n").unwrap();
        let _ = update(&mut state, Edit::Open);
        let _ = update(&mut state, Edit::Query("ciao".into()));
        let _ = update(&mut state, Edit::Dir(dir.display().to_string()));
        let _ = update(&mut state, Edit::Glob("*.txt".into()));
        let _ = update(&mut state, Edit::Recursive(true));
        let task = update(&mut state, Edit::SearchFiles);
        drop(task);
        let id = state.pq.files_run.as_ref().unwrap().0;
        // Lo stesso lavoro del thread, consegnato a mano.
        let matcher = params(&state.pq).matcher().unwrap();
        let mut hits = Vec::new();
        let outcome = pq::search_files(
            &dir,
            &pq::Scope {
                glob: "*.txt".into(),
                recursive: true,
                hidden: false,
            },
            &matcher,
            pq::RESULT_LIMIT,
            &AtomicBool::new(false),
            |e| {
                if let pq::FilesEvent::Batch(b) = e {
                    hits.extend(b);
                }
            },
        );
        let _ = update(&mut state, Edit::FilesEvent(id, FilesMsg::Batch(hits)));
        let _ = update(&mut state, Edit::FilesEvent(id, FilesMsg::Done(outcome)));
        assert_eq!(state.pq.groups[0].files.len(), 2);
        assert!(
            state.pq.status.starts_with("2 risultati in 2 file"),
            "{}",
            state.pq.status
        );
        // Apri il risultato: il file si apre alla riga con l'occorrenza selezionata.
        let row = *state
            .pq
            .rows
            .iter()
            .find(|r| matches!(r, Row::Hit(..)))
            .unwrap();
        let _ = update(&mut state, Edit::Activate(row));
        assert!(active_path(&state).is_some_and(|p| p.ends_with("a.txt")));
        let sel = state.active_editor().unwrap().selection();
        assert_eq!((sel.anchor.0, sel.head.0), (4, 8));
        // Sostituisci in tutti i file: conferma, poi il lavoro.
        let _ = update(&mut state, Edit::Replace("salve".into()));
        let _ = update(&mut state, Edit::ReplaceFiles);
        assert_eq!(state.pq.confirm_files, Some(2));
        let files = result_files(&state.pq);
        let outcome = pq::replace_in_files(&files, &matcher, "salve", &AtomicBool::new(false));
        let _ = update(&mut state, Edit::ReplaceFilesDone(Box::new(outcome)));
        assert!(
            state
                .pq
                .status
                .starts_with("Sostituite 3 occorrenze in 2 file"),
            "{}",
            state.pq.status
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("sub/b.txt")).unwrap(),
            "salve salve\n"
        );
        assert_eq!(std::fs::read_to_string(dir.join("c.md")).unwrap(), "ciao\n");
        assert!(
            state.active_editor().unwrap().text().contains("salve"),
            "documento aperto riallineato"
        );
        // Le opzioni restano.
        let saved: Saved = serde_json::from_str(&state.settings.get_string("pq/state")).unwrap();
        assert_eq!(saved.glob, "*.txt");
    }
}
