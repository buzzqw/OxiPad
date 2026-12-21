//! Pannello «Cerca / Sostituisci» a quattro schede, come il dock
//! `ui/find_replace.py` dell'upstream: nel documento (con l'elenco delle
//! occorrenze), nella directory e nei documenti aperti.
//!
//! La barra «Trasparente» dell'originale agisce solo sulla finestra
//! fluttuante: il pannello agganciato non ne ha bisogno.

use super::*;
use iced::widget::{column, row};

/// Indice legacy `bottom_tab` del pannello (panel 21 nel layout ad aree).
pub const TAB: usize = 10;

pub const TABS: [&str; 4] = [
    "Cerca",
    "Sostituisci",
    "Cerca e Sostituisci nella directory",
    "Cerca e Sostituisci nei documenti aperti",
];

/// Occorrenze mostrate al massimo in un elenco.
const MAX_ROWS: usize = 500;

const REGEX_HELP: &str = r"SINTASSI ESPRESSIONI REGOLARI
  .        qualsiasi carattere        \d \D    cifra / non cifra
  \w \W    carattere di parola        \s \S    spazio / non spazio
  \b \B    confine di parola          ^  $     inizio / fine riga
  *  +  ?  0+, 1+, 0 o 1 (golosi)     *? +?    versioni non golose
  {n} {n,m} ripetizioni               a|b      alternativa
  [abc] [^abc] [a-z]  classi          (...) (?:...)  gruppi
  \1 \2    valore del gruppo nel campo Sostituisci";

#[derive(Debug, Default, Clone)]
pub struct Dock {
    /// Aperto almeno una volta: la scheda compare tra i pannelli.
    pub loaded: bool,
    pub tab: usize,
    pub backwards: bool,
    /// Più parole: tutte sulla stessa riga, in qualsiasi ordine.
    pub smart: bool,
    pub auto_refresh: bool,
    pub dir: String,
    pub flat: bool,
    pub all_query: String,
    pub all_replace: String,
    pub all_case: bool,
    pub all_regex: bool,
    pub all_hits: Vec<AllHit>,
    pub all_status: String,
    /// Cronologia dei campi, la più recente prima (le `QComboBox`
    /// modificabili di upstream; qui condivisa fra le quattro schede).
    pub find_history: Vec<String>,
    pub replace_history: Vec<String>,
    /// Mouse sopra il pannello fluttuante: torna opaco (upstream
    /// `enterEvent`/`leaveEvent`).
    pub hovered: bool,
    /// Opacità mentre si trascina il cursore (salvata al rilascio).
    pub opacity: Option<u8>,
    /// Angolo in alto a sinistra del pannello fluttuante, in coordinate
    /// di finestra; `None` = ancoraggio predefinito (in alto a destra).
    pub float_pos: Option<(f32, f32)>,
    /// Trascinamento della barra dell'intestazione in corso.
    pub float_drag: Option<FloatDrag>,
}

/// Trascinamento del pannello fluttuante: `grab` è lo scarto fra il
/// puntatore e l'angolo del pannello alla pressione (nessun salto),
/// `start` l'angolo di partenza (ripristinato all'annullo).
#[derive(Debug, Clone, Copy)]
pub struct FloatDrag {
    pub grab: (f32, f32),
    pub start: (f32, f32),
}

/// Larghezza del pannello fluttuante e sua posizione predefinita
/// (in alto a destra, `view`).
const FLOAT_W: f32 = 720.0;
const FLOAT_RIGHT: f32 = 24.0;
const FLOAT_TOP: f32 = 96.0;

fn float_panel_height(state: &State) -> f32 {
    f32::from(state.panels.find_height.max(240))
}

/// Angolo del pannello fluttuante tenuto dentro la finestra.
fn clamp_float_pos(pos: (f32, f32), window: (f32, f32), panel_h: f32) -> (f32, f32) {
    (
        pos.0.clamp(0.0, (window.0 - FLOAT_W).max(0.0)),
        pos.1.clamp(0.0, (window.1 - panel_h).max(0.0)),
    )
}

/// Angolo effettivo del pannello fluttuante: quello trascinato, o
/// l'ancoraggio predefinito in alto a destra.
fn float_origin(state: &State) -> (f32, f32) {
    let raw = state
        .find
        .float_pos
        .unwrap_or((state.window_size.0 - FLOAT_RIGHT - FLOAT_W, FLOAT_TOP));
    clamp_float_pos(raw, state.window_size, float_panel_height(state))
}

fn move_float(state: &mut State, at: Point) {
    if let Some(drag) = &state.find.float_drag {
        let target = (at.x - drag.grab.0, at.y - drag.grab.1);
        state.find.float_pos = Some(clamp_float_pos(
            target,
            state.window_size,
            float_panel_height(state),
        ));
    }
}

fn cancel_float_drag(state: &mut State) {
    if let Some(drag) = state.find.float_drag.take() {
        state.find.float_pos = Some(drag.start);
    }
}

/// Voci tenute per campo.
pub const HISTORY_MAX: usize = 20;

fn push_history(list: &mut Vec<String>, value: &str) {
    if value.trim().is_empty() {
        return;
    }
    list.retain(|item| item != value);
    list.insert(0, value.to_string());
    list.truncate(HISTORY_MAX);
}

/// Registra i campi usati da un'azione di ricerca o sostituzione.
/// Vede ogni messaggio prima del dispatch: qui segue anche il
/// trascinamento del pannello fluttuante, perché i movimenti del
/// puntatore arrivano come `Msg::Pointer` globali (sottoscrizione
/// della finestra) anche fuori dalla barra di trascinamento.
pub fn remember(state: &mut State, msg: &Msg) {
    match msg {
        Msg::Pointer(at) => move_float(state, *at),
        Msg::PointerRelease => state.find.float_drag = None,
        Msg::WindowUnfocused(_) => cancel_float_drag(state),
        _ => {}
    }
    let (find, replace) = match msg {
        Msg::FindStep(_) | Msg::FindDock(Edit::MarkAll) => (state.find_query.clone(), None),
        Msg::ReplaceOne | Msg::ReplaceAll => {
            (state.find_query.clone(), Some(state.replace_text.clone()))
        }
        Msg::SearchRun => (state.search_query.clone(), None),
        Msg::SearchReplaceAsk => (
            state.search_query.clone(),
            Some(state.search_replace.clone()),
        ),
        Msg::FindDock(Edit::AllRun) => (state.find.all_query.clone(), None),
        Msg::FindDock(Edit::AllReplaceRun) => (
            state.find.all_query.clone(),
            Some(state.find.all_replace.clone()),
        ),
        _ => return,
    };
    push_history(&mut state.find.find_history, &find);
    if let Some(replace) = replace {
        push_history(&mut state.find.replace_history, &replace);
    }
    let find_history = state.find.find_history.clone();
    let replace_history = state.find.replace_history.clone();
    state
        .settings
        .set_string_list("find/find_history", &find_history);
    state
        .settings
        .set_string_list("find/replace_history", &replace_history);
}

/// Tooltip sopra l'elemento: il pannello sta in basso e i menu a
/// tendina si aprono sotto i pulsanti, quindi mai in basso.
fn tip<'a>(c: Chrome, elem: Element<'a, Msg>, text: &str) -> Element<'a, Msg> {
    iced::widget::tooltip(
        elem,
        menu_view::tooltip_box(text, c.panel_alt, c.border, c.text),
        iced::widget::tooltip::Position::Top,
    )
    .delay(std::time::Duration::from_millis(500))
    .gap(4)
    .into()
}

