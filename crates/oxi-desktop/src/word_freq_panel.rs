//! Pannello inferiore «Frequenza» (scheda 9): frequenza delle parole del
//! documento (o della selezione) come tabella parola | occorrenze,
//! ordinabile e filtrabile; click su una parola la evidenzia/seleziona
//! nel documento. I conteggi sono calcolati una sola volta all'apertura
//! (stato in `State`); la lista è virtualizzata, così un documento da
//! 3 MB resta fluido. Sostituisce l'info dialog «Frequenza parole».

use std::collections::HashMap;

use iced::widget::{column, row};

use super::*;

pub const TAB: usize = 9;
pub const PANEL: u8 = 20;
const MIN_HEIGHT: u16 = 200;
const ROW_H: f32 = 20.0;
const LIST_ID: &str = "oxipad-word-freq-list";
/// Tetto alle evidenziazioni impostate nell'editor.
const HIGHLIGHT_MAX: usize = 5000;

#[derive(Debug, Clone)]
pub enum Edit {
    Open,
    Refresh,
    Filter(String),
    /// `true` = per occorrenze (desc), `false` = alfabetico.
    SortByCount(bool),
    Activate(String),
    Scroll(f32, f32),
}

#[derive(Debug)]
pub struct WordFreq {
    pub loaded: bool,
    /// (parola minuscola, occorrenze), ordinate per conteggio desc.
    pub entries: Vec<(String, usize)>,
    /// Indici in `entries` dopo filtro+ordinamento, ricalcolati solo al
    /// cambio di filtro/ordinamento/dati (mai per frame).
    pub visible: Vec<usize>,
    pub total_words: usize,
    pub filter: String,
    pub by_count: bool,
    pub selected: Option<String>,
    /// Scheda e intervallo byte (nel documento) su cui valgono i conteggi
    /// (selezione all'apertura, altrimenti l'intero documento).
    pub tab: Option<TabId>,
    pub scope: Option<(usize, usize)>,
    pub from_selection: bool,
    pub scroll: f32,
    pub view_h: f32,
}

impl Default for WordFreq {
    fn default() -> Self {
        Self {
            loaded: false,
            entries: Vec::new(),
            visible: Vec::new(),
            total_words: 0,
            filter: String::new(),
            by_count: true,
            selected: None,
            tab: None,
            scope: None,
            from_selection: false,
            scroll: 0.0,
            view_h: 0.0,
        }
    }
}

/// Tokenizza come il vecchio `tools::word_frequency` (alfanumerici e
/// apostrofo, minuscole) e conta: `(voci per conteggio desc, totale)`.
pub fn count_words(text: &str) -> (Vec<(String, usize)>, usize) {
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut current = String::new();
    let mut total = 0usize;
    let flush = |counts: &mut HashMap<String, usize>, current: &mut String, total: &mut usize| {
        if !current.is_empty() {
            *counts.entry(current.to_lowercase()).or_insert(0) += 1;
            *total += 1;
            current.clear();
        }
    };
    for c in text.chars() {
        if c.is_alphanumeric() || c == '\'' {
            current.push(c);
        } else {
            flush(&mut counts, &mut current, &mut total);
        }
    }
    flush(&mut counts, &mut current, &mut total);
    let mut entries: Vec<(String, usize)> = counts.into_iter().collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    (entries, total)
}

/// Byte range di ogni token uguale a `word` (minuscola) in `text`.
pub fn occurrences(text: &str, word: &str) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut start: Option<usize> = None;
    let mut token = String::new();
    let close = |found: &mut Vec<(usize, usize)>,
                 token: &mut String,
                 start: &mut Option<usize>,
                 end: usize| {
        if let Some(begin) = start.take()
            && token == word
        {
            found.push((begin, end));
        }
        token.clear();
    };
    for (at, c) in text.char_indices() {
        if c.is_alphanumeric() || c == '\'' {
            if start.is_none() {
                start = Some(at);
            }
            token.extend(c.to_lowercase());
        } else {
            close(&mut found, &mut token, &mut start, at);
        }
    }
    close(&mut found, &mut token, &mut start, text.len());
    found
}

