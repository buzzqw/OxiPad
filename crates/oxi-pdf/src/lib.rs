//! Rasterizzazione della prima pagina di un PDF, senza C++ né GPU (D-10).
//!
//! `hayro` è un renderer PDF puro Rust. OxiPad lo usa per il pannello
//! Preview: il risultato è un PNG già pronto per `iced::widget::image`.

#![forbid(unsafe_code)]

pub mod rich;
pub use rich::{RichBlock, RichRun, rich_pdf, rich_pdf_with_base};

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};

/// Dimensione massima di una pagina rasterizzata, in pixel.
pub const MAX_SIDE: f32 = 4096.0;
/// Scala predefinita per l'anteprima.
pub const DEFAULT_SCALE: f32 = 1.5;

/// Margini di ritaglio in punti PDF (alto, basso, sinistra, destra).
pub type CropMargins = (f32, f32, f32, f32);

/// Vero se `pdftoppm` (Poppler) è eseguibile nel PATH.
#[must_use]
pub fn pdftoppm_available() -> bool {
    static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        std::process::Command::new("pdftoppm")
            .arg("-v")
            .output()
            .map(|output| {
                output.status.success()
                    || String::from_utf8_lossy(&output.stderr).contains("pdftoppm version")
                    || String::from_utf8_lossy(&output.stdout).contains("pdftoppm version")
            })
            .unwrap_or(false)
    })
}

/// Pixel RGBA non premoltiplicati di una pagina, pronti per
/// `iced::widget::image::Handle::from_rgba`: niente codifica PNG da
/// rifare a ogni pagina (costava più del rendering stesso).
#[derive(Debug, Clone)]
pub struct RgbaPage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Pagina renderizzata di una finestra: (indice, pixel, margini applicati).
pub type RenderedPage = (usize, RgbaPage, CropMargins);

/// Link di ogni pagina e segnalibri, estratti da lopdf in un thread a parte
/// (costa più del parsing hayro e serve solo a fine finestra). L'albero di
/// lopdf si libera subito.
struct PdfExtras {
    /// `None` per una pagina le cui annotazioni non si leggono.
    links: Vec<Option<Vec<PdfLink>>>,
    outline: Vec<(usize, String, usize)>,
}

impl PdfExtras {
    fn read(bytes: &[u8]) -> Option<Self> {
        let doc = lopdf::Document::load_mem(bytes).ok()?;
        // `get_pages` è già ordinata per numero di pagina.
        let page_ids: Vec<lopdf::ObjectId> = doc.get_pages().into_values().collect();
        let links = page_ids
            .iter()
            .map(|&page| page_links_in_doc(&doc, &page_ids, page).ok())
            .collect();
        let outline = doc
            .get_toc()
            .map(|toc| {
                toc.toc
                    .into_iter()
                    .map(|entry| (entry.level, entry.title, entry.page.saturating_sub(1)))
                    .collect()
            })
            .unwrap_or_default();
        Some(Self { links, outline })
    }

    fn page_links(&self, page_index: usize) -> Result<Vec<PdfLink>, PdfError> {
        match self.links.get(page_index) {
            None => Err(PdfError::Empty),
            Some(None) => Err(PdfError::Parse("annotazioni illeggibili".into())),
            Some(Some(links)) => Ok(links.clone()),
        }
    }
}

type LinksDoc = std::sync::Arc<std::sync::OnceLock<Option<PdfExtras>>>;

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
    PdfDocument::open_render_only(bytes)?.page_dimensions(page_index)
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
    PdfDocument::open_render_only(bytes)?.render_page_png_cropped(page_index, scale, crop)
}

pub fn render_page_png(bytes: Vec<u8>, page_index: usize, scale: f32) -> Result<Vec<u8>, PdfError> {
    PdfDocument::open_render_only(bytes)?.render_page_png(page_index, scale)
}

/// Sessione di rendering su un PDF già parsato: evita di riparsare
/// l'intero documento (e ricopiare i byte) a ogni pagina, che su
/// file grandi (decine di MB, centinaia di pagine) dominava il
/// tempo di anteprima.
pub struct PdfDocument {
    pdf: Pdf,
    links_doc: LinksDoc,
}

impl std::fmt::Debug for PdfDocument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PdfDocument")
            .field("pages", &self.page_count())
            .finish_non_exhaustive()
    }
}