/// Pulsante con il suo tooltip informativo.
fn tip_button<'a>(c: Chrome, label: &str, message: Msg, help: &str) -> Element<'a, Msg> {
    tip(c, dynamic_button(c, label, message), help)
}

/// Casella di controllo con il suo tooltip informativo.
fn check_tip<'a>(
    c: Chrome,
    label: &'a str,
    on: bool,
    message: Msg,
    help: &str,
) -> Element<'a, Msg> {
    tip(c, check(c, label, on, message), help)
}

/// «▾» accanto a un campo: le voci recenti in un menu; la scelta riempie
/// il campo.
fn history_button<'a>(
    c: Chrome,
    history: &[String],
    fill: impl Fn(String) -> Msg,
    help: &str,
) -> Element<'a, Msg> {
    let items = if history.is_empty() {
        vec![PopupItem::Item(
            "(nessuna voce recente)".to_string(),
            Msg::CloseMenus,
        )]
    } else {
        history
            .iter()
            .map(|item| {
                let shown: String = item.chars().take(60).collect();
                PopupItem::Item(shown, fill(item.clone()))
            })
            .collect()
    };
    // Il tooltip sta sopra il pulsante (`tip`), così non copre la
    // tendina che si apre sotto il puntatore.
    tip(c, dynamic_button(c, "▾", Msg::PopupOpen(items)), help)
}

#[derive(Debug, Clone)]
pub struct AllHit {
    pub tab: TabId,
    pub name: String,
    pub line: u64,
    pub text: String,
}

#[derive(Debug, Clone)]
pub enum Edit {
    Tab(usize),
    Backwards(bool),
    Smart,
    AutoRefresh,
    MarkAll,
    Goto(usize),
    ReplaceAt(usize),
    Dir(String),
    Flat,
    Browse,
    Picked(Option<PathBuf>),
    AllQuery(String),
    AllReplace(String),
    AllCase,
    AllRegex,
    AllRun,
    AllReplaceRun,
    AllOpen(TabId, u64),
    Floating,
    /// Pressione sulla barra del pannello fluttuante (coordinate di finestra).
    FloatDragStart(Point),
    /// Pressione sulla maniglia sotto l'intestazione: il punto si
    /// prende da `State::pointer_pos` (il canvas da solo non bastava).
    FloatDragStartPointer,
    /// Movimento del puntatore durante il trascinamento.
    FloatDragMove(Point),
    /// Rilascio del pulsante durante il trascinamento.
    FloatDragEnd,
    Transparent,
    Opacity(u8),
    OpacitySave,
    Hover(bool),
}

/// Occorrenze della «ricerca intelligente»: le righe che contengono tutti i
/// termini, con ogni termine evidenziato.
pub fn smart_matches(
    text: &str,
    query: &str,
    regex: bool,
    case: bool,
    word: bool,
) -> Result<Vec<(u64, u64)>, String> {
    let terms: Vec<&str> = query.split_whitespace().collect();
    let mut compiled = Vec::with_capacity(terms.len());
    for term in &terms {
        compiled.push(
            regex::RegexBuilder::new(&find_pattern_ascii(term, regex, word))
                .case_insensitive(!case)
                .build()
                .map_err(|error| error.to_string())?,
        );
    }
    let mut found = Vec::new();
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        if compiled.iter().all(|term| term.is_match(line)) {
            let mut spans: Vec<(u64, u64)> = compiled
                .iter()
                .flat_map(|term| term.find_iter(line))
                .map(|hit| ((offset + hit.start()) as u64, (offset + hit.end()) as u64))
                .collect();
            spans.sort_unstable();
            found.extend(spans);
        }
        offset += line.len();
    }
    Ok(found)
}

fn find_pattern_ascii(term: &str, regex: bool, word: bool) -> String {
    let base = if regex {
        term.to_string()
    } else {
        regex::escape(term)
    };
    if word {
        format!(r"\b(?:{base})\b")
    } else {
        base
    }
}

/// `(numero di riga, riga)` di ogni occorrenza, per l'elenco.
pub fn rows(text: &str, matches: &[(u64, u64)]) -> Vec<(u64, String)> {
    let mut line = 1;
    let mut seen = 0;
    matches
        .iter()
        .take(MAX_ROWS)
        .map(|(start, _)| {
            let at = (*start as usize).min(text.len());
            line += text[seen..at].matches('\n').count() as u64;
            seen = at;
            let from = text[..at].rfind('\n').map_or(0, |i| i + 1);
            let to = text[at..].find('\n').map_or(text.len(), |i| at + i);
            (line, text[from..to].trim_end().chars().take(300).collect())
        })
        .collect()
}

pub fn open(state: &mut State, tab: usize) {
    if tab != 0 {
        // «Nella selezione» non ha un controllo nelle altre schede:
        // non deve restare attivo di nascosto.
        state.find_in_selection = false;
    }
    state.find.loaded = true;
    state.find_open = true;
    // Pannello dockabile come gli altri (id 21): bit nel layout,
    // mirror legacy per la stradina senza aree. `find_height` diventa
    // l'altezza iniziale dell'area inferiore (da fluttuante resta
    // l'altezza del pannello staccato).
    state.panels.activate_panel(oxi_session::PANEL_FIND);
    state.panels.bottom_open = true;
    state.panels.bottom_tab = TAB;
    let adopted = state.panels.find_height.clamp(200, 600);
    if state.panels.bottom_height < adopted {
        state.panels.bottom_height = adopted;
    }
    state.find.tab = tab;
    state.replace_open = tab == 1;
    if tab == 2 && state.find.dir.is_empty() {
        state.find.dir = state.file_browser_root.display().to_string();
    }
}

/// Chiude il pannello: bit del layout spento e mirror legacy allineati.
pub fn close(state: &mut State) {
    state.find_open = false;
    state.panels.set_panel(oxi_session::PANEL_FIND, false);
    if state.panels.bottom_tab == TAB {
        state.panels.bottom_open = false;
    }
}

/// Cartella in cui cercare (scheda «nella directory»).
pub fn search_root(state: &State) -> PathBuf {
    if state.find.dir.trim().is_empty() {
        state.file_browser_root.clone()
    } else {
        PathBuf::from(state.find.dir.trim())
    }
}

fn open_documents(state: &State) -> Vec<(TabId, String)> {
    state
        .model
        .snapshot()
        .tabs
        .iter()
        .filter(|tab| state.documents.contains_key(&tab.id))
        .map(|tab| {
            let name = tab
                .path
                .as_ref()
                .and_then(|path| path.file_name())
                .map_or_else(
                    || "senza_nome".to_string(),
                    |name| name.to_string_lossy().into_owned(),
                );
            (tab.id, name)
        })
        .collect()
}

fn find_all_documents(state: &mut State) {
    state.find.all_hits.clear();
    if state.find.all_query.is_empty() {
        state.find.all_status.clear();
        return;
    }
    let pattern = build_search_pattern(&state.find.all_query, state.find.all_regex, false);
    let mut total = 0;
    let mut hits = Vec::new();
    for (tab, name) in open_documents(state) {
        let Some(editor) = state.documents.get(&tab) else {
            continue;
        };
        let all_case = state.find.all_case
            || (state.find_smart_case && state.find.all_query.chars().any(char::is_uppercase));
        match search_text(editor.text(), &pattern, !all_case, MAX_ROWS) {
            Ok(outcome) => {
                total += outcome.count;
                hits.extend(outcome.hits.into_iter().map(|hit| AllHit {
                    tab,
                    name: name.clone(),
                    line: hit.line_index as u64 + 1,
                    text: hit.line.trim_end().to_string(),
                }));
            }
            Err(error) => {
                state.find.all_status = error.to_string();
                return;
            }
        }
    }
    hits.truncate(MAX_ROWS);
    state.find.all_hits = hits;
    state.find.all_status = format!("{total} occorrenze");
}

