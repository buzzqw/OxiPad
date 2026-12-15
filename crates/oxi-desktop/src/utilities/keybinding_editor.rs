//! Editor delle scorciatoie a tabella come `ui/keybinding.py`: filtro,
//! colonna default, conflitti, assegna/rimuovi/ripristina e OK/Annulla.
//!
//! Spostato dalla radice e da `app/` senza riscritture (A-04 fase 2).

use crate::*;
use iced::widget::column;

/// Messaggi del dialogo; la radice li porta in `Msg::Keybinding`.
#[derive(Debug, Clone)]
pub(crate) enum Edit {
    /// Cambia profilo scorciatoie (etichetta, come in Preferenze).
    Profile(String),
    Filter(String),
    Select(usize),
    Draft(String),
    Capture,
    Assign,
    Remove,
    ResetOne,
    ResetAll,
    Ok,
    Cancel,
}

/// Riga dell'editor scorciatoie: percorso stabile (non tradotto), azione,
/// default immutabile e chord effettivo.
pub(crate) struct KeybindingRow {
    pub(crate) path: String,
    pub(crate) label: String,
    pub(crate) default: String,
    pub(crate) current: String,
}

/// Editor scorciatoie a tabella come `ui/keybinding.py`: filtro, colonna
/// default, conflitti, assegna/rimuovi/ripristina e OK/Annulla.
pub(crate) struct KeybindingState {
    pub(crate) rows: Vec<KeybindingRow>,
    pub(crate) filtered: Vec<usize>,
    pub(crate) filter: String,
    pub(crate) selected: Option<usize>,
    pub(crate) draft: String,
    pub(crate) conflict: String,
    pub(crate) capturing: bool,
    /// Override al momento dell'apertura, per Annulla.
    pub(crate) initial: std::collections::BTreeMap<String, String>,
    /// Profilo scorciatoie corrente (etichetta): si applica subito e
    /// Annulla non lo ripristina (come in Preferenze).
    pub(crate) profile: String,
}

impl KeybindingState {
    pub(crate) fn new(state: &State) -> Self {
        let mut ctx = state.menu_context();
        ctx.shortcut_overrides.clear();
        let menus = menu::commands(&ctx);
        let defaults = state.default_shortcuts();
        let overrides = state.settings.shortcut_overrides();
        let mut rows = Vec::new();
        for (path, entry) in menu::leaves(&menus) {
            let menu::Entry::Item { label, .. } = entry else {
                continue;
            };
            let default = defaults.get(&path).cloned().unwrap_or_default();
            let current = overrides
                .get(&path)
                .cloned()
                .unwrap_or_else(|| default.clone());
            rows.push(KeybindingRow {
                path,
                label: label.clone(),
                default,
                current,
            });
        }
        rows.sort_by(|a, b| {
            a.path
                .to_lowercase()
                .cmp(&b.path.to_lowercase())
                .then_with(|| a.path.cmp(&b.path))
        });
        let filtered = (0..rows.len()).collect();
        Self {
            rows,
            filtered,
            filter: String::new(),
            selected: None,
            draft: String::new(),
            conflict: String::new(),
            capturing: false,
            initial: state.settings.shortcut_overrides(),
            profile: crate::keymaps::profile(&state.settings.shortcut_profile())
                .label
                .to_string(),
        }
    }

    /// Ricostruisce le righe dopo un cambio profilo, conservando
    /// filtro, selezione (per percorso) e snapshot Annulla.
    pub(crate) fn rebuild(&mut self, state: &State) {
        let filter = self.filter.clone();
        let selected_path = self
            .selected
            .and_then(|index| self.rows.get(index))
            .map(|row| row.path.clone());
        let initial = self.initial.clone();
        *self = Self::new(state);
        self.initial = initial;
        self.filter = filter;
        self.refilter();
        if let Some(path) = selected_path
            && let Some(index) = self.rows.iter().position(|row| row.path == path)
        {
            self.select(index);
        }
    }

