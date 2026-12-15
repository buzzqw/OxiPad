//! «Ricerca incrementale» (`ui/incremental_search.py` dell'upstream): barra
//! sopra la barra di stato, ricerca mentre si scrive.

use super::*;
use iced::widget::row;
use std::hash::{Hash, Hasher};

pub const FIELD: &str = "incremental-search";
/// Oltre, l'elenco non serve più a niente e costa a ogni tasto.
const LIMIT: usize = 10_000;

#[derive(Debug, Default)]
pub struct Bar {
    pub query: String,
    pub case: bool,
    pub regex: bool,
    pub word: bool,
    pub matches: Vec<(usize, usize)>,
    pub current: usize,
    pub invalid: bool,
    /// Documento e testo per cui valgono i risultati.
    seen: (Option<TabId>, u64),
    /// Angolo della barra flottante (trascinata dall'utente); `None`
    /// = ancoraggio predefinito centrato in alto.
    pub float_pos: Option<(f32, f32)>,
    /// Trascinamento in corso dalla maniglia (🔍 o spazio vuoto).
    pub float_drag: Option<IncDrag>,
}

/// Trascinamento della barra: scarto puntatore-angolo e partenza.
#[derive(Debug, Clone, Copy)]
pub struct IncDrag {
    pub grab: (f32, f32),
    pub start: (f32, f32),
}

/// Dimensioni e ancoraggio predefinito della barra flottante.
pub const BAR_W: f32 = 780.0;
pub const BAR_H: f32 = 38.0;
const BAR_TOP: f32 = 84.0;

fn clamp_bar(window: (f32, f32), pos: (f32, f32)) -> (f32, f32) {
    (
        pos.0.clamp(0.0, (window.0 - BAR_W).max(0.0)),
        pos.1.clamp(0.0, (window.1 - BAR_H).max(0.0)),
    )
}

fn float_origin(state: &State) -> (f32, f32) {
    let default = (((state.window_size.0 - BAR_W) / 2.0).max(0.0), BAR_TOP);
    let raw = state
        .incremental
        .as_ref()
        .and_then(|bar| bar.float_pos)
        .unwrap_or(default);
    clamp_bar(state.window_size, raw)
}

/// Segue il trascinamento dai `Msg::Pointer` globali (come gli altri
/// flottanti): rilascio = fine e salvataggio posizione nelle
/// impostazioni, perdita di fuoco = annullo alla partenza.
pub fn remember(state: &mut State, msg: &Msg) {
    match msg {
        Msg::Pointer(at) => {
            if let Some(bar) = &mut state.incremental
                && let Some(drag) = &bar.float_drag
            {
                let target = (at.x - drag.grab.0, at.y - drag.grab.1);
                bar.float_pos = Some(clamp_bar(state.window_size, target));
            }
        }
        Msg::PointerRelease => {
            let save = state.incremental.as_mut().and_then(|bar| {
                if bar.float_drag.take().is_some() {
                    bar.float_pos
                } else {
                    None
                }
            });
            if let Some(pos) = save {
                state.settings.set_incremental_pos(pos);
            }
        }
        Msg::WindowUnfocused(_) => {
            if let Some(bar) = &mut state.incremental
                && let Some(drag) = bar.float_drag.take()
            {
                bar.float_pos = Some(drag.start);
            }
        }
        _ => {}
    }
}

#[derive(Debug, Clone)]
pub enum Edit {
    Query(String),
    Case,
    Regex,
    Word,
    Next,
    Previous,
    Close,
    /// Pressione sulla maniglia: inizia il trascinamento (il punto
    /// si prende da `State::pointer_pos`).
    DragStart,
}

/// Le occorrenze secondo le tre opzioni della barra.
pub fn matches(
    text: &str,
    query: &str,
    case: bool,
    regex: bool,
    word: bool,
) -> Result<Vec<(usize, usize)>, ()> {
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let mut pattern = if regex {
        query.to_string()
    } else {
        regex::escape(query)
    };
    if word {
        pattern = format!(r"\b(?:{pattern})\b");
    }
    let pattern = regex::RegexBuilder::new(&pattern)
        .case_insensitive(!case)
        .multi_line(true)
        .build()
        .map_err(|_| ())?;
    Ok(pattern
        .find_iter(text)
        .filter(|found| !found.is_empty())
        .take(LIMIT)
        .map(|found| (found.start(), found.end()))
        .collect())
}

fn fingerprint(state: &State) -> (Option<TabId>, u64) {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    if let Some(editor) = state.active_editor() {
        editor.text().hash(&mut hasher);
    }
    (state.active(), hasher.finish())
}

/// Ricalcola le occorrenze; la selezione non si tocca.
fn search(state: &mut State) {
    let seen = fingerprint(state);
    let Some(bar) = &mut state.incremental else {
        return;
    };
    bar.seen = seen;
    let text = seen
        .0
        .and_then(|tab| state.documents.get(&tab))
        .map_or("", |editor| editor.text());
    let found = matches(text, &bar.query, bar.case, bar.regex, bar.word);
    bar.invalid = found.is_err();
    bar.matches = found.unwrap_or_default();
    bar.current = bar.current.min(bar.matches.len().saturating_sub(1));
    paint(state);
}