fn replace_all_documents(state: &mut State) {
    if state.find.all_query.is_empty() {
        state.find.all_status = "Pattern vuoto".to_string();
        state.status = state.find.all_status.clone();
        return;
    }
    let pattern = build_search_pattern(&state.find.all_query, state.find.all_regex, false);
    let replacement = template(&state.find.all_replace, state.find.all_regex);
    let all_case = state.find.all_case
        || (state.find_smart_case && state.find.all_query.chars().any(char::is_uppercase));
    let flags = RegexFlags {
        case_insensitive: !all_case,
        multiline: true,
        dot_all: false,
        verbose: false,
    };
    if let Err(error) = regex_sub(&pattern, &replacement, "", flags) {
        state.find.all_status = error.to_string();
        state.status = state.find.all_status.clone();
        return;
    }
    let mut planned = Vec::new();
    let mut skipped = 0usize;
    for (tab, _) in open_documents(state) {
        let Some(editor) = state.documents.get(&tab) else {
            continue;
        };
        if editor.is_read_only() {
            skipped += 1;
            continue;
        }
        let source = editor.text().to_string();
        match regex_sub(&pattern, &replacement, &source, flags) {
            Ok(result) if result.count > 0 && result.text != source => {
                planned.push((tab, result.count, result.text));
            }
            Ok(_) => {}
            Err(error) => {
                state.find.all_status = error.to_string();
                state.status = state.find.all_status.clone();
                return;
            }
        }
    }
    let (mut count, mut documents, mut failed) = (0, 0, 0);
    for (tab, replacements, text) in planned {
        let applied = state.edit_tab(tab, |source, _| {
            (source != text).then(|| textops::Edit {
                start: 0,
                end: source.len(),
                text: text.clone(),
                selection: (0, 0),
            })
        });
        if applied {
            count += replacements;
            documents += 1;
        } else {
            failed += 1;
        }
    }
    find_all_documents(state);
    state.find.all_status = if failed == 0 && skipped == 0 {
        format!("{count} sostituzioni in {documents} documenti")
    } else {
        format!(
            "{count} sostituzioni in {documents} documenti ({skipped} in sola lettura, {failed} non applicati)"
        )
    };
    state.status = state.find.all_status.clone();
}

/// Il testo di sostituzione: fuori dalla modalità regex è letterale.
pub fn template(replacement: &str, regex: bool) -> String {
    if regex {
        replacement.to_string()
    } else {
        replacement.replace('\\', r"\\")
    }
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Tab(tab) => {
            // La ricerca digitata passa alle schede successive.
            if tab == 2 && state.search_query.is_empty() {
                state.search_query = state.find_query.clone();
            }
            if tab == 3 && state.find.all_query.is_empty() {
                state.find.all_query = state.find_query.clone();
            }
            open(state, tab);
            refresh_find(state);
        }
        Edit::Backwards(backwards) => state.find.backwards = backwards,
        Edit::Smart => {
            state.find.smart = !state.find.smart;
            refresh_find(state);
        }
        Edit::AutoRefresh => {
            state.find.auto_refresh = !state.find.auto_refresh;
            refresh_find(state);
        }
        Edit::MarkAll => {
            refresh_find(state);
            if let Some(error) = &state.find_error {
                state.status = error.clone();
            } else {
                let highlights: Vec<(u64, u64)> = state
                    .find_matches
                    .iter()
                    .map(|&(start, end)| (start, end))
                    .collect();
                if let Some(editor) = state.active_editor_mut() {
                    editor.set_find_highlights(highlights);
                }
                state.status = format!("{} occorrenze segnate", state.find_matches.len());
            }
        }
        Edit::Goto(index) => {
            if index < state.find_matches.len() {
                // `find_step` avanza di uno: si parte dalla precedente.
                let count = state.find_matches.len();
                state.find_index = (index + count - 1) % count;
                let wrap = std::mem::replace(&mut state.find_wrap, true);
                find_step(state, true);
                state.find_wrap = wrap;
            }
        }
        Edit::ReplaceAt(index) => {
            if index < state.find_matches.len() {
                state.find_index = index;
                replace_current(state);
            }
        }
        Edit::Dir(dir) => state.find.dir = dir,
        Edit::Flat => state.find.flat = !state.find.flat,
        Edit::Browse => {
            let start = search_root(state);
            return Task::perform(
                async move {
                    rfd::AsyncFileDialog::new()
                        .set_directory(start)
                        .pick_folder()
                        .await
                        .map(|dir| dir.path().to_path_buf())
                },
                |dir| Msg::FindDock(Edit::Picked(dir)),
            );
        }
        Edit::Picked(dir) => {
            if let Some(dir) = dir {
                state.find.dir = dir.display().to_string();
            }
        }
        Edit::AllQuery(query) => state.find.all_query = query,
        Edit::AllReplace(replacement) => state.find.all_replace = replacement,
        Edit::AllCase => state.find.all_case = !state.find.all_case,
        Edit::AllRegex => state.find.all_regex = !state.find.all_regex,
        Edit::Floating => {
            let value = !state.settings.find_floating();
            state.settings.set_find_floating(value);
            state.find.hovered = false;
            state.find.float_drag = None;
        }
        Edit::FloatDragStart(at) => {
            if state.settings.find_floating() {
                let origin = float_origin(state);
                state.find.float_drag = Some(FloatDrag {
                    grab: (at.x - origin.0, at.y - origin.1),
                    start: origin,
                });
            }
        }
        Edit::FloatDragStartPointer => {
            if state.settings.find_floating() {
                let origin = float_origin(state);
                let pointer = state.pointer_pos;
                state.find.float_drag = Some(FloatDrag {
                    grab: (pointer.0 - origin.0, pointer.1 - origin.1),
                    start: origin,
                });
            }
        }
        Edit::FloatDragMove(at) => move_float(state, at),
        Edit::FloatDragEnd => state.find.float_drag = None,
        Edit::Transparent => {
            let value = !state.settings.find_transparent();
            state.settings.set_find_transparent(value);
        }
        Edit::Opacity(value) => state.find.opacity = Some(value.clamp(20, 100)),
        Edit::OpacitySave => {
            if let Some(value) = state.find.opacity.take() {
                state.settings.set_find_opacity(value);
            }
        }
        Edit::Hover(inside) => state.find.hovered = inside,
        Edit::AllRun => find_all_documents(state),
        Edit::AllReplaceRun => replace_all_documents(state),
        Edit::AllOpen(tab, line) => {
            let _ = super::update(state, Msg::Tab(tab));
            if let Some(editor) = state.active_editor_mut() {
                let at = textops::offset_of_line(editor.text(), line as usize, 1);
                editor.set_selection(Selection::caret(ByteOffset(at as u64)));
                editor.ensure_cursor_visible();
            }
            state.set_editor_keyboard(true);
        }
    }
    Task::none()
}

fn check<'a>(c: Chrome, label: &'a str, on: bool, message: Msg) -> Element<'a, Msg> {
    iced::widget::Checkbox::new(on)
        .label(crate::i18n::tr(label))
        .on_toggle(move |_| message.clone())
        .size(15.0)
        .text_size(12.0)
        .style(move |_, _status| iced::widget::checkbox::Style {
            background: Background::Color(c.panel),
            icon_color: c.text,
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 3.0.into(),
            },
            text_color: Some(c.text),
        })
        .into()
}