    pub(crate) fn refilter(&mut self) {
        let needle = self.filter.to_lowercase();
        self.filtered = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                needle.is_empty()
                    || row.path.to_lowercase().contains(&needle)
                    || row.current.to_lowercase().contains(&needle)
            })
            .map(|(index, _)| index)
            .collect();
        if self
            .selected
            .is_some_and(|selected| !self.filtered.contains(&selected))
        {
            self.selected = None;
            self.draft.clear();
        }
    }

    pub(crate) fn select(&mut self, index: usize) {
        if let Some(row) = self.rows.get(index) {
            self.selected = Some(index);
            self.draft = row.current.clone();
            self.conflict.clear();
            self.capturing = false;
        }
    }

    pub(crate) fn assign(&mut self, settings: &mut AppSettings) {
        let Some(index) = self.selected else {
            return;
        };
        let Some(row) = self.rows.get(index) else {
            return;
        };
        let path = row.path.clone();
        let default = row.default.clone();
        let draft = self.draft.trim().to_string();
        if draft.is_empty() {
            self.conflict = "Scorciatoia vuota: usa Rimuovi o Ripristina".to_string();
            return;
        }
        if menu::Chord::parse(&draft).is_none() {
            self.conflict = format!("Combinazione non valida: {draft}");
            return;
        }
        let conflict = self
            .rows
            .iter()
            .enumerate()
            .find(|(other, candidate)| {
                *other != index
                    && !candidate.current.is_empty()
                    && candidate.current.eq_ignore_ascii_case(&draft)
            })
            .map(|(_, candidate)| candidate.path.clone());
        if let Some(other) = conflict {
            self.conflict = format!("Conflitto con: {other}");
            return;
        }
        if draft == default {
            settings.clear_shortcut_override(&path);
        } else {
            settings.set_shortcut_override(&path, &draft);
        }
        if let Some(row) = self.rows.get_mut(index) {
            row.current = draft;
        }
        self.conflict.clear();
    }

    pub(crate) fn remove(&mut self, settings: &mut AppSettings) {
        let Some(index) = self.selected else {
            return;
        };
        let Some(path) = self.rows.get(index).map(|row| row.path.clone()) else {
            return;
        };
        settings.set_shortcut_override(&path, "");
        if let Some(row) = self.rows.get_mut(index) {
            row.current.clear();
        }
        self.draft.clear();
        self.conflict.clear();
    }

    pub(crate) fn reset_one(&mut self, settings: &mut AppSettings) {
        let Some(index) = self.selected else {
            return;
        };
        let Some(path) = self.rows.get(index).map(|row| row.path.clone()) else {
            return;
        };
        settings.clear_shortcut_override(&path);
        if let Some(row) = self.rows.get_mut(index) {
            row.current = row.default.clone();
            self.draft = row.current.clone();
        }
        self.conflict.clear();
    }

    pub(crate) fn reset_all(&mut self, settings: &mut AppSettings) {
        settings.clear_shortcut_overrides();
        for row in &mut self.rows {
            row.current = row.default.clone();
        }
        if let Some(index) = self.selected
            && let Some(row) = self.rows.get(index)
        {
            self.draft = row.current.clone();
        }
        self.conflict.clear();
    }

    pub(crate) fn restore(&self, settings: &mut AppSettings) {
        let current = settings.shortcut_overrides();
        for path in current.keys() {
            if !self.initial.contains_key(path) {
                settings.clear_shortcut_override(path);
            }
        }
        for (path, chord) in &self.initial {
            if settings.shortcut_overrides().get(path) != Some(chord) {
                if chord.is_empty() {
                    settings.set_shortcut_override(path, "");
                } else {
                    settings.set_shortcut_override(path, chord);
                }
            }
        }
    }
}

pub(crate) fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Profile(label) => {
            if let Some(profile) = crate::keymaps::by_label(&label)
                && state.settings.set_shortcut_profile(profile.id)
            {
                crate::keymaps::install_editor_filter(profile.id);
                state.status = format!("Scorciatoie: profilo {label}");
                if let Some(mut keybinding) = state.keybinding.take() {
                    keybinding.profile = label;
                    keybinding.rebuild(state);
                    state.keybinding = Some(keybinding);
                }
            }
        }
        Edit::Filter(filter) => {
            if let Some(keybinding) = state.keybinding.as_mut() {
                keybinding.filter = filter;
                keybinding.refilter();
            }
        }
        Edit::Select(index) => {
            if let Some(keybinding) = state.keybinding.as_mut() {
                keybinding.select(index);
            }
        }
        Edit::Draft(draft) => {
            if let Some(keybinding) = state.keybinding.as_mut() {
                keybinding.draft = draft;
                keybinding.conflict.clear();
            }
        }
        Edit::Capture => {
            if let Some(keybinding) = state.keybinding.as_mut() {
                keybinding.capturing = true;
                keybinding.conflict = "Premi la combinazione (Esc annulla la cattura)".to_string();
            }
        }
        Edit::Assign => {
            if let Some(keybinding) = state.keybinding.as_mut() {
                keybinding.assign(&mut state.settings);
            }
        }
        Edit::Remove => {
            if let Some(keybinding) = state.keybinding.as_mut() {
                keybinding.remove(&mut state.settings);
            }
        }
        Edit::ResetOne => {
            if let Some(keybinding) = state.keybinding.as_mut() {
                keybinding.reset_one(&mut state.settings);
            }
        }
        Edit::ResetAll => {
            if let Some(keybinding) = state.keybinding.as_mut() {
                keybinding.reset_all(&mut state.settings);
            }
        }
        Edit::Ok => {
            state.keybinding = None;
            state.set_editor_keyboard(true);
        }
        Edit::Cancel => {
            if let Some(keybinding) = state.keybinding.take() {
                keybinding.restore(&mut state.settings);
            }
            state.set_editor_keyboard(true);
        }
    }
    Task::none()
}

