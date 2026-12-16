//! SyncTeX bidirezionale, port di `editor/synctex.py`.
//!
//! La 2.3.0 usa il CLI `synctex` incluso in TeX Live; questo crate mantiene lo
//! stesso contratto (comandi `view`/`edit`, output testuale parsato) senza
//! dipendenze da Python. I parser sono funzioni pure e testabili.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use oxi_build::process;

pub mod index;
pub use index::{PdfSpot, SyncIndex};

/// Ultimo indice letto, valido finché il file synctex non cambia
/// (percorso, data di modifica, dimensione).
type CachedIndex = (PathBuf, Option<SystemTime>, u64, Arc<SyncIndex>);
/// Più voci: con più PDF aperti (progetti, anteprime) una voce sola
/// faceva riparsare il synctex a ogni cambio di documento.
static INDEX_CACHE: Mutex<Vec<CachedIndex>> = Mutex::new(Vec::new());
const INDEX_CACHE_ENTRIES: usize = 4;

const TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq)]
pub struct TexToPdf {
    pub page: usize,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfToTex {
    pub file: PathBuf,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct SyncTex {
    tex_path: PathBuf,
    pdf_path: PathBuf,
}

impl SyncTex {
    pub fn new(tex_path: impl Into<PathBuf>, pdf_path: impl Into<PathBuf>) -> Self {
        Self {
            tex_path: tex_path.into(),
            pdf_path: pdf_path.into(),
        }
    }

    /// True se il CLI `synctex` risponde a `help` entro il timeout.
    pub fn is_available() -> bool {
        match process::run("synctex", &["help".to_string()], None, TIMEOUT) {
            Ok(output) => output.success(),
            Err(_) => false,
        }
    }

    /// True se accanto al PDF esiste `pdf.synctex` o `pdf.synctex.gz`.
    pub fn has_synctex_file(&self) -> bool {
        self.synctex_file().is_some()
    }

    fn synctex_file(&self) -> Option<PathBuf> {
        [
            self.pdf_path.with_extension("synctex.gz"),
            self.pdf_path.with_extension("synctex"),
        ]
        .into_iter()
        .find(|path| path.is_file())
    }

    /// Indice nativo del file synctex, dalla cache se il file è lo stesso.
    pub fn index(&self) -> Option<Arc<SyncIndex>> {
        let path = self.synctex_file()?;
        let metadata = std::fs::metadata(&path).ok()?;
        let (modified, len) = (metadata.modified().ok(), metadata.len());
        let cached = INDEX_CACHE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .iter()
            .find(|(cached, cached_modified, cached_len, _)| {
                *cached == path && *cached_modified == modified && *cached_len == len
            })
            .map(|(_, _, _, index)| Arc::clone(index));
        if let Some(index) = cached {
            return Some(index);
        }
        // Parse senza il lock: prima un salto su un altro PDF (o sul
        // thread UI) aspettava la fine del parse in corso.
        let index = Arc::new(SyncIndex::load(&path).ok()?);
        let mut cache = INDEX_CACHE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        cache.retain(|(cached, ..)| *cached != path);
        cache.insert(0, (path, modified, len, Arc::clone(&index)));
        cache.truncate(INDEX_CACHE_ENTRIES);
        Some(index)
    }

    /// Sorgente → PDF: riga/colonna 1-based del `.tex`. Indice nativo;
    /// il CLI `synctex` resta come ripiego.
    pub fn tex_to_pdf(&self, line: usize, col: usize) -> Option<TexToPdf> {
        if !self.has_synctex_file() {
            return None;
        }
        if let Some(spot) = self
            .index()
            .and_then(|index| index.forward(&self.tex_path, line))
        {
            return Some(TexToPdf {
                page: spot.page,
                x: spot.x,
                y: spot.y,
            });
        }
        let output = process::run(
            "synctex",
            &[
                "view".to_string(),
                "-i".to_string(),
                format!("{line}:{col}:{}", self.tex_path.display()),
                "-o".to_string(),
                self.pdf_path.display().to_string(),
            ],
            None,
            TIMEOUT,
        )
        .ok()?;
        parse_view(&output.stdout)
    }

    /// PDF → sorgente: pagina 1-based e coordinate in punti PDF.
    pub fn pdf_to_tex(&self, page: usize, x: f32, y: f32) -> Option<PdfToTex> {
        if !self.has_synctex_file() {
            return None;
        }
        if let Some((file, line)) = self.index().and_then(|index| index.backward(page, x, y)) {
            return Some(PdfToTex { file, line });
        }
        let output = process::run(
            "synctex",
            &[
                "edit".to_string(),
                "-o".to_string(),
                format!("{page}:{x:.1}:{y:.1}:{}", self.pdf_path.display()),
            ],
            None,
            TIMEOUT,
        )
        .ok()?;
        parse_edit(&output.stdout, &self.tex_path)
    }

    /// PDF corrispondente al sorgente, se esiste accanto ad esso.
    pub fn find_pdf_for_tex(tex_path: &Path) -> Option<PathBuf> {
        let pdf = tex_path.with_extension("pdf");
        pdf.is_file().then_some(pdf)
    }
}

/// Parsa l'output di `synctex view` (port di `SyncTeX._parse_view`).
pub fn parse_view(output: &str) -> Option<TexToPdf> {
    if !output.contains("SyncTeX result begin") {
        return None;
    }
    let mut page = None;
    let mut x = None;
    let mut y = None;
    for line in output.lines() {
        if let Some(value) = line.strip_prefix("Page:") {
            page = value.trim().parse::<usize>().ok();
        } else if let Some(value) = line.strip_prefix("x:") {
            x = value.trim().parse::<f32>().ok();
        } else if let Some(value) = line.strip_prefix("y:") {
            y = value.trim().parse::<f32>().ok();
        }
    }
    Some(TexToPdf {
        page: page?,
        x: x.unwrap_or(0.0),
        y: y.unwrap_or(0.0),
    })
}

/// Parsa l'output di `synctex edit` (port di `SyncTeX._parse_edit`).
pub fn parse_edit(output: &str, tex_path: &Path) -> Option<PdfToTex> {
    if !output.contains("SyncTeX result begin") {
        return None;
    }
    let mut file = None;
    let mut line = None;
    for raw in output.lines() {
        if let Some(value) = raw.strip_prefix("Input:") {
            let input = PathBuf::from(value.trim());
            let input = if input.is_absolute() {
                input
            } else {
                tex_path.parent().unwrap_or(Path::new(".")).join(input)
            };
            file = Some(input);
        } else if let Some(value) = raw.strip_prefix("Line:") {
            line = value.trim().parse::<usize>().ok();
        }
    }
    Some(PdfToTex {
        file: file.unwrap_or_else(|| tex_path.to_path_buf()),
        line: line?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_view_output_like_python() {
        let output = "This is SyncTeX command line utility, version 1.5\n\
                      SyncTeX result begin\n\
                      Output:main.pdf\n\
                      Page:3\n\
                      x:171.125\n\
                      y:134.5\n\
                      h:0\nv:0\nW:0\nH:0\n\
                      SyncTeX result end\n";
        assert_eq!(
            parse_view(output),
            Some(TexToPdf {
                page: 3,
                x: 171.125,
                y: 134.5
            })
        );
    }

    #[test]
    fn parses_edit_output_and_resolves_relative_input() {
        let output = "SyncTeX result begin\n\
                      Input:./capitoli/intro.tex\n\
                      Line:42\n\
                      SyncTeX result end\n";
        let tex = Path::new("/tmp/lavoro/main.tex");
        assert_eq!(
            parse_edit(output, tex),
            Some(PdfToTex {
                file: PathBuf::from("/tmp/lavoro/capitoli/intro.tex"),
                line: 42,
            })
        );
    }

    #[test]
    fn missing_marker_or_required_field_is_none() {
        assert_eq!(parse_view("nessun risultato"), None);
        assert_eq!(parse_view("SyncTeX result begin\nx:1\ny:2\n"), None);
        assert_eq!(
            parse_edit("nessun risultato", Path::new("/tmp/x.tex")),
            None
        );
    }
}