fn field<'a>(
    c: Chrome,
    label: &'a str,
    input: iced::widget::TextInput<'a, Msg>,
    help: &str,
) -> iced::widget::Row<'a, Msg> {
    row![
        text(label)
            .size(12)
            .color(c.text)
            .width(Length::Fixed(110.0)),
        tip(
            c,
            input
                .style(qt_line_edit_style(c))
                .padding(Padding::from([4.0, 8.0]))
                .size(13)
                .into(),
            help,
        ),
    ]
    .spacing(6)
    .align_y(iced::alignment::Vertical::Center)
}

/// Riga di un elenco risultati, con l'eventuale pulsante «Sostituisci».
/// `open_help` descrive l'azione della riga stessa (vai alla riga o
/// apri il file), `replace_help` quella del pulsante a fondo riga.
fn result_row<'a>(
    c: Chrome,
    place: String,
    line: String,
    open: Msg,
    replace: Option<Msg>,
    open_help: &str,
    replace_help: &str,
) -> Element<'a, Msg> {
    // Il testo della riga è `Fill` e il contenitore lo ritaglia
    // (`clip`): con larghezza intrinseca e `Wrapping::None` una riga
    // lunga occupava tutto lo spazio e si disegnava sopra il pulsante
    // «Sostituisci» a fondo riga, coprendolo e rendendolo invisibile.
    let row_content = row![
        text(place)
            .size(11)
            .color(c.text_dim)
            .width(Length::Fixed(120.0)),
        container(
            text(line)
                .size(12)
                .color(c.text)
                .font(Font::MONOSPACE)
                .wrapping(iced::widget::text::Wrapping::None)
                .width(Length::Fill),
        )
        .width(Length::Fill)
        .clip(true),
    ]
    .width(Length::Fill);
    let clickable = tip(
        c,
        list_row_button(c, row_content, false, None, open),
        open_help,
    );
    let mut item = row![clickable]
        .width(Length::Fill)
        .spacing(6)
        // A destra resta il posto per la barra di scorrimento.
        .padding(Padding {
            top: 1.0,
            bottom: 1.0,
            left: 6.0,
            right: 16.0,
        })
        .align_y(iced::alignment::Vertical::Center);
    if let Some(replace) = replace {
        item = item.push(tip(
            c,
            iced::widget::button(text("Sostituisci").size(11).color(c.text))
                .on_press(replace)
                .padding(Padding::from([1.0, 8.0]))
                .style(chrome_button_style(c, 3.0))
                .into(),
            replace_help,
        ));
    }
    item.into()
}

fn options(state: &State, c: Chrome) -> iced::widget::Row<'_, Msg> {
    row![
        check_tip(
            c,
            "Maiuscole/minuscole",
            state.find_case_sensitive,
            Msg::FindToggleCase,
            "Distingue maiuscole e minuscole: con l'opzione attiva «Uno» non corrisponde a «uno» e «UNO» resta fuori dai risultati; le occorrenze si ricalcolano subito.",
        ),
        check_tip(
            c,
            "Smart case",
            state.find_smart_case,
            Msg::FindToggleSmartCase,
            "Attiva maiuscole/minuscole solo quando la ricerca contiene almeno una maiuscola: «uno» trova anche «Uno», «Uno» trova solo «Uno».",
        ),
        check_tip(
            c,
            "Parola intera",
            state.find_whole_word,
            Msg::FindToggleWhole,
            "Accetta solo corrispondenze che sono parole complete: «uno» non viene più trovato dentro «unone», perché prima e dopo deve esserci un confine di parola.",
        ),
        check_tip(
            c,
            "Espressione regolare",
            state.find_regex,
            Msg::FindToggleRegex,
            "Interpreta il testo cercato come pattern (., \\d, *, gruppi…): nel campo Sostituisci puoi riusare i gruppi catturati con \\1, \\2. Quando è attiva, qui sotto compare il riassunto della sintassi.",
        ),
        check_tip(
            c,
            "Cerca circolare",
            state.find_wrap,
            Msg::FindToggleWrap,
            "Quando il passo successivo arriva oltre l'ultima occorrenza ricomincia dall'inizio del documento (e viceversa all'indietro): senza questa opzione la ricerca si ferma ai bordi.",
        ),
    ]
    .spacing(16)
}

fn status_line(state: &State) -> String {
    if let Some(error) = &state.find_error {
        error.clone()
    } else if state.find_query.is_empty() {
        String::new()
    } else if state.find_matches.is_empty() {
        "nessun risultato".to_string()
    } else {
        format!("{} di {}", state.find_index + 1, state.find_matches.len())
    }
}

/// Elenco delle occorrenze del documento corrente.
fn occurrences<'a>(state: &'a State, c: Chrome, replace: bool) -> Element<'a, Msg> {
    let mut list = column![];
    if let Some(editor) = state.active_editor() {
        for (index, (line, content)) in rows(editor.text(), &state.find_matches)
            .into_iter()
            .enumerate()
        {
            list = list.push(result_row(
                c,
                format!("Riga {line}"),
                content,
                Msg::FindDock(Edit::Goto(index)),
                replace.then_some(Msg::FindDock(Edit::ReplaceAt(index))),
                "Porta il cursore su questa occorrenza, la seleziona e la rende visibile nell'editor, così puoi leggere il contesto prima di decidere.",
                "Sostituisce questa sola occorrenza con il testo del campo «Sostituisci con» e aggiorna l'elenco, senza toccare le altre righe mostrate.",
            ));
        }
    }
    scrollable(list)
        .height(Length::Fill)
        .width(Length::Fill)
        .into()
}

