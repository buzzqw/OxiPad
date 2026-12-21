//! Selettore colore (traduttore upstream): crea il colore con slider
//! RGB/HSV, campo testuale e campioni, poi inserisce o copia le
//! rappresentazioni CSS/RGB/HSL.
//!
//! Spostato dalla radice e da `app/` senza riscritture (A-04 fase 2).

use crate::*;
use iced::widget::column;

/// Messaggi del dialogo; la radice li porta in `Msg::ColorPicker`.
#[derive(Debug, Clone)]
pub(crate) enum Edit {
    Input(String),
    /// Scelta dagli slider o dai campioni: `(r, g, b)`.
    Rgb(u8, u8, u8),
    /// «Prendi dallo schermo…»: aspetta un clic globale sulla schermata.
    Capture,
    /// Esito del prelievo diretto: colore RGB del pixel cliccato.
    Picked(Result<(u8, u8, u8), String>),
    Insert(String),
    Copy(String),
    Close,
}

/// Stato del selettore colore (traduttore upstream).
pub(crate) struct ColorPickerState {
    pub(crate) input: String,
    /// Ultimo colore valido: alimenta slider e campioni anche mentre
    /// il campo testuale contiene un valore non valido.
    pub(crate) rgb: (u8, u8, u8),
    /// Prelievo dallo schermo in corso (attesa del clic).
    pub(crate) picking: bool,
    /// Nota/avviso mostrato nel dialogo (esiti del prelievo schermo).
    pub(crate) note: String,
}

/// Campioni rapidi (colori web comuni) per creare una base al volo.
const SWATCHES: [(u8, u8, u8); 24] = [
    (0, 0, 0),
    (128, 128, 128),
    (192, 192, 192),
    (255, 255, 255),
    (128, 0, 0),
    (255, 0, 0),
    (255, 165, 0),
    (255, 255, 0),
    (128, 128, 0),
    (0, 128, 0),
    (0, 255, 0),
    (0, 128, 128),
    (0, 255, 255),
    (0, 0, 128),
    (0, 0, 255),
    (75, 0, 130),
    (128, 0, 128),
    (255, 0, 255),
    (255, 192, 203),
    (165, 42, 42),
    (210, 180, 140),
    (48, 140, 198),
    (46, 160, 67),
    (229, 83, 75),
];