/// Indici visibili dopo filtro e ordinamento scelto.
pub fn visible_indices(entries: &[(String, usize)], filter: &str, by_count: bool) -> Vec<usize> {
    let needle = filter.trim().to_lowercase();
    let mut visible: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, (word, _))| needle.is_empty() || word.contains(&needle))
        .map(|(index, _)| index)
        .collect();
    if by_count {
        visible.sort_by(|&a, &b| {
            entries[b]
                .1
                .cmp(&entries[a].1)
                .then_with(|| entries[a].0.cmp(&entries[b].0))
        });
    } else {
        visible.sort_by(|&a, &b| entries[a].0.cmp(&entries[b].0));
    }
    visible
}

fn rebuild_visible(freq: &mut WordFreq) {
    freq.visible = visible_indices(&freq.entries, &freq.filter, freq.by_count);
}

/// Ricalcola i conteggi dal documento/selezione attivi. Una sola volta
/// all'apertura (o su «Aggiorna»): la vista usa solo `visible`.
fn recompute(state: &mut State) -> bool {
    let Some(tab) = state.active() else {
        state.status = "Nessun documento attivo".to_string();
        return false;
    };
    let Some(editor) = state.documents.get(&tab) else {
        state.status = "Nessun documento attivo".to_string();
        return false;
    };
    let text = editor.text();
    let sel = editor.selection();
    let (a, b) = (
        (sel.anchor.0 as usize).min(sel.head.0 as usize),
        (sel.anchor.0 as usize).max(sel.head.0 as usize),
    );
    let (source, from_selection) =
        if a != b && b <= text.len() && text.is_char_boundary(a) && text.is_char_boundary(b) {
            (&text[a..b], true)
        } else {
            (text, false)
        };
    let scope = if from_selection {
        Some((a, b))
    } else {
        Some((0, text.len()))
    };
    let (entries, total) = count_words(source);
    let freq = &mut state.word_freq;
    freq.entries = entries;
    freq.total_words = total;
    freq.tab = Some(tab);
    freq.scope = scope;
    freq.from_selection = from_selection;
    freq.selected = None;
    freq.scroll = 0.0;
    rebuild_visible(freq);
    true
}

fn show(state: &mut State) {
    state.word_freq.loaded = true;
    ensure_dock_layout(state);
    state.panels.activate_panel(PANEL);
    state.panels.bottom_height = state.panels.bottom_height.max(MIN_HEIGHT);
}

/// Azione di menu: apre (ricalcolando) o chiude il pannello.
pub fn toggle(state: &mut State) {
    if state.panels.panel_open(PANEL) {
        state.panels.set_panel(PANEL, false);
        if !state.panels.has_dock_layout() && state.panels.bottom_tab == TAB {
            state.panels.bottom_open = false;
        }
        if let Some(editor) = state.active_editor_mut() {
            editor.set_find_highlights(Vec::new());
        }
        state.set_editor_keyboard(true);
        return;
    }
    if recompute(state) {
        show(state);
    }
}

fn open(state: &mut State) {
    if !state.word_freq.loaded && !recompute(state) {
        return;
    }
    show(state);
}

