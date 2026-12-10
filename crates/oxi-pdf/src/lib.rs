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
    fn rejects_invalid_and_empty_input() {
        assert!(matches!(
            render_first_page_png(b"non un pdf".to_vec(), 1.0),
            Err(PdfError::Parse(_))
        ));
        assert!(looks_like_pdf(&minimal_pdf()));
        assert!(!looks_like_pdf(b"nope"));
    }
}
