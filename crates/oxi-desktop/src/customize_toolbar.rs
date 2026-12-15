//! «Personalizza barra degli strumenti» come nell'upstream
//! (`ui/customize_toolbar_dialog.py`): due elenchi, ricerca, ordinamento,
//! separatori, ripristino, OK/Annulla.

use crate::menu::{self, Action};
use crate::{Msg, State, text, text_input};
use iced::widget::{Space, column, container, mouse_area, row, scrollable};
use iced::{Background, Border, Element, Length, Padding};
use std::collections::{BTreeMap, HashMap};

pub(crate) const SEPARATOR: &str = "|";

/// Un'azione che può stare nella barra.
#[derive(Debug, Clone)]
pub(crate) struct Choice {
    pub key: String,
    pub label: String,
    /// Suggerimento del pulsante nella barra.
    pub tip: String,
    pub action: Action,
}

/// Menu e chiavi esportati dall'upstream (`tools/npq_export.py`).
const UPSTREAM: &str = include_str!("../../../fixtures/ui/npq_menu.tsv");

fn normalized(path: &str) -> String {
    path.split('›')
        .map(|part| part.trim().trim_end_matches(['.', '…', ' ']).to_lowercase())
        .collect::<Vec<_>>()
        .join("›")
}

/// Tutte le azioni del programma, con le chiavi dell'upstream dove esistono,
/// ordinate per chiave.
pub(crate) fn catalog(menus: &[menu::Menu]) -> Vec<Choice> {
    // Letta una volta: prima la tabella si rileggeva a ogni chiamata.
    static KEYS: std::sync::LazyLock<HashMap<String, &'static str>> =
        std::sync::LazyLock::new(|| {
            UPSTREAM
                .lines()
                .filter_map(|line| {
                    let mut columns = line.split('\t');
                    let path = columns.next()?;
                    let key = columns.next().filter(|key| !key.is_empty())?;
                    Some((normalized(path), key))
                })
                .collect()
        });
    let keys = &*KEYS;
    let mut found: BTreeMap<String, Choice> = BTreeMap::new();
    for item in crate::toolbars::toolbar_items() {
        found.insert(
            item.key.to_string(),
            Choice {
                key: item.key.to_string(),
                label: item.label.to_string(),
                tip: item.label.to_string(),
                action: item.action,
            },
        );
    }
    for (path, entry) in menu::leaves(menus) {
        let menu::Entry::Item { label, action, .. } = entry else {
            continue;
        };
        let upstream = keys.get(&normalized(&path)).copied();
        // Le aggiunte di OxiPad valgono se sono comandi fissi: niente voci
        // che dipendono da file, schede o plugin del momento. I plugin
        // esterni non entrano mai nel catalogo (chiamata dinamica).
        if matches!(action, Action::Plugin(..)) {
            continue;
        }
        if upstream.is_none() && format!("{action:?}").contains('(') {
            continue;
        }
        let label = label.trim_end_matches(['.', '…', ' ']).to_string();
        let same = found.values_mut().find(|choice| choice.action == *action);
        if let Some(choice) = same {
            // Il testo è quello del menu, come nell'upstream.
            choice.label = label;
            continue;
        }
        let key = if matches!(action, Action::BuildProfileAuto) {
            // Il percorso del menu contiene il profilo attivo (cambia a
            // ogni scelta): la chiave del pulsante deve restare stabile.
            "oxipad.action.build_profile_auto".to_string()
        } else {
            upstream.map_or_else(|| path.clone(), str::to_string)
        };
        found.entry(key.clone()).or_insert(Choice {
            key,
            tip: label.clone(),
            label,
            action: action.clone(),
        });
    }
    found.into_values().collect()
}

/// Lo stato del dialogo: le modifiche valgono solo con «OK».
#[derive(Debug, Clone, Default)]
pub(crate) struct Dialog {
    pub items: Vec<String>,
    pub query: String,
    pub available: Option<String>,
    pub current: Option<usize>,
    pub dragging: bool,
}

impl Dialog {
    pub(crate) fn new(items: Vec<String>) -> Self {
        Self {
            items,
            ..Self::default()
        }
    }
    /// Inserisce l'azione scelta a sinistra dopo la riga selezionata.
    pub(crate) fn add(&mut self) {
        let Some(key) = self.available.take() else {
            return;
        };
        self.insert(key);
    }

    fn insert(&mut self, key: String) {
        let at = self
            .current
            .map_or(self.items.len(), |row| (row + 1).min(self.items.len()));
        self.items.insert(at, key);
        self.current = Some(at);
    }

    pub(crate) fn remove(&mut self) {
        if let Some(row) = self.current.filter(|&row| row < self.items.len()) {
            self.items.remove(row);
            self.current = (!self.items.is_empty()).then(|| row.min(self.items.len() - 1));
        }
    }

    pub(crate) fn shift(&mut self, down: bool) {
        let Some(row) = self.current else { return };
        let target = if down { row + 1 } else { row.wrapping_sub(1) };
        if row < self.items.len() && target < self.items.len() {
            self.items.swap(row, target);
            self.current = Some(target);
        }
    }

