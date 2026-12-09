//! Geometria verticale del viewport: righe ↔ offset dello `scrollable`.
//!
//! iced misura in `f32`. Sopra 2²⁴ px un `f32` non rappresenta più ogni pixel
//! intero e lo spostamento del contenuto diventa grossolano: un file da 4 GB
//! con righe da 64 byte (67 M righe × 18 px ≈ 1,2·10⁹ px) avrebbe una
//! granularità di 64 px. Per questo l'altezza virtuale del contenuto è
//! limitata a [`MAX_VIRTUAL_HEIGHT`]:
//!
//! - **modalità esatta** (`righe × altezza_riga ≤ MAX_VIRTUAL_HEIGHT`): un
//!   pixel di scroll è un pixel di testo, scroll fluido sub-riga;
//! - **modalità scalata** (oltre): l'offset dello `scrollable` è una
//!   *proporzione*; la riga in cima si ottiene da `offset / offset_max ×
//!   riga_max`, e la posizione esatta (in righe, `u64`) è tenuta dal
//!   componente, non dall'`f32`.
//!
//! In entrambi i casi la barra è proporzionale alla posizione nel file.

/// Altezza virtuale massima del contenuto (2²² px: passo `f32` ≤ 0,5 px).
pub const MAX_VIRTUAL_HEIGHT: f32 = 4_194_304.0;

/// Geometria verticale di un documento di `lines` righe alte `row_height`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geometry {
    pub lines: u64,
    pub row_height: f32,
    pub max_virtual: f32,
}

impl Geometry {
    pub fn new(lines: u64, row_height: f32) -> Self {
        Self {
            lines: lines.max(1),
            row_height,
            max_virtual: MAX_VIRTUAL_HEIGHT,
        }
    }

    /// Altezza reale (non limitata) in pixel, in `f64`.
    pub fn real_height(&self) -> f64 {
        self.lines as f64 * self.row_height as f64
    }

    /// `true` se l'altezza reale supera il limite e si usa la scala.
    pub fn is_scaled(&self) -> bool {
        self.real_height() > self.max_virtual as f64
    }

    /// Altezza del contenuto dello `scrollable`.
    pub fn content_height(&self) -> f32 {
        if self.is_scaled() {
            self.max_virtual
        } else {
            self.real_height() as f32
        }
    }

    /// Righe intere che stanno in un viewport alto `viewport`.
    pub fn rows_fitting(&self, viewport: f32) -> u64 {
        (viewport / self.row_height).floor().max(1.0) as u64
    }

    /// Ultima riga che può stare in cima (l'ultima riga del file resta visibile).
    pub fn max_top_line(&self, viewport: f32) -> u64 {
        self.lines.saturating_sub(self.rows_fitting(viewport))
    }

    /// Offset massimo dello `scrollable`.
    pub fn max_offset(&self, viewport: f32) -> f32 {
        (self.content_height() - viewport).max(0.0)
    }

    /// Offset che porta `line` in cima al viewport.
    pub fn offset_for_line(&self, line: u64, viewport: f32) -> f32 {
        let max_offset = self.max_offset(viewport);
        if !self.is_scaled() {
            return (line as f64 * self.row_height as f64).min(max_offset as f64) as f32;
        }
        let max_line = self.max_top_line(viewport);
        if max_line == 0 {
            return 0.0;
        }
        let line = line.min(max_line);
        (line as f64 / max_line as f64 * max_offset as f64) as f32
    }

    /// Riga in cima per un offset dello `scrollable`, più lo scarto in pixel
    /// tra l'inizio di quella riga e il bordo del viewport (solo in modalità
    /// esatta; `0.0` in modalità scalata).
    pub fn line_for_offset(&self, offset: f32, viewport: f32) -> (u64, f32) {
        let max_offset = self.max_offset(viewport);
        let offset = offset.clamp(0.0, max_offset);
        if !self.is_scaled() {
            let line = (offset as f64 / self.row_height as f64).floor() as u64;
            let line = line.min(self.lines - 1);
            let into = offset - (line as f64 * self.row_height as f64) as f32;
            return (line, into);
        }
        let max_line = self.max_top_line(viewport);
        if max_offset <= 0.0 {
            return (0, 0.0);
        }
        let line = (offset as f64 / max_offset as f64 * max_line as f64).round() as u64;
        (line.min(max_line), 0.0)
    }
}