/// RGB → HSV con h in gradi 0..360, s/v in 0..100.
fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (u16, u8, u8) {
    let (r, g, b) = (
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let chroma = max - min;
    let hue = if chroma == 0.0 {
        0.0
    } else if max == r {
        (((g - b) / chroma) % 6.0 + 6.0) % 6.0 * 60.0
    } else if max == g {
        ((b - r) / chroma + 2.0) * 60.0
    } else {
        ((r - g) / chroma + 4.0) * 60.0
    };
    let saturation = if max == 0.0 { 0.0 } else { chroma / max };
    (
        hue.round() as u16 % 360,
        (saturation * 100.0).round() as u8,
        (max * 100.0).round() as u8,
    )
}

/// HSV (h 0..360, s/v 0..100) → RGB.
fn hsv_to_rgb(h: u16, s: u8, v: u8) -> (u8, u8, u8) {
    let (h, s, v) = (
        (h % 360) as f32 / 60.0,
        f32::from(s) / 100.0,
        f32::from(v) / 100.0,
    );
    let c = v * s;
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    (
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    )
}

pub(crate) fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Input(value) => {
            if let Some(picker) = state.color_picker.as_mut() {
                if let Some(rgb) = tools::parse_color_input(&value) {
                    picker.rgb = rgb;
                }
                picker.input = value;
            }
        }
        Edit::Rgb(r, g, b) => {
            if let Some(picker) = state.color_picker.as_mut() {
                picker.rgb = (r, g, b);
                picker.input = format!("#{r:02X}{g:02X}{b:02X}");
                picker.note.clear();
            }
        }
        Edit::Capture => {
            let Some(picker) = state.color_picker.as_mut() else {
                return Task::none();
            };
            if picker.picking {
                return Task::none();
            }
            picker.picking = true;
            picker.note = "Clicca in qualsiasi punto dello schermo per prendere il colore (tasto destro per annullare).".to_string();
            return Task::perform(
                async {
                    let (sender, receiver) = futures::channel::oneshot::channel();
                    std::thread::spawn(move || {
                        let _ = sender.send(pick_screen_color());
                    });
                    receiver
                        .await
                        .unwrap_or_else(|_| Err("prelievo dallo schermo interrotto".to_string()))
                },
                |result| Msg::ColorPicker(Edit::Picked(result)),
            );
        }
        Edit::Picked(result) => {
            if let Some(picker) = state.color_picker.as_mut() {
                picker.picking = false;
                match result {
                    Ok((r, g, b)) => {
                        picker.rgb = (r, g, b);
                        picker.input = format!("#{r:02X}{g:02X}{b:02X}");
                        picker.note = format!("Colore preso: #{r:02X}{g:02X}{b:02X}");
                    }
                    Err(error) => {
                        picker.note = format!("Prelievo dallo schermo non riuscito: {error}");
                    }
                }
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

/// Estrae un canale da un valore pixel X11 secondo maschera e bit.
fn channel_from_mask(pixel: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 0;
    }
    let shift = mask.trailing_zeros();
    let bits = mask.count_ones();
    let value = (pixel & mask) >> shift;
    let max = (1_u32 << bits) - 1;
    (value * 255)
        .checked_div(max)
        .map_or(0, |scaled| scaled as u8)
}

fn pixel_rgb(
    data: &[u8],
    lsb_first: bool,
    red_mask: u32,
    green_mask: u32,
    blue_mask: u32,
) -> Option<(u8, u8, u8)> {
    if data.is_empty() || data.len() > 4 {
        return None;
    }
    let mut raw = [0_u8; 4];
    raw[..data.len()].copy_from_slice(data);
    let pixel = if lsb_first {
        u32::from_le_bytes(raw)
    } else {
        u32::from_be_bytes(raw)
    };
    Some((
        channel_from_mask(pixel, red_mask),
        channel_from_mask(pixel, green_mask),
        channel_from_mask(pixel, blue_mask),
    ))
}

/// Prelievo diretto del colore cliccato: nessuno screenshot mostrato,
/// si aspetta un clic globale e si legge il pixel sotto il puntatore.
fn pick_screen_color() -> Result<(u8, u8, u8), String> {
    #[cfg(target_os = "linux")]
    {
        pick_x11()
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err("prelievo globale del colore non disponibile su questa piattaforma".to_string())
    }
}

/// Su X11: grab del puntatore sulla root window, attesa del clic e
/// lettura del singolo pixel alla posizione del clic (tasto destro = annulla).
#[cfg(target_os = "linux")]
fn pick_x11() -> Result<(u8, u8, u8), String> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{
        ConnectionExt as _, EventMask, GrabMode, GrabStatus, ImageFormat,
    };

    let (conn, screen_no) = x11rb::rust_connection::RustConnection::connect(None)
        .map_err(|error| format!("X11: {error}"))?;
    let root = {
        let setup = conn.setup();
        let screen = setup
            .roots
            .get(screen_no)
            .ok_or_else(|| "X11: schermo assente".to_string())?;
        screen.root
    };
    let grabbed = conn
        .grab_pointer(
            false,
            root,
            EventMask::BUTTON_PRESS,
            GrabMode::ASYNC,
            GrabMode::ASYNC,
            x11rb::NONE,
            x11rb::NONE,
            x11rb::CURRENT_TIME,
        )
        .map_err(|error| format!("X11: {error}"))?
        .reply()
        .map_err(|error| format!("X11: {error}"))?;
    if grabbed.status != GrabStatus::SUCCESS {
        return Err("X11: puntatore occupato da un altro programma".to_string());
    }
    let pressed = (|| -> Result<x11rb::protocol::xproto::ButtonPressEvent, String> {
        loop {
            if let x11rb::protocol::Event::ButtonPress(event) = conn
                .wait_for_event()
                .map_err(|error| format!("X11: {error}"))?
            {
                return Ok(event);
            }
        }
    })();
    if let Ok(cookie) = conn.ungrab_pointer(x11rb::CURRENT_TIME) {
        let _ = cookie.check();
    }
    let event = pressed?;
    if event.detail == 3 {
        return Err("annullato".to_string());
    }
    let (target_root, target_visual, lsb_first) = {
        let setup = conn.setup();
        let screen = setup
            .roots
            .get(screen_no)
            .ok_or_else(|| "X11: schermo assente".to_string())?;
        let visual = screen
            .allowed_depths
            .iter()
            .flat_map(|depth| depth.visuals.iter())
            .find(|visual| visual.visual_id == screen.root_visual)
            .ok_or_else(|| "X11: visuale root non trovata".to_string())?;
        (
            screen.root,
            (visual.red_mask, visual.green_mask, visual.blue_mask),
            setup.image_byte_order == x11rb::protocol::xproto::ImageOrder::LSB_FIRST,
        )
    };
    let reply = conn
        .get_image(
            ImageFormat::Z_PIXMAP,
            target_root,
            event.root_x,
            event.root_y,
            1,
            1,
            u32::MAX,
        )
        .map_err(|error| format!("X11: {error}"))?
        .reply()
        .map_err(|error| format!("X11: {error}"))?;
    let (red_mask, green_mask, blue_mask) = target_visual;
    pixel_rgb(&reply.data, lsb_first, red_mask, green_mask, blue_mask)
        .ok_or_else(|| "X11: pixel non leggibile".to_string())
}

/// Tooltip informativo (pattern di `toolbars`/`menu_view`): Bottom,
/// ritardo 500 ms, box da `menu_view::tooltip_box`.
fn tip_wrap<'a>(c: Chrome, elem: Element<'a, Msg>, tip: &str) -> Element<'a, Msg> {
    iced::widget::tooltip(
        elem,
        crate::menu_view::tooltip_box(tip, c.panel_alt, c.border, c.text),
        iced::widget::tooltip::Position::Bottom,
    )
    .delay(std::time::Duration::from_millis(500))
    .gap(4)
    .into()
}

