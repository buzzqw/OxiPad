//! Stili condivisi di pulsanti, campi e livelli modali.
//!
//! Spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;

pub(crate) fn color_lum(color: Color) -> f32 {
    0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b
}

/// Miscela lineare tra due colori (`t`: 0 = a, 1 = b).
pub(crate) fn color_mix(a: Color, b: Color, t: f32) -> Color {
    Color::from_rgb(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
    )
}

/// Pulsante in stile Qt6/Fusion: superficie appena più scura del
/// pannello, hover schiarito, pressed scurito, bordo intenso.
pub(crate) fn chrome_button_style(
    c: Chrome,
    radius: f32,
) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
    move |_, status| {
        let dark = color_lum(c.panel) < 0.5;
        // Base tra pannello e barra: `panel_alt` viene da
        // `caret_line_bg` (giallo crema nel tema Light), non va bene
        // come fondo pulsante. In scuro la base va schiarita verso
        // il bianco, altrimenti il pulsante si confonde col pannello.
        let base = color_mix(c.panel, c.bar, 0.55);
        let base = if dark {
            color_mix(base, Color::WHITE, 0.12)
        } else {
            base
        };
        let background = match status {
            iced::widget::button::Status::Hovered => {
                color_mix(base, Color::WHITE, if dark { 0.10 } else { 0.55 })
            }
            iced::widget::button::Status::Pressed => color_mix(
                base,
                if dark { Color::BLACK } else { c.text },
                if dark { 0.30 } else { 0.12 },
            ),
            _ => base,
        };
        let border_color = if dark {
            color_mix(c.border, Color::WHITE, 0.15)
        } else {
            color_mix(c.border, Color::BLACK, 0.10)
        };
        iced::widget::button::Style {
            background: Some(Background::Color(background)),
            text_color: c.text,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: iced::border::Radius {
                    top_left: radius,
                    top_right: radius,
                    bottom_right: radius,
                    bottom_left: radius,
                },
            },
            shadow: Default::default(),
            snap: false,
        }
    }
}

/// Stile di una riga cliccabile di elenco/pannello: sfondo trasparente
/// a riposo, evidenziazione al passaggio del mouse, selezione e premuto.
/// Il cursore a mano arriva dal widget `button`.
pub(crate) fn list_row_style(
    c: Chrome,
    selected: bool,
    selected_bg: Option<Color>,
) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
    let dark = color_lum(c.panel) < 0.5;
    let base = selected_bg.unwrap_or(c.panel_alt);
    let hover = if dark {
        color_mix(c.panel, c.text, 0.12)
    } else {
        color_mix(c.panel, c.text, 0.09)
    };
    let hover_selected = color_mix(base, c.text, if dark { 0.10 } else { 0.08 });
    let pressed = color_mix(hover, c.text, if dark { 0.10 } else { 0.06 });
    move |_, status| {
        let background = match status {
            iced::widget::button::Status::Hovered => {
                if selected {
                    hover_selected
                } else {
                    hover
                }
            }
            iced::widget::button::Status::Pressed => pressed,
            _ => {
                if selected {
                    base
                } else {
                    Color::TRANSPARENT
                }
            }
        };
        iced::widget::button::Style {
            background: Some(Background::Color(background)),
            text_color: c.text,
            border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

/// Riga cliccabile standard di un elenco: occupa la larghezza, non ha
/// padding proprio (lo dà il contenuto) e usa [`list_row_style`].
pub(crate) fn list_row_button<'a>(
    c: Chrome,
    content: impl Into<Element<'a, Msg>>,
    selected: bool,
    selected_bg: Option<Color>,
    msg: Msg,
) -> Element<'a, Msg> {
    iced::widget::button(content)
        .on_press(msg)
        .padding(0)
        .width(Length::Fill)
        .style(list_row_style(c, selected, selected_bg))
        .into()
}