/// Overlay «Editor scorciatoie» a tabella come il dialogo upstream.
pub(crate) fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(keybinding) = &state.keybinding else {
        return Space::new().into();
    };
    let error_color = Color::from_rgb(0.92, 0.29, 0.28);
    let selected_bg = if dark {
        Color::from_rgb8(0x2b, 0x36, 0x46)
    } else {
        Color::from_rgb8(0xd8, 0xe6, 0xf7)
    };
    let mut rows = column![].spacing(1);
    for &index in keybinding.filtered.iter().take(400) {
        let Some(row) = keybinding.rows.get(index) else {
            continue;
        };
        let selected = keybinding.selected == Some(index);
        let line = row![
            text(row.label.clone())
                .size(12)
                .color(c.text)
                .width(Length::Fill),
            text(if row.current.is_empty() {
                "—".to_string()
            } else {
                row.current.clone()
            })
            .size(12)
            .font(Font::MONOSPACE)
            .color(c.text)
            .width(Length::Fixed(160.0)),
            text(if row.default.is_empty() {
                "—".to_string()
            } else {
                row.default.clone()
            })
            .size(12)
            .font(Font::MONOSPACE)
            .color(c.text_dim)
            .width(Length::Fixed(160.0)),
        ]
        .spacing(8);
        let entry = mouse_area(
            container(line)
                .padding(Padding::from([3.0, 6.0]))
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: selected.then_some(Background::Color(selected_bg)),
                    ..Default::default()
                }),
        )
        .on_press(Msg::Keybinding(Edit::Select(index)));
        rows = rows.push(entry);
    }
    let panel = container(
        column![
            row![
                text("Editor scorciatoie").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::Keybinding(Edit::Cancel)),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            row![
                text("Profilo scorciatoie")
                    .size(12)
                    .color(c.text_dim)
                    .width(Length::Fixed(140.0)),
                iced::widget::pick_list(
                    crate::keymaps::PROFILES
                        .iter()
                        .map(|p| p.label)
                        .collect::<Vec<_>>(),
                    Some(keybinding.profile.as_str()),
                    |label| Msg::Keybinding(Edit::Profile(label.to_string())),
                )
                .text_size(12)
                .width(Length::Fixed(220.0)),
                text("le scorciatoie personalizzate restano prioritarie")
                    .size(11)
                    .color(c.text_dim),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            text_input("Filtra azioni o scorciatoia", &keybinding.filter)
                .style(qt_line_edit_style(c))
                .on_input(|value| Msg::Keybinding(Edit::Filter(value)))
                .padding(Padding::from([6.0, 10.0])),
            row![
                text("Azione")
                    .size(11)
                    .color(c.text_dim)
                    .width(Length::Fill),
                text("Scorciatoia")
                    .size(11)
                    .color(c.text_dim)
                    .width(Length::Fixed(160.0)),
                text("Predefinita")
                    .size(11)
                    .color(c.text_dim)
                    .width(Length::Fixed(160.0)),
            ]
            .spacing(8),
            scrollable(rows).height(Length::Fixed(380.0)),
            row![
                text_input("Nuova scorciatoia", &keybinding.draft)
                    .style(qt_line_edit_style(c))
                    .on_input(|value| Msg::Keybinding(Edit::Draft(value)))
                    .padding(Padding::from([6.0, 10.0]))
                    .width(Length::Fill),
                settings_button(
                    c,
                    if keybinding.capturing {
                        "Premi…"
                    } else {
                        "Cattura"
                    },
                    Msg::Keybinding(Edit::Capture)
                ),
                settings_button(c, "Assegna", Msg::Keybinding(Edit::Assign)),
                settings_button(c, "Rimuovi", Msg::Keybinding(Edit::Remove)),
                settings_button(c, "Ripristina voce", Msg::Keybinding(Edit::ResetOne)),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center),
            {
                let message: Element<'_, Msg> = if keybinding.conflict.is_empty() {
                    Space::new().height(Length::Fixed(0.0)).into()
                } else {
                    text(keybinding.conflict.clone())
                        .size(12)
                        .color(error_color)
                        .into()
                };
                message
            },
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Ripristina tutto", Msg::Keybinding(Edit::ResetAll)),
                settings_button(c, "Annulla", Msg::Keybinding(Edit::Cancel)),
                settings_button(c, "OK", Msg::Keybinding(Edit::Ok)),
            ]
            .spacing(8),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(900.0))
    .padding(Padding::from(20))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::Keybinding(Edit::Cancel))
    .into()
}