fn paint(state: &mut State) {
    let found: Vec<(u64, u64)> = state.incremental.as_ref().map_or_else(Vec::new, |bar| {
        bar.matches
            .iter()
            .map(|(from, to)| (*from as u64, *to as u64))
            .collect()
    });
    if let Some(editor) = state.active_editor_mut() {
        editor.set_find_highlights(found);
    }
}

/// Seleziona l'occorrenza `index`.
fn go(state: &mut State, index: usize) {
    let Some(bar) = &mut state.incremental else {
        return;
    };
    let Some(&(from, to)) = bar.matches.get(index) else {
        return;
    };
    bar.current = index;
    if let Some(editor) = state.active_editor_mut() {
        editor.set_selection(Selection {
            anchor: ByteOffset(from as u64),
            head: ByteOffset(to as u64),
        });
        editor.ensure_cursor_visible();
    }
}

/// Dopo una modifica o un cambio di scheda.
pub fn refresh(state: &mut State) {
    if state
        .incremental
        .as_ref()
        .is_some_and(|bar| bar.seen != fingerprint(state))
    {
        search(state);
    }
}

/// Mostra la barra, con la selezione su una riga come testo cercato.
pub fn open(state: &mut State) -> Task<Msg> {
    let selected = state
        .active_editor()
        .map(|editor| editor.selected_text().to_string())
        .filter(|text| !text.is_empty() && !text.contains('\n'));
    let bar = state.incremental.get_or_insert_with(Bar::default);
    if bar.float_pos.is_none() {
        bar.float_pos = state.settings.incremental_pos();
    }
    if let Some(selected) = selected {
        bar.query = selected;
    }
    state.set_editor_keyboard(false);
    search(state);
    jump(state);
    Task::batch([operation::focus(FIELD), operation::select_all(FIELD)])
}

/// Apre la barra per la ricerca rapida (Ctrl+F / campo toolbar): se è già
/// aperta la rifocalizza senza toccare query e occorrenza corrente.
pub fn open_for_quick_search(state: &mut State) -> Task<Msg> {
    if state.incremental.is_some() {
        state.set_editor_keyboard(false);
        return Task::batch([operation::focus(FIELD), operation::select_all(FIELD)]);
    }
    open(state)
}

/// Imposta la query della barra (campo toolbar): cerca mentre si digita,
/// come `Edit::Query`, aprendo la barra se serve.
pub fn set_query(state: &mut State, query: String) {
    state.incremental.get_or_insert_with(Bar::default).query = query;
    state.set_editor_keyboard(false);
    search(state);
    jump(state);
}

/// Passo avanti/indietro della ricerca rapida (pulsanti ◀/▶ della toolbar):
/// apre la barra se serve, poi scorre le sue occorrenze.
pub fn step(state: &mut State, forward: bool) -> Task<Msg> {
    let opened = if state.incremental.is_none() {
        Some(open(state))
    } else {
        None
    };
    update(state, if forward { Edit::Next } else { Edit::Previous });
    opened.unwrap_or_else(Task::none)
}

/// Come upstream: l'ultima occorrenza che inizia prima del cursore.
fn jump(state: &mut State) {
    let caret = state
        .active_editor()
        .map_or(0, |editor| editor.cursor().0 as usize);
    let index = state.incremental.as_ref().map_or(0, |bar| {
        bar.matches
            .partition_point(|(from, _)| *from < caret)
            .saturating_sub(1)
    });
    go(state, index);
}

pub fn close(state: &mut State) {
    state.incremental = None;
    if let Some(editor) = state.active_editor_mut() {
        editor.set_find_highlights(Vec::new());
    }
    state.set_editor_keyboard(true);
}

pub fn update(state: &mut State, edit: Edit) {
    let Some(bar) = &mut state.incremental else {
        return;
    };
    match edit {
        Edit::Query(query) => bar.query = query,
        Edit::Case => bar.case = !bar.case,
        Edit::Regex => bar.regex = !bar.regex,
        Edit::Word => bar.word = !bar.word,
        Edit::Next | Edit::Previous => {
            let total = bar.matches.len();
            if total > 0 {
                let step = if matches!(edit, Edit::Next) {
                    1
                } else {
                    total - 1
                };
                let index = (bar.current + step) % total;
                go(state, index);
            }
            return;
        }
        Edit::Close => {
            close(state);
            return;
        }
        Edit::DragStart => {
            let default = (((state.window_size.0 - BAR_W) / 2.0).max(0.0), BAR_TOP);
            let origin = clamp_bar(state.window_size, bar.float_pos.unwrap_or(default));
            bar.float_pos = Some(origin);
            let pointer = state.pointer_pos;
            bar.float_drag = Some(IncDrag {
                grab: (pointer.0 - origin.0, pointer.1 - origin.1),
                start: origin,
            });
            return;
        }
    }
    search(state);
    jump(state);
}

/// Avvolge un elemento della barra con un tooltip sopra di essa (la
/// barra sta in basso: sotto coprirebbe la barra di stato).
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