impl PdfDocument {
    /// Apre il documento una volta (hayro per il render, lopdf per
    /// i link; se lopdf non riesce, i link sono semplicemente vuoti).
    pub fn open(bytes: Vec<u8>) -> Result<Self, PdfError> {
        // Un solo buffer condiviso tra hayro e il thread lopdf: prima
        // `bytes.clone()` teneva una seconda copia dell'intero PDF in
        // memoria finché il parse dei link non finiva.
        let shared: std::sync::Arc<Vec<u8>> = std::sync::Arc::new(bytes);
        let links_doc = LinksDoc::default();
        let pending = std::sync::Arc::clone(&links_doc);
        let worker_bytes = std::sync::Arc::clone(&shared);
        // lopdf (83 ms su un PDF da 1,4 MB contro 5 ms di hayro) lavora
        // mentre hayro disegna; un panic di lopdf lascia solo i link vuoti.
        std::thread::spawn(move || {
            let loaded = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                PdfExtras::read(worker_bytes.as_slice())
            }))
            .ok()
            .flatten();
            let _ = pending.set(loaded);
        });
        Self::from_parts(shared, links_doc)
    }

    fn open_render_only(bytes: Vec<u8>) -> Result<Self, PdfError> {
        let links_doc = LinksDoc::default();
        let _ = links_doc.set(None);
        let shared: std::sync::Arc<Vec<u8>> = std::sync::Arc::new(bytes);
        Self::from_parts(shared, links_doc)
    }

    fn from_parts(bytes: std::sync::Arc<Vec<u8>>, links_doc: LinksDoc) -> Result<Self, PdfError> {
        let pdf = Pdf::new(bytes).map_err(|error| PdfError::Parse(format!("{error:?}")))?;
        Ok(Self { pdf, links_doc })
    }

    pub fn page_count(&self) -> usize {
        self.pdf.pages().len()
    }

    /// Dimensioni della pagina in punti PDF (0-based).
    pub fn page_dimensions(&self, page_index: usize) -> Result<(f32, f32), PdfError> {
        let Some(page) = self.pdf.pages().get(page_index) else {
            return Err(PdfError::Empty);
        };
        Ok(page.render_dimensions())
    }

    /// Rasterizza una pagina in immagine (nessun round-trip PNG:
    /// il pixmap hayro diventa `DynamicImage` direttamente).
    fn render_page_image(
        &self,
        page_index: usize,
        scale: f32,
    ) -> Result<image::DynamicImage, PdfError> {
        let cache = RenderCache::new();
        self.render_page_image_with(page_index, scale, &cache)
    }

    /// Come [`Self::render_page_image`] con cache hayro del caller:
    /// font/immagini condivisi tra pagine si decodificano una volta
    /// (su documenti grandi era la voce dominante del render-finestra).
    fn render_page_image_with<'a>(
        &'a self,
        page_index: usize,
        scale: f32,
        cache: &RenderCache<'a>,
    ) -> Result<image::DynamicImage, PdfError> {
        let Some(page) = self.pdf.pages().get(page_index) else {
            return Err(PdfError::Empty);
        };
        let (width, height) = page.render_dimensions();
        let requested = scale.max(0.1);
        let limit = requested
            .min(MAX_SIDE / width.max(1.0))
            .min(MAX_SIDE / height.max(1.0));
        let scale = requested.min(limit).max(0.1);
        let pixmap = render(
            page,
            cache,
            &InterpreterSettings::default(),
            &RenderSettings::default(),
            &PixmapSettings {
                x_scale: scale,
                y_scale: scale,
                bg_color: WHITE,
            },
        );
        let (w, h) = (pixmap.width() as u32, pixmap.height() as u32);
        // Pixmap premoltiplicato su fondo WHITE opaco: alfa 255 ovunque
        // in pratica; se mai trasparisse, de-premoltiplica per correttezza.
        let data = pixmap.data_as_u8_slice().to_vec();
        if data.as_chunks::<4>().0.iter().any(|p| p[3] != 255)
            && let Some(img) = image::RgbaImage::from_raw(w, h, data.clone())
        {
            let mut img = img;
            for px in img.pixels_mut() {
                let a = px[3].max(1) as u32;
                if a < 255 {
                    px[0] = ((px[0] as u32 * 255) / a).min(255) as u8;
                    px[1] = ((px[1] as u32 * 255) / a).min(255) as u8;
                    px[2] = ((px[2] as u32 * 255) / a).min(255) as u8;
                }
            }
            return Ok(image::DynamicImage::ImageRgba8(img));
        }
        Ok(image::DynamicImage::ImageRgba8(
            image::RgbaImage::from_raw(w, h, data).ok_or(PdfError::Empty)?,
        ))
    }

    /// Ritaglia `img` dei margini (punti PDF: alto, basso, sinistra,
    /// destra) rispetto alle dimensioni pagina.
    fn crop_image(
        img: &image::DynamicImage,
        page_w: f32,
        page_h: f32,
        crop: (f32, f32, f32, f32),
    ) -> Result<image::DynamicImage, PdfError> {
        let (top, bottom, left, right) = crop;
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
        Ok(image::DynamicImage::ImageRgba8(
            image::imageops::crop_imm(img, x0, y0, x1 - x0, y1 - y0).to_image(),
        ))
    }

    /// Auto-crop sullo stesso bitmap: margini dai pixel non bianchi
    /// (padding 15 pt). Ritorna (immagine ritagliata, margini applicati);
    /// pagina vuota o ritaglio degenere = immagine intera, margini 0.
    fn autocrop_image(
        img: &image::DynamicImage,
        page_w: f32,
        page_h: f32,
    ) -> (image::DynamicImage, (f32, f32, f32, f32)) {
        let Some((x0, y0, x1, y1)) = content_bounds_image(img) else {
            return (img.clone(), (0.0, 0.0, 0.0, 0.0));
        };
        let image_wf = img.width() as f32;
        let image_hf = img.height() as f32;
        let scale_x = page_w / image_wf.max(1.0);
        let scale_y = page_h / image_hf.max(1.0);
        let padding = 15.0f32;
        let left = (x0 as f32 * scale_x - padding).max(0.0).min(page_w);
        let top = (y0 as f32 * scale_y - padding).max(0.0).min(page_h);
        let right = (page_w - x1 as f32 * scale_x - padding)
            .max(0.0)
            .min(page_w);
        let bottom = (page_h - y1 as f32 * scale_y - padding)
            .max(0.0)
            .min(page_h);
        let eff = (top, bottom, left, right);
        match Self::crop_image(img, page_w, page_h, eff) {
            Ok(cropped) => (cropped, eff),
            Err(_) => (img.clone(), (0.0, 0.0, 0.0, 0.0)),
        }
    }

    /// Rasterizza una pagina (0-based) in PNG; la scala è limitata
    /// come in [`render_page_png`].
    pub fn render_page_png(&self, page_index: usize, scale: f32) -> Result<Vec<u8>, PdfError> {
        let img = self.render_page_image(page_index, scale)?;
        encode_png(&img)
    }

    /// Come [`PdfDocument::render_page_png`], con ritaglio margini
    /// (punti PDF: alto, basso, sinistra, destra) sul render.
    pub fn render_page_png_cropped(
        &self,
        page_index: usize,
        scale: f32,
        crop: (f32, f32, f32, f32),
    ) -> Result<Vec<u8>, PdfError> {
        if crop == (0.0, 0.0, 0.0, 0.0) {
            return self.render_page_png(page_index, scale);
        }
        let (page_w, page_h) = self.page_dimensions(page_index)?;
        let img = self.render_page_image(page_index, scale)?;
        let cropped = Self::crop_image(&img, page_w, page_h, crop)?;
        encode_png(&cropped)
    }

    /// Auto-crop in un solo render: rasterizza a `scale`, ricava i
    /// margini di contenuto dal bitmap stesso (niente seconda
    /// rasterizzazione a 1.0 come in `autocrop_margins` libera) e
    /// ritaglia dallo stesso bitmap. Ritorna (png, margini applicati).
    /// Un solo encode PNG finale (prima: encode+decode+encode).
    pub fn render_page_png_autocropped(
        &self,
        page_index: usize,
        scale: f32,
    ) -> Result<(Vec<u8>, CropMargins), PdfError> {
        let (page_w, page_h) = self.page_dimensions(page_index)?;
        let img = self.render_page_image(page_index, scale)?;
        let (cropped, eff) = Self::autocrop_image(&img, page_w, page_h);
        Ok((encode_png(&cropped)?, eff))
    }

    /// Renderizza una finestra di pagine con UNA cache hayro condivisa
    /// (font/immagini decodificati una volta sola per tutta la finestra).
    /// `crop` fisso (se non nullo) vince su `autocrop`.
    /// Ritorna (indice, png, margini applicati) per pagina, in ordine.
    pub fn render_window(
        &self,
        indices: &[usize],
        scale: f32,
        crop: (f32, f32, f32, f32),
        autocrop: bool,
    ) -> Result<Vec<RenderedPage>, PdfError> {
        // Pagine in parallelo (fino a 4 thread, ognuno con la sua cache
        // hayro): la finestra continua da 5 pagine era tutta in serie.
        let workers = std::thread::available_parallelism()
            .map_or(1, std::num::NonZero::get)
            .min(4)
            .min(indices.len())
            .max(1);
        let render_chunk = |chunk: &[usize]| -> Result<Vec<RenderedPage>, PdfError> {
            let cache = RenderCache::new();
            chunk
                .iter()
                .map(|&index| self.render_window_page(index, scale, crop, autocrop, &cache))
                .collect()
        };
        if workers == 1 {
            return render_chunk(indices);
        }
        let size = indices.len().div_ceil(workers);
        std::thread::scope(|scope| {
            let handles: Vec<_> = indices
                .chunks(size)
                .map(|chunk| scope.spawn(move || render_chunk(chunk)))
                .collect();
            let mut out = Vec::with_capacity(indices.len());
            for handle in handles {
                let pages = handle
                    .join()
                    .map_err(|_| PdfError::Render("thread di rendering interrotto".into()))??;
                out.extend(pages);
            }
            Ok(out)
        })
    }

    /// Come [`Self::render_window`] ma rasterizza con Poppler
    /// (`pdftoppm` di `poppler-utils`) sul file in `path`: stessa
    /// interfaccia e stesse rifiniture (crop/autocrop in Rust sui PNG).
    /// Richiede [`pdftoppm_available`]; il chiamante può ripiegare su
    /// hayro in caso di errore.
    pub fn render_window_pdftoppm(
        &self,
        path: &std::path::Path,
        indices: &[usize],
        scale: f32,
        crop: (f32, f32, f32, f32),
        autocrop: bool,
    ) -> Result<Vec<RenderedPage>, PdfError> {
        if indices.is_empty() {
            return Ok(Vec::new());
        }
        if !pdftoppm_available() {
            return Err(PdfError::Render("pdftoppm non disponibile".into()));
        }
        let first = *indices.iter().min().expect("indici non vuoti");
        let last = *indices.iter().max().expect("indici non vuoti");
        let dpi = (72.0 * scale.clamp(0.1, 8.0)).max(1.0);
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let mut dir = None;
        for _ in 0..32 {
            let candidate = std::env::temp_dir().join(format!(
                "oxipad-pdftoppm-{}-{}-{}-{seq}",
                std::process::id(),
                nanos,
                SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            let mut builder = std::fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            match builder.create(&candidate) {
                Ok(()) => {
                    dir = Some(candidate);
                    break;
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(PdfError::Render(error.to_string())),
            }
        }
        let dir =
            dir.ok_or_else(|| PdfError::Render("cartella temporanea non disponibile".into()))?;
        let prefix = dir.join("page");
        let result = (|| -> Result<Vec<RenderedPage>, PdfError> {
            let mut child = std::process::Command::new("pdftoppm")
                .arg("-png")
                .arg("-r")
                .arg(format!("{dpi:.2}"))
                .arg("-f")
                .arg((first + 1).to_string())
                .arg("-l")
                .arg((last + 1).to_string())
                .arg(path)
                .arg(&prefix)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .map_err(|e| PdfError::Render(e.to_string()))?;
            let mut stderr_pipe = child
                .stderr
                .take()
                .ok_or_else(|| PdfError::Render("pdftoppm: stderr non disponibile".into()))?;
            let stderr_reader = std::thread::spawn(move || {
                use std::io::Read as _;
                let mut text = Vec::new();
                let _ = stderr_pipe.by_ref().take(64 * 1024).read_to_end(&mut text);
                String::from_utf8_lossy(&text).into_owned()
            });
            let started = std::time::Instant::now();
            let status = loop {
                match child.try_wait() {
                    Ok(Some(status)) => break status,
                    Ok(None) if started.elapsed() < std::time::Duration::from_secs(60) => {
                        std::thread::sleep(std::time::Duration::from_millis(25));
                    }
                    _ => {
                        let _ = child.kill();
                        let _ = child.wait();
                        let _ = stderr_reader.join();
                        return Err(PdfError::Render("pdftoppm: tempo scaduto".into()));
                    }
                }
            };
            let stderr = stderr_reader.join().unwrap_or_default();
            if !status.success() {
                return Err(PdfError::Render(format!(
                    "pdftoppm uscita {:?}: {}",
                    status,
                    stderr.trim()
                )));
            }
            let mut files: Vec<std::path::PathBuf> = Vec::new();
            for entry in std::fs::read_dir(&dir).map_err(|e| PdfError::Render(e.to_string()))? {
                let entry = entry.map_err(|e| PdfError::Render(e.to_string()))?;
                if entry.path().extension().is_some_and(|ext| ext == "png") {
                    files.push(entry.path());
                }
            }
            files.sort();
            if files.len() != last - first + 1 {
                return Err(PdfError::Render(format!(
                    "pdftoppm: attese {} pagine, ottenute {}",
                    last - first + 1,
                    files.len()
                )));
            }
            let mut out = Vec::new();
            for index in indices {
                let file = &files[index - first];
                let img = image::open(file).map_err(|e| PdfError::Render(e.to_string()))?;
                let (page_w, page_h) = self.page_dimensions(*index)?;
                let (img, eff) = if crop != (0.0, 0.0, 0.0, 0.0) {
                    (Self::crop_image(&img, page_w, page_h, crop)?, crop)
                } else if autocrop {
                    Self::autocrop_image(&img, page_w, page_h)
                } else {
                    (img, (0.0, 0.0, 0.0, 0.0))
                };
                let rgba = img.into_rgba8();
                out.push((
                    *index,
                    RgbaPage {
                        width: rgba.width(),
                        height: rgba.height(),
                        pixels: rgba.into_raw(),
                    },
                    eff,
                ));
            }
            Ok(out)
        })();
        let _ = std::fs::remove_dir_all(&dir);
        result
    }

    fn render_window_page<'a>(
        &'a self,
        index: usize,
        scale: f32,
        crop: (f32, f32, f32, f32),
        autocrop: bool,
        cache: &RenderCache<'a>,
    ) -> Result<RenderedPage, PdfError> {
        let img = self.render_page_image_with(index, scale, cache)?;
        let (img, eff) = if crop != (0.0, 0.0, 0.0, 0.0) {
            let (page_w, page_h) = self.page_dimensions(index)?;
            (Self::crop_image(&img, page_w, page_h, crop)?, crop)
        } else if autocrop {
            let (page_w, page_h) = self.page_dimensions(index)?;
            Self::autocrop_image(&img, page_w, page_h)
        } else {
            (img, (0.0, 0.0, 0.0, 0.0))
        };
        let rgba = img.into_rgba8();
        let page = RgbaPage {
            width: rgba.width(),
            height: rgba.height(),
            pixels: rgba.into_raw(),
        };
        Ok((index, page, eff))
    }

    /// Link cliccabili della pagina (0-based); vuoti se il documento
    /// lopdf non è disponibile.
    pub fn page_links(&self, page_index: usize) -> Result<Vec<PdfLink>, PdfError> {
        match self.links_doc.wait() {
            Some(extras) => extras.page_links(page_index),
            None => Ok(Vec::new()),
        }
    }

    /// Come [`Self::page_links`] ma senza attendere `lopdf`: `None` finché
    /// il caricamento in sottofondo non è finito.
    pub fn page_links_if_ready(&self, page_index: usize) -> Option<Vec<PdfLink>> {
        let doc = self.links_doc.get()?;
        Some(match doc {
            Some(extras) => extras.page_links(page_index).unwrap_or_default(),
            None => Vec::new(),
        })
    }

    /// Testo della pagina (0-based) glifo per glifo, con il rettangolo
    /// di ciascuno in punti, origine in alto a sinistra (come l'immagine
    /// renderizzata a scala 1). Serve per cercare e selezionare nel PDF.
    pub fn page_text(&self, page_index: usize) -> Result<Vec<PdfGlyph>, PdfError> {
        use hayro::hayro_interpret::{Context, InterpreterCache, TransformExt, interpret_page};
        let Some(page) = self.pdf.pages().get(page_index) else {
            return Err(PdfError::Empty);
        };
        let (width, height) = page.render_dimensions();
        let transform = page.initial_transform(true).to_kurbo();
        let cache = InterpreterCache::new();
        let mut context = Context::new(
            transform,
            hayro::kurbo::Rect::new(0.0, 0.0, f64::from(width), f64::from(height)),
            &cache,
            page.xref(),
            InterpreterSettings::default(),
        );
        let mut device = TextDevice::default();
        interpret_page(page, &mut context, &mut device);
        Ok(device.glyphs)
    }

    /// Indice (segnalibri) del documento: `(livello, titolo, pagina 0-based)`.
    pub fn outline(&self) -> Vec<(usize, String, usize)> {
        self.links_doc
            .wait()
            .as_ref()
            .map(|extras| extras.outline.clone())
            .unwrap_or_default()
    }

    /// Margini di auto-crop della pagina (vedi [`autocrop_margins`]).
    pub fn autocrop_margins(
        &self,
        page_index: usize,
    ) -> Result<Option<(f32, f32, f32, f32)>, PdfError> {
        let (page_w, page_h) = self.page_dimensions(page_index)?;
        let img = self.render_page_image(page_index, 1.0)?;
        let Some((x0, y0, x1, y1)) = content_bounds_image(&img) else {
            return Ok(None);
        };
        let (image_w, image_h) = (img.width() as f32, img.height() as f32);
        let scale_x = page_w / image_w.max(1.0);
        let scale_y = page_h / image_h.max(1.0);
        let padding = 15.0f32;
        let left = (x0 as f32 * scale_x - padding).max(0.0).min(page_w);
        let top = (y0 as f32 * scale_y - padding).max(0.0).min(page_h);
        let right = (page_w - x1 as f32 * scale_x - padding)
            .max(0.0)
            .min(page_w);
        let bottom = (page_h - y1 as f32 * scale_y - padding)
            .max(0.0)
            .min(page_h);
        Ok(Some((top, bottom, left, right)))
    }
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

/// Dimensioni carta in punti PDF (72/inch): `Imposta pagina` dell'upstream
/// (`QPrinter.setPageSize`). Nome ignoto → A4.
#[must_use]
pub fn paper_size_pt(paper: &str) -> (f32, f32) {
    paper_size_pt_oriented(paper, false)
}

/// Come [`paper_size_pt`] con orientamento: orizzontale scambia i lati.
#[must_use]
pub fn paper_size_pt_oriented(paper: &str, landscape: bool) -> (f32, f32) {
    // «Custom:210x297», in millimetri.
    if let Some((w, h)) = paper
        .trim()
        .strip_prefix("Custom:")
        .and_then(|size| size.split_once('x'))
        && let (Ok(w), Ok(h)) = (w.trim().parse::<f32>(), h.trim().parse::<f32>())
        && w >= 40.0
        && h >= 40.0
    {
        let (w, h) = (w * 72.0 / 25.4, h * 72.0 / 25.4);
        return if landscape && w < h { (h, w) } else { (w, h) };
    }
    let name: String = paper
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_uppercase();
    let (width, height) = match name.as_str() {
        "A3" => (842.0, 1191.0),
        "A5" => (420.0, 595.0),
        "A6" => (298.0, 420.0),
        "LETTER" => (612.0, 792.0),
        "LEGAL" => (612.0, 1008.0),
        "B5" => (499.0, 709.0),
        _ => (PAGE_WIDTH, PAGE_HEIGHT),
    };
    if landscape && width < height {
        (height, width)
    } else {
        (width, height)
    }
}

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

/// Il font della famiglia chiesta; se manca, quello generico.
fn load_family(
    family: &str,
    fallback: fontdb::Family<'_>,
) -> Option<(std::sync::Arc<Vec<u8>>, u32)> {
    static FONTS: std::sync::OnceLock<fontdb::Database> = std::sync::OnceLock::new();
    let db = FONTS.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        db
    });
    // Il generico «monospace» di fontdb è Courier New: meglio i font che il
    // sistema usa a schermo.
    let mut families = vec![fontdb::Family::Name(family)];
    if fallback == fontdb::Family::Monospace {
        families.extend(
            ["DejaVu Sans Mono", "Noto Sans Mono", "Liberation Mono"].map(fontdb::Family::Name),
        );
    }
    families.push(fallback);
    let id = db.query(&fontdb::Query {
        families: &families,
        ..fontdb::Query::default()
    })?;
    db.with_face_data(id, |data, index| {
        (std::sync::Arc::new(data.to_vec()), index)
    })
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
fn wrap_line(line: &str, face: &ttf_parser::Face<'_>, size: f32, max_width: f32) -> Vec<String> {
    let width = |s: &str| text_width(face, s, size);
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
/// PDF dell'upstream, `QTextDocument.print` su `QPrinter`): pagine
/// A4, font sans di sistema incorporato e subsettato da krilla,
/// shaping Unicode (rustybuzz), a-capo con metriche reali.
#[must_use]
pub fn text_pdf(text: &str) -> Vec<u8> {
    text_pdf_with_page(text, "A4", [MARGIN, MARGIN, MARGIN, MARGIN])
}

/// Come [`text_pdf`] con formato carta e margini espliciti in punti
/// (ordine: superiore, inferiore, sinistro, destro), da «Imposta pagina».
/// Margini assurdi (area di stampa nulla) ricadono sul margine uniforme.
#[must_use]
pub fn text_pdf_with_page(text: &str, paper: &str, margins_pt: [f32; 4]) -> Vec<u8> {
    text_pdf_with_page_oriented(text, paper, margins_pt, false)
}

/// Come [`text_pdf_with_page`] con orientamento esplicito.
#[must_use]
pub fn text_pdf_with_page_oriented(
    text: &str,
    paper: &str,
    margins_pt: [f32; 4],
    landscape: bool,
) -> Vec<u8> {
    let (page_width, page_height) = paper_size_pt_oriented(paper, landscape);
    let [top, bottom, left, right] = margins_pt.map(|m| m.clamp(0.0, 400.0));
    let (left, right, top, bottom) =
        if page_width - left - right < 120.0 || page_height - top - bottom < LINE_HEIGHT * 2.0 {
            (MARGIN, MARGIN, MARGIN, MARGIN)
        } else {
            (left, right, top, bottom)
        };
    let Some((font_data, face_index)) = load_system_font() else {
        return blank_pdf();
    };
    let Ok(face) = ttf_parser::Face::parse(&font_data, face_index) else {
        return blank_pdf();
    };
    let Some(font) = krilla::text::Font::new(font_data.clone().into(), face_index) else {
        return blank_pdf();
    };
    let max_width = page_width - left - right;
    let mut lines: Vec<String> = Vec::new();
    for logical in text.lines() {
        let expanded = logical.replace('\t', "    ");
        lines.extend(wrap_line(&expanded, &face, FONT_SIZE, max_width));
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    let per_page = ((page_height - top - bottom) / LINE_HEIGHT) as usize;

    let mut document = krilla::Document::new();
    for page_lines in lines.chunks(per_page.max(1)) {
        let mut page = document
            .start_page_with(krilla::page::PageSettings::from_wh(page_width, page_height).unwrap());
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
            let y = top + FONT_SIZE + index as f32 * LINE_HEIGHT;
            surface.draw_text(
                krilla::geom::Point::from_xy(left, y),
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

/// Intestazione o piè di pagina: sinistra, centro, destra.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Band {
    pub fields: [String; 3],
    /// Linea di separazione dal corpo.
    pub line: bool,
}

/// Impaginazione di «Stampa» e «Anteprima di stampa».
#[derive(Debug, Clone)]
pub struct PrintJob<'a> {
    pub paper: &'a str,
    pub landscape: bool,
    /// Superiore, inferiore, sinistro, destro, in punti.
    pub margins_pt: [f32; 4],
    pub body_family: &'a str,
    pub body_size: f32,
    pub band_family: &'a str,
    pub band_size: f32,
    pub header: Option<Band>,
    pub footer: Option<Band>,
}

/// PDF di stampa: corpo nel font dell'editor, intestazione e piè su ogni
/// pagina. `resolve(campo, pagina, totale)` sostituisce i segnaposto.
#[must_use]
pub fn print_pdf(
    text: &str,
    job: &PrintJob<'_>,
    resolve: &dyn Fn(&str, usize, usize) -> String,
) -> Vec<u8> {
    let (page_width, page_height) = paper_size_pt_oriented(job.paper, job.landscape);
    let [top, bottom, left, right] = job.margins_pt.map(|m| m.clamp(0.0, 400.0));
    let (left, right, top, bottom) =
        if page_width - left - right < 120.0 || page_height - top - bottom < 120.0 {
            (MARGIN, MARGIN, MARGIN, MARGIN)
        } else {
            (left, right, top, bottom)
        };
    let load = |family: &str, fallback| {
        let (data, index) = load_family(family, fallback)?;
        let font = krilla::text::Font::new(data.clone().into(), index)?;
        Some((data, index, font))
    };
    let Some((body_data, body_index, body_font)) = load(job.body_family, fontdb::Family::Monospace)
    else {
        return blank_pdf();
    };
    let Some((band_data, band_index, band_font)) = load(job.band_family, fontdb::Family::SansSerif)
    else {
        return blank_pdf();
    };
    let (Ok(body_face), Ok(band_face)) = (
        ttf_parser::Face::parse(&body_data, body_index),
        ttf_parser::Face::parse(&band_data, band_index),
    ) else {
        return blank_pdf();
    };
    let body_size = job.body_size.clamp(4.0, 72.0);
    let line_height = body_size * 1.3;
    let band_size = job.band_size.clamp(6.0, 24.0);
    let band_height = band_size * 1.3 + 4.0;
    let header_space = job.header.as_ref().map_or(0.0, |_| band_height + 6.0);
    let footer_space = job.footer.as_ref().map_or(0.0, |_| band_height + 6.0);
    let max_width = page_width - left - right;
    let mut lines: Vec<String> = Vec::new();
    for logical in text.lines() {
        let expanded = logical.replace('\t', "    ");
        lines.extend(wrap_line(&expanded, &body_face, body_size, max_width));
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    let body_height = page_height - top - bottom - header_space - footer_space;
    let per_page = ((body_height / line_height) as usize).max(1);
    let pages = lines.len().div_ceil(per_page);

    let black = || krilla::paint::Fill {
        paint: krilla::color::rgb::Color::new(0, 0, 0).into(),
        opacity: krilla::num::NormalizedF32::ONE,
        rule: Default::default(),
    };
    let mut document = krilla::Document::new();
    for (number, page_lines) in lines.chunks(per_page).enumerate() {
        let Some(settings) = krilla::page::PageSettings::from_wh(page_width, page_height) else {
            return blank_pdf();
        };
        let mut page = document.start_page_with(settings);
        let mut surface = page.surface();
        surface.set_fill(Some(black()));
        let mut draw = |x: f32, y: f32, font: &krilla::text::Font, size: f32, line: &str| {
            if !line.is_empty() {
                surface.draw_text(
                    krilla::geom::Point::from_xy(x, y),
                    font.clone(),
                    size,
                    line,
                    false,
                    krilla::text::TextDirection::Auto,
                );
            }
        };
        let mut rules = Vec::new();
        for (band, baseline, rule) in [
            (&job.header, top + band_size, top + band_height + 2.0),
            (
                &job.footer,
                page_height - bottom - 4.0,
                page_height - bottom - band_height - 2.0,
            ),
        ] {
            let Some(band) = band else { continue };
            for (slot, template) in band.fields.iter().enumerate() {
                let value = resolve(template, number + 1, pages);
                let width = text_width(&band_face, &value, band_size);
                let x = match slot {
                    0 => left,
                    1 => left + (max_width - width) / 2.0,
                    _ => left + max_width - width,
                };
                draw(x, baseline, &band_font, band_size, &value);
            }
            if band.line {
                rules.push(rule);
            }
        }
        for (index, line) in page_lines.iter().enumerate() {
            let y = top + header_space + body_size + index as f32 * line_height;
            draw(left, y, &body_font, body_size, line);
        }
        for y in rules {
            let mut path = krilla::geom::PathBuilder::new();
            if let Some(rect) = krilla::geom::Rect::from_xywh(left, y, max_width, 0.6) {
                path.push_rect(rect);
            }
            if let Some(path) = path.finish() {
                surface.draw_path(&path);
            }
        }
        surface.finish();
        page.finish();
    }
    document.finish().unwrap_or_else(|_| blank_pdf())
}

/// Un collegamento cliccabile della pagina (annotazione `/Link`).
#[derive(Debug, Clone, PartialEq)]
pub struct PdfLink {
    /// Rettangolo in punti PDF: `[x0, y0, x1, y1]` con origine in basso
    /// a sinistra (coordinate PDF native).
    pub rect: [f32; 4],
    /// URL esterno (`/A << /URI ... >>`), se presente.
    pub uri: Option<String>,
    /// Pagina di destinazione 0-based (`/Dest` esplicita o nominata).
    pub dest_page: Option<usize>,
}

/// Profondità massima di risoluzione di una destinazione nominata:
/// oltre, una dest ciclica (nome che rimanda a sé stesso) viene
/// abbandonata invece di causare uno stack overflow.
const MAX_DEST_DEPTH: usize = 16;

/// Risolve un valore `/Dest`: riferimento pagina diretto, array
/// destinazione, oppure nome (stringa) da cercare nel name tree.
fn resolve_dest(
    doc: &lopdf::Document,
    pages: &[lopdf::ObjectId],
    dest: &lopdf::Object,
) -> Option<usize> {
    resolve_dest_at_depth(doc, pages, dest, 0)
}

fn resolve_dest_at_depth(
    doc: &lopdf::Document,
    pages: &[lopdf::ObjectId],
    dest: &lopdf::Object,
    depth: usize,
) -> Option<usize> {
    if depth >= MAX_DEST_DEPTH {
        return None;
    }
    match dest {
        // Riferimento alla pagina, oppure a un oggetto destinazione
        // (array o dizionario) da seguire.
        lopdf::Object::Reference(id) => pages.iter().position(|page| page == id).or_else(|| {
            doc.get_object(*id)
                .ok()
                .and_then(|object| resolve_dest_at_depth(doc, pages, object, depth + 1))
        }),
        lopdf::Object::Array(items) => items.first().and_then(|first| {
            first
                .as_reference()
                .ok()
                .and_then(|id| pages.iter().position(|page| page == &id))
        }),
        lopdf::Object::Name(name) | lopdf::Object::String(name, _) => {
            let catalog = doc.catalog().ok()?;
            fn deref_dict<'a>(
                doc: &'a lopdf::Document,
                object: &'a lopdf::Object,
            ) -> Option<&'a lopdf::Dictionary> {
                doc.dereference(object)
                    .ok()
                    .and_then(|(_, object)| object.as_dict().ok())
            }
            let deref = |object| deref_dict(doc, object);
            // Albero dei nomi `/Names /Dests` (con `/Kids`), poi il
            // vecchio dizionario `/Dests` del catalogo (PDF 1.1).
            let from_tree = catalog
                .get(b"Names")
                .ok()
                .and_then(deref)
                .and_then(|names| names.get(b"Dests").ok())
                .and_then(deref)
                .and_then(|root| name_tree_lookup(doc, root, name, 0));
            let found = from_tree.or_else(|| {
                catalog
                    .get(b"Dests")
                    .ok()
                    .and_then(deref)
                    .and_then(|dests| dests.get(name).ok())
            })?;
            resolve_dest_at_depth(doc, pages, found, depth + 1)
        }
        lopdf::Object::Dictionary(dict) => dict
            .get(b"D")
            .ok()
            .and_then(|dest| resolve_dest_at_depth(doc, pages, dest, depth + 1)),
        _ => None,
    }
}

/// Un glifo del testo della pagina.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfGlyph {
    pub text: String,
    /// `[x0, y0, x1, y1]` in punti, origine in alto a sinistra.
    pub rect: [f32; 4],
}

/// Unisce i glifi in righe di testo (per la ricerca e la copia): un salto
/// verticale apre una riga nuova, uno spazio orizzontale ampio inserisce
/// uno spazio. Restituisce il testo e, per ogni carattere, l'indice del
/// glifo da cui viene (`usize::MAX` per spazi e a capo aggiunti).
pub fn glyphs_to_text(glyphs: &[PdfGlyph]) -> (String, Vec<usize>) {
    let mut text = String::new();
    let mut owners = Vec::new();
    let mut previous: Option<&PdfGlyph> = None;
    for (index, glyph) in glyphs.iter().enumerate() {
        if let Some(last) = previous {
            let height = (last.rect[3] - last.rect[1]).max(1.0);
            let same_line = (glyph.rect[1] - last.rect[1]).abs() < height * 0.5;
            if !same_line {
                text.push('\n');
                owners.push(usize::MAX);
            } else if glyph.rect[0] - last.rect[2] > height * 0.15
                && !last.text.ends_with(' ')
                && !glyph.text.starts_with(' ')
            {
                text.push(' ');
                owners.push(usize::MAX);
            }
        }
        for ch in glyph.text.chars() {
            text.push(ch);
            owners.push(index);
        }
        previous = Some(glyph);
    }
    (text, owners)
}

/// `Device` di hayro che non disegna: raccoglie i glifi con il loro
/// rettangolo (glifi a 1000 unità per em, come i contorni di hayro).
#[derive(Default)]
struct TextDevice {
    glyphs: Vec<PdfGlyph>,
}

impl<'a> hayro::hayro_interpret::Device<'a> for TextDevice {
    fn draw_path(
        &mut self,
        _: &hayro::kurbo::BezPath,
        _: hayro::hayro_interpret::DrawProps<'a>,
        _: &hayro::hayro_interpret::DrawMode,
    ) {
    }

    fn push_clip_path(&mut self, _: &hayro::hayro_interpret::ClipPath) {}

    fn push_transparency_group(
        &mut self,
        _: f32,
        _: Option<hayro::hayro_interpret::SoftMask<'a>>,
        _: hayro::hayro_interpret::BlendMode,
        _: bool,
        _: bool,
    ) {
    }

    fn draw_glyph_run(
        &mut self,
        glyph_run: &hayro::hayro_interpret::font::GlyphRun<'_, 'a>,
        props: hayro::hayro_interpret::DrawProps<'a>,
        _: &hayro::hayro_interpret::DrawMode,
    ) {
        use hayro::hayro_interpret::font::Glyph;
        use hayro::hayro_interpret::hayro_cmap::BfString;
        for glyph in glyph_run.glyphs() {
            let text = match glyph.as_unicode() {
                Some(BfString::Char(ch)) => ch.to_string(),
                Some(BfString::String(text)) => text,
                None => continue,
            };
            let advance = match &**glyph {
                Glyph::Outline(outline) => outline.advance_width(),
                Glyph::Type3(type3) => type3.advance_width(),
            }
            .filter(|advance| *advance > 0.0)
            .unwrap_or(500.0);
            let transform = props.transform * glyph.transform();
            let corners = [
                (0.0, -200.0),
                (f64::from(advance), -200.0),
                (0.0, 800.0),
                (f64::from(advance), 800.0),
            ]
            .map(|(x, y)| transform * hayro::kurbo::Point::new(x, y));
            let xs = corners.map(|point| point.x as f32);
            let ys = corners.map(|point| point.y as f32);
            let min = |values: [f32; 4]| values.into_iter().fold(f32::INFINITY, f32::min);
            let max = |values: [f32; 4]| values.into_iter().fold(f32::NEG_INFINITY, f32::max);
            self.glyphs.push(PdfGlyph {
                text,
                rect: [min(xs), min(ys), max(xs), max(ys)],
            });
        }
    }

    fn draw_image(
        &mut self,
        _: hayro::hayro_interpret::Image<'a, '_>,
        _: hayro::hayro_interpret::ImageDrawProps<'a>,
    ) {
    }

    fn pop_clip(&mut self) {}

    fn pop_transparency_group(&mut self) {}
}

/// Cerca `key` in un albero dei nomi PDF (`/Names` a coppie, `/Kids`
/// per i sottoalberi), con profondità limitata contro i cicli.
fn name_tree_lookup<'a>(
    doc: &'a lopdf::Document,
    node: &'a lopdf::Dictionary,
    key: &[u8],
    depth: usize,
) -> Option<&'a lopdf::Object> {
    if depth >= MAX_DEST_DEPTH {
        return None;
    }
    let deref = |object: &'a lopdf::Object| -> &'a lopdf::Object {
        doc.dereference(object).map_or(object, |(_, object)| object)
    };
    if let Ok(names) = node
        .get(b"Names")
        .map(deref)
        .and_then(lopdf::Object::as_array)
    {
        let mut i = 0;
        while i + 1 < names.len() {
            let matches = match deref(&names[i]) {
                lopdf::Object::String(candidate, _) | lopdf::Object::Name(candidate) => {
                    candidate.as_slice() == key
                }
                _ => false,
            };
            if matches {
                return Some(deref(&names[i + 1]));
            }
            i += 2;
        }
    }
    let kids = node
        .get(b"Kids")
        .map(deref)
        .and_then(lopdf::Object::as_array)
        .ok()?;
    for kid in kids {
        let Ok(kid) = deref(kid).as_dict() else {
            continue;
        };
        // `/Limits [primo ultimo]`: si scende solo dove la chiave può stare.
        if let Ok(limits) = kid
            .get(b"Limits")
            .map(deref)
            .and_then(lopdf::Object::as_array)
            && let (Some(low), Some(high)) = (limits.first(), limits.get(1))
            && let (Ok(low), Ok(high)) = (deref(low).as_str(), deref(high).as_str())
            && (key < low || key > high)
        {
            continue;
        }
        if let Some(found) = name_tree_lookup(doc, kid, key, depth + 1) {
            return Some(found);
        }
    }
    None
}

