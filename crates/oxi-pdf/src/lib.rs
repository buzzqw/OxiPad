//! Rasterizzazione della prima pagina di un PDF, senza C++ né GPU (D-10).
//!
//! `hayro` è un renderer PDF puro Rust. OxiPad lo usa per il pannello
//! Preview: il risultato è un PNG già pronto per `iced::widget::image`.

#![forbid(unsafe_code)]

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};

/// Dimensione massima di una pagina rasterizzata, in pixel.
pub const MAX_SIDE: f32 = 4096.0;
/// Scala predefinita per l'anteprima.
pub const DEFAULT_SCALE: f32 = 1.5;

#[derive(Debug)]
pub enum PdfError {
    Parse(String),
    Empty,
    Render(String),
}

impl std::fmt::Display for PdfError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Parse(error) => write!(f, "PDF non valido: {error}"),
            Self::Empty => f.write_str("il PDF non contiene pagine"),
            Self::Render(error) => write!(f, "rendering PDF: {error}"),
        }
    }
}

impl std::error::Error for PdfError {}

/// Numero di pagine del PDF.
pub fn page_count(bytes: &[u8]) -> Result<usize, PdfError> {
    let pdf = Pdf::new(bytes.to_vec()).map_err(|error| PdfError::Parse(format!("{error:?}")))?;
    Ok(pdf.pages().len())
}

/// Dimensioni della pagina in punti PDF (0-based).
pub fn page_dimensions(bytes: Vec<u8>, page_index: usize) -> Result<(f32, f32), PdfError> {
    let pdf = Pdf::new(bytes).map_err(|error| PdfError::Parse(format!("{error:?}")))?;
    let Some(page) = pdf.pages().get(page_index) else {
        return Err(PdfError::Empty);
    };
    Ok(page.render_dimensions())
}

/// Rasterizza la prima pagina in PNG.
pub fn render_first_page_png(bytes: Vec<u8>, scale: f32) -> Result<Vec<u8>, PdfError> {
    render_page_png(bytes, 0, scale)
}

/// Rasterizza una pagina (0-based) in PNG. La scala viene ridotta se la pagina
/// supererebbe [`MAX_SIDE`], per non allocare bitmap arbitrariamente grandi.
/// Come [`render_page_png`], ritagliando i margini indicati
/// (punti PDF: alto, basso, sinistra, destra) prima della
/// codifica: è il crop delle pagine upstream sul render, non
/// una modifica del `CropBox` del file.
pub fn render_page_png_cropped(
    bytes: Vec<u8>,
    page_index: usize,
    scale: f32,
    crop: (f32, f32, f32, f32),
) -> Result<Vec<u8>, PdfError> {
    let (top, bottom, left, right) = crop;
    if top <= 0.0 && bottom <= 0.0 && left <= 0.0 && right <= 0.0 {
        return render_page_png(bytes, page_index, scale);
    }
    let (page_w, page_h) = page_dimensions(bytes.clone(), page_index)?;
    let png = render_page_png(bytes, page_index, scale)?;
    let img = image::load_from_memory(&png).map_err(|error| PdfError::Render(error.to_string()))?;
    let (image_w, image_h) = (img.width(), img.height());
    let x0 = (left / page_w.max(1.0) * image_w as f32)
        .round()
        .clamp(0.0, image_w as f32) as u32;
    let y0 = (top / page_h.max(1.0) * image_h as f32)
        .round()
        .clamp(0.0, image_h as f32) as u32;
    let x1 = (image_w as f32 - right / page_w.max(1.0) * image_w as f32)
        .round()
        .clamp(x0 as f32 + 1.0, image_w as f32) as u32;
    let y1 = (image_h as f32 - bottom / page_h.max(1.0) * image_h as f32)
        .round()
        .clamp(y0 as f32 + 1.0, image_h as f32) as u32;
    if x1 <= x0 || y1 <= y0 {
        return Err(PdfError::Empty);
    }
    let cropped = image::imageops::crop_imm(&img, x0, y0, x1 - x0, y1 - y0).to_image();
    let mut out = Vec::new();
    cropped
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .map_err(|error| PdfError::Render(error.to_string()))?;
    Ok(out)
}