pub fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let Some(bar) = &state.incremental else {
        return Space::new().into();
    };
    let option = |on: bool, label: &str, edit: Edit, help: &str| {
        tip(
            c,
            dynamic_button(
                c,
                &format!("{} {label}", if on { "☑" } else { "☐" }),
                Msg::Incremental(edit),
            ),
            help,
        )
    };
    let count = if bar.invalid {
        "regex ✗".to_string()
    } else if bar.query.is_empty() {
        String::new()
    } else if bar.matches.is_empty() {
        "nessuno".to_string()
    } else {
        format!("{} / {}", bar.current + 1, bar.matches.len())
    };
    let wrong = bar.invalid || (!bar.query.is_empty() && bar.matches.is_empty());
    let bar_box = container(
        row![
            tip(
                c,
                mouse_area(
                    container(text("🔍").size(12)).padding(Padding::from([3.0, 6.0])),
                )
                .on_press(Msg::Incremental(Edit::DragStart))
                .into(),
                "Trascina per spostare la barra di ricerca dove vuoi sullo schermo; la posizione viene ricordata.",
            ),
            tip(
                c,
                text_input(
                    "Ricerca incrementale…  (F3 succ.  Shift+F3 prec.  Esc chiudi)",
                    &bar.query
                )
                .id(FIELD)
                .style(qt_line_edit_style(c))
                .on_input(|query| Msg::Incremental(Edit::Query(query)))
                .on_submit(Msg::Incremental(Edit::Next))
                .size(12)
                .padding(Padding::from([3.0, 8.0]))
                .into(),
                "Cerca mentre digiti nel documento attivo e seleziona subito l'occorrenza in prossimità del cursore: Invio o F3 passa alla successiva, Shift+F3 torna alla precedente, Esc chiude la barra e restituisce il focus all'editor.",
            ),
            text(count)
                .size(12)
                .width(Length::Fixed(80.0))
                .color(if wrong {
                    Color::from_rgb8(0xcc, 0x33, 0x33)
                } else {
                    c.text
                }),
            option(
                bar.case,
                "Aa",
                Edit::Case,
                "Distingue maiuscole e minuscole nel confronto: con l'opzione attiva «Uno» non corrisponde a «uno», e le occorrenze evidenziate si ricalcolano subito.",
            ),
            option(
                bar.regex,
                ".*",
                Edit::Regex,
                "Interpreta il testo come espressione regolare (per esempio «u.o» o «\\d+») invece di cercarlo alla lettera: un pattern non valido è segnalato in rosso accanto al contatore.",
            ),
            option(
                bar.word,
                "\\b",
                Edit::Word,
                "Accetta solo parole intere: «uno» trova la parola «uno» ma non le occorrenze dentro «unone» o simili.",
            ),
            tip(
                c,
                dynamic_button(c, "▲", Msg::Incremental(Edit::Previous)),
                "Seleziona l'occorrenza precedente rispetto a quella corrente e la porta in vista, risalendo verso l'inizio del documento (alla fine ricomincia dall'ultima). Scorciatoia: Shift+F3.",
            ),
            tip(
                c,
                dynamic_button(c, "▼", Msg::Incremental(Edit::Next)),
                "Seleziona l'occorrenza successiva a quella corrente e la porta in vista, scendendo verso la fine del documento (alla fine ricomincia dalla prima). Scorciatoie: F3, oppure Invio nel campo di ricerca.",
            ),
            tip(
                c,
                dynamic_button(c, "✕", Msg::Incremental(Edit::Close)),
                "Nasconde la barra, rimuove le evidenziazioni delle occorrenze e restituisce il focus all'editor, lasciando la selezione sull'ultima occorrenza raggiunta. Scorciatoia: Esc.",
            ),
            // Spazio vuoto a destra della «✕»: altra maniglia di trascinamento.
            mouse_area(Space::new().width(Length::Fill).height(Length::Fixed(20.0)))
                .on_press(Msg::Incremental(Edit::DragStart)),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center),
    )
    .padding(Padding::from([3.0, 6.0]))
    .width(Length::Fixed(BAR_W))
    .style(move |_| container::Style {
        background: Some(Background::Color(c.panel_alt)),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    });
    // Overlay flottante sopra l'editor (niente più striscia ancorata in
    // colonna): i clic sulla barra non arrivano all'editor sotto.
    let hover = mouse_area(bar_box).on_press(Msg::Nothing);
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
    fn options_change_what_matches() {
        let text = "Uno uno unone u.o";
        let found = |query, case, regex, word| {
            matches(text, query, case, regex, word)
                .unwrap()
                .iter()
                .map(|(from, _)| *from)
                .collect::<Vec<_>>()
        };
        assert_eq!(found("uno", false, false, false), [0, 4, 8]);
        assert_eq!(found("uno", true, false, false), [4, 8]);
        assert_eq!(found("uno", false, false, true), [0, 4]);
        assert_eq!(found("u.o", false, false, false), [14]);
        assert_eq!(found("u.o", false, true, false), [0, 4, 8, 14]);
        assert!(found("", false, false, false).is_empty());
        assert!(matches(text, "(", false, true, false).is_err());
    }
}