fn find_tab(state: &State, c: Chrome) -> Element<'_, Msg> {
    let input = text_input("Trova nel documento…", &state.find_query)
        .id(FIND_INPUT)
        .on_input(Msg::FindInput)
        .on_submit(Msg::FindStep(!state.find.backwards));
    let mut body = column![
        field(
            c,
            "Cerca:",
            input,
            "Testo da cercare nel documento attivo: digitando, l'elenco qui sotto si aggiorna se è attiva l'opzione di aggiornamento automatico; Invio equivale a proseguire nella direzione impostata.",
        )
        .push(history_button(
            c,
            &state.find.find_history,
            Msg::FindInput,
            "Mostra le ricerche recenti (fino a 20, la più nuova in cima, condivise fra le schede): scegline una per inserirla nel campo senza riscriverla.",
        )),
        options(state, c),
        row![
            check_tip(
                c,
                "Nella selezione",
                state.find_in_selection,
                Msg::FindToggleInSelection,
                "Limita ricerca ed elenco alla sola porzione di testo selezionata nell'editor, invece che all'intero documento: utile con selezioni lunghe o multi-cursore.",
            ),
            check_tip(
                c,
                "Ricerca intelligente",
                state.find.smart,
                Msg::FindDock(Edit::Smart),
                "Tratta il campo come più parole separate da spazi: sono mostrate solo le righe che le contengono tutte, in qualsiasi ordine, con ogni termine evidenziato.",
            ),
            check_tip(
                c,
                "Aggiorna risultati automaticamente",
                state.find.auto_refresh,
                Msg::FindDock(Edit::AutoRefresh),
                "Ricalcola occorrenze ed elenco a ogni modifica del testo o della query, così l'elenco resta allineato a ciò che stai scrivendo senza rilanciare la ricerca.",
            ),
        ]
        .spacing(16),
        row![
            check_tip(
                c,
                "Avanti",
                !state.find.backwards,
                Msg::FindDock(Edit::Backwards(false)),
                "Imposta la direzione verso la fine del documento: il passo successivo e Invio nel campo partono dal cursore in avanti, fino all'ultima occorrenza.",
            ),
            check_tip(
                c,
                "Indietro",
                state.find.backwards,
                Msg::FindDock(Edit::Backwards(true)),
                "Imposta la direzione verso l'inizio del documento: con questa scelta, Invio nel campo cerca all'indietro a partire dal cursore.",
            ),
        ]
        .spacing(16),
        row![
            tip_button(
                c,
                "Trova successivo",
                Msg::FindStep(true),
                "Seleziona la prima occorrenza dopo il cursore (a capo dall'inizio se è attiva la ricerca circolare) e la porta in vista. Scorciatoie: F3, oppure Invio nel campo Cerca.",
            ),
            tip_button(
                c,
                "Trova precedente",
                Msg::FindStep(false),
                "Seleziona l'occorrenza prima del cursore, risalendo verso l'inizio del documento (a capo dalla fine con la ricerca circolare). Scorciatoia: Shift+F3.",
            ),
            tip_button(
                c,
                "Segna tutto",
                Msg::FindDock(Edit::MarkAll),
                "Evidenzia nel documento tutte le occorrenze della ricerca corrente e aggiorna il conteggio in fondo alla riga, senza spostare la selezione attuale.",
            ),
            text(status_line(state)).size(12).color(c.text_dim),
        ]
        .spacing(6)
        .align_y(iced::alignment::Vertical::Center),
    ]
    .spacing(6);
    if state.find_regex {
        body = body.push(
            text(REGEX_HELP)
                .size(11)
                .font(Font::MONOSPACE)
                .color(c.text_dim),
        );
    }
    body.push(occurrences(state, c, false)).into()
}

fn replace_tab(state: &State, c: Chrome) -> Element<'_, Msg> {
    let input = text_input("", &state.find_query)
        .id(FIND_INPUT)
        .on_input(Msg::FindInput)
        .on_submit(Msg::FindStep(true));
    let replacement = text_input("", &state.replace_text)
        .id(REPLACE_INPUT)
        .on_input(Msg::ReplaceInput)
        .on_submit(Msg::ReplaceOne);
    column![
        field(
            c,
            "Cerca:",
            input,
            "Testo da cercare nel documento attivo: l'elenco qui sotto mostra le occorrenze su cui agiscono i pulsanti di sostituzione e quelle per-riga.",
        )
        .push(history_button(
            c,
            &state.find.find_history,
            Msg::FindInput,
            "Mostra le ricerche recenti (fino a 20, la più nuova in cima, condivise fra le schede): scegline una per inserirla nel campo senza riscriverla.",
        )),
        field(
            c,
            "Sostituisci con:",
            replacement,
            "Testo inserito al posto delle occorrenze: fuori dalla modalità regolare le barre rovesce restano alla lettera, dentro il pattern regolare puoi riusare i gruppi catturati con \\1, \\2.",
        )
        .push(history_button(
            c,
            &state.find.replace_history,
            Msg::ReplaceInput,
            "Mostra le sostituzioni recenti (fino a 20, la più nuova in cima): scegline una per inserirla nel campo senza riscriverla.",
        )),
        options(state, c).push(check_tip(
            c,
            "Aggiorna risultati automaticamente",
            state.find.auto_refresh,
            Msg::FindDock(Edit::AutoRefresh),
            "Ricalcola occorrenze ed elenco a ogni modifica del testo o della query, così l'elenco resta allineato a ciò che stai scrivendo senza rilanciare la ricerca.",
        )),
        row![
            tip_button(
                c,
                "Trova tutto",
                Msg::FindDock(Edit::MarkAll),
                "Elenca qui sotto ed evidenzia nel documento tutte le occorrenze della ricerca corrente, senza sostituire nulla: è il punto di partenza per le sostituzioni per-riga.",
            ),
            tip_button(
                c,
                "Trova successivo",
                Msg::FindStep(true),
                "Seleziona la prima occorrenza dopo il cursore (a capo dall'inizio se è attiva la ricerca circolare) e la porta in vista. Scorciatoie: F3, oppure Invio nel campo Cerca.",
            ),
            tip_button(
                c,
                "Sostituisci",
                Msg::ReplaceOne,
                "Sostituisce solo l'occorrenza attualmente selezionata con il testo del campo «Sostituisci con», poi avanza alla successiva. Scorciatoia: Invio nel campo Sostituisci.",
            ),
            tip_button(
                c,
                "Sostituisci tutto",
                Msg::ReplaceAll,
                "Sostituisce in un'unica operazione tutte le occorrenze trovate nel documento attivo, rispettando opzioni e pattern correnti, e aggiorna l'elenco dei risultati.",
            ),
            text(status_line(state)).size(12).color(c.text_dim),
        ]
        .spacing(6)
        .align_y(iced::alignment::Vertical::Center),
        occurrences(state, c, true),
    ]
    .spacing(6)
    .into()
}