pub fn render_page_png(bytes: Vec<u8>, page_index: usize, scale: f32) -> Result<Vec<u8>, PdfError> {
    let pdf = Pdf::new(bytes).map_err(|error| PdfError::Parse(format!("{error:?}")))?;
    let Some(page) = pdf.pages().get(page_index) else {
        return Err(PdfError::Empty);
    };
    let (width, height) = page.render_dimensions();
    let requested = scale.max(0.1);
    let limit = requested
        .min(MAX_SIDE / width.max(1.0))
        .min(MAX_SIDE / height.max(1.0));
    let scale = requested.min(limit).max(0.1);

    let cache = RenderCache::new();
    let pixmap = render(
        page,
        &cache,
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );
    pixmap
        .into_png()
        .map_err(|error| PdfError::Render(format!("{error:?}")))
}

/// True se i byte iniziano con la firma PDF.
pub fn looks_like_pdf(bytes: &[u8]) -> bool {
    bytes.starts_with(b"%PDF-")
}

/// Dimensioni A4 in punti PDF e impaginazione del testo.
const PAGE_WIDTH: f32 = 595.0;
const PAGE_HEIGHT: f32 = 842.0;
const MARGIN: f32 = 40.0;
const FONT_SIZE: f32 = 10.0;
const LINE_HEIGHT: f32 = 14.0;

/// Carica il primo font sans di sistema (per nome famiglia generica)
/// tramite fontdb; restituisce (dati, indice nella facciata).
fn load_system_font() -> Option<(std::sync::Arc<Vec<u8>>, u32)> {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();
    let id = db.query(&fontdb::Query {
        families: &[fontdb::Family::SansSerif],
        stretch: fontdb::Stretch::Normal,
        style: fontdb::Style::Normal,
        weight: fontdb::Weight::NORMAL,
    })?;
    let mut face_data: Option<(std::sync::Arc<Vec<u8>>, u32)> = None;
    db.with_face_data(id, |data, index| {
        face_data = Some((std::sync::Arc::new(data.to_vec()), index));
    });
    face_data
}

/// Larghezza di una stringa in punti con le metriche reali del font
/// (`ttf-parser`), usata per l'a-capo ai margini (niente conteggi a
/// caratteri fissi).
fn text_width(face: &ttf_parser::Face<'_>, text: &str, size: f32) -> f32 {
    let scale = size / face.units_per_em() as f32;
    text.chars()
        .map(|ch| {
            face.glyph_index(ch)
                .and_then(|glyph| face.glyph_hor_advance(glyph))
                .map_or(size * 0.5, |advance| f32::from(advance) * scale)
        })
        .sum()
}

/// Spezzatura a parole entro `max_width`; parole più lunghe della
/// riga vengono spezzate per caratteri. Le righe logiche vuote
/// restano una riga vuota.
fn wrap_line(line: &str, face: &ttf_parser::Face<'_>, max_width: f32) -> Vec<String> {
    let width = |s: &str| text_width(face, s, FONT_SIZE);
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in line.split(' ') {
        if width(word) > max_width {
            if !current.is_empty() {
                lines.push(std::mem::take(&mut current));
            }
            let mut chunk = String::new();
            for ch in word.chars() {
                let candidate = format!("{chunk}{ch}");
                if width(&candidate) > max_width && !chunk.is_empty() {
                    lines.push(std::mem::take(&mut chunk));
                    chunk = ch.to_string();
                } else {
                    chunk = candidate;
                }
            }
            current = chunk;
            continue;
        }
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{current} {word}")
        };
        if width(&candidate) <= max_width || current.is_empty() {
            current = candidate;
        } else {
            lines.push(std::mem::take(&mut current));
            current = word.to_string();
        }
    }
    lines.push(current);
    lines
}

/// PDF con una pagina vuota via krilla (fallback senza font di
/// sistema: documento valido, nessuna riga disegnata).
fn blank_pdf() -> Vec<u8> {
    let mut document = krilla::Document::new();
    let mut page = document
        .start_page_with(krilla::page::PageSettings::from_wh(PAGE_WIDTH, PAGE_HEIGHT).unwrap());
    page.surface().finish();
    page.finish();
    document.finish().unwrap_or_default()
}

