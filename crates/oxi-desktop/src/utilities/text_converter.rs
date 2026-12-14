//! Convertitore di testo (ROT13, URL, Base64, entità HTML, Hex).
//!
//! Spostato dalla radice e da `app/` senza riscritture (A-04 fase 2).

use crate::*;
use iced::widget::column;

/// Messaggi del dialogo; la radice li porta in `Msg::TextConverter`.
#[derive(Debug, Clone)]
pub(crate) enum Edit {
    Kind(u8),
    Text(iced::widget::text_editor::Action),
    Run(bool),
    Swap,
    Copy,
    Close,
}

/// Convertitore di testo con le cinque schede dell'oracle (ROT13, URL,
/// Base64, HTML entities, Hex): input, output, encode/decode, scambia e copia.
pub(crate) struct TextConverterState {
    pub(crate) kind: usize,
    pub(crate) input: iced::widget::text_editor::Content,
    pub(crate) output: String,
    pub(crate) status: String,
}

impl TextConverterState {
    pub(crate) fn new(initial: &str) -> Self {
        Self {
            kind: 0,
            input: iced::widget::text_editor::Content::with_text(initial),
            output: String::new(),
            status: String::new(),
        }
    }

    pub(crate) fn apply(&mut self, encode: bool) {
        let text = self.input.text();
        let result = match (self.kind, encode) {
            (0, _) => tools::rot13(&text),
            (1, true) => tools::url_encode(&text),
            (1, false) => tools::url_decode(&text),
            (2, true) => tools::base64_encode(&text),
            (2, false) => tools::base64_decode(&text),
            (3, true) => tools::html_escape(&text),
            (3, false) => tools::html_unescape(&text),
            (_, false) => tools::hex_decode(&text),
            (_, true) => tools::hex_encode(&text),
        };
        match result {
            Ok(output) => {
                self.output = output;
                self.status.clear();
            }
            Err(error) => {
                self.output.clear();
                self.status = format!("Errore: {error}");
            }
        }
    }
}

pub(crate) fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Kind(kind) => {
            if let Some(converter) = state.text_converter.as_mut() {
                converter.kind = (kind as usize).min(4);
                converter.status.clear();
            }
        }
        Edit::Text(action) => {
            if let Some(converter) = state.text_converter.as_mut() {
                converter.input.perform(action);
            }
        }
        Edit::Run(encode) => {
            if let Some(converter) = state.text_converter.as_mut() {
                converter.apply(encode);
            }
        }
        Edit::Swap => {
            if let Some(converter) = state.text_converter.as_mut() {
                let input = converter.input.text();
                let output = converter.output.clone();
                converter.input = iced::widget::text_editor::Content::with_text(&output);
                converter.output = input;
                converter.status.clear();
            }
        }
        Edit::Copy => {
            if let Some(converter) = &state.text_converter {
                return iced::clipboard::write(converter.output.clone());
            }
        }
        Edit::Close => {
            state.text_converter = None;
            state.set_editor_keyboard(true);
        }
    }
    Task::none()
}

/// Overlay «Converti testo» con le cinque schede del dialogo upstream.
pub(crate) fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(converter) = &state.text_converter else {
        return Space::new().into();
    };
    const KINDS: [&str; 5] = ["ROT13", "URL", "Base64", "HTML entities", "Hex"];
    const ENCODE: [&str; 5] = [
        "ROT13 →/←",
        "URL encode →",
        "Base64 encode →",
        "HTML escape →",
        "HEX encode →",
    ];
    const DECODE: [&str; 5] = [
        "ROT13 →/←",
        "← URL decode",
        "← Base64 decode",
        "← HTML unescape",
        "← HEX decode",
    ];
    let mut tabs: iced::widget::Row<'_, Msg> = row![].spacing(6).align_y(iced::Alignment::Center);
    for (index, label) in KINDS.iter().enumerate() {
        tabs = tabs.push(dynamic_button(
            c,
            &format!(
                "{} {label}",
                if converter.kind == index { "•" } else { " " }
            ),
            Msg::TextConverter(Edit::Kind(index as u8)),
        ));
    }
    let error_color = Color::from_rgb(0.92, 0.29, 0.28);
    let panel = container(
        column![
            row![
                text("Converti testo").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::TextConverter(Edit::Close)),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            tabs,
            text("Testo di input").size(12).color(c.text_dim),
            iced::widget::text_editor(&converter.input)
                .placeholder("Testo da convertire")
                .on_action(|value| Msg::TextConverter(Edit::Text(value)))
                .height(Length::Fixed(150.0))
                .padding(Padding::from([6.0, 8.0])),
            row![
                dynamic_button(
                    c,
                    ENCODE[converter.kind],
                    Msg::TextConverter(Edit::Run(true))
                ),
                dynamic_button(
                    c,
                    DECODE[converter.kind],
                    Msg::TextConverter(Edit::Run(false))
                ),
                Space::new().width(Length::Fill),
                settings_button(c, "Scambia", Msg::TextConverter(Edit::Swap)),
                settings_button(c, "Copia output", Msg::TextConverter(Edit::Copy)),
            ]
            .spacing(8),
            text("Risultato").size(12).color(c.text_dim),
            scrollable(
                text(converter.output.clone())
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(c.text)
            )
            .height(Length::Fixed(150.0)),
            {
                let status: Element<'_, Msg> = if converter.status.is_empty() {
                    Space::new().height(Length::Fixed(0.0)).into()
                } else {
                    text(converter.status.clone())
                        .size(12)
                        .color(error_color)
                        .into()
                };
                status
            },
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::TextConverter(Edit::Close)),
            ],
        ]
        .spacing(10),
    )
    .width(Length::Fixed(680.0))
    .padding(Padding::from(24))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::TextConverter(Edit::Close))
    .into()
}
