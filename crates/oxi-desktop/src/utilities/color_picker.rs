//! Selettore colore (traduttore upstream): input con anteprima e
//! rappresentazioni CSS/RGB/HSL inseribili o copiabili.
//!
//! Spostato dalla radice e da `app/` senza riscritture (A-04 fase 2).

use crate::*;
use iced::widget::column;

/// Messaggi del dialogo; la radice li porta in `Msg::ColorPicker`.
#[derive(Debug, Clone)]
pub(crate) enum Edit {
    Input(String),
    Insert(String),
    Copy(String),
    Close,
}

/// Stato del selettore colore (traduttore upstream).
pub(crate) struct ColorPickerState {
    pub(crate) input: String,
}

pub(crate) fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Input(value) => {
            if let Some(picker) = state.color_picker.as_mut() {
                picker.input = value;
            }
        }
        Edit::Insert(text) => {
            state.edit_with(|source, sel| Some(textops::insert(source, sel, &text, None)));
            state.status = format!("Inserito: {text}");
        }
        Edit::Copy(text) => {
            return iced::clipboard::write(text);
        }
        Edit::Close => {
            state.color_picker = None;
            state.set_editor_keyboard(true);
        }
    }
    Task::none()
}

/// Overlay «Selettore colore» (traduttore upstream): input con
/// anteprima e rappresentazioni CSS/RGB/HSL inseribili o copiabili.
pub(crate) fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(picker) = &state.color_picker else {
        return Space::new().into();
    };
    let parsed = tools::parse_color_input(&picker.input);
    let representations: Vec<(&str, Option<String>)> = match parsed {
        Some((r, g, b)) => vec![
            (
                "Nome CSS",
                css_colors::name_for_rgb(r, g, b).map(str::to_string),
            ),
            ("HEX maiuscolo", Some(format!("#{r:02X}{g:02X}{b:02X}"))),
            ("HEX minuscolo", Some(format!("#{r:02x}{g:02x}{b:02x}"))),
            ("RGB", Some(format!("rgb({r}, {g}, {b})"))),
            ("RGB %", Some(tools::rgb_percent_string(r, g, b))),
            ("HSL", Some(tools::hsl_string(r, g, b))),
        ],
        None => vec![
            ("Nome CSS", None),
            ("HEX maiuscolo", None),
            ("HEX minuscolo", None),
            ("RGB", None),
            ("RGB %", None),
            ("HSL", None),
        ],
    };
    let mut rows = column![].spacing(6);
    for (label, value) in &representations {
        let mut row = row![
            text(label.to_string())
                .size(12)
                .color(c.text_dim)
                .width(Length::Fixed(110.0)),
            text(value.clone().unwrap_or_else(|| "—".to_string()))
                .size(13)
                .color(c.text)
                .width(Length::Fill),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);
        if let Some(value) = value {
            row = row.push(settings_button(
                c,
                "Inserisci",
                Msg::ColorPicker(Edit::Insert(value.clone())),
            ));
            row = row.push(settings_button(
                c,
                "Copia",
                Msg::ColorPicker(Edit::Copy(value.clone())),
            ));
        }
        rows = rows.push(row);
    }
    let swatch_color = parsed.map(|(r, g, b)| Color::from_rgb8(r, g, b));
    let panel = container(
        column![
            row![
                text("Selettore colore").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::ColorPicker(Edit::Close)),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            row![
                text_input("Colore (#RGB, nome CSS, rgb(…))", &picker.input)
                    .style(qt_line_edit_style(c))
                    .id(COLOR_INPUT)
                    .on_input(|value| Msg::ColorPicker(Edit::Input(value)))
                    .padding(Padding::from([6.0, 10.0]))
                    .width(Length::Fill),
                container(
                    Space::new()
                        .width(Length::Fixed(28.0))
                        .height(Length::Fixed(28.0))
                )
                .style(move |_| container::Style {
                    background: swatch_color.map(Background::Color),
                    border: Border {
                        color: c.border,
                        width: 1.0,
                        radius: 4.0.into(),
                    },
                    ..Default::default()
                }),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            if parsed.is_none() {
                text("Colore non valido").size(12).color(c.text_dim)
            } else {
                text("Rappresentazioni:").size(12).color(c.text_dim)
            },
            rows,
        ]
        .spacing(12),
    )
    .width(Length::Fixed(520.0))
    .padding(Padding::from(24))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::ColorPicker(Edit::Close))
    .into()
}