    pub(crate) fn separator(&mut self) {
        self.insert(SEPARATOR.to_string());
    }

    /// Trascinamento: la riga presa segue il puntatore.
    pub(crate) fn drag_to(&mut self, index: usize) {
        if let Some(from) = self.current
            && self.dragging
            && from < self.items.len()
            && index < self.items.len()
        {
            let item = self.items.remove(from);
            self.items.insert(index, item);
            self.current = Some(index);
        }
    }

    /// Senza separatori doppi, iniziali o finali.
    pub(crate) fn cleaned(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for key in &self.items {
            if key == SEPARATOR && out.last().is_none_or(|last| last == SEPARATOR) {
                continue;
            }
            out.push(key.clone());
        }
        if out.last().is_some_and(|last| last == SEPARATOR) {
            out.pop();
        }
        out
    }
}

/// Comandi del dialogo.
#[derive(Debug, Clone)]
pub(crate) enum Edit {
    Search(String),
    PickAvailable(String),
    AddKey(String),
    Add,
    Remove,
    Press(usize),
    Enter(usize),
    Up,
    Down,
    Separator,
    Reset,
    Ok,
    Cancel,
}

pub(crate) fn update(state: &mut State, edit: Edit) {
    let Some(mut dialog) = state.toolbar_dialog.take() else {
        return;
    };
    match edit {
        Edit::Search(query) => dialog.query = query,
        Edit::PickAvailable(key) => dialog.available = Some(key),
        Edit::AddKey(key) => {
            dialog.available = Some(key);
            dialog.add();
        }
        Edit::Add => dialog.add(),
        Edit::Remove => dialog.remove(),
        Edit::Press(row) => {
            dialog.current = Some(row);
            dialog.dragging = true;
        }
        Edit::Enter(row) => dialog.drag_to(row),
        Edit::Up => dialog.shift(false),
        Edit::Down => dialog.shift(true),
        Edit::Separator => dialog.separator(),
        Edit::Reset => {
            dialog = Dialog {
                query: dialog.query,
                ..Dialog::new(crate::toolbars::default_toolbar_items())
            };
        }
        Edit::Ok => {
            state.settings.set_toolbar_items(&dialog.cleaned());
            state.set_editor_keyboard(true);
            return;
        }
        Edit::Cancel => {
            state.set_editor_keyboard(true);
            return;
        }
    }
    state.toolbar_dialog = Some(dialog);
}

const LIST_HEIGHT: f32 = 340.0;