/// Link cliccabili di una pagina (0-based), in ordine di annotazione.
pub fn page_links(bytes: &[u8], page_index: usize) -> Result<Vec<PdfLink>, PdfError> {
    let doc =
        lopdf::Document::load_from(bytes).map_err(|error| PdfError::Parse(format!("{error:?}")))?;
    let page_ids: Vec<lopdf::ObjectId> = doc.get_pages().into_values().collect();
    let page = *page_ids.get(page_index).ok_or(PdfError::Empty)?;
    page_links_in_doc(&doc, &page_ids, page)
}

fn page_links_in_doc(
    doc: &lopdf::Document,
    page_ids: &[lopdf::ObjectId],
    page_id: lopdf::ObjectId,
) -> Result<Vec<PdfLink>, PdfError> {
    let annotations = doc
        .get_page_annotations(page_id)
        .map_err(|error| PdfError::Parse(format!("{error:?}")))?;
    let mut links = Vec::new();
    for annot in annotations {
        let subtype = annot
            .get(b"Subtype")
            .ok()
            .and_then(|object| object.as_name().ok());
        if subtype != Some(b"Link".as_slice()) {
            continue;
        }
        let Some(rect_obj) = annot.get(b"Rect").ok().and_then(|o| o.as_array().ok()) else {
            continue;
        };
        if rect_obj.len() < 4 {
            continue;
        }
        let mut rect = [0f32; 4];
        let mut valid = true;
        for (slot, value) in rect.iter_mut().zip(rect_obj.iter()) {
            match value.as_f32().or_else(|_| value.as_i64().map(|i| i as f32)) {
                Ok(number) => *slot = number,
                Err(_) => {
                    valid = false;
                    break;
                }
            }
        }
        if !valid || rect.iter().any(|value| !value.is_finite()) {
            continue;
        }
        // L'azione può essere un dizionario (`/A <<...>>`) o un array di
        // azioni: `/URI` per i link esterni, `/D` per le destinazioni
        // interne (GoTo). Il `/Dest` diretto sull'annotazione è la forma
        // più vecchia; molti PDF usano solo l'azione.
        let action = annot.get(b"A").ok().and_then(|action| {
            let action = doc.dereference(action).map_or(action, |(_, object)| object);
            action.as_dict().ok().or_else(|| {
                action
                    .as_array()
                    .ok()
                    .and_then(|actions| actions.first())
                    .and_then(|first| first.as_dict().ok())
            })
        });
        let uri = action
            .and_then(|action| action.get(b"URI").ok())
            .and_then(|uri| uri.as_str().ok())
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned());
        let dest_page = if uri.is_some() {
            None
        } else if let Some(dest) = action.and_then(|action| action.get(b"D").ok()) {
            resolve_dest(doc, page_ids, dest)
        } else {
            annot
                .get(b"Dest")
                .ok()
                .and_then(|dest| resolve_dest(doc, page_ids, dest))
        };
        links.push(PdfLink {
            rect,
            uri,
            dest_page,
        });
    }
    Ok(links)
}