/// Riga cliccabile che reagisce anche al doppio clic (apri/attiva).
/// Il doppio clic deve stare nel `mouse_area` interno: un `button` cattura
/// il press e non lascia arrivare l'evento a un `mouse_area` esterno.
/// L'hover è un velo leggero disegnato sopra la riga dal widget `hover`,
/// così si mantengono selezione, cursore a mano e doppio clic insieme.
pub(crate) fn list_row_button_double<'a>(
    c: Chrome,
    content: impl Into<Element<'a, Msg>>,
    selected: bool,
    selected_bg: Option<Color>,
    msg: Msg,
    double: Msg,
) -> Element<'a, Msg> {
    let dark = color_lum(c.panel) < 0.5;
    let base = selected_bg.unwrap_or(c.panel_alt);
    let background = if selected { base } else { Color::TRANSPARENT };
    let inner = container(content)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(background)),
            border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });
    let area = mouse_area(inner)
        .on_press(msg)
        .on_double_click(double)
        .interaction(iced::mouse::Interaction::Pointer);
    let alpha = if selected {
        if dark { 0.10 } else { 0.08 }
    } else if dark {
        0.12
    } else {
        0.09
    };
    let tint = Color { a: alpha, ..c.text };
    let overlay = container(Space::new().width(Length::Fill).height(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(tint)),
            border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });
    iced::widget::hover(area, overlay)
}

/// Voce cliccabile di un dialogo/maschera: aspetto da pulsante sempre
/// visibile (fondo e bordo, non solo testo nudo), hover/pressed come gli
/// altri pulsanti dell'interfaccia, contenuto allineato a sinistra.
pub(crate) fn dialog_option_button<'a>(
    c: Chrome,
    content: impl Into<Element<'a, Msg>>,
    msg: Msg,
) -> Element<'a, Msg> {
    iced::widget::button(
        container(content)
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Left),
    )
    .on_press(msg)
    .padding(Padding::from([7.0, 10.0]))
    .width(Length::Fill)
    .style(chrome_button_style(c, 5.0))
    .into()
}

/// Stile `text_input` Qt6/Fusion: sfondo input (bianco in chiaro,
/// scurito in scuro), bordo del tema, anello di focus blu accent.
pub(crate) fn qt_line_edit_style(
    c: Chrome,
) -> impl Fn(&iced::Theme, iced::widget::text_input::Status) -> iced::widget::text_input::Style {
    move |_, status| {
        let dark = color_lum(c.panel) < 0.5;
        let focused = matches!(status, iced::widget::text_input::Status::Focused { .. });
        iced::widget::text_input::Style {
            background: Background::Color(if dark {
                color_mix(c.panel, Color::BLACK, 0.35)
            } else {
                Color::WHITE
            }),
            border: Border {
                color: if focused {
                    Color::from_rgb8(0x30, 0x8c, 0xc6)
                } else {
                    c.border
                },
                width: if focused { 1.5 } else { 1.0 },
                radius: 3.0.into(),
            },
            icon: c.text_dim,
            placeholder: c.text_dim,
            value: c.text,
            selection: Color::from_rgba8(0x30, 0x8c, 0xc6, 0.35),
        }
    }
}

/// Stile comune dei pannelli sovrapposti (palette, trova, vai a riga).
/// Niente `Shadow`: con tiny-skia viene disegnata sopra il contenuto.
pub(crate) fn overlay_style(c: Chrome, dark: bool) -> container::Style {
    // Bordo e raggio marcati: un dialogo deve staccarsi dal documento, come
    // la finestra Qt dell'upstream.
    container::Style {
        background: Some(Background::Color(if dark {
            c.panel_alt
        } else {
            Color::WHITE
        })),
        border: Border {
            color: color_mix(c.border, c.text_dim, 0.45),
            width: 2.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

/// Sfondo di un dialogo modale: attenua la finestra e centra il pannello,
/// così il dialogo si vede subito (in Qt è la finestra separata con ombra).
pub(crate) fn modal_layer<'a>(panel: Element<'a, Msg>, dark: bool, close: Msg) -> Element<'a, Msg> {
    let scrim = if dark {
        Color::from_rgba8(0x00, 0x00, 0x00, 0.45)
    } else {
        Color::from_rgba8(0x00, 0x00, 0x00, 0.18)
    };
    mouse_area(
        container(
            container(mouse_area(panel).on_press(Msg::PanelPress))
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(scrim)),
            ..Default::default()
        }),
    )
    .on_press(close)
    .into()
}