pub(crate) fn overlay(state: &State) -> Element<'_, Msg> {
    let Some(dialog) = &state.toolbar_dialog else {
        return Space::new().into();
    };
    let c = crate::chrome(state);
    let dark = state.settings.is_dark();
    // Dal registro (A-05): chiavi uguali in ogni lingua, etichette tradotte.
    let registry = state.registry();
    let choices = registry.toolbar();
    let row_of = move |label: Element<'static, Msg>, selected: bool| {
        container(label)
            .width(Length::Fill)
            .padding(Padding::from([3.0, 8.0]))
            .style(move |_| container::Style {
                background: selected
                    .then(|| Background::Color(iced::Color::from_rgba8(0x30, 0x8c, 0xc6, 0.55))),
                ..Default::default()
            })
    };
    let icon_keys: HashMap<String, &'static str> = choices
        .iter()
        .filter_map(|choice| {
            crate::icons::for_action(&choice.action).map(|icon| (choice.key.clone(), icon))
        })
        .collect();
    let line = |key: &str, label: &str| -> Element<'static, Msg> {
        let glyph: Element<'static, Msg> = icon_keys
            .get(key)
            .and_then(|name| crate::icons::view(name, 14.0, c.text))
            .unwrap_or_else(|| Space::new().width(Length::Fixed(14.0)).into());
        row![glyph, text(label.to_string()).size(13).color(c.text)]
            .spacing(8)
            .align_y(iced::Alignment::Center)
            .into()
    };

    let query = dialog.query.trim().to_lowercase();
    let mut available = column![];
    for choice in choices {
        if dialog.items.contains(&choice.key) || !choice.label.to_lowercase().contains(&query) {
            continue;
        }
        let selected = dialog.available.as_deref() == Some(choice.key.as_str());
        available = available.push(
            mouse_area(row_of(line(&choice.key, &choice.label), selected))
                .on_press(Msg::ToolbarEdit(Edit::PickAvailable(choice.key.clone())))
                .on_double_click(Msg::ToolbarEdit(Edit::AddKey(choice.key.clone()))),
        );
    }
    let mut current = column![];
    for (index, key) in dialog.items.iter().enumerate() {
        let label: Element<'static, Msg> = if key == SEPARATOR {
            text("─────── Separatore ───────")
                .size(13)
                .color(c.text_dim)
                .into()
        } else {
            let name = choices
                .iter()
                .find(|choice| choice.key == *key)
                .map_or(key.as_str(), |choice| choice.label.as_str());
            line(key, name)
        };
        current = current.push(
            mouse_area(row_of(label, dialog.current == Some(index)))
                .on_press(Msg::ToolbarEdit(Edit::Press(index)))
                .on_enter(Msg::ToolbarEdit(Edit::Enter(index))),
        );
    }
    let list = |rows: iced::widget::Column<'static, Msg>| {
        container(scrollable(rows).height(Length::Fixed(LIST_HEIGHT)))
            .width(Length::Fill)
            .padding(2)
            .style(move |_| container::Style {
                border: Border {
                    color: c.border,
                    width: 1.0,
                    radius: 4.0.into(),
                },
                ..Default::default()
            })
    };
    let button = move |label: &'static str, edit: Edit| {
        crate::settings_button(c, label, Msg::ToolbarEdit(edit))
    };
    let search = text_input("Cerca…", &dialog.query)
        .style(crate::qt_line_edit_style(c))
        .on_input(|value| Msg::ToolbarEdit(Edit::Search(value)))
        .size(13);
    let columns = row![
        column![
            text("Azioni disponibili").size(13).color(c.text),
            search,
            list(available),
        ]
        .spacing(6)
        .width(Length::FillPortion(1)),
        column![
            Space::new().height(Length::Fixed(150.0)),
            button("→", Edit::Add),
            button("←", Edit::Remove),
        ]
        .spacing(4),
        column![
            text("Toolbar corrente").size(13).color(c.text),
            list(current),
            row![
                button("Su", Edit::Up),
                button("Giù", Edit::Down),
                button("+ Separatore", Edit::Separator),
                button("Rimuovi", Edit::Remove),
            ]
            .spacing(4),
        ]
        .spacing(6)
        .width(Length::FillPortion(1)),
    ]
    .spacing(8);
    let footer = row![
        button("Ripristina default", Edit::Reset),
        Space::new().width(Length::Fill),
        button("OK", Edit::Ok),
        button("Annulla", Edit::Cancel),
    ]
    .spacing(8);
    let panel = container(
        column![
            text("Personalizza barra degli strumenti")
                .size(16)
                .color(c.text),
            columns,
            footer,
        ]
        .spacing(10),
    )
    .width(Length::Fixed(720.0))
    .padding(Padding::from(14))
    .style(move |_| crate::overlay_style(c, dark));
    // Modale: lo sfondo assorbe i clic.
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center),
    )
    .on_press(Msg::Nothing)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dialog(items: &[&str]) -> Dialog {
        Dialog::new(items.iter().map(|s| (*s).to_string()).collect())
    }

    #[test]
    fn add_goes_after_the_selected_row() {
        let mut d = dialog(&["new", "open"]);
        d.available = Some("find".into());
        d.add();
        assert_eq!(d.items, ["new", "open", "find"]);
        d.current = Some(0);
        d.available = Some("save".into());
        d.add();
        assert_eq!(d.items, ["new", "save", "open", "find"]);
        assert_eq!((d.current, d.available), (Some(1), None));
    }

    #[test]
    fn remove_move_separate_and_drag() {
        let mut d = dialog(&["a", "b", "c"]);
        d.current = Some(0);
        d.shift(false);
        assert_eq!(d.items, ["a", "b", "c"]);
        d.shift(true);
        assert_eq!(
            (d.items.clone(), d.current),
            (vec!["b".into(), "a".into(), "c".into()], Some(1))
        );
        d.separator();
        assert_eq!(d.items, ["b", "a", "|", "c"]);
        d.remove();
        assert_eq!(d.items, ["b", "a", "c"]);
        d.current = Some(2);
        d.dragging = true;
        d.drag_to(0);
        assert_eq!(
            (d.items.clone(), d.current),
            (vec!["c".into(), "b".into(), "a".into()], Some(0))
        );
    }

    #[test]
    fn ok_drops_double_and_outer_separators() {
        let d = dialog(&["|", "a", "|", "|", "b", "|"]);
        assert_eq!(d.cleaned(), ["a", "|", "b"]);
    }

    #[test]
    fn the_catalog_covers_the_menus_with_upstream_keys() {
        let (state, _) = crate::State::new();
        let catalog = catalog(&state.commands());
        assert!(catalog.len() > 150, "solo {}", catalog.len());
        let align = catalog.iter().find(|c| c.key == "align_table").unwrap();
        assert_eq!(align.label, "Allinea Tabella");
        for key in crate::toolbars::default_toolbar_items() {
            assert!(
                key == SEPARATOR || catalog.iter().any(|c| c.key == key),
                "{key}"
            );
        }
        let mut keys: Vec<&str> = catalog.iter().map(|c| c.key.as_str()).collect();
        let total = keys.len();
        keys.dedup();
        assert_eq!(keys.len(), total, "chiavi doppie");
        assert!(keys.windows(2).all(|w| w[0] <= w[1]), "non in ordine");
    }
}