/// Encode PNG in un passaggio (usato ovunque al posto di
/// encode+decode+encode sui percorsi di preview).
fn encode_png(img: &image::DynamicImage) -> Result<Vec<u8>, PdfError> {
    let mut out = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .map_err(|error| PdfError::Render(error.to_string()))?;
    Ok(out)
}

/// Come [`content_bounds_png`] ma sul bitmap grezzo (niente decode).
/// Scansione sui chunk RGBA: divisioni solo per i pixel di contenuto.
fn content_bounds_image(img: &image::DynamicImage) -> Option<(u32, u32, u32, u32)> {
    let rgba = img.as_rgba8()?;
    let width = rgba.width();
    let raw = rgba.as_raw();
    let mut bounds: Option<(u32, u32, u32, u32)> = None;
    for (index, pixel) in raw.as_chunks::<4>().0.iter().enumerate() {
        if pixel[0] < 248 || pixel[1] < 248 || pixel[2] < 248 {
            let x = (index as u32) % width;
            let y = (index as u32) / width;
            let entry = bounds.get_or_insert((x, y, x + 1, y + 1));
            entry.0 = entry.0.min(x);
            entry.1 = entry.1.min(y);
            entry.2 = entry.2.max(x + 1);
            entry.3 = entry.3.max(y + 1);
        }
    }
    bounds
}