fn activate(state: &mut State, word: String) {
    let tab = state
        .word_freq
        .tab
        .filter(|tab| state.documents.contains_key(tab))
        .or_else(|| state.active());
    let Some(tab) = tab else {
        return;
    };
    if state.active() != Some(tab) {
        let _ = crate::update(state, Msg::Tab(tab));
    }
    let scope = state.word_freq.scope.unwrap_or((0, usize::MAX));
    let Some(editor) = state.documents.get_mut(&tab) else {
        return;
    };
    let text = editor.text();
    let (lo, hi) = (scope.0.min(text.len()), scope.1.min(text.len()));
    let slice = if lo <= hi && text.is_char_boundary(lo) && text.is_char_boundary(hi) {
        &text[lo..hi]
    } else {
        text
    };
    let base = if slice.as_ptr() == text.as_ptr() {
        0
    } else {
        lo
    };
    let hits: Vec<(u64, u64)> = occurrences(slice, &word)
        .into_iter()
        .map(|(s, e)| ((base + s) as u64, (base + e) as u64))
        .collect();
    if hits.is_empty() {
        state.word_freq.selected = None;
        state.status = format!("«{word}» non trovata nel documento");
        return;
    }
    state.word_freq.selected = Some(word.clone());
    editor.set_find_highlights(hits.iter().take(HIGHLIGHT_MAX).copied().collect());
    editor.set_selection(Selection {
        anchor: ByteOffset(hits[0].0),
        head: ByteOffset(hits[0].1),
    });
    editor.ensure_cursor_visible();
    state.status = format!("«{word}»: {} occorrenze, prima selezionata", hits.len());
    state.set_editor_keyboard(true);
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Open => open(state),
        Edit::Refresh => {
            if recompute(state) {
                show(state);
            }
        }
        Edit::Filter(value) => {
            state.word_freq.filter = value;
            rebuild_visible(&mut state.word_freq);
        }
        Edit::SortByCount(by_count) => {
            state.word_freq.by_count = by_count;
            rebuild_visible(&mut state.word_freq);
        }
        Edit::Scroll(y, h) => {
            state.word_freq.scroll = y;
            state.word_freq.view_h = h;
        }
        Edit::Activate(word) => activate(state, word),
    }
    Task::none()
}