/// Genera un PDF di testo impaginato con krilla (come la stampa su
/// PDF di NotePadPQ, `QTextDocument.print` su `QPrinter`): pagine
/// A4, font sans di sistema incorporato e subsettato da krilla,
/// shaping Unicode (rustybuzz), a-capo con metriche reali.
#[must_use]
pub fn text_pdf(text: &str) -> Vec<u8> {
    let Some((font_data, face_index)) = load_system_font() else {
        return blank_pdf();
    };
    let Ok(face) = ttf_parser::Face::parse(&font_data, face_index) else {
        return blank_pdf();
    };
    let Some(font) = krilla::text::Font::new(font_data.clone().into(), face_index) else {
        return blank_pdf();
    };
    let max_width = PAGE_WIDTH - 2.0 * MARGIN;
    let mut lines: Vec<String> = Vec::new();
    for logical in text.lines() {
        let expanded = logical.replace('\t', "    ");
        lines.extend(wrap_line(&expanded, &face, max_width));
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    let per_page = ((PAGE_HEIGHT - 2.0 * MARGIN) / LINE_HEIGHT) as usize;

    let mut document = krilla::Document::new();
    for page_lines in lines.chunks(per_page.max(1)) {
        let mut page = document
            .start_page_with(krilla::page::PageSettings::from_wh(PAGE_WIDTH, PAGE_HEIGHT).unwrap());
        let mut surface = page.surface();
        surface.set_fill(Some(krilla::paint::Fill {
            paint: krilla::color::rgb::Color::new(0, 0, 0).into(),
            opacity: krilla::num::NormalizedF32::ONE,
            rule: Default::default(),
        }));
        for (index, line) in page_lines.iter().enumerate() {
            if line.is_empty() {
                continue;
            }
            let y = MARGIN + FONT_SIZE + index as f32 * LINE_HEIGHT;
            surface.draw_text(
                krilla::geom::Point::from_xy(MARGIN, y),
                font.clone(),
                FONT_SIZE,
                line,
                false,
                krilla::text::TextDirection::Auto,
            );
        }
        surface.finish();
        page.finish();
    }
    document.finish().unwrap_or_else(|_| blank_pdf())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal_pdf() -> Vec<u8> {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] >>".to_string(),
        ];
        let mut pdf = String::from("%PDF-1.4\n");
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            pdf.push_str(&format!("{} 0 obj\n{object}\nendobj\n", index + 1));
        }
        let xref = pdf.len();
        pdf.push_str(&format!("xref\n0 {}\n", objects.len() + 1));
        pdf.push_str("0000000000 65535 f \n");
        for offset in &offsets {
            pdf.push_str(&format!("{offset:010} 00000 n \n"));
        }
        pdf.push_str(&format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        ));
        pdf.into_bytes()
    }

    #[test]
    fn renders_the_first_page_to_png() {
        let png = render_first_page_png(minimal_pdf(), 1.0).unwrap();
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
        assert!(png.len() > 100);
    }

    #[test]
    fn counts_pages_and_rejects_out_of_range() {
        let bytes = minimal_pdf();
        assert_eq!(page_count(&bytes).unwrap(), 1);
        assert!(render_page_png(bytes, 1, 1.0).is_err());
    }

    #[test]
    fn text_pdf_paginates_and_renders_with_embedded_font() {
        let text = "citta d'arte\n".repeat(120);
        let bytes = text_pdf(&text);
        assert!(looks_like_pdf(&bytes));
        assert_eq!(page_count(&bytes).unwrap(), 3);
        // Il PDF generato deve essere rileggibile dal renderer hayro.
        let png = render_page_png(bytes, 0, 0.5).unwrap();
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));

        let accented = text_pdf("citt\u{e0} funzionale \u{1f600}");
        assert_eq!(page_count(&accented).unwrap(), 1);
        let png = render_page_png(accented, 0, 0.5).unwrap();
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));

        let blank = text_pdf("");
        assert_eq!(page_count(&blank).unwrap(), 1);
    }

    #[test]
    fn cropped_page_is_narrower_than_full_page() {
        let full = render_page_png(text_pdf("hello world"), 0, 1.0).unwrap();
        let cropped =
            render_page_png_cropped(text_pdf("hello world"), 0, 1.0, (10.0, 10.0, 20.0, 20.0))
                .unwrap();
        let full_img = image::load_from_memory(&full).unwrap();
        let cropped_img = image::load_from_memory(&cropped).unwrap();
        assert!(cropped_img.width() < full_img.width());
        assert!(cropped_img.height() < full_img.height());
    }

    #[test]
    fn rejects_invalid_and_empty_input() {
        assert!(matches!(
            render_first_page_png(b"non un pdf".to_vec(), 1.0),
            Err(PdfError::Parse(_))
        ));
        assert!(looks_like_pdf(&minimal_pdf()));
        assert!(!looks_like_pdf(b"nope"));
    }
}