/// Bounding box (pixel, `[x0, y0, x1, y1]` inclusivo-esclusivo) dei pixel
/// non bianchi di un PNG renderizzato; `None` se la pagina è vuota.
#[must_use]
pub fn content_bounds_png(png: &[u8]) -> Option<(u32, u32, u32, u32)> {
    let img = image::load_from_memory(png).ok()?;
    let rgb = img.to_rgb8();
    let (width, height) = (rgb.width(), rgb.height());
    let mut bounds: Option<(u32, u32, u32, u32)> = None;
    for y in 0..height {
        for x in 0..width {
            let pixel = rgb.get_pixel(x, y);
            if pixel[0] < 248 || pixel[1] < 248 || pixel[2] < 248 {
                let entry = bounds.get_or_insert((x, y, x + 1, y + 1));
                entry.0 = entry.0.min(x);
                entry.1 = entry.1.min(y);
                entry.2 = entry.2.max(x + 1);
                entry.3 = entry.3.max(y + 1);
            }
        }
    }
    bounds
}

/// Margini di auto-crop (punti: alto, basso, sinistra, destra) dai blocchi
/// di contenuto della pagina, con 15 pt di margine come upstream
/// (`page.get_text("blocks")` + padding 15). `None` se pagina vuota.
pub fn autocrop_margins(
    bytes: &[u8],
    page_index: usize,
) -> Result<Option<(f32, f32, f32, f32)>, PdfError> {
    PdfDocument::open_render_only(bytes.to_vec())?.autocrop_margins(page_index)
}

