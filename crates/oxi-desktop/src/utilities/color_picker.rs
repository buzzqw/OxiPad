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
    /// «Prendi dallo schermo…»: cattura lo schermo in background.
    Capture,
    /// Esito della cattura: `(pixel RGBA, larghezza, altezza)`.
    Captured(Result<(Vec<u8>, u32, u32), String>),
    /// Posizione del mouse sullo screenshot mostrato.
    ShotMove(f32, f32),
    /// Click sullo screenshot: prende il colore al punto.
    ShotPick,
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
    /// Screenshot per l'eyedropper: `(pixel RGBA, larghezza, altezza)`.
    pub(crate) screenshot: Option<(Vec<u8>, u32, u32)>,
    /// Ultima posizione del mouse sullo screenshot (coordinate locali
    /// all'immagine come è mostrata).
    pub(crate) shot_point: Option<(f32, f32)>,
    /// Nota/avviso mostrato nel dialogo (esiti della cattura schermo).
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
            return Task::perform(
                async {
                    let (sender, receiver) = futures::channel::oneshot::channel();
                    std::thread::spawn(move || {
                        let _ = sender.send(capture_screen());
                    });
                    receiver
                        .await
                        .unwrap_or_else(|_| Err("cattura dello schermo interrotta".to_string()))
                },
                |result| Msg::ColorPicker(Edit::Captured(result)),
            );
        }
        Edit::Captured(result) => {
            if let Some(picker) = state.color_picker.as_mut() {
                match result {
                    Ok((pixels, width, height)) => {
                        picker.screenshot = Some((pixels, width, height));
                        picker.shot_point = None;
                        picker.note = "Clicca un punto dello screenshot per prendere il colore lì."
                            .to_string();
                    }
                    Err(error) => {
                        picker.note = format!("Cattura dello schermo non riuscita: {error}");
                    }
                }
            }
        }
        Edit::ShotMove(x, y) => {
            if let Some(picker) = state.color_picker.as_mut() {
                picker.shot_point = Some((x, y));
            }
        }
        Edit::ShotPick => {
            if let Some(picker) = state.color_picker.as_mut()
                && let Some((pixels, width, height)) = picker.screenshot.as_ref()
                && let Some(point) = picker.shot_point
                && let Some((r, g, b)) = sample_shot(pixels, *width, *height, point)
            {
                picker.rgb = (r, g, b);
                picker.input = format!("#{r:02X}{g:02X}{b:02X}");
                picker.note = format!("Colore preso: #{r:02X}{g:02X}{b:02X}");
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

/// Dimensioni di visualizzazione dello screenshot nel dialogo:
/// larghezza piena (512 px utili nel pannello da 560), altezza in
/// proporzione ma cappata a 240 px.
fn shot_display_dims(width: u32, height: u32) -> (f32, f32) {
    let display_w = 512.0_f32;
    let display_h = (display_w * height as f32 / (width.max(1) as f32)).clamp(48.0, 240.0);
    (display_w, display_h)
}

/// Campione RGBA allo screenshot: converte il punto locale
/// all'immagine mostrata nelle coordinate del pixel reale.
fn sample_shot(pixels: &[u8], width: u32, height: u32, point: (f32, f32)) -> Option<(u8, u8, u8)> {
    let (display_w, display_h) = shot_display_dims(width, height);
    if width == 0 || height == 0 || point.0 < 0.0 || point.1 < 0.0 {
        return None;
    }
    let x = ((point.0 / display_w) * width as f32) as u32;
    let y = ((point.1 / display_h) * height as f32) as u32;
    let index = (y.min(height - 1) * width + x.min(width - 1)) as usize * 4;
    let pixel = pixels.get(index..index + 3)?;
    Some((pixel[0], pixel[1], pixel[2]))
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

/// Cattura l'intero schermo in RGBA. Su X11 legge la root window con
/// x11rb; in fallback usa `grim` (compositori Wayland wlroots) o
/// `import` (ImageMagick, X11). Su Wayland non-wlroots senza XWayland
/// non esiste un modo per un'app di leggere pixel globali: errore onesto.
fn capture_screen() -> Result<(Vec<u8>, u32, u32), String> {
    let mut errors = Vec::new();
    #[cfg(target_os = "linux")]
    match capture_x11() {
        Ok(shot) => return Ok(shot),
        Err(error) => errors.push(error),
    }
    for (program, args) in [
        ("grim", vec!["-t", "png", "-"]),
        ("import", vec!["-window", "root", "png:-"]),
    ] {
        match capture_tool(program, &args) {
            Ok(shot) => return Ok(shot),
            Err(error) => errors.push(format!("{program}: {error}")),
        }
    }
    Err(errors.join("; "))
}

#[cfg(target_os = "linux")]
fn capture_x11() -> Result<(Vec<u8>, u32, u32), String> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt as _, ImageFormat};
    let (conn, screen_no) = x11rb::rust_connection::RustConnection::connect(None)
        .map_err(|error| format!("X11: {error}"))?;
    let setup = conn.setup();
    let screen = setup
        .roots
        .get(screen_no)
        .ok_or_else(|| "X11: schermo assente".to_string())?;
    let width = u32::from(screen.width_in_pixels);
    let height = u32::from(screen.height_in_pixels);
    if width == 0 || height == 0 {
        return Err("X11: schermo senza dimensioni".to_string());
    }
    let visual = screen
        .allowed_depths
        .iter()
        .flat_map(|depth| depth.visuals.iter())
        .find(|visual| visual.visual_id == screen.root_visual)
        .ok_or_else(|| "X11: visuale root non trovata".to_string())?;
    let (red_mask, green_mask, blue_mask) = (visual.red_mask, visual.green_mask, visual.blue_mask);
    let reply = conn
        .get_image(
            ImageFormat::Z_PIXMAP,
            screen.root,
            0,
            0,
            screen.width_in_pixels,
            screen.height_in_pixels,
            u32::MAX,
        )
        .map_err(|error| format!("X11: {error}"))?
        .reply()
        .map_err(|error| format!("X11: {error}"))?;
    let total = (width * height) as usize;
    let bytes_per_pixel = reply.data.len() / total.max(1);
    if !(3..=4).contains(&bytes_per_pixel) || reply.data.len() < total * bytes_per_pixel {
        return Err("X11: formato immagine inatteso".to_string());
    }
    let lsb_first = setup.image_byte_order == x11rb::protocol::xproto::ImageOrder::LSB_FIRST;
    let mut rgba = Vec::with_capacity(total * 4);
    for chunk in reply.data[..total * bytes_per_pixel].chunks_exact(bytes_per_pixel) {
        let mut raw = [0_u8; 4];
        raw[..chunk.len()].copy_from_slice(chunk);
        let pixel = if lsb_first {
            u32::from_le_bytes(raw)
        } else {
            u32::from_be_bytes(raw)
        };
        rgba.push(channel_from_mask(pixel, red_mask));
        rgba.push(channel_from_mask(pixel, green_mask));
        rgba.push(channel_from_mask(pixel, blue_mask));
        rgba.push(255);
    }
    Ok((rgba, width, height))
}

/// Cattura tramite un tool esterno che scrive una PNG su stdout.
fn capture_tool(program: &str, args: &[&str]) -> Result<(Vec<u8>, u32, u32), String> {
    let output = std::process::Command::new(program)
        .args(args)
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() || output.stdout.is_empty() {
        return Err(format!("uscita {}", output.status));
    }
    let decoded = ::image::ImageReader::new(std::io::Cursor::new(output.stdout))
        .with_guessed_format()
        .map_err(|error| error.to_string())?
        .decode()
        .map_err(|error| error.to_string())?;
    let (width, height) = (decoded.width(), decoded.height());
    Ok((decoded.to_rgba8().into_raw(), width, height))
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
                settings_button(c, "Prendi dallo schermo…", Msg::ColorPicker(Edit::Capture)),
                "Cattura l'intero schermo in background e mostra lo screenshot qui sotto: poi clicca un punto dell'immagine per prelevare il colore di quel pixel. Su Wayland senza supporto alla cattura può fallire, e l'errore viene mostrato nella nota del dialogo.",
            ),
            text("poi clicca un punto dell'immagine")
                .size(11)
                .color(c.text_dim),
        ]
        .spacing(8)
        .align_y(iced::alignment::Vertical::Center),
    );
    if !picker.note.is_empty() {
        creators = creators.push(text(picker.note.clone()).size(12).color(c.text_dim));
    }
    if let Some((pixels, shot_w, shot_h)) = &picker.screenshot {
        let (display_w, display_h) = shot_display_dims(*shot_w, *shot_h);
        let handle = iced::widget::image::Handle::from_rgba(*shot_w, *shot_h, pixels.clone());
        let shot = mouse_area(
            iced::widget::image(handle)
                .width(Length::Fixed(display_w))
                .height(Length::Fixed(display_h))
                .content_fit(iced::ContentFit::Fill),
        )
        .on_move(|point| Msg::ColorPicker(Edit::ShotMove(point.x, point.y)))
        .on_press(Msg::ColorPicker(Edit::ShotPick));
        creators = creators.push(
            text("Screenshot — clicca un punto per prendere il colore lì:")
                .size(12)
                .color(c.text_dim),
        );
        creators = creators.push(tip_wrap(
            c,
            shot.into(),
            "Muovi il mouse per puntare un pixel, clicca per confermare: il colore preso aggiorna slider, anteprima e campo, e la nota sopra conferma il valore HEX.",
        ));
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
    // Prima 560×640: valori HEX/RGB/HSL a capo accanto ai pulsanti e
    // screenshot (512 px) a ridosso della barra di scorrimento.
    .width(Length::Fixed(720.0))
    .height(Length::Fixed((state.window_size.1 - 40.0).clamp(400.0, 800.0)))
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
    fn shot_sampling_maps_display_point_to_pixel() {
        // Screenshot 4×2: pixel (2,1) è il terzo della seconda riga.
        let mut pixels = vec![0_u8; 4 * 2 * 4];
        let at = 24; // (riga 1 × larghezza 4 + colonna 2) × 4 byte RGBA
        pixels[at..at + 4].copy_from_slice(&[10, 20, 30, 255]);
        let (display_w, display_h) = shot_display_dims(4, 2);
        // Centro del pixel (2,1) nelle coordinate di visualizzazione.
        let point = (display_w * 2.5 / 4.0, display_h * 1.5 / 2.0);
        assert_eq!(sample_shot(&pixels, 4, 2, point), Some((10, 20, 30)));
        assert_eq!(sample_shot(&pixels, 4, 2, (-1.0, 0.0)), None);
    }

    #[test]
    fn x11_channel_extraction_scales_by_mask() {
        // Rosso in 5 bit (tipico 565): 0b11111 << 11 → 255.
        assert_eq!(channel_from_mask(0b11111 << 11, 0b11111 << 11), 255);
        assert_eq!(channel_from_mask(0, 0xFF), 0);
        assert_eq!(channel_from_mask(0xAB, 0xFF), 0xAB);
    }

    #[test]
    fn capture_screen_soft_fails_without_a_display() {
        // Su una macchina con schermo cattura davvero; senza, errore
        // spiegato (mai panic né schermo vuoto spacciato per colore).
        match capture_screen() {
            Ok((pixels, width, height)) => {
                assert!(width > 0 && height > 0);
                assert_eq!(pixels.len(), (width * height * 4) as usize);
            }
            Err(error) => assert!(!error.is_empty()),
        }
    }
}