/// Riga etichetta + slider + valore numerico del creatore colore.
fn slider_row<'a>(
    c: Chrome,
    label: &str,
    value: String,
    slider: Element<'a, Msg>,
) -> Element<'a, Msg> {
    row![
        text(label.to_string())
            .size(12)
            .color(c.text_dim)
            .width(Length::Fixed(28.0)),
        slider,
        text(value)
            .size(12)
            .color(c.text)
            .width(Length::Fixed(44.0)),
    ]
    .spacing(8)
    .align_y(iced::alignment::Vertical::Center)
    .into()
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
            let insert_tip = format!(
                "Inserisce «{value}» ({label}) nel documento, al cursore o sostituendo la selezione. Non chiude il selettore: puoi inserire più rappresentazioni di fila."
            );
            let copy_tip = format!(
                "Copia «{value}» ({label}) negli appunti, per incollarla in un'altra app o in un foglio di stile. Non modifica il documento e non chiude il selettore."
            );
            row = row.push(tip_wrap(
                c,
                settings_button(
                    c,
                    "Inserisci",
                    Msg::ColorPicker(Edit::Insert(value.clone())),
                ),
                &insert_tip,
            ));
            row = row.push(tip_wrap(
                c,
                settings_button(c, "Copia", Msg::ColorPicker(Edit::Copy(value.clone()))),
                &copy_tip,
            ));
        }
        rows = rows.push(row);
    }
    let swatch_color = parsed.map(|(r, g, b)| Color::from_rgb8(r, g, b));
    // Creatore visuale: slider RGB/HSV, campioni, eyedropper.
    let (cr, cg, cb) = picker.rgb;
    let (ch, cs, cv) = rgb_to_hsv(cr, cg, cb);
    let mut creators = column![
        text("Crea il colore:").size(12).color(c.text_dim),
        tip_wrap(
            c,
            slider_row(
                c,
                "R",
                cr.to_string(),
                iced::widget::slider(0..=255_u8, cr, move |v| {
                    Msg::ColorPicker(Edit::Rgb(v, cg, cb))
                })
                .width(Length::Fill)
                .into(),
            ),
            "Rosso (0–255): alza o abbassa solo la componente rossa. Muoverlo aggiorna subito anteprima, campo testuale e rappresentazioni HEX/RGB/HSL; usalo per correggere un colore esistente.",
        ),
        tip_wrap(
            c,
            slider_row(
                c,
                "G",
                cg.to_string(),
                iced::widget::slider(0..=255_u8, cg, move |v| {
                    Msg::ColorPicker(Edit::Rgb(cr, v, cb))
                })
                .width(Length::Fill)
                .into(),
            ),
            "Verde (0–255): alza o abbassa solo la componente verde. Muoverlo aggiorna subito anteprima, campo testuale e rappresentazioni HEX/RGB/HSL; usalo per correggere un colore esistente.",
        ),
        tip_wrap(
            c,
            slider_row(
                c,
                "B",
                cb.to_string(),
                iced::widget::slider(0..=255_u8, cb, move |v| {
                    Msg::ColorPicker(Edit::Rgb(cr, cg, v))
                })
                .width(Length::Fill)
                .into(),
            ),
            "Blu (0–255): alza o abbassa solo la componente blu. Muoverlo aggiorna subito anteprima, campo testuale e rappresentazioni HEX/RGB/HSL; usalo per correggere un colore esistente.",
        ),
        tip_wrap(
            c,
            slider_row(
                c,
                "H",
                format!("{ch}°"),
                iced::widget::slider(0..=359_u16, ch, move |v| {
                    let (r, g, b) = hsv_to_rgb(v, cs, cv);
                    Msg::ColorPicker(Edit::Rgb(r, g, b))
                })
                .width(Length::Fill)
                .into(),
            ),
            "Tonalità (0–359°): ruota il colore sulla ruota cromatica tenendo fisse saturazione e luminosità. Utile per varianti vicine (es. azzurro → verde → giallo) senza ripartire da zero.",
        ),
        tip_wrap(
            c,
            slider_row(
                c,
                "S",
                format!("{cs}%"),
                iced::widget::slider(0..=100_u8, cs, move |v| {
                    let (r, g, b) = hsv_to_rgb(ch, v, cv);
                    Msg::ColorPicker(Edit::Rgb(r, g, b))
                })
                .width(Length::Fill)
                .into(),
            ),
            "Saturazione (0–100%): a 0% il colore è un grigio neutro, a 100% è il più intenso della sua tonalità. Regola quanto una tinta è spenta o vivida, senza cambiarne la famiglia.",
        ),
        tip_wrap(
            c,
            slider_row(
                c,
                "V",
                format!("{cv}%"),
                iced::widget::slider(0..=100_u8, cv, move |v| {
                    let (r, g, b) = hsv_to_rgb(ch, cs, v);
                    Msg::ColorPicker(Edit::Rgb(r, g, b))
                })
                .width(Length::Fill)
                .into(),
            ),
            "Valore/luminosità (0–100%): a 0% è nero, a 100% la tinta piena della tonalità scelta. Più pratico di R/G/B per schiarire o scurire un colore mantenendone il carattere.",
        ),
    ]
    .spacing(6);
    creators = creators.push(text("Campioni:").size(12).color(c.text_dim));
    for chunk in SWATCHES.chunks(8) {
        let mut swatches = row![].spacing(4);
        for &(sr, sg, sb) in chunk {
            let swatch_tip = format!(
                "Campione #{sr:02X}{sg:02X}{sb:02X}: un clic lo applica come colore corrente (slider, anteprima e campo si aggiornano). È un colore web comune, comodo come base da rifinire con gli slider."
            );
            swatches = swatches.push(tip_wrap(
                c,
                mouse_area(
                    container(
                        Space::new()
                            .width(Length::Fixed(30.0))
                            .height(Length::Fixed(22.0)),
                    )
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color::from_rgb8(sr, sg, sb))),
                        border: Border {
                            color: c.border,
                            width: 1.0,
                            radius: 3.0.into(),
                        },
                        ..Default::default()
                    }),
                )
                .on_press(Msg::ColorPicker(Edit::Rgb(sr, sg, sb)))
                .into(),
                &swatch_tip,
            ));
        }
        creators = creators.push(swatches);
    }
    creators = creators.push(
        row![
            tip_wrap(
                c,
                dynamic_button_enabled(
                    c,
                    "Prendi dallo schermo…",
                    !picker.picking,
                    Msg::ColorPicker(Edit::Capture),
                ),
                "Clicca questo pulsante e poi clicca in un punto qualsiasi dello schermo: il colore del pixel sotto il mouse viene letto direttamente, senza screenshot. Tasto destro per annullare; richiede un ambiente X11.",
            ),
            text(if picker.picking {
                "Clicca in un punto qualsiasi dello schermo…"
            } else {
                "poi clicca in un punto qualsiasi dello schermo"
            })
            .size(11)
            .color(c.text_dim),
        ]
        .spacing(8)
        .align_y(iced::alignment::Vertical::Center),
    );
    if !picker.note.is_empty() {
        creators = creators.push(text(picker.note.clone()).size(12).color(c.text_dim));
    }
    let panel = container(scrollable(
        column![
            row![
                text("Selettore colore").size(20).color(c.text),
                Space::new().width(Length::Fill),
                tip_wrap(
                    c,
                    settings_button(c, "Chiudi", Msg::ColorPicker(Edit::Close)),
                    "Chiude il selettore senza inserire nulla nel documento. Stesso effetto con un clic fuori dal pannello.",
                ),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            row![
                tip_wrap(
                    c,
                    text_input("Colore (#RGB, nome CSS, rgb(…))", &picker.input)
                        .style(qt_line_edit_style(c))
                        .id(COLOR_INPUT)
                        .on_input(|value| Msg::ColorPicker(Edit::Input(value)))
                        .padding(Padding::from([6.0, 10.0]))
                        .width(Length::Fill)
                        .into(),
                    "Accetta #RGB, #RRGGBB, un nome CSS (es. coral) o rgb(…). Mentre digiti un valore valido, slider e anteprima si aggiornano; con un valore non valido restano all'ultimo colore valido e sotto compare «Colore non valido».",
                ),
                tip_wrap(
                    c,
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
                    })
                    .into(),
                    "Anteprima del colore attualmente valido (da campo, slider, campioni o prelievo dallo schermo). È solo visiva: per usarla nel testo premi «Inserisci» in una rappresentazione qui sotto.",
                ),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            creators,
            if parsed.is_none() {
                text("Colore non valido").size(12).color(c.text_dim)
            } else {
                text("Rappresentazioni:").size(12).color(c.text_dim)
            },
            rows,
        ]
        .spacing(12)
        .height(Length::Fill),
    ))
    // Pannello ampio e alto quanto basta: prima 560×640 stretto, poi
    // 720 px con lo screenshot; ora si adatta alla finestra (640–960 ×
    // 460–900) senza tagliare le rappresentazioni.
    .width(Length::Fixed((state.window_size.0 - 80.0).clamp(640.0, 960.0)))
    .height(Length::Fixed(
        (state.window_size.1 - 32.0).clamp(460.0, 900.0),
    ))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_round_trips_through_rgb() {
        for rgb in [
            (0_u8, 0_u8, 0_u8),
            (255, 255, 255),
            (255, 0, 0),
            (48, 140, 198),
            (229, 83, 75),
            (12, 200, 90),
        ] {
            let (h, s, v) = rgb_to_hsv(rgb.0, rgb.1, rgb.2);
            let back = hsv_to_rgb(h, s, v);
            for (got, want) in [back.0, back.1, back.2].iter().zip([rgb.0, rgb.1, rgb.2]) {
                assert!(
                    got.abs_diff(want) <= 2,
                    "{rgb:?} via HSV({h},{s},{v}) = {back:?}"
                );
            }
        }
        assert_eq!(rgb_to_hsv(255, 0, 0), (0, 100, 100));
        assert_eq!(hsv_to_rgb(240, 100, 100), (0, 0, 255));
    }

    #[test]
    fn x11_channel_extraction_scales_by_mask() {
        // Rosso in 5 bit (tipico 565): 0b11111 << 11 → 255.
        assert_eq!(channel_from_mask(0b11111 << 11, 0b11111 << 11), 255);
        assert_eq!(channel_from_mask(0, 0xFF), 0);
        assert_eq!(channel_from_mask(0xAB, 0xFF), 0xAB);
        // Pixel X11 32-bit BGRA little-endian (byte 0 = blu).
        assert_eq!(
            pixel_rgb(
                &[0x30, 0x80, 0xCC, 0x00],
                true,
                0xFF0000,
                0x00FF00,
                0x0000FF
            ),
            Some((0xCC, 0x80, 0x30))
        );
    }
}