pub fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let freq = &state.word_freq;
    if !freq.loaded {
        return container(
            iced::widget::tooltip(
                iced::widget::button(text("Apri frequenza".to_string()).size(12).color(c.text))
                    .on_press(Msg::WordFreq(Edit::Open))
                    .padding(Padding::from([3.0, 8.0]))
                    .style(chrome_button_style(c, 4.0)),
                menu_view::tooltip_box(
                    "Conta le parole del documento attivo (o solo della selezione, se hai \
                 selezionato del testo) e apre la tabella parola → occorrenze.",
                    c.panel_alt,
                    c.border,
                    c.text,
                ),
                iced::widget::tooltip::Position::Top,
            )
            .delay(std::time::Duration::from_millis(500))
            .gap(4),
        )
        .center(Length::Fill)
        .into();
    }
    let scope = if freq.from_selection {
        "selezione"
    } else {
        "documento"
    };
    let top = row![
        iced::widget::tooltip(
            text_input("Filtra parole…", &freq.filter)
                .style(qt_line_edit_style(c))
                .on_input(|v| Msg::WordFreq(Edit::Filter(v)))
                .size(12)
                .width(Length::Fill)
                .padding(Padding::from([3.0, 8.0])),
            menu_view::tooltip_box(
                "Mostra solo le parole che contengono il testo digitato, senza \
                 distinguere maiuscole e minuscole; i conteggi restano quelli \
                 calcolati all'apertura o all'ultimo aggiornamento.",
                c.panel_alt,
                c.border,
                c.text,
            ),
            iced::widget::tooltip::Position::Top,
        )
        .delay(std::time::Duration::from_millis(500))
        .gap(4),
        iced::widget::tooltip(
            iced::widget::button(
                text(if freq.by_count {
                    "Occorrenze ↓"
                } else {
                    "Occorrenze"
                })
                .size(12)
                .color(c.text)
            )
            .on_press(Msg::WordFreq(Edit::SortByCount(true)))
            .padding(Padding::from([3.0, 8.0]))
            .style(chrome_button_style(c, 4.0)),
            menu_view::tooltip_box(
                "Riordina la tabella partendo dalla parola più frequente; a parità di \
                 occorrenze, in ordine alfabetico. La freccia ↓ segna l'ordinamento attivo.",
                c.panel_alt,
                c.border,
                c.text,
            ),
            iced::widget::tooltip::Position::Top,
        )
        .delay(std::time::Duration::from_millis(500))
        .gap(4),
        iced::widget::tooltip(
            iced::widget::button(
                text(if freq.by_count {
                    "Parola"
                } else {
                    "Parola ↓"
                })
                .size(12)
                .color(c.text)
            )
            .on_press(Msg::WordFreq(Edit::SortByCount(false)))
            .padding(Padding::from([3.0, 8.0]))
            .style(chrome_button_style(c, 4.0)),
            menu_view::tooltip_box(
                "Riordina la tabella in ordine alfabetico delle parole, ignorando \
                 quante volte compaiono nel testo. La freccia ↓ segna l'ordinamento attivo.",
                c.panel_alt,
                c.border,
                c.text,
            ),
            iced::widget::tooltip::Position::Top,
        )
        .delay(std::time::Duration::from_millis(500))
        .gap(4),
        iced::widget::tooltip(
            iced::widget::button(text("↻").size(12).color(c.text))
                .on_press(Msg::WordFreq(Edit::Refresh))
                .padding(Padding::from([3.0, 8.0]))
                .style(chrome_button_style(c, 4.0)),
            menu_view::tooltip_box(
                "Ricalcola i conteggi dal documento attivo (o solo dalla selezione \
                 corrente, se hai del testo selezionato) e azzera la selezione nella \
                 tabella; filtro e ordinamento scelti restano.",
                c.panel_alt,
                c.border,
                c.text,
            ),
            iced::widget::tooltip::Position::Top,
        )
        .delay(std::time::Duration::from_millis(500))
        .gap(4),
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center);
    let info = text(format!(
        "{} parole totali — {} uniche ({scope}) — {} in vista",
        freq.total_words,
        freq.entries.len(),
        freq.visible.len()
    ))
    .size(11)
    .color(c.text_dim);
    let header = row![
        text("Parola")
            .size(11)
            .color(c.text_dim)
            .width(Length::Fill),
        text("Occorrenze").size(11).color(c.text_dim),
    ]
    .spacing(8)
    .padding(Padding::from([2.0, 8.0]));
    // Lista virtualizzata: solo la finestra visibile diventa widget.
    let total = freq.visible.len();
    let first = ((freq.scroll / ROW_H).floor().max(0.0) as usize).min(total);
    let shown = ((freq.view_h.max(400.0) / ROW_H).ceil() as usize + 2).min(total - first);
    let mut list = column![Space::new().height(Length::Fixed(first as f32 * ROW_H))].spacing(0);
    for &index in &freq.visible[first..first + shown] {
        let (word, count) = &freq.entries[index];
        let selected = freq.selected.as_deref() == Some(word.as_str());
        let tip = if freq.from_selection {
            format!(
                "Evidenzia tutte le «{word}» nella selezione conteggiata ({count} \
                 occorrenze) e seleziona la prima, portando il cursore su di essa."
            )
        } else {
            format!(
                "Evidenzia tutte le «{word}» nel documento ({count} occorrenze) e \
                 seleziona la prima, portando il cursore su di essa."
            )
        };
        list = list.push(
            iced::widget::tooltip(
                mouse_area(
                    container(
                        row![
                            text(word.clone())
                                .size(12)
                                .font(Font::MONOSPACE)
                                .color(c.text)
                                .width(Length::Fill),
                            text(format!("{count}"))
                                .size(12)
                                .font(Font::MONOSPACE)
                                .color(c.text_dim),
                        ]
                        .spacing(8),
                    )
                    .height(Length::Fixed(ROW_H))
                    .width(Length::Fill)
                    .padding(Padding::from([0.0, 8.0]))
                    .clip(true)
                    .style(move |_| container::Style {
                        background: selected.then_some(Background::Color(c.panel_alt)),
                        ..Default::default()
                    }),
                )
                .on_press(Msg::WordFreq(Edit::Activate(word.clone())))
                .interaction(iced::mouse::Interaction::Pointer),
                menu_view::tooltip_box(&tip, c.panel_alt, c.border, c.text),
                iced::widget::tooltip::Position::Top,
            )
            .delay(std::time::Duration::from_millis(500))
            .gap(4),
        );
    }
    if total == 0 {
        list = list.push(
            container(
                text(if freq.entries.is_empty() {
                    "Nessuna parola trovata."
                } else {
                    "Nessuna parola corrisponde al filtro."
                })
                .size(11)
                .color(c.text_dim),
            )
            .padding(Padding::from([4.0, 8.0])),
        );
    }
    list = list.push(Space::new().height(Length::Fixed((total - first - shown) as f32 * ROW_H)));
    column![
        top,
        header,
        scrollable(list.width(Length::Fill))
            .id(LIST_ID)
            .on_scroll(|v| Msg::WordFreq(Edit::Scroll(v.absolute_offset().y, v.bounds().height,)))
            .height(Length::Fill),
        container(info).padding(Padding::from([2.0, 8.0])),
    ]
    .spacing(4)
    .padding(6)
    .height(Length::Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_words_case_insensitive() {
        let (entries, total) = count_words("Uno due uno, UNO! due tre?");
        assert_eq!(total, 6);
        assert_eq!(
            entries,
            vec![
                ("uno".to_string(), 3),
                ("due".to_string(), 2),
                ("tre".to_string(), 1),
            ]
        );
        assert_eq!(count_words(""), (Vec::new(), 0));
    }

    #[test]
    fn occurrences_find_all_token_boundaries() {
        let hits = occurrences("uno due UNO unodiuno uno.", "uno");
        let texts: Vec<&str> = hits
            .iter()
            .map(|&(s, e)| &"uno due UNO unodiuno uno."[s..e])
            .collect();
        assert_eq!(texts, vec!["uno", "UNO", "uno"]);
        assert!(occurrences("niente qui", "uno").is_empty());
    }

    #[test]
    fn visible_filter_and_sort() {
        let entries = vec![
            ("banana".to_string(), 5),
            ("uva".to_string(), 2),
            ("ananas".to_string(), 9),
        ];
        // Per conteggio desc: ananas, banana, uva.
        assert_eq!(visible_indices(&entries, "", true), vec![2, 0, 1]);
        // Alfabetico.
        assert_eq!(visible_indices(&entries, "", false), vec![2, 0, 1]);
        // Filtro "an": ananas, banana (per conteggio).
        assert_eq!(visible_indices(&entries, "an", true), vec![2, 0]);
        assert_eq!(visible_indices(&entries, "AN", false), vec![2, 0]);
    }

    #[test]
    fn toggle_computes_counts_once_and_click_selects_first() {
        use crate::menu_audit::{Doc, Env, fresh, set_text};
        let env = Env::new("word-freq");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        set_text(&mut state, "uno due uno tre due uno");
        toggle(&mut state);
        assert!(state.word_freq.loaded);
        assert!(state.panels.panel_open(PANEL));
        assert_eq!(state.word_freq.total_words, 6);
        assert_eq!(state.word_freq.entries[0], ("uno".to_string(), 3));
        // Secondo click chiude senza ricalcolare/riaprire.
        toggle(&mut state);
        assert!(!state.panels.panel_open(PANEL));
        // Click sulla parola: seleziona la prima occorrenza.
        toggle(&mut state);
        let _ = update(&mut state, Edit::Activate("due".to_string()));
        let sel = state.active_editor().unwrap().selection();
        let text = state.active_editor().unwrap().text().to_string();
        assert_eq!(&text[sel.anchor.0 as usize..sel.head.0 as usize], "due");
        assert_eq!(state.word_freq.selected.as_deref(), Some("due"));
    }
}