#[cfg(test)]
mod tests {
    #[test]
    fn page_text_finds_words_with_their_place() {
        let bytes = text_pdf("Ciao mondo\nseconda riga con àè");
        let document = PdfDocument::open(bytes).unwrap();
        let (width, height) = document.page_dimensions(0).unwrap();
        let glyphs = document.page_text(0).unwrap();
        let (text, owners) = glyphs_to_text(&glyphs);
        assert!(text.contains("Ciao mondo"), "{text:?}");
        assert!(text.contains("seconda riga"), "{text:?}");
        assert_eq!(text.chars().count(), owners.len());
        let first = &glyphs[0];
        assert!(first.rect[0] >= 0.0 && first.rect[2] <= width, "{first:?}");
        assert!(first.rect[1] >= 0.0 && first.rect[3] <= height, "{first:?}");
        // La prima riga sta sopra la seconda (origine in alto).
        let line_two = glyphs.iter().find(|glyph| glyph.text == "s").unwrap();
        assert!(line_two.rect[1] > first.rect[1]);
    }

    use super::*;

    #[test]
    fn pdftoppm_backend_renders_the_same_page() {
        if !pdftoppm_available() {
            eprintln!("pdftoppm assente: test saltato");
            return;
        }
        let bytes = text_pdf("Pagina di prova Poppler\nseconda riga");
        let dir = std::env::temp_dir().join(format!("oxipad-pdftoppm-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("prova.pdf");
        std::fs::write(&path, &bytes).unwrap();
        let doc = PdfDocument::open(bytes).unwrap();
        let hayro = doc
            .render_window(&[0], 1.0, (0.0, 0.0, 0.0, 0.0), false)
            .unwrap();
        let poppler = doc
            .render_window_pdftoppm(&path, &[0], 1.0, (0.0, 0.0, 0.0, 0.0), false)
            .unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(poppler.len(), 1);
        let (index, page, _) = &poppler[0];
        assert_eq!(*index, 0);
        assert!((page.width as i64 - hayro[0].1.width as i64).abs() <= 2);
        let dark = page
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| (px[0] as u32) + (px[1] as u32) + (px[2] as u32) < 300)
            .count();
        assert!(dark > 100, "pagina Poppler quasi vuota: {dark} pixel scuri");
    }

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
    fn print_job_repeats_header_and_footer_with_page_numbers() {
        let seen = std::cell::RefCell::new(Vec::new());
        let job = PrintJob {
            paper: "A4",
            landscape: false,
            margins_pt: [40.0; 4],
            body_family: "DejaVu Sans Mono",
            body_size: 10.0,
            band_family: "Sans Serif",
            band_size: 8.0,
            header: Some(Band {
                fields: ["{file}".into(), String::new(), String::new()],
                line: true,
            }),
            footer: None,
        };
        let bytes = print_pdf(&"riga\n".repeat(200), &job, &|field, page, pages| {
            seen.borrow_mut().push((field.to_string(), page, pages));
            field.replace("{file}", "prova.txt")
        });
        let pages = page_count(&bytes).unwrap();
        assert!(pages > 1);
        let headers: Vec<_> = seen
            .borrow()
            .iter()
            .filter(|(field, ..)| field == "{file}")
            .map(|(_, page, total)| (*page, *total))
            .collect();
        assert_eq!(headers, (1..=pages).map(|p| (p, pages)).collect::<Vec<_>>());
        assert_eq!(paper_size_pt("Custom:100x200"), (283.46457, 566.92914));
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
    fn paper_sizes_and_page_setup_margins() {
        assert_eq!(paper_size_pt("A4"), (595.0, 842.0));
        assert_eq!(paper_size_pt(" letter "), (612.0, 792.0));
        assert_eq!(paper_size_pt("Legal"), (612.0, 1008.0));
        assert_eq!(paper_size_pt("sconosciuto"), (595.0, 842.0));
        assert_eq!(paper_size_pt_oriented("A4", true), (842.0, 595.0));
        assert_eq!(paper_size_pt_oriented("A4", false), (595.0, 842.0));
        // Margini ampi → più pagine; margini assurdi → ricadono su quelli base.
        let text = "riga di testo\n".repeat(120);
        let wide = text_pdf_with_page(&text, "A4", [300.0, 300.0, 200.0, 200.0]);
        assert!(page_count(&wide).unwrap() > page_count(&text_pdf(&text)).unwrap());
        let absurd = text_pdf_with_page(&text, "A4", [400.0, 400.0, 400.0, 400.0]);
        assert_eq!(
            page_count(&absurd).unwrap(),
            page_count(&text_pdf(&text)).unwrap()
        );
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
    fn autocrop_margins_shrink_page() {
        let pdf = text_pdf("hello world");
        let margins = autocrop_margins(&pdf, 0).unwrap().expect("margini");
        let (top, bottom, left, right) = margins;
        assert!(left < 595.0 && right < 595.0 && top < 842.0 && bottom < 842.0);
        assert!(left >= 0.0 && top >= 0.0);
    }

    #[test]
    fn page_links_extract_uri_annotations() {
        use lopdf::{Dictionary, Object, Stream};
        let mut doc = lopdf::Document::with_version("1.5");
        let catalog_id = doc.new_object_id();
        let pages_id = doc.new_object_id();
        let page_id = doc.new_object_id();
        let content_id = doc.new_object_id();
        let annot_id = doc.new_object_id();
        let mut annot = Dictionary::new();
        annot.set("Type", Object::Name(b"Annot".to_vec()));
        annot.set("Subtype", Object::Name(b"Link".to_vec()));
        annot.set(
            "Rect",
            Object::Array(vec![
                Object::Real(100.0),
                Object::Real(600.0),
                Object::Real(200.0),
                Object::Real(620.0),
            ]),
        );
        let mut action = Dictionary::new();
        action.set("S", Object::Name(b"URI".to_vec()));
        action.set(
            "URI",
            Object::String(
                b"https://example.org".to_vec(),
                lopdf::StringFormat::Literal,
            ),
        );
        annot.set("A", Object::Dictionary(action));
        doc.objects.insert(annot_id, Object::Dictionary(annot));
        let mut page = Dictionary::new();
        page.set("Type", Object::Name(b"Page".to_vec()));
        page.set("Parent", Object::Reference(pages_id));
        page.set(
            "MediaBox",
            Object::Array(vec![
                Object::Integer(0),
                Object::Integer(0),
                Object::Integer(595),
                Object::Integer(842),
            ]),
        );
        page.set("Contents", Object::Reference(content_id));
        page.set("Annots", Object::Array(vec![Object::Reference(annot_id)]));
        doc.objects.insert(page_id, Object::Dictionary(page));
        doc.objects.insert(
            content_id,
            Object::Stream(Stream::new(Dictionary::new(), Vec::new())),
        );
        let mut pages = Dictionary::new();
        pages.set("Type", Object::Name(b"Pages".to_vec()));
        pages.set("Kids", Object::Array(vec![Object::Reference(page_id)]));
        pages.set("Count", Object::Integer(1));
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let mut catalog = Dictionary::new();
        catalog.set("Type", Object::Name(b"Catalog".to_vec()));
        catalog.set("Pages", Object::Reference(pages_id));
        doc.objects.insert(catalog_id, Object::Dictionary(catalog));
        doc.trailer.set("Root", Object::Reference(catalog_id));
        let mut buf = Vec::new();
        doc.save_to(&mut buf).unwrap();
        let links = page_links(&buf, 0).unwrap();
        assert_eq!(links.len(), 1, "{links:?}");
        assert_eq!(links[0].uri.as_deref(), Some("https://example.org"));
        assert_eq!(links[0].rect, [100.0, 600.0, 200.0, 620.0]);
    }

    /// Link interni: `/A << /S /GoTo /D [...] >>` (azione) e `/Dest`
    /// diretto o per nome devono risolvere la pagina di destinazione.
    #[test]
    fn page_links_resolve_goto_action_and_named_dest() {
        use lopdf::{Dictionary, Object, Stream};
        let mut doc = lopdf::Document::with_version("1.5");
        let catalog_id = doc.new_object_id();
        let pages_id = doc.new_object_id();
        let first_id = doc.new_object_id();
        let second_id = doc.new_object_id();
        let content_id = doc.new_object_id();
        let goto_action_id = doc.new_object_id();
        let direct_dest_id = doc.new_object_id();
        let named_dest_id = doc.new_object_id();
        let rect = || {
            Object::Array(vec![
                Object::Real(10.0),
                Object::Real(10.0),
                Object::Real(120.0),
                Object::Real(30.0),
            ])
        };
        // 1) azione GoTo con destinazione esplicita alla seconda pagina.
        let mut action = Dictionary::new();
        action.set("S", Object::Name(b"GoTo".to_vec()));
        action.set(
            "D",
            Object::Array(vec![
                Object::Reference(second_id),
                Object::Name(b"Fit".to_vec()),
            ]),
        );
        let mut goto_annot = Dictionary::new();
        goto_annot.set("Type", Object::Name(b"Annot".to_vec()));
        goto_annot.set("Subtype", Object::Name(b"Link".to_vec()));
        goto_annot.set("Rect", rect());
        goto_annot.set("A", Object::Dictionary(action));
        doc.objects
            .insert(goto_action_id, Object::Dictionary(goto_annot));
        // 2) /Dest diretto con riferimento pagina.
        let mut direct = Dictionary::new();
        direct.set("Type", Object::Name(b"Annot".to_vec()));
        direct.set("Subtype", Object::Name(b"Link".to_vec()));
        direct.set("Rect", rect());
        direct.set("Dest", Object::Reference(second_id));
        doc.objects
            .insert(direct_dest_id, Object::Dictionary(direct));
        // 3) /Dest per nome, risolto dall'albero Names.
        let mut named = Dictionary::new();
        named.set("Type", Object::Name(b"Annot".to_vec()));
        named.set("Subtype", Object::Name(b"Link".to_vec()));
        named.set("Rect", rect());
        named.set("Dest", Object::Name(b"cap2".to_vec()));
        doc.objects.insert(named_dest_id, Object::Dictionary(named));
        // 4) azione indiretta (`/A n 0 R`) verso un nome dell'albero.
        let indirect_action_id = doc.new_object_id();
        let indirect_annot_id = doc.new_object_id();
        let mut indirect_action = Dictionary::new();
        indirect_action.set("S", Object::Name(b"GoTo".to_vec()));
        indirect_action.set(
            "D",
            Object::String(b"cap2".to_vec(), lopdf::StringFormat::Literal),
        );
        doc.objects
            .insert(indirect_action_id, Object::Dictionary(indirect_action));
        let mut indirect = Dictionary::new();
        indirect.set("Type", Object::Name(b"Annot".to_vec()));
        indirect.set("Subtype", Object::Name(b"Link".to_vec()));
        indirect.set("Rect", rect());
        indirect.set("A", Object::Reference(indirect_action_id));
        doc.objects
            .insert(indirect_annot_id, Object::Dictionary(indirect));
        let mut first = Dictionary::new();
        first.set("Type", Object::Name(b"Page".to_vec()));
        first.set("Parent", Object::Reference(pages_id));
        first.set(
            "MediaBox",
            Object::Array(vec![
                Object::Integer(0),
                Object::Integer(0),
                Object::Integer(595),
                Object::Integer(842),
            ]),
        );
        first.set("Contents", Object::Reference(content_id));
        first.set(
            "Annots",
            Object::Array(vec![
                Object::Reference(goto_action_id),
                Object::Reference(direct_dest_id),
                Object::Reference(named_dest_id),
                Object::Reference(indirect_annot_id),
            ]),
        );
        doc.objects.insert(first_id, Object::Dictionary(first));
        let mut second = Dictionary::new();
        second.set("Type", Object::Name(b"Page".to_vec()));
        second.set("Parent", Object::Reference(pages_id));
        second.set(
            "MediaBox",
            Object::Array(vec![
                Object::Integer(0),
                Object::Integer(0),
                Object::Integer(595),
                Object::Integer(842),
            ]),
        );
        second.set("Contents", Object::Reference(content_id));
        doc.objects.insert(second_id, Object::Dictionary(second));
        doc.objects.insert(
            content_id,
            Object::Stream(Stream::new(Dictionary::new(), Vec::new())),
        );
        let mut pages = Dictionary::new();
        pages.set("Type", Object::Name(b"Pages".to_vec()));
        pages.set(
            "Kids",
            Object::Array(vec![
                Object::Reference(first_id),
                Object::Reference(second_id),
            ]),
        );
        pages.set("Count", Object::Integer(2));
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let mut names_dict = Dictionary::new();
        names_dict.set(
            "Names",
            Object::Array(vec![
                Object::String(b"cap2".to_vec(), lopdf::StringFormat::Literal),
                Object::Array(vec![
                    Object::Reference(second_id),
                    Object::Name(b"Fit".to_vec()),
                ]),
            ]),
        );
        // Albero dei nomi come lo scrive pdfTeX/dblatex: radice indiretta
        // con `/Kids`, foglie con `/Limits`; la prima foglia non contiene
        // la chiave e va saltata.
        let decoy_id = doc.new_object_id();
        let leaf_id = doc.new_object_id();
        let root_id = doc.new_object_id();
        let literal = |text: &[u8]| Object::String(text.to_vec(), lopdf::StringFormat::Literal);
        let mut decoy = Dictionary::new();
        decoy.set("Limits", Object::Array(vec![literal(b"a"), literal(b"b")]));
        decoy.set(
            "Names",
            Object::Array(vec![literal(b"a"), Object::Reference(first_id)]),
        );
        doc.objects.insert(decoy_id, Object::Dictionary(decoy));
        names_dict.set(
            "Limits",
            Object::Array(vec![literal(b"cap1"), literal(b"cap3")]),
        );
        doc.objects.insert(leaf_id, Object::Dictionary(names_dict));
        let mut root = Dictionary::new();
        root.set(
            "Kids",
            Object::Array(vec![
                Object::Reference(decoy_id),
                Object::Reference(leaf_id),
            ]),
        );
        doc.objects.insert(root_id, Object::Dictionary(root));
        let names = {
            let mut names = Dictionary::new();
            names.set("Dests", Object::Reference(root_id));
            names
        };
        let mut catalog = Dictionary::new();
        catalog.set("Type", Object::Name(b"Catalog".to_vec()));
        catalog.set("Pages", Object::Reference(pages_id));
        catalog.set("Names", Object::Dictionary(names));
        doc.objects.insert(catalog_id, Object::Dictionary(catalog));
        doc.trailer.set("Root", Object::Reference(catalog_id));
        let mut buf = Vec::new();
        doc.save_to(&mut buf).unwrap();
        let links = page_links(&buf, 0).unwrap();
        assert_eq!(links.len(), 4, "{links:?}");
        for link in &links {
            assert_eq!(
                link.dest_page,
                Some(1),
                "destinazione non risolta: {link:?}"
            );
        }
    }

    fn doc_with_link_rects(rects: &[&[f32]]) -> lopdf::Document {
        use lopdf::{Dictionary, Object, Stream};
        let mut doc = lopdf::Document::with_version("1.5");
        let catalog_id = doc.new_object_id();
        let pages_id = doc.new_object_id();
        let page_id = doc.new_object_id();
        let content_id = doc.new_object_id();
        let mut annot_refs = Vec::new();
        for rect in rects {
            let annot_id = doc.new_object_id();
            let mut annot = Dictionary::new();
            annot.set("Type", Object::Name(b"Annot".to_vec()));
            annot.set("Subtype", Object::Name(b"Link".to_vec()));
            annot.set(
                "Rect",
                Object::Array(rect.iter().map(|value| Object::Real(*value)).collect()),
            );
            let mut action = Dictionary::new();
            action.set("S", Object::Name(b"URI".to_vec()));
            action.set(
                "URI",
                Object::String(
                    b"https://example.org".to_vec(),
                    lopdf::StringFormat::Literal,
                ),
            );
            annot.set("A", Object::Dictionary(action));
            doc.objects.insert(annot_id, Object::Dictionary(annot));
            annot_refs.push(Object::Reference(annot_id));
        }
        let mut page = Dictionary::new();
        page.set("Type", Object::Name(b"Page".to_vec()));
        page.set("Parent", Object::Reference(pages_id));
        page.set(
            "MediaBox",
            Object::Array(vec![
                Object::Integer(0),
                Object::Integer(0),
                Object::Integer(595),
                Object::Integer(842),
            ]),
        );
        page.set("Contents", Object::Reference(content_id));
        page.set("Annots", Object::Array(annot_refs));
        doc.objects.insert(page_id, Object::Dictionary(page));
        doc.objects.insert(
            content_id,
            Object::Stream(Stream::new(Dictionary::new(), Vec::new())),
        );
        let mut pages = Dictionary::new();
        pages.set("Type", Object::Name(b"Pages".to_vec()));
        pages.set("Kids", Object::Array(vec![Object::Reference(page_id)]));
        pages.set("Count", Object::Integer(1));
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let mut catalog = Dictionary::new();
        catalog.set("Type", Object::Name(b"Catalog".to_vec()));
        catalog.set("Pages", Object::Reference(pages_id));
        doc.objects.insert(catalog_id, Object::Dictionary(catalog));
        doc.trailer.set("Root", Object::Reference(catalog_id));
        doc
    }

    #[test]
    fn page_links_skip_non_finite_and_short_rects() {
        let doc = doc_with_link_rects(&[
            &[100.0, 600.0, 200.0, 620.0],
            &[f32::NAN, 600.0, 200.0, 620.0],
            &[100.0, f32::INFINITY, 200.0, 620.0],
            &[100.0, 600.0, 200.0, f32::NEG_INFINITY],
            &[100.0, 600.0],
        ]);
        let page_ids: Vec<_> = doc.get_pages().into_values().collect();
        let links = page_links_in_doc(&doc, &page_ids, page_ids[0]).unwrap();
        assert_eq!(links.len(), 1, "{links:?}");
        assert_eq!(links[0].rect, [100.0, 600.0, 200.0, 620.0]);
    }

    #[test]
    fn resolve_dest_named_cycle_terminates() {
        use lopdf::{Dictionary, Object};
        let mut doc = lopdf::Document::with_version("1.5");
        let catalog_id = doc.new_object_id();
        let page_id = doc.new_object_id();
        let mut loop_dict = Dictionary::new();
        loop_dict.set("D", Object::Name(b"loop".to_vec()));
        let names = Object::Array(vec![
            Object::String(b"ok".to_vec(), lopdf::StringFormat::Literal),
            Object::Array(vec![Object::Reference(page_id)]),
            Object::String(b"loop".to_vec(), lopdf::StringFormat::Literal),
            Object::Dictionary(loop_dict),
        ]);
        let mut dests = Dictionary::new();
        dests.set("Names", names);
        let mut names_dict = Dictionary::new();
        names_dict.set("Dests", Object::Dictionary(dests));
        let mut catalog = Dictionary::new();
        catalog.set("Names", Object::Dictionary(names_dict));
        doc.objects.insert(catalog_id, Object::Dictionary(catalog));
        doc.trailer.set("Root", Object::Reference(catalog_id));

        let ok = Object::Name(b"ok".to_vec());
        assert_eq!(resolve_dest(&doc, &[page_id], &ok), Some(0));
        let cyclic = Object::Name(b"loop".to_vec());
        assert_eq!(resolve_dest(&doc, &[page_id], &cyclic), None);

        let self_id = doc.new_object_id();
        let mut self_dict = Dictionary::new();
        self_dict.set("D", Object::Reference(self_id));
        let cyclic_dict = Object::Dictionary(self_dict);
        assert_eq!(resolve_dest(&doc, &[page_id], &cyclic_dict), None);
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