fn directory_tab(state: &State, c: Chrome) -> Element<'_, Msg> {
    let query = text_input("", &state.search_query)
        .id(SEARCH_INPUT)
        .on_input(Msg::SearchInput)
        .on_submit(Msg::SearchRun);
    let replacement = text_input("", &state.search_replace)
        .id(SEARCH_REPLACE_INPUT)
        .on_input(Msg::SearchReplaceInput);
    let dir = text_input("", &state.find.dir).on_input(|dir| Msg::FindDock(Edit::Dir(dir)));
    let filter = text_input("*.py;*.txt;*.md;*.tex", &state.search_filter)
        .id(SEARCH_FILTER_INPUT)
        .on_input(Msg::SearchFilterInput);
    let exclude = text_input("*.log;target", &state.search_exclude)
        .id(SEARCH_EXCLUDE_INPUT)
        .on_input(Msg::SearchExcludeInput);
    let mut list = column![];
    let mut current: Option<&Path> = None;
    for hit in &state.search_results {
        if current != Some(hit.path.as_path()) {
            current = Some(hit.path.as_path());
            list = list.push(
                container(text(hit.path.display().to_string()).size(11).color(c.text))
                    .padding(Padding::from([3.0, 6.0])),
            );
        }
        list = list.push(result_row(
            c,
            format!("    {}", hit.line),
            hit.text.trim().to_string(),
            Msg::SearchOpen(hit.path.clone(), hit.line),
            Some(Msg::SearchReplaceHit(hit.path.clone(), hit.line)),
            "Apre il file di questo risultato posizionando il cursore alla riga indicata, per vedere il contesto ed eventualmente modificarlo nell'editor.",
            "Sostituisce la prima corrispondenza di questa riga con il testo del campo «Sostituisci con»: se il file è già aperto agisce sul documento in memoria, altrimenti scrive direttamente nel file su disco.",
        ));
    }
    column![
        field(
            c,
            "Cerca:",
            query,
            "Testo o pattern cercato in tutti i file della directory indicata qui sotto, con filtro, esclusioni e opzioni impostate: Invio avvia la scansione.",
        )
        .push(history_button(
            c,
            &state.find.find_history,
            Msg::SearchInput,
            "Mostra le ricerche recenti (fino a 20, la più nuova in cima, condivise fra le schede): scegline una per inserirla nel campo senza riscriverla.",
        )),
        field(
            c,
            "Sostituisci con:",
            replacement,
            "Testo che la sostituzione in directory userà al posto delle corrispondenze trovate, dopo la richiesta di conferma; fuori dalla modalità regolare resta alla lettera.",
        )
        .push(history_button(
            c,
            &state.find.replace_history,
            Msg::SearchReplaceInput,
            "Mostra le sostituzioni recenti (fino a 20, la più nuova in cima): scegline una per inserirla nel campo senza riscriverla.",
        )),
        field(
            c,
            "Directory:",
            dir,
            "Cartella in cui cercare: può essere scritta a mano oppure scelta con il pulsante di sfogliatura accanto; se lasciata vuota si usa la radice del browser dei file.",
        )
        .push(tip_button(
            c,
            "Sfoglia...",
            Msg::FindDock(Edit::Browse),
            "Apre la finestra di scelta della cartella a partire dalla directory corrente e inserisce il percorso scelto nel campo accanto, pronto per la scansione.",
        )),
        field(
            c,
            "Filtro file:",
            filter,
            "Limita la scansione ai file i cui nomi corrispondono a uno dei pattern separati da «;» (per esempio *.py;*.txt): lascia vuoto solo se vuoi includere ogni file.",
        ),
        field(
            c,
            "Escludi:",
            exclude,
            "Salta file e cartelle i cui nomi corrispondono a uno dei pattern separati da «;» (per esempio *.log;target), anche se passano il filtro qui sopra.",
        ),
        row![
            check_tip(
                c,
                "Maiuscole/minuscole",
                state.search_case,
                Msg::SearchToggleCase,
                "Distingue maiuscole e minuscole in tutti i file della directory: con l'opzione attiva «Uno» non corrisponde a «uno» in nessun file.",
            ),
            check_tip(
                c,
                "Espressione regolare",
                state.search_regex,
                Msg::SearchToggleRegex,
                "Interpreta il campo Cerca come pattern regolare per l'intera directory, e usa la stessa lettura per la sostituzione nei file.",
            ),
            check_tip(
                c,
                "Parola intera",
                state.search_whole_word,
                Msg::SearchToggleWholeWord,
                "Accetta solo corrispondenze che sono parole complete nei file della directory, escludendo quelle contenute dentro parole più lunghe.",
            ),
            check_tip(
                c,
                "Sottodirectory",
                !state.find.flat,
                Msg::FindDock(Edit::Flat),
                "Include nella scansione anche le cartelle annidate sotto quella indicata; disattivandola si leggono solo i file del primo livello, senza scendere nelle sottocartelle.",
            ),
        ]
        .spacing(16),
        row![
            tip_button(
                c,
                "Trova nei file",
                Msg::SearchRun,
                "Avvia la scansione della directory con filtro, esclusioni e opzioni correnti e raggruppa i risultati per file nell'elenco sotto. Scorciatoia: Invio nel campo Cerca.",
            ),
            tip_button(
                c,
                "Sostituisci nei file",
                Msg::SearchReplaceAsk,
                "Chiede prima conferma, poi applica il testo del campo «Sostituisci con» a tutte le corrispondenze della directory e riporta numero di sostituzioni, file toccati e file saltati.",
            ),
            text(state.search_note.clone()).size(12).color(c.text_dim),
        ]
        .spacing(6)
        .align_y(iced::alignment::Vertical::Center),
        scrollable(list).height(Length::Fill).width(Length::Fill),
    ]
    .spacing(6)
    .into()
}

fn documents_tab(state: &State, c: Chrome) -> Element<'_, Msg> {
    let query = text_input("", &state.find.all_query)
        .on_input(|query| Msg::FindDock(Edit::AllQuery(query)))
        .on_submit(Msg::FindDock(Edit::AllRun));
    let replacement = text_input("", &state.find.all_replace)
        .on_input(|value| Msg::FindDock(Edit::AllReplace(value)));
    let mut list = column![];
    for hit in &state.find.all_hits {
        list = list.push(result_row(
            c,
            format!("{}:{}", hit.name, hit.line),
            hit.text.trim().to_string(),
            Msg::FindDock(Edit::AllOpen(hit.tab, hit.line)),
            None,
            "Passa alla scheda del documento indicato e posiziona il cursore alla riga del risultato, per leggere il contesto senza perdere il punto in cui eri negli altri documenti.",
            "",
        ));
    }
    column![
        field(
            c,
            "Cerca:",
            query,
            "Testo o pattern cercato contemporaneamente in tutti i documenti aperti nelle schede (anche non salvati su disco): Invio avvia la ricerca.",
        )
        .push(history_button(
            c,
            &state.find.find_history,
            |v| Msg::FindDock(Edit::AllQuery(v)),
            "Mostra le ricerche recenti (fino a 20, la più nuova in cima, condivise fra le schede): scegline una per inserirla nel campo senza riscriverla.",
        )),
        field(
            c,
            "Sostituisci con:",
            replacement,
            "Testo inserito al posto delle occorrenze quando premi il pulsante di sostituzione nei documenti aperti; con il pattern regolare puoi riusare i gruppi catturati con \\1, \\2.",
        )
        .push(history_button(
            c,
            &state.find.replace_history,
            |v| Msg::FindDock(Edit::AllReplace(v)),
            "Mostra le sostituzioni recenti (fino a 20, la più nuova in cima): scegline una per inserirla nel campo senza riscriverla.",
        )),
        row![
            check_tip(
                c,
                "Maiuscole/minuscole",
                state.find.all_case,
                Msg::FindDock(Edit::AllCase),
                "Distingue maiuscole e minuscole in tutti i documenti aperti: con l'opzione attiva «Uno» non corrisponde a «uno» in nessuna scheda.",
            ),
            check_tip(
                c,
                "Espressione regolare",
                state.find.all_regex,
                Msg::FindDock(Edit::AllRegex),
                "Interpreta la ricerca nei documenti aperti come pattern regolare e abilita i riferimenti \\1, \\2 ai gruppi catturati nel testo di sostituzione.",
            ),
        ]
        .spacing(16),
        row![
            tip_button(
                c,
                "Trova nei documenti",
                Msg::FindDock(Edit::AllRun),
                "Raccoglie le occorrenze di tutti i documenti aperti con nome del file e numero di riga, così puoi passare da un risultato all'altro anche fra schede diverse. Scorciatoia: Invio nel campo Cerca.",
            ),
            tip_button(
                c,
                "Sostituisci in tutti i documenti aperti",
                Msg::FindDock(Edit::AllReplaceRun),
                "Applica la sostituzione a ogni documento aperto (esclusi quelli di sola lettura), poi aggiorna l'elenco e riporta qui accanto quante sostituzioni sono state fatte e in quanti documenti.",
            ),
            text(state.find.all_status.clone())
                .size(12)
                .color(c.text_dim),
        ]
        .spacing(6)
        .align_y(iced::alignment::Vertical::Center),
        scrollable(list).height(Length::Fill).width(Length::Fill),
    ]
    .spacing(6)
    .into()
}

/// Maniglia di trascinamento del pannello fluttuante, stesa sotto
/// l'intestazione (schede e «×» restano sopra e prendono i loro clic;
/// la pressione sulle zone vuote della barra avvia lo spostamento).
/// I movimenti durante il trascinamento li segue anche `remember`
/// dai `Msg::Pointer` globali, così il pannello segue il puntatore
/// anche uscito dalla barra.
struct FloatDragProgram {
    dragging: bool,
    grip: Color,
}

impl canvas::Program<Msg> for FloatDragProgram {
    type State = ();

