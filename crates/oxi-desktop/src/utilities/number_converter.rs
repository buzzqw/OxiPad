//! Convertitore numerico con i quattro campi sincronizzati dell'oracle
//! (decimale, esadecimale, binario, ottale).
//!
//! Spostato dalla radice e da `app/` senza riscritture (A-04 fase 2).

use crate::*;
use iced::widget::column;

/// Messaggi del dialogo; la radice li porta in `Msg::NumberConverter`.
#[derive(Debug, Clone)]
pub(crate) enum Edit {
    Input(u8, String),
    Clear,
    Close,
}

/// Convertitore numerico con i quattro campi sincronizzati dell'oracle
/// (decimale, esadecimale, binario, ottale).
pub(crate) struct NumberConverterState {
    pub(crate) fields: [String; 4],
}

impl NumberConverterState {
    pub(crate) fn from_text(text: &str) -> Self {
        let fields = tools::parse_integer(text).map_or_else(
            || std::array::from_fn(|_| String::new()),
            tools::number_fields,
        );
        Self { fields }
    }

    pub(crate) fn set_field(&mut self, index: usize, text: String) {
        if index >= self.fields.len() {
            return;
        }
        self.fields[index] = text;
        let radix = [10, 16, 2, 8].get(index).copied().unwrap_or(10);
        if let Some(value) = tools::parse_number_base(&self.fields[index], radix) {
            let formatted = tools::number_fields(value);
            for (position, slot) in self.fields.iter_mut().enumerate() {
                if position != index {
                    *slot = formatted[position].clone();
                }
            }
        } else {
            for (position, slot) in self.fields.iter_mut().enumerate() {
                if position != index {
                    slot.clear();
                }
            }
        }
    }

    pub(crate) fn clear(&mut self) {
        self.fields = std::array::from_fn(|_| String::new());
    }
}

pub(crate) fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Input(index, text) => {
            if let Some(converter) = state.number_converter.as_mut() {
                converter.set_field(index as usize, text);
            }
        }
        Edit::Clear => {
            if let Some(converter) = state.number_converter.as_mut() {
                converter.clear();
            }
        }
        Edit::Close => {
            state.number_converter = None;
            state.set_editor_keyboard(true);
        }
    }
    Task::none()
}

/// Overlay «Convertitore numerico»: quattro campi sincronizzati come il
/// dialogo upstream (decimale, esadecimale, binario, ottale).
pub(crate) fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(converter) = &state.number_converter else {
        return Space::new().into();
    };
    let row_for = |label: &'static str, index: usize| {
        row![
            text(label)
                .size(13)
                .color(c.text)
                .width(Length::Fixed(110.0)),
            text_input("", &converter.fields[index])
                .style(qt_line_edit_style(c))
                .font(Font::MONOSPACE)
                .on_input(move |value| Msg::NumberConverter(Edit::Input(index as u8, value)))
                .padding(Padding::from([6.0, 10.0]))
                .width(Length::Fill),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center)
    };
    let panel = container(
        column![
            row![
                text("Convertitore numerico").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::NumberConverter(Edit::Close)),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            row_for("Decimale", 0),
            row_for("Esadecimale", 1),
            row_for("Binario", 2),
            row_for("Ottale", 3),
            text("Un campo non valido svuota gli altri, come nell'oracle.")
                .size(11)
                .color(c.text_dim),
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Pulisci", Msg::NumberConverter(Edit::Clear)),
                settings_button(c, "Chiudi", Msg::NumberConverter(Edit::Close)),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(420.0))
    .padding(Padding::from(24))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::NumberConverter(Edit::Close))
    .into()
}