    fn update(
        &self,
        _state: &mut Self::State,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Option<canvas::Action<Msg>> {
        use iced::mouse::{Button, Event as Mouse};
        match event {
            iced::Event::Mouse(Mouse::ButtonPressed(Button::Left)) => {
                cursor.position_in(bounds)?;
                let at = cursor.position()?;
                Some(canvas::Action::publish(Msg::FindDock(Edit::FloatDragStart(at))).and_capture())
            }
            iced::Event::Mouse(Mouse::CursorMoved { .. }) if self.dragging => {
                let at = cursor.position()?;
                Some(canvas::Action::publish(Msg::FindDock(Edit::FloatDragMove(at))).and_capture())
            }
            iced::Event::Mouse(Mouse::ButtonReleased(Button::Left)) if self.dragging => {
                Some(canvas::Action::publish(Msg::FindDock(Edit::FloatDragEnd)))
            }
            iced::Event::Mouse(Mouse::CursorLeft) if self.dragging => {
                Some(canvas::Action::publish(Msg::FindDock(Edit::FloatDragEnd)))
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        if bounds.width < FLOAT_W - 160.0 {
            return Vec::new();
        }
        // Presa stilizzata (6 punti) a destra, prima della «×».
        let mut frame = Frame::new(renderer, bounds.size());
        let cy = bounds.height / 2.0;
        for row in 0..2 {
            for col in 0..3 {
                frame.fill_rectangle(
                    Point::new(
                        bounds.width - 62.0 + col as f32 * 8.0,
                        cy - 5.0 + row as f32 * 8.0,
                    ),
                    Size::new(3.0, 3.0),
                    self.grip,
                );
            }
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _state: &Self::State,
        _bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> iced::mouse::Interaction {
        if self.dragging {
            iced::mouse::Interaction::Grabbing
        } else {
            iced::mouse::Interaction::Grab
        }
    }
}

/// Il pannello, agganciato sotto l'editor.
pub fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let mut header = row![].spacing(2);
    for (index, label) in TABS.iter().enumerate() {
        let help = match index {
            1 => {
                "Cerca nel documento attivo e sostituisce occorrenze singole, tutte insieme o una riga alla volta direttamente dall'elenco dei risultati."
            }
            2 => {
                "Estende ricerca e sostituzione a tutti i file di una directory, con filtro di inclusione, esclusioni e sostituzione per singola riga."
            }
            3 => {
                "Cerca e sostituisce contemporaneamente in tutti i documenti già aperti nelle schede, senza leggere altri file dal disco."
            }
            _ => {
                "Cerca solo nel documento attivo e mostra l'elenco delle sue occorrenze, con direzione, limiti alla selezione e aggiornamento dei risultati."
            }
        };
        header = header.push(tip(
            c,
            panel_tab(
                label,
                index == state.find.tab,
                Msg::FindDock(Edit::Tab(index)),
                c,
            ),
            help,
        ));
    }
    header = header.push(Space::new().width(Length::Fill)).push(tip(
        c,
        mouse_area(
            container(text("×").size(14).color(c.text_dim)).padding(Padding::from([3.0, 10.0])),
        )
        .on_press(Msg::FindClose)
        .into(),
        "Nasconde il pannello conservando query, opzioni e risultati già calcolati per la prossima apertura, e restituisce il focus all'editor.",
    ));
    let floating = state.settings.find_floating();
    // Da fluttuante la barra delle schede è anche la maniglia di
    // trascinamento: il canvas sta sotto, schede e «×» sopra.
    let header: Element<'_, Msg> = if floating {
        stack![
            // Maniglia vera: tutta la barra (sotto schede e «×», che
            // prendono i loro clic) avvia il trascinamento; il punto
            // viene da `pointer_pos`, non dal canvas.
            mouse_area(Space::new().width(Length::Fill).height(Length::Fill))
                .on_press(Msg::FindDock(Edit::FloatDragStartPointer)),
            Canvas::new(FloatDragProgram {
                dragging: state.find.float_drag.is_some(),
                grip: c.text_dim,
            })
            .width(Length::Fill)
            .height(Length::Fill),
            header,
        ]
        .width(Length::Fill)
        .into()
    } else {
        header.into()
    };
    let body = match state.find.tab {
        1 => replace_tab(state, c),
        2 => directory_tab(state, c),
        3 => documents_tab(state, c),
        _ => find_tab(state, c),
    };
    let transparent = state.settings.find_transparent();
    let opacity = state
        .find
        .opacity
        .unwrap_or_else(|| state.settings.find_opacity());
    // Barra in fondo di upstream (`_build_transparency_bar`), più
    // «Fluttuante» al posto del distacco del dock.
    let mut bar = row![
        check_tip(
            c,
            "Fluttuante",
            floating,
            Msg::FindDock(Edit::Floating),
            "Stacca il pannello dall'ancoraggio in basso e lo mostra come finestra mobile sopra l'editor: si sposta trascinando le zone vuote della barra con le schede, e resta dentro la finestra.",
        ),
        check_tip(
            c,
            "Trasparente",
            transparent,
            Msg::FindDock(Edit::Transparent),
            "Rende il pannello semitrasparente solo quando è fluttuante e il puntatore è fuori, così si continua a vedere l'editor sotto; mentre ci passi sopra torna opaco. Da agganciato non ha effetto visibile.",
        ),
    ]
    .spacing(12)
    .align_y(iced::alignment::Vertical::Center);
    if transparent {
        bar = bar
            .push(tip(
                c,
                iced::widget::slider(20..=100u8, opacity, |value| {
                    Msg::FindDock(Edit::Opacity(value))
                })
                .on_release(Msg::FindDock(Edit::OpacitySave))
                .width(Length::Fixed(160.0))
                .into(),
                "Regola quanto il pannello fluttuante lascia vedere dell'editor sottostante quando il puntatore è fuori (da 20% a 100%); il valore viene salvato solo al rilascio del cursore.",
            ))
            .push(text(format!("{opacity}%")).size(12).color(c.text_dim));
    }
    if transparent && !floating {
        bar = bar.push(
            text("(la trasparenza vale per il pannello fluttuante)")
                .size(11)
                .color(c.text_dim),
        );
    }
    // Come upstream: trasparente solo staccato e con il mouse fuori.
    let alpha = if floating && transparent && !state.find.hovered {
        f32::from(opacity) / 100.0
    } else {
        1.0
    };
    let panel = Color {
        a: alpha,
        ..c.panel
    };
    let panel_box = container(column![
        header,
        container(column![body, bar].spacing(4).height(Length::Fill))
            .padding(Padding::from([4.0, 8.0]))
    ])
    .width(if floating {
        Length::Fixed(720.0)
    } else {
        Length::Fill
    })
    .height(if floating {
        Length::Fixed(f32::from(state.panels.find_height.max(240)))
    } else {
        Length::Fill
    })
    .style(move |_| container::Style {
        background: Some(Background::Color(panel)),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: if floating { 6.0 } else { 0.0 }.into(),
        },
        ..Default::default()
    });
    if !floating {
        return panel_box.into();
    }
    // I clic sulle zone vuote del pannello non arrivano all'editor sotto.
    let hover = mouse_area(panel_box)
        .on_press(Msg::Nothing)
        .on_enter(Msg::FindDock(Edit::Hover(true)))
        .on_exit(Msg::FindDock(Edit::Hover(false)));
    // Sopra l'editor, sotto menu, barre e schede: in alto a destra di
    // partenza, poi dove lo ha lasciato il trascinamento della barra.
    let (fx, fy) = float_origin(state);
    container(hover)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Left)
        .align_y(iced::alignment::Vertical::Top)
        .padding(Padding {
            top: fy,
            right: 0.0,
            bottom: 0.0,
            left: fx,
        })
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smart_search_wants_every_term_on_the_line() {
        let text = "alfa beta\nsolo alfa\nBeta e Alfa\n";
        let hits = smart_matches(text, "alfa beta", false, false, false).unwrap();
        let lines: Vec<u64> = rows(text, &hits).iter().map(|(line, _)| *line).collect();
        assert_eq!(lines, [1, 1, 3, 3]);
    }

    #[test]
    fn history_and_floating_transparent_panel() {
        let env = crate::menu_audit::Env::new("find-history");
        let (mut state, _) = crate::menu_audit::fresh(&env, 1, crate::menu_audit::Doc::Tex);
        for query in ["uno", "due", "uno", "  "] {
            state.find_query = query.to_string();
            let _ = crate::update(&mut state, Msg::FindStep(true));
        }
        assert_eq!(
            state.find.find_history,
            ["uno", "due"],
            "recente prima, senza doppi"
        );
        state.replace_text = "tre".into();
        let _ = crate::update(&mut state, Msg::ReplaceAll);
        assert_eq!(state.find.replace_history, ["tre"]);
        state.find.all_query = "quattro".into();
        let _ = crate::update(&mut state, Msg::FindDock(Edit::AllRun));
        assert_eq!(
            state.find.find_history[0], "quattro",
            "condivisa fra le schede"
        );
        for index in 0..30 {
            push_history(&mut state.find.find_history, &format!("q{index}"));
        }
        assert_eq!(state.find.find_history.len(), HISTORY_MAX);
        // Pannello fluttuante e trasparenza (salvati nelle impostazioni).
        let _ = update(&mut state, Edit::Floating);
        assert!(state.settings.find_floating());
        let _ = update(&mut state, Edit::Transparent);
        assert!(state.settings.find_transparent());
        let _ = update(&mut state, Edit::Opacity(5));
        assert_eq!(state.find.opacity, Some(20), "mai sotto il 20%");
        assert_eq!(
            state.settings.find_opacity(),
            70,
            "salvata solo al rilascio"
        );
        let _ = update(&mut state, Edit::OpacitySave);
        assert_eq!(state.settings.find_opacity(), 20);
        let _ = update(&mut state, Edit::Hover(true));
        assert!(state.find.hovered);
        let _ = update(&mut state, Edit::Floating);
        assert!(!state.settings.find_floating() && !state.find.hovered);
    }

    /// Una riga risultato lunghissima non deve disegnarsi sopra il
    /// pulsante «Sostituisci» di fondo riga: il suo spazio allocato è
    /// ritagliato (`container::clip`, come in `compare_view`) entro
    /// ciò che resta (larghezza finestra meno colonna «Riga n»,
    /// pulsante e margini). Il simulatore misura i bounds allocati,
    /// non l'estensione dipinta dei glifi: è la condizione necessaria
    /// perché il ritaglio lasci libero il pulsante.
    #[test]
    fn long_result_line_stays_clear_of_the_replace_button() {
        use iced_test::Simulator;
        let env = crate::menu_audit::Env::new("find-overlap");
        let (mut state, _) = crate::menu_audit::fresh(&env, 1, crate::menu_audit::Doc::Tex);
        let long = format!("uno {}", "x".repeat(400));
        let content = format!("{long}\nuno due\n");
        state.edit_with(|text, _| {
            Some(textops::Edit {
                start: 0,
                end: text.len(),
                text: content.clone(),
                selection: (0, 0),
            })
        });
        let _ = crate::update(&mut state, Msg::FindInput("uno".into()));
        let _ = crate::update(&mut state, Msg::FindDock(Edit::Tab(1)));
        // `rows` tronca la riga mostrata a 300 caratteri.
        let shown: String = long.chars().take(300).collect();
        let mut sim = Simulator::with_size(
            iced::Settings::default(),
            iced::Size::new(700.0, 800.0),
            view(&state),
        );
        let bounds = sim
            .find(shown.as_str())
            .ok()
            .and_then(|found| found.visible_bounds())
            .expect("la riga lunga è nell'elenco");
        let right = bounds.x + bounds.width;
        assert!(
            right <= 650.0 && bounds.width <= 540.0,
            "la riga si disegna sopra il pulsante: {bounds:?}"
        );
    }

    /// Il pannello fluttuante si trascina dalla barra: segue il
    /// puntatore senza salti, resta dentro la finestra, e i
    /// movimenti globali contano solo con un trascinamento attivo.
    #[test]
    fn floating_panel_drag_moves_clamps_and_ends() {
        use iced_test::Simulator;
        let env = crate::menu_audit::Env::new("find-float-drag");
        let (mut state, _) = crate::menu_audit::fresh(&env, 1, crate::menu_audit::Doc::Tex);
        state.settings.set_find_floating(true);
        state.window_size = (1200.0, 750.0);
        let origin = float_origin(&state);
        assert_eq!(origin, (456.0, 96.0), "ancoraggio in alto a destra");
        let tab_bounds = |state: &State| {
            let mut sim = Simulator::with_size(
                iced::Settings::default(),
                iced::Size::new(1200.0, 750.0),
                view(state),
            );
            sim.find(TABS[0])
                .ok()
                .and_then(|found| found.visible_bounds())
                .expect("la scheda Cerca è visibile")
        };
        let before = tab_bounds(&state);
        // Pressione sulla barra, scarto (100, 10) dall'angolo.
        let _ = update(
            &mut state,
            Edit::FloatDragStart(Point::new(origin.0 + 100.0, origin.1 + 10.0)),
        );
        assert_eq!(
            state.find.float_drag.map(|drag| drag.grab),
            Some((100.0, 10.0))
        );
        // Movimento globale (Msg::Pointer): il pannello segue.
        let _ = crate::update(&mut state, Msg::Pointer(Point::new(350.0, 200.0)));
        assert_eq!(float_origin(&state), (250.0, 190.0));
        let after = tab_bounds(&state);
        assert!(
            (after.x - before.x + 206.0).abs() <= 2.0,
            "{before:?} -> {after:?}"
        );
        assert!(
            (after.y - before.y - 94.0).abs() <= 2.0,
            "{before:?} -> {after:?}"
        );
        // Oltre i bordi: resta interamente nella finestra.
        let _ = crate::update(&mut state, Msg::Pointer(Point::new(5000.0, 5000.0)));
        assert_eq!(float_origin(&state), (480.0, 390.0));
        // Rilascio: i movimenti successivi non spostano più.
        let _ = crate::update(&mut state, Msg::PointerRelease);
        assert!(state.find.float_drag.is_none());
        let _ = crate::update(&mut state, Msg::Pointer(Point::new(300.0, 200.0)));
        assert_eq!(float_origin(&state), (480.0, 390.0));
        // Annullo (perdita del focus): torna all'angolo di partenza.
        let _ = update(&mut state, Edit::FloatDragStart(Point::new(500.0, 400.0)));
        let _ = crate::update(&mut state, Msg::Pointer(Point::new(400.0, 300.0)));
        assert_eq!(float_origin(&state), (380.0, 290.0));
        remember(
            &mut state,
            &Msg::WindowUnfocused(iced::window::Id::unique()),
        );
        assert!(state.find.float_drag.is_none());
        assert_eq!(float_origin(&state), (480.0, 390.0));
    }

    #[test]
    fn literal_replacement_keeps_backslashes() {
        assert_eq!(template(r"\textbf", false), r"\\textbf");
        assert_eq!(template(r"\1", true), r"\1");
    }
}
