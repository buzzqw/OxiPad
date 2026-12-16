//! Visualizzatore PDF in una scheda (P-11), a pari con
//! `ui/pdf_viewer_widget.py` dell'upstream: barra con miniature e
//! segnalibri, scorrimento continuo o pagina singola, pagina
//! precedente/successiva, link, zoom (Auto, percentuali, larghezza,
//! pagina intera), stampa, ricerca nel testo, lente, apertura esterna.
//!
//! Le pagine si disegnano in thread di lavoro e solo quelle visibili
//! (più una di margine): le altre si scartano, così un PDF di 300
//! pagine tiene in memoria una manciata di immagini.

use std::sync::Arc;

use iced::widget::{column, row};

use super::*;

/// Voci della scelta dello zoom, come la combo upstream.
pub const ZOOMS: [&str; 13] = [
    "Auto",
    "25%",
    "50%",
    "75%",
    "100%",
    "125%",
    "150%",
    "175%",
    "200%",
    "300%",
    "400%",
    "Larghezza pagina",
    "Intera pagina",
];

pub const SCROLL_ID: &str = "oxipad-pdf-tab-pages";
pub const THUMBS_ID: &str = "oxipad-pdf-tab-thumbs";
pub const SEARCH_ID: &str = "oxipad-pdf-tab-search";
pub const PAGE_ID: &str = "oxipad-pdf-tab-page";

const PAD: f32 = 12.0;
const GAP: f32 = 10.0;
const SCROLLBAR: f32 = 12.0;
const LENS_W: f32 = 280.0;
const LENS_H: f32 = 180.0;
const LENS_FACTOR: f32 = 2.5;
const THUMB_W: f32 = 120.0;
const THUMB_LABEL: f32 = 16.0;
const SIDE_W: f32 = 168.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Zoom {
    /// Larghezza della pagina, al massimo 125% (default upstream).
    Auto,
    Percent(u32),
    FitWidth,
    FitPage,
}

impl Zoom {
    pub fn label(self) -> String {
        match self {
            Self::Auto => ZOOMS[0].to_string(),
            Self::Percent(percent) => format!("{percent}%"),
            Self::FitWidth => ZOOMS[11].to_string(),
            Self::FitPage => ZOOMS[12].to_string(),
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        match text {
            "Auto" => Some(Self::Auto),
            "Larghezza pagina" => Some(Self::FitWidth),
            "Intera pagina" => Some(Self::FitPage),
            _ => text
                .trim_end_matches(['%', ' '])
                .parse::<f32>()
                .ok()
                .map(|percent| Self::Percent(percent.clamp(25.0, 400.0).round() as u32)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Thumbs,
    Outline,
}

/// Un risultato della ricerca: pagina e rettangoli (punti PDF, origine
/// in alto a sinistra) da evidenziare.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub page: usize,
    pub rects: Vec<[f32; 4]>,
}

struct Rendered {
    scale: f32,
    handle: image::Handle,
}

/// Risultato dell'analisi PDF: documento e dimensioni delle pagine.
type LoadedDocument = Result<(Arc<oxi_pdf::PdfDocument>, Vec<(f32, f32)>), String>;
/// Caricamento grande PDF in corso in un thread (file > soglia sync).
type PendingLoad = Arc<std::sync::Mutex<Option<LoadedDocument>>>;
/// Sotto questa dimensione il PDF si apre subito (file piccoli e test);
/// sopra, lettura e parsing vanno in un thread.
const SYNC_PDF_BYTES: u64 = 1_500_000;

pub struct PdfTab {
    pub path: PathBuf,
    stamp: Option<(u64, u64, u64)>,
    document: Option<Arc<oxi_pdf::PdfDocument>>,
    pub error: Option<String>,
    /// Dimensioni delle pagine in punti.
    pub sizes: Vec<(f32, f32)>,
    pub page: usize,
    pub page_input: String,
    pub zoom: Zoom,
    pub continuous: bool,
    pub side: Option<Side>,
    pub links_visible: bool,
    pub magnifier: bool,
    hover: Option<(usize, Point)>,
    /// Pagina ingrandita per la lente (pixel grezzi) e il ritaglio
    /// mostrato: `image::crop` di iced è solo un ritaglio di disegno che
    /// il renderer software ignora.
    lens: Option<(usize, f32, Arc<oxi_pdf::RgbaPage>)>,
    /// Puntatore, ritaglio e sua origine nella pagina ingrandita: se
    /// l'origine non cambia si riusa l'immagine invece di ricopiarla.
    lens_view: Option<(Point, image::Handle, (u32, u32))>,
    lens_pending: bool,
    pages: HashMap<usize, Rendered>,
    pending: HashSet<usize>,
    thumbs: HashMap<usize, image::Handle>,
    thumbs_pending: HashSet<usize>,
    thumbs_view: (f32, f32),
    links: HashMap<usize, Vec<oxi_pdf::PdfLink>>,
    links_pending: HashSet<usize>,
    pub outline: Option<Vec<(usize, String, usize)>>,
    outline_pending: bool,
    pub search_open: bool,
    pub query: String,
    searched_query: String,
    pub hits: Vec<Hit>,
    pub hit: usize,
    pub searching: bool,
    /// Area misurata della zona pagine (larghezza, altezza).
    pub area: Option<(f32, f32)>,
    /// Scorrimento verticale e altezza visibile della zona pagine.
    view: (f32, f32),
    /// Ultimo cambio pagina da rotella (pagina singola).
    last_wheel: Option<Instant>,
    /// Ultima posizione del puntatore su una pagina e trascinamento in
    /// corso `(pagina, da, a)`, in pixel della pagina mostrata.
    pointer: Option<(usize, Point)>,
    drag: Option<(usize, Point, Point)>,
    /// Testo selezionato col trascinamento (`PdfTextSelector` di upstream).
    pub selection: Option<Selection>,
    generation: u64,
    pending_load: Option<PendingLoad>,
}

/// Testo dentro il riquadro trascinato e i rettangoli (in punti, uno per
/// riga) da evidenziare.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Selection {
    pub page: usize,
    pub rects: Vec<[f32; 4]>,
    pub text: String,
}

#[derive(Debug, Clone)]
pub enum Edit {
    Noop,
    Rendered {
        generation: u64,
        page: usize,
        scale: f32,
        result: Result<oxi_pdf::RgbaPage, String>,
    },
    Thumb {
        generation: u64,
        page: usize,
        result: Result<oxi_pdf::RgbaPage, String>,
    },
    Lens {
        generation: u64,
        page: usize,
        scale: f32,
        result: Result<oxi_pdf::RgbaPage, String>,
    },
    Links {
        generation: u64,
        page: usize,
        links: Vec<oxi_pdf::PdfLink>,
    },
    Outline(u64, Vec<(usize, String, usize)>),
    Step(i32),
    Goto(usize),
    PageInput(String),
    PageSubmit,
    Home,
    End,
    Zoom(String),
    ZoomStep(i32),
    ToggleSide,
    SideTab(Side),
    ToggleContinuous,
    ToggleLinks,
    ToggleMagnifier,
    HoverEnd,
    Print,
    PrintDone(Result<String, String>),
    OpenExternal,
    SearchToggle,
    Query(String),
    SearchRun,
    SearchDone(u64, String, Vec<Hit>),
    SearchStep(i32),
    Area(Size),
    Scrolled(f32, f32),
    ThumbsScrolled(f32, f32),
    Wheel(f32),
    ScrollBy(f32),
    Follow(oxi_pdf::PdfLink),
    /// Puntatore su una pagina (lente e selezione).
    Pointer(usize, Point),
    Press(usize),
    Release,
    Selected(u64, Selection),
}

impl PdfTab {
    pub fn open(path: PathBuf) -> Self {
        let mut tab = Self {
            path,
            stamp: None,
            document: None,
            error: None,
            sizes: Vec::new(),
            page: 0,
            page_input: "1".to_string(),
            zoom: Zoom::Auto,
            continuous: true,
            side: None,
            links_visible: false,
            magnifier: false,
            hover: None,
            lens: None,
            lens_view: None,
            lens_pending: false,
            pages: HashMap::new(),
            pending: HashSet::new(),
            thumbs: HashMap::new(),
            thumbs_pending: HashSet::new(),
            thumbs_view: (0.0, 0.0),
            links: HashMap::new(),
            links_pending: HashSet::new(),
            outline: None,
            outline_pending: false,
            search_open: false,
            query: String::new(),
            searched_query: String::new(),
            hits: Vec::new(),
            hit: 0,
            searching: false,
            area: None,
            view: (0.0, 0.0),
            last_wheel: None,
            pointer: None,
            drag: None,
            selection: None,
            generation: 0,
            pending_load: None,
        };
        let large = fs::metadata(&tab.path).is_ok_and(|meta| meta.len() > SYNC_PDF_BYTES);
        if large {
            tab.begin_async_load();
        } else {
            tab.load();
        }
        tab
    }

    fn clear_loaded(&mut self) {
        self.pages.clear();
        self.pending.clear();
        self.thumbs.clear();
        self.thumbs_pending.clear();
        self.links.clear();
        self.links_pending.clear();
        self.lens = None;
        self.lens_view = None;
        self.lens_pending = false;
        self.outline = None;
        self.outline_pending = false;
        self.hits.clear();
        self.searched_query.clear();
        self.searching = false;
        self.drag = None;
        self.selection = None;
    }

    fn read_document(path: &Path) -> LoadedDocument {
        let bytes = fs::read(path).map_err(|error| error.to_string())?;
        let document = oxi_pdf::PdfDocument::open(bytes).map_err(|error| error.to_string())?;
        let sizes: Vec<(f32, f32)> = (0..document.page_count())
            .map(|page| document.page_dimensions(page).unwrap_or((595.0, 842.0)))
            .collect();
        Ok((Arc::new(document), sizes))
    }

    fn apply_loaded(&mut self, result: LoadedDocument) {
        match result {
            Ok((document, sizes)) => {
                self.error = sizes.is_empty().then(|| "il PDF non ha pagine".to_string());
                self.sizes = sizes;
                self.document = Some(document);
            }
            Err(error) => {
                self.sizes.clear();
                self.document = None;
                self.error = Some(error);
            }
        }
        self.page = self.page.min(self.sizes.len().saturating_sub(1));
        self.page_input = (self.page + 1).to_string();
    }

    /// (Ri)legge il file: azzera immagini e risultati, tiene pagina,
    /// zoom e modalità.
    fn load(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.stamp = pdf_stamp(&self.path);
        self.pending_load = None;
        self.clear_loaded();
        let result = Self::read_document(&self.path);
        self.apply_loaded(result);
    }

    fn begin_async_load(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.stamp = pdf_stamp(&self.path);
        self.clear_loaded();
        self.document = None;
        self.sizes.clear();
        self.error = Some("Caricamento PDF…".to_string());
        let slot: PendingLoad = Arc::new(std::sync::Mutex::new(None));
        self.pending_load = Some(Arc::clone(&slot));
        let path = self.path.clone();
        std::thread::spawn(move || {
            let result = Self::read_document(&path);
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(result);
            }
        });
    }

    fn poll_load(&mut self) {
        let Some(slot) = self.pending_load.clone() else {
            return;
        };
        let ready = slot.lock().ok().and_then(|mut guard| guard.take());
        if let Some(result) = ready {
            self.pending_load = None;
            self.apply_loaded(result);
        }
    }

    /// Riporta la vista dov'era: aprire miniature o ricerca ricrea lo
    /// scrollable, che ripartirebbe dalla prima pagina.
    fn restore_scroll(&self) -> Task<Msg> {
        operation::scroll_to(
            SCROLL_ID,
            iced::widget::scrollable::AbsoluteOffset {
                x: None,
                y: Some(self.view.0),
            },
        )
    }

    /// Ritaglia dalla pagina ingrandita la zona sotto il puntatore.
    fn update_lens(&mut self) {
        let (Some((page, point)), Some((lens_page, lens_scale, image))) = (self.hover, &self.lens)
        else {
            self.lens_view = None;
            return;
        };
        if page != *lens_page {
            self.lens_view = None;
            return;
        }
        let factor = lens_scale / self.scale();
        let crop_w = (LENS_W as u32).min(image.width);
        let crop_h = (LENS_H as u32).min(image.height);
        let cx =
            ((point.x * factor - crop_w as f32 / 2.0).max(0.0) as u32).min(image.width - crop_w);
        let cy =
            ((point.y * factor - crop_h as f32 / 2.0).max(0.0) as u32).min(image.height - crop_h);
        if let Some((shown, _, origin)) = &mut self.lens_view
            && *origin == (cx, cy)
        {
            *shown = point;
            return;
        }
        let mut pixels = Vec::with_capacity((crop_w * crop_h * 4) as usize);
        for y in cy..cy + crop_h {
            let start = ((y * image.width + cx) * 4) as usize;
            pixels.extend_from_slice(&image.pixels[start..start + (crop_w * 4) as usize]);
        }
        self.lens_view = Some((
            point,
            image::Handle::from_rgba(crop_w, crop_h, pixels),
            (cx, cy),
        ));
    }

    pub fn page_count(&self) -> usize {
        self.sizes.len()
    }

    fn widest(&self) -> (f32, f32) {
        self.sizes
            .iter()
            .copied()
            .fold((1.0_f32, 1.0_f32), |(w, h), (pw, ph)| {
                (w.max(pw), h.max(ph))
            })
    }

    /// Fattore punti → pixel per lo zoom scelto e l'area misurata.
    #[cfg(test)]
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn scale(&self) -> f32 {
        let (area_w, area_h) = self.area.unwrap_or((900.0, 700.0));
        let (page_w, page_h) = self.widest();
        let fit_w = ((area_w - 2.0 * PAD - SCROLLBAR) / page_w).max(0.1);
        let fit_h = ((area_h - 2.0 * PAD) / page_h).max(0.1);
        let scale = match self.zoom {
            Zoom::Auto => fit_w.min(1.25),
            Zoom::Percent(percent) => percent as f32 / 100.0,
            Zoom::FitWidth => fit_w,
            Zoom::FitPage => fit_w.min(fit_h),
        };
        scale.clamp(0.1, 4.0)
    }

    /// Ordinata di inizio di ogni pagina nella vista continua.
    fn tops(&self, scale: f32) -> Vec<f32> {
        let mut y = PAD;
        self.sizes
            .iter()
            .map(|(_, h)| {
                let top = y;
                y += h * scale + 2.0 + GAP;
                top
            })
            .collect()
    }

    /// Pagine da tenere disegnate: quelle visibili (continua) o la
    /// corrente (pagina singola).
    fn wanted(&self, scale: f32) -> Vec<usize> {
        if self.sizes.is_empty() {
            return Vec::new();
        }
        if !self.continuous {
            return vec![self.page];
        }
        let (y, height) = self.view;
        let height = if height > 0.0 {
            height
        } else {
            self.area.map_or(700.0, |area| area.1)
        };
        let (from, to) = (y - 0.25 * height, y + 1.25 * height);
        let tops = self.tops(scale);
        let visible: Vec<usize> = tops
            .iter()
            .enumerate()
            .filter(|(index, top)| {
                let bottom = **top + self.sizes[*index].1 * scale;
                bottom >= from && **top <= to
            })
            .map(|(index, _)| index)
            .collect();
        if visible.is_empty() {
            vec![self.page]
        } else {
            visible
        }
    }

    fn page_at(&self, y: f32, scale: f32) -> usize {
        let tops = self.tops(scale);
        tops.iter()
            .rposition(|top| *top <= y)
            .unwrap_or(0)
            .min(self.sizes.len().saturating_sub(1))
    }

    fn set_page(&mut self, page: usize) {
        self.page = page.min(self.sizes.len().saturating_sub(1));
        self.page_input = (self.page + 1).to_string();
    }

    /// Porta la vista alla pagina (e a un'ordinata nella pagina, in punti);
    /// con le miniature aperte, anche la colonna delle miniature la segue.
    fn show_page(&mut self, page: usize, y_in_page: f32) -> Task<Msg> {
        let pages = self.show_page_only(page, y_in_page);
        if self.side != Some(Side::Thumbs) {
            return pages;
        }
        let top: f32 = PAD
            + self.sizes[..self.page]
                .iter()
                .map(|(w, h)| THUMB_W * h / w.max(1.0) + THUMB_LABEL + GAP)
                .sum::<f32>();
        let thumbs = operation::scroll_to(
            THUMBS_ID,
            iced::widget::scrollable::AbsoluteOffset {
                x: None,
                y: Some((top - 40.0).max(0.0)),
            },
        );
        Task::batch([pages, thumbs])
    }

    fn show_page_only(&mut self, page: usize, y_in_page: f32) -> Task<Msg> {
        self.set_page(page);
        if self.continuous {
            let scale = self.scale();
            let top = self.tops(scale).get(self.page).copied().unwrap_or(0.0);
            // Un risultato non resta attaccato al bordo: margine sopra.
            let margin = if y_in_page > 0.0 { 80.0 } else { PAD };
            let y = (top + y_in_page * scale - margin).max(0.0);
            self.view.0 = y;
            operation::scroll_to(
                SCROLL_ID,
                iced::widget::scrollable::AbsoluteOffset {
                    x: None,
                    y: Some(y),
                },
            )
        } else {
            let scale = self.scale();
            let y = (y_in_page * scale - 40.0).max(0.0);
            operation::scroll_to(
                SCROLL_ID,
                iced::widget::scrollable::AbsoluteOffset {
                    x: None,
                    y: Some(y),
                },
            )
        }
    }
}

/// Lavoro in un thread: il risultato torna come `Msg::PdfTab`.
fn spawn(tab: TabId, job: impl FnOnce() -> Edit + Send + 'static) -> Task<Msg> {
    let (sender, receiver) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = sender.send(job());
    });
    Task::perform(receiver, move |result| {
        Msg::PdfTab(tab, result.unwrap_or(Edit::Noop))
    })
}

fn render(
    document: &oxi_pdf::PdfDocument,
    page: usize,
    scale: f32,
) -> Result<oxi_pdf::RgbaPage, String> {
    document
        .render_window(&[page], scale, (0.0, 0.0, 0.0, 0.0), false)
        .map_err(|error| error.to_string())?
        .into_iter()
        .next()
        .map(|(_, page, _)| page)
        .ok_or_else(|| "pagina non disegnata".to_string())
}

/// Avvia ciò che manca alla scheda PDF attiva: pagine visibili, link,
/// miniature, indice, lente; rilegge il file se è cambiato su disco.
pub fn pump(state: &mut State) -> Task<Msg> {
    let Some(tab) = state
        .active()
        .filter(|tab| state.pdf_tabs.contains_key(tab))
    else {
        state.pdf_last_active = None;
        return Task::none();
    };
    let Some(pdf) = state.pdf_tabs.get_mut(&tab) else {
        return Task::none();
    };
    pdf.poll_load();
    if pdf_stamp(&pdf.path) != pdf.stamp && pdf.path.is_file() {
        if fs::metadata(&pdf.path).is_ok_and(|meta| meta.len() > SYNC_PDF_BYTES) {
            pdf.begin_async_load();
        } else {
            pdf.load();
        }
        state.status = format!("{}: PDF ricaricato", pdf.path.display());
    }
    let Some(document) = pdf.document.clone() else {
        return Task::none();
    };
    let mut tasks = Vec::new();
    // Tornando sulla scheda la vista è nuova (scorrimento a zero):
    // si riporta dov'era.
    if state.pdf_last_active != Some(tab) {
        state.pdf_last_active = Some(tab);
        if pdf.view.0 > 0.0 {
            tasks.push(operation::scroll_to(
                SCROLL_ID,
                iced::widget::scrollable::AbsoluteOffset {
                    x: None,
                    y: Some(pdf.view.0),
                },
            ));
        }
    }
    let generation = pdf.generation;
    let scale = pdf.scale();
    let wanted = pdf.wanted(scale);
    // Fuori dalla finestra (± 2 pagine) le immagini si liberano.
    let (low, high) = (
        wanted.first().copied().unwrap_or(0).saturating_sub(2),
        wanted.last().copied().unwrap_or(0) + 2,
    );
    pdf.pages.retain(|page, _| (low..=high).contains(page));
    for &page in &wanted {
        let fresh = pdf
            .pages
            .get(&page)
            .is_some_and(|rendered| (rendered.scale - scale).abs() < 0.005);
        if !fresh && pdf.pending.insert(page) {
            let document = Arc::clone(&document);
            tasks.push(spawn(tab, move || Edit::Rendered {
                generation,
                page,
                scale,
                result: render(&document, page, scale),
            }));
        }
        if !pdf.links.contains_key(&page) && pdf.links_pending.insert(page) {
            let document = Arc::clone(&document);
            tasks.push(spawn(tab, move || Edit::Links {
                generation,
                page,
                links: document.page_links(page).unwrap_or_default(),
            }));
        }
    }
    if pdf.side == Some(Side::Outline) && pdf.outline.is_none() && !pdf.outline_pending {
        pdf.outline_pending = true;
        let document = Arc::clone(&document);
        tasks.push(spawn(tab, move || {
            Edit::Outline(generation, document.outline())
        }));
    }
    if pdf.side == Some(Side::Thumbs) {
        let (y, height) = pdf.thumbs_view;
        let height = if height > 0.0 { height } else { 800.0 };
        let mut top = PAD;
        let mut visible = Vec::new();
        for (page, (w, h)) in pdf.sizes.iter().enumerate() {
            let bottom = top + THUMB_W * h / w.max(1.0) + THUMB_LABEL;
            if bottom >= y - height && top <= y + 2.0 * height {
                visible.push(page);
            }
            top = bottom + GAP;
        }
        if let (Some(first), Some(last)) = (visible.first().copied(), visible.last().copied()) {
            pdf.thumbs
                .retain(|page, _| (first.saturating_sub(40)..=last + 40).contains(page));
        }
        for page in visible {
            if !pdf.thumbs.contains_key(&page) && pdf.thumbs_pending.insert(page) {
                let document = Arc::clone(&document);
                let scale = THUMB_W / pdf.sizes[page].0.max(1.0);
                tasks.push(spawn(tab, move || Edit::Thumb {
                    generation,
                    page,
                    result: render(&document, page, scale),
                }));
            }
        }
    }
    if pdf.magnifier
        && let Some((page, _)) = pdf.hover
        && !pdf.lens_pending
    {
        let lens_scale = scale * LENS_FACTOR;
        let fresh = pdf
            .lens
            .as_ref()
            .is_some_and(|(lens_page, s, _)| *lens_page == page && (s - lens_scale).abs() < 0.01);
        if !fresh {
            pdf.lens_pending = true;
            let document = Arc::clone(&document);
            tasks.push(spawn(tab, move || Edit::Lens {
                generation,
                page,
                scale: lens_scale,
                result: render(&document, page, lens_scale),
            }));
        }
    }
    Task::batch(tasks)
}

/// Testo dei glifi col centro dentro `area` (`[x0, y0, x1, y1]` in punti,
/// origine in alto a sinistra), come `page.get_textbox` di upstream.
pub fn select_text(document: &oxi_pdf::PdfDocument, page: usize, area: [f32; 4]) -> Selection {
    let mut selection = Selection {
        page,
        ..Selection::default()
    };
    let Ok(glyphs) = document.page_text(page) else {
        return selection;
    };
    let inside: Vec<oxi_pdf::PdfGlyph> = glyphs
        .into_iter()
        .filter(|glyph| {
            let [x0, y0, x1, y1] = glyph.rect;
            let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
            cx >= area[0] && cx <= area[2] && cy >= area[1] && cy <= area[3]
        })
        .collect();
    let (text, _) = oxi_pdf::glyphs_to_text(&inside);
    selection.text = text.trim().to_string();
    for glyph in &inside {
        let rect = glyph.rect;
        match selection.rects.last_mut() {
            Some(last) if (last[1] - rect[1]).abs() < 2.0 => {
                last[0] = last[0].min(rect[0]);
                last[2] = last[2].max(rect[2]);
                last[1] = last[1].min(rect[1]);
                last[3] = last[3].max(rect[3]);
            }
            _ => selection.rects.push(rect),
        }
    }
    selection
}

/// Cerca `query` (senza distinguere maiuscole) in tutte le pagine.
pub fn search(document: &oxi_pdf::PdfDocument, query: &str) -> Vec<Hit> {
    const MAX_HITS: usize = 10_000;
    let needle: Vec<char> = query.to_lowercase().chars().collect();
    if needle.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    for page in 0..document.page_count() {
        if hits.len() >= MAX_HITS {
            break;
        }
        let Ok(glyphs) = document.page_text(page) else {
            continue;
        };
        let (text, owners) = oxi_pdf::glyphs_to_text(&glyphs);
        let chars: Vec<char> = text
            .chars()
            .map(|ch| ch.to_lowercase().next().unwrap_or(ch))
            .collect();
        let mut start = 0;
        while start + needle.len() <= chars.len() {
            if chars[start..start + needle.len()] == needle[..] {
                let mut rects: Vec<[f32; 4]> = Vec::new();
                for &owner in &owners[start..start + needle.len()] {
                    let Some(glyph) = glyphs.get(owner) else {
                        continue;
                    };
                    let rect = glyph.rect;
                    match rects.last_mut() {
                        Some(last) if (last[1] - rect[1]).abs() < 2.0 => {
                            last[0] = last[0].min(rect[0]);
                            last[2] = last[2].max(rect[2]);
                            last[1] = last[1].min(rect[1]);
                            last[3] = last[3].max(rect[3]);
                        }
                        _ => rects.push(rect),
                    }
                }
                if !rects.is_empty() {
                    hits.push(Hit { page, rects });
                    if hits.len() >= MAX_HITS {
                        break;
                    }
                }
                start += needle.len();
            } else {
                start += 1;
            }
        }
    }
    hits
}

pub fn update(state: &mut State, tab: TabId, edit: Edit) -> Task<Msg> {
    let Some(pdf) = state.pdf_tabs.get_mut(&tab) else {
        return Task::none();
    };
    let generation = pdf.generation;
    let task = match edit {
        Edit::Noop => Task::none(),
        Edit::Rendered {
            generation: from,
            page,
            scale,
            result,
        } => {
            pdf.pending.remove(&page);
            if from == generation {
                match result {
                    Ok(image) => {
                        let handle =
                            image::Handle::from_rgba(image.width, image.height, image.pixels);
                        pdf.pages.insert(page, Rendered { scale, handle });
                    }
                    Err(error) => state.status = format!("PDF, pagina {}: {error}", page + 1),
                }
            }
            Task::none()
        }
        Edit::Thumb {
            generation: from,
            page,
            result,
        } => {
            pdf.thumbs_pending.remove(&page);
            if from == generation
                && let Ok(image) = result
            {
                pdf.thumbs.insert(
                    page,
                    image::Handle::from_rgba(image.width, image.height, image.pixels),
                );
            }
            Task::none()
        }
        Edit::Lens {
            generation: from,
            page,
            scale,
            result,
        } => {
            pdf.lens_pending = false;
            if from == generation
                && let Ok(image) = result
            {
                pdf.lens = Some((page, scale, Arc::new(image)));
                // Nuova pagina ingrandita: il ritaglio va rifatto anche
                // se l'origine coincide.
                pdf.lens_view = None;
                pdf.update_lens();
            }
            Task::none()
        }
        Edit::Links {
            generation: from,
            page,
            links,
        } => {
            pdf.links_pending.remove(&page);
            if from == generation {
                pdf.links.insert(page, links);
            }
            Task::none()
        }
        Edit::Outline(from, outline) => {
            pdf.outline_pending = false;
            if from == generation {
                pdf.outline = Some(outline);
            }
            Task::none()
        }
        Edit::Step(delta) => {
            let last = pdf.page_count().saturating_sub(1) as i64;
            let page = (pdf.page as i64 + i64::from(delta)).clamp(0, last) as usize;
            pdf.show_page(page, 0.0)
        }
        Edit::Goto(page) => pdf.show_page(page, 0.0),
        Edit::Home => pdf.show_page(0, 0.0),
        Edit::End => {
            let last = pdf.page_count().saturating_sub(1);
            pdf.show_page(last, 0.0)
        }
        Edit::PageInput(value) => {
            pdf.page_input = value.chars().filter(char::is_ascii_digit).take(6).collect();
            Task::none()
        }
        Edit::PageSubmit => match pdf.page_input.parse::<usize>() {
            Ok(page) if page >= 1 => pdf.show_page(page - 1, 0.0),
            _ => {
                pdf.page_input = (pdf.page + 1).to_string();
                Task::none()
            }
        },
        Edit::Zoom(choice) => {
            if let Some(zoom) = Zoom::parse(&choice) {
                pdf.zoom = zoom;
            }
            let page = pdf.page;
            pdf.show_page(page, 0.0)
        }
        Edit::ZoomStep(direction) => {
            let current = (pdf.scale() * 100.0).round() as i64;
            let next = (current + i64::from(direction) * 10).clamp(25, 400);
            pdf.zoom = Zoom::Percent(next as u32);
            let page = pdf.page;
            pdf.show_page(page, 0.0)
        }
        Edit::ToggleSide => {
            pdf.side = match pdf.side {
                Some(_) => None,
                None => Some(Side::Thumbs),
            };
            pdf.restore_scroll()
        }
        Edit::SideTab(side) => {
            pdf.side = Some(side);
            pdf.restore_scroll()
        }
        Edit::ToggleContinuous => {
            pdf.continuous = !pdf.continuous;
            let page = pdf.page;
            pdf.show_page(page, 0.0)
        }
        Edit::ToggleLinks => {
            pdf.links_visible = !pdf.links_visible;
            Task::none()
        }
        Edit::ToggleMagnifier => {
            pdf.magnifier = !pdf.magnifier;
            if !pdf.magnifier {
                pdf.hover = None;
                pdf.lens = None;
                pdf.lens_view = None;
            }
            Task::none()
        }
        Edit::Pointer(page, point) => {
            pdf.pointer = Some((page, point));
            if let Some((drag_page, _, to)) = &mut pdf.drag
                && *drag_page == page
            {
                *to = point;
            }
            if pdf.magnifier {
                pdf.hover = Some((page, point));
                pdf.update_lens();
            }
            Task::none()
        }
        Edit::HoverEnd => {
            pdf.hover = None;
            pdf.lens_view = None;
            // Uscita dalla pagina col tasto premuto: la selezione finisce
            // lì (il rilascio fuori dalla pagina non arriverebbe).
            if pdf.drag.is_some() {
                return update(state, tab, Edit::Release);
            }
            Task::none()
        }
        Edit::Press(page) => {
            pdf.selection = None;
            pdf.drag = None;
            if !pdf.magnifier
                && let Some((at, point)) = pdf.pointer
                && at == page
            {
                pdf.drag = Some((page, point, point));
            }
            Task::none()
        }
        Edit::Release => {
            let Some((page, from, to)) = pdf.drag.take() else {
                return Task::none();
            };
            // Un clic non è una selezione (soglia di upstream: 3 pixel).
            if (to.x - from.x).abs() < 3.0 && (to.y - from.y).abs() < 3.0 {
                return Task::none();
            }
            let (Some(document), scale) = (pdf.document.clone(), pdf.scale()) else {
                return Task::none();
            };
            let area = [
                from.x.min(to.x) / scale,
                from.y.min(to.y) / scale,
                from.x.max(to.x) / scale,
                from.y.max(to.y) / scale,
            ];
            spawn(tab, move || {
                Edit::Selected(generation, select_text(&document, page, area))
            })
        }
        Edit::Selected(from, selection) => {
            if from != generation {
                return Task::none();
            }
            if selection.text.is_empty() {
                pdf.selection = None;
                state.status = "Nessun testo nell'area selezionata".to_string();
                return Task::none();
            }
            let text = selection.text.clone();
            state.status = format!(
                "Testo copiato negli appunti ({} caratteri)",
                text.chars().count()
            );
            pdf.selection = Some(selection);
            iced::clipboard::write(text)
        }
        Edit::Print => {
            let path = pdf.path.clone();
            state.status = format!("Stampa di {}…", path.display());
            spawn(tab, move || Edit::PrintDone(print_file(&path)))
        }
        Edit::PrintDone(result) => {
            state.status = match result {
                Ok(message) | Err(message) => message,
            };
            Task::none()
        }
        Edit::OpenExternal => {
            let target = pdf.path.display().to_string();
            state.status = open_url(&target);
            Task::none()
        }
        Edit::SearchToggle => {
            pdf.search_open = !pdf.search_open;
            let restore = pdf.restore_scroll();
            if pdf.search_open {
                Task::batch([operation::focus(SEARCH_ID), restore])
            } else {
                pdf.hits.clear();
                pdf.searched_query.clear();
                restore
            }
        }
        Edit::Query(query) => {
            pdf.query = query;
            Task::none()
        }
        Edit::SearchRun => {
            if !pdf.hits.is_empty() && pdf.query == pdf.searched_query {
                return update(state, tab, Edit::SearchStep(1));
            }
            let Some(document) = pdf.document.clone() else {
                return Task::none();
            };
            if pdf.query.trim().is_empty() {
                pdf.hits.clear();
                pdf.searched_query.clear();
                return Task::none();
            }
            pdf.searching = true;
            let query = pdf.query.clone();
            spawn(tab, move || {
                let hits = search(&document, &query);
                Edit::SearchDone(generation, query, hits)
            })
        }
        Edit::SearchDone(from, query, hits) => {
            pdf.searching = false;
            if from != generation {
                return Task::none();
            }
            pdf.searched_query = query;
            pdf.hits = hits;
            // Primo risultato dalla pagina corrente in avanti.
            let current = pdf.page;
            pdf.hit = pdf
                .hits
                .iter()
                .position(|hit| hit.page >= current)
                .unwrap_or(0);
            match pdf.hits.get(pdf.hit).cloned() {
                Some(hit) => pdf.show_page(hit.page, hit.rects[0][1]),
                None => Task::none(),
            }
        }
        Edit::SearchStep(delta) => {
            let count = pdf.hits.len();
            if count == 0 {
                return Task::none();
            }
            pdf.hit = (pdf.hit as i64 + i64::from(delta)).rem_euclid(count as i64) as usize;
            let hit = pdf.hits[pdf.hit].clone();
            pdf.show_page(hit.page, hit.rects[0][1])
        }
        Edit::Area(size) => {
            pdf.area = Some((size.width, size.height));
            Task::none()
        }
        Edit::Scrolled(y, height) => {
            pdf.view = (y, height);
            if pdf.continuous {
                let scale = pdf.scale();
                let page = pdf.page_at(y + height / 3.0, scale);
                pdf.set_page(page);
            }
            Task::none()
        }
        Edit::ThumbsScrolled(y, height) => {
            pdf.thumbs_view = (y, height);
            Task::none()
        }
        Edit::Wheel(delta) => {
            // Pagina singola: la rotella cambia pagina (tooltip upstream).
            // Sotto X11 uno scatto arriva come due eventi: un cambio ogni
            // 150 ms al massimo.
            if pdf
                .last_wheel
                .is_some_and(|last| last.elapsed() < Duration::from_millis(150))
            {
                return Task::none();
            }
            pdf.last_wheel = Some(Instant::now());
            if delta < 0.0 && pdf.page + 1 < pdf.page_count() {
                let page = pdf.page + 1;
                pdf.show_page(page, 0.0)
            } else if delta > 0.0 && pdf.page > 0 {
                let page = pdf.page - 1;
                pdf.show_page(page, 0.0)
            } else {
                Task::none()
            }
        }
        Edit::ScrollBy(dy) => {
            if pdf.continuous {
                operation::scroll_by(
                    SCROLL_ID,
                    iced::widget::scrollable::AbsoluteOffset { x: 0.0, y: dy },
                )
            } else if dy.abs() > 100.0 {
                update(state, tab, Edit::Step(dy.signum() as i32))
            } else {
                operation::scroll_by(
                    SCROLL_ID,
                    iced::widget::scrollable::AbsoluteOffset { x: 0.0, y: dy },
                )
            }
        }
        Edit::Follow(link) => match (link.dest_page, link.uri) {
            (Some(page), _) => pdf.show_page(page, 0.0),
            (None, Some(uri)) => {
                state.status = open_url(&uri);
                Task::none()
            }
            (None, None) => Task::none(),
        },
    };
    Task::batch([task, pump(state)])
}

/// Stampa il file PDF così com'è con `lp` (stampante predefinita).
fn print_file(path: &Path) -> Result<String, String> {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    if std::env::var_os("OXIPAD_NO_PRINT").is_some() {
        return Ok(format!("Stampa simulata: {name} (lp)"));
    }
    match std::process::Command::new("lp").arg(path).status() {
        Ok(status) if status.success() => Ok(format!("Stampa inviata: {name}")),
        Ok(status) => Err(format!("Stampa non riuscita: lp è uscito con {status}")),
        Err(error) => Err(format!(
            "Stampa non riuscita: {error} — verifica che CUPS sia attivo (lpstat -d)"
        )),
    }
}

/// Tasti della scheda PDF (PagSu/PagGiù, Inizio/Fine, frecce, Ctrl+F,
/// Ctrl++/Ctrl+-). `None` se il tasto non la riguarda.
pub fn key(
    state: &mut State,
    key: &keyboard::Key,
    modifiers: keyboard::Modifiers,
) -> Option<Task<Msg>> {
    let tab = state.active()?;
    let pdf = state.pdf_tabs.get(&tab)?;
    let page_step = pdf.view.1.max(200.0) * 0.9;
    let edit = match key {
        keyboard::Key::Character(c) if modifiers.control() => match c.as_str() {
            "f" | "F" => {
                if pdf.search_open {
                    return Some(operation::focus(SEARCH_ID));
                }
                Edit::SearchToggle
            }
            "+" | "=" => Edit::ZoomStep(1),
            "-" => Edit::ZoomStep(-1),
            _ => return None,
        },
        keyboard::Key::Named(named) if !modifiers.control() && !modifiers.alt() => match named {
            Named::PageDown => Edit::ScrollBy(page_step),
            Named::PageUp => Edit::ScrollBy(-page_step),
            Named::ArrowDown => Edit::ScrollBy(40.0),
            Named::ArrowUp => Edit::ScrollBy(-40.0),
            Named::ArrowRight if !pdf.search_open => Edit::Step(1),
            Named::ArrowLeft if !pdf.search_open => Edit::Step(-1),
            Named::Home if !pdf.search_open => Edit::Home,
            Named::End if !pdf.search_open => Edit::End,
            Named::Escape if pdf.search_open => Edit::SearchToggle,
            _ => return None,
        },
        _ => return None,
    };
    Some(update(state, tab, edit))
}

fn toggle<'a>(
    c: Chrome,
    label: &'static str,
    on: bool,
    message: Msg,
    tip: &str,
) -> Element<'a, Msg> {
    let accent = Color::from_rgb(0.30, 0.55, 0.85);
    let button =
        iced::widget::button(
            text(label)
                .size(11)
                .color(if on { Color::WHITE } else { c.text }),
        )
        .on_press(message)
        .padding(Padding::from([3.0, 6.0]))
        .style(move |theme, status| {
            let mut style = chrome_button_style(c, 4.0)(theme, status);
            if on {
                style.background = Some(Background::Color(accent));
            }
            style
        });
    iced::widget::tooltip::<Msg, iced::Theme, iced::Renderer>(
        button,
        menu_view::tooltip_box(tip, c.panel_alt, c.border, c.text),
        iced::widget::tooltip::Position::Bottom,
    )
    .delay(std::time::Duration::from_millis(500))
    .into()
}

/// Un elemento a posizione fissa dentro uno `stack`.
fn place<'a>(x: f32, y: f32, content: Element<'a, Msg>) -> Element<'a, Msg> {
    column![
        Space::new().height(Length::Fixed(y.max(0.0))),
        row![Space::new().width(Length::Fixed(x.max(0.0))), content],
    ]
    .into()
}

fn tinted<'a>(w: f32, h: f32, fill: Color, border: Color) -> iced::widget::Container<'a, Msg> {
    container(Space::new())
        .width(Length::Fixed(w.max(1.0)))
        .height(Length::Fixed(h.max(1.0)))
        .style(move |_| container::Style {
            background: Some(Background::Color(fill)),
            border: Border {
                color: border,
                width: 1.0,
                radius: 2.0.into(),
            },
            ..Default::default()
        })
}

fn page_view<'a>(
    tab: TabId,
    pdf: &'a PdfTab,
    page: usize,
    scale: f32,
    c: Chrome,
) -> Element<'a, Msg> {
    let (pw, ph) = pdf.sizes[page];
    let (w, h) = (pw * scale, ph * scale);
    let base: Element<'a, Msg> = match pdf.pages.get(&page) {
        Some(rendered) => image(rendered.handle.clone())
            .width(Length::Fixed(w))
            .height(Length::Fixed(h))
            .into(),
        None => container(
            text(format!("Pagina {}…", page + 1))
                .size(12)
                .color(Color::from_rgb(0.5, 0.5, 0.5)),
        )
        .center_x(Length::Fixed(w))
        .center_y(Length::Fixed(h))
        .style(|_| container::Style {
            background: Some(Background::Color(Color::WHITE)),
            ..Default::default()
        })
        .into(),
    };
    let mut layers: Vec<Element<'a, Msg>> = vec![base];
    for (index, hit) in pdf
        .hits
        .iter()
        .enumerate()
        .filter(|(_, hit)| hit.page == page)
    {
        let current = index == pdf.hit;
        let fill = if current {
            Color::from_rgba(1.0, 0.55, 0.0, 0.40)
        } else {
            Color::from_rgba(1.0, 0.92, 0.0, 0.35)
        };
        for rect in &hit.rects {
            layers.push(place(
                rect[0] * scale - 1.0,
                rect[1] * scale - 1.0,
                tinted(
                    (rect[2] - rect[0]) * scale + 2.0,
                    (rect[3] - rect[1]) * scale + 2.0,
                    fill,
                    Color::TRANSPARENT,
                )
                .into(),
            ));
        }
    }
    // Selezione: colori di `pdf_tools.py` (66,133,244 a 60/180).
    let select_fill = Color::from_rgba8(66, 133, 244, 60.0 / 255.0);
    let select_border = Color::from_rgba8(66, 133, 244, 180.0 / 255.0);
    if let Some(selection) = pdf.selection.as_ref().filter(|s| s.page == page) {
        for rect in &selection.rects {
            layers.push(place(
                rect[0] * scale - 1.0,
                rect[1] * scale - 1.0,
                tinted(
                    (rect[2] - rect[0]) * scale + 2.0,
                    (rect[3] - rect[1]) * scale + 2.0,
                    select_fill,
                    Color::TRANSPARENT,
                )
                .into(),
            ));
        }
    }
    if let Some((_, from, to)) = pdf.drag.filter(|d| d.0 == page) {
        layers.push(place(
            from.x.min(to.x),
            from.y.min(to.y),
            tinted(
                (to.x - from.x).abs(),
                (to.y - from.y).abs(),
                select_fill,
                select_border,
            )
            .into(),
        ));
    }
    if let Some(links) = pdf.links.get(&page) {
        for link in links {
            let [x0, y0, x1, y1] = link.rect;
            let (x, y) = (x0.min(x1) * scale, (ph - y0.max(y1)) * scale);
            let (lw, lh) = ((x1 - x0).abs() * scale, (y1 - y0).abs() * scale);
            let (fill, border) = if pdf.links_visible {
                (
                    Color::from_rgba(0.2, 0.45, 0.95, 0.12),
                    Color::from_rgba(0.2, 0.45, 0.95, 0.8),
                )
            } else {
                (Color::TRANSPARENT, Color::TRANSPARENT)
            };
            let tip = match (&link.dest_page, &link.uri) {
                (Some(dest), _) => format!("Vai a pagina {}", dest + 1),
                (None, Some(uri)) => uri.clone(),
                // Destinazione non risolta: niente area cliccabile.
                (None, None) => continue,
            };
            let area = mouse_area(tinted(lw, lh, fill, border))
                .on_press(Msg::PdfTab(tab, Edit::Follow(link.clone())))
                .interaction(iced::mouse::Interaction::Pointer);
            let element: Element<'a, Msg> =
                iced::widget::tooltip::<Msg, iced::Theme, iced::Renderer>(
                    area,
                    menu_view::tooltip_box(&tip, c.panel_alt, c.border, c.text),
                    iced::widget::tooltip::Position::FollowCursor,
                )
                .into();
            layers.push(place(x, y, element));
        }
    }
    if pdf.magnifier
        && let Some((hover_page, _)) = pdf.hover
        && hover_page == page
        && let Some((point, handle, _)) = &pdf.lens_view
    {
        let (crop_w, crop_h) = (LENS_W, LENS_H);
        let point = *point;
        let lens = container(
            image(handle.clone())
                .width(Length::Fixed(crop_w))
                .height(Length::Fixed(crop_h)),
        )
        .padding(2)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.25, 0.25, 0.30))),
            border: Border {
                color: Color::from_rgb(0.25, 0.25, 0.30),
                width: 2.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        });
        let x = (point.x - crop_w / 2.0).clamp(0.0, (w - crop_w).max(0.0));
        let y = (point.y - crop_h / 2.0).clamp(0.0, (h - crop_h).max(0.0));
        layers.push(place(x, y, lens.into()));
    }
    let mut area = mouse_area(
        iced::widget::Stack::with_children(layers)
            .width(Length::Fixed(w))
            .height(Length::Fixed(h)),
    );
    // Puntatore sempre seguito: serve alla lente e alla selezione col
    // trascinamento (i link catturano il loro clic prima della pagina).
    area = area
        .on_move(move |point| Msg::PdfTab(tab, Edit::Pointer(page, point)))
        .on_exit(Msg::PdfTab(tab, Edit::HoverEnd))
        .on_press(Msg::PdfTab(tab, Edit::Press(page)))
        .on_release(Msg::PdfTab(tab, Edit::Release))
        .interaction(if pdf.magnifier {
            iced::mouse::Interaction::ZoomIn
        } else {
            iced::mouse::Interaction::Text
        });
    if !pdf.continuous {
        area = area.on_scroll(move |delta| {
            let dy = match delta {
                iced::mouse::ScrollDelta::Lines { y, .. } => y,
                iced::mouse::ScrollDelta::Pixels { y, .. } => y / 40.0,
            };
            Msg::PdfTab(tab, Edit::Wheel(dy))
        });
    }
    // Bordo e non ombra: le ombre di iced non rispettano il ritaglio
    // dello scrollable e sporcavano barra e menu.
    container(area)
        .padding(1)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.45))),
            ..Default::default()
        })
        .into()
}

fn side_view<'a>(tab: TabId, pdf: &'a PdfTab, side: Side, c: Chrome) -> Element<'a, Msg> {
    let tabs = row![
        toggle(
            c,
            "Miniature",
            side == Side::Thumbs,
            Msg::PdfTab(tab, Edit::SideTab(Side::Thumbs)),
            "Miniature delle pagine"
        ),
        toggle(
            c,
            "Segnalibri",
            side == Side::Outline,
            Msg::PdfTab(tab, Edit::SideTab(Side::Outline)),
            "Indice del documento"
        ),
    ]
    .spacing(4);
    let body: Element<'a, Msg> = match side {
        Side::Thumbs => {
            let items = pdf.sizes.iter().enumerate().map(|(page, (w, h))| {
                let th = THUMB_W * h / w.max(1.0);
                let picture: Element<'a, Msg> = match pdf.thumbs.get(&page) {
                    Some(handle) => image(handle.clone())
                        .width(Length::Fixed(THUMB_W))
                        .height(Length::Fixed(th))
                        .into(),
                    None => container(Space::new())
                        .width(Length::Fixed(THUMB_W))
                        .height(Length::Fixed(th))
                        .style(|_| container::Style {
                            background: Some(Background::Color(Color::WHITE)),
                            ..Default::default()
                        })
                        .into(),
                };
                let current = page == pdf.page;
                let accent = Color::from_rgb(0.30, 0.55, 0.85);
                let framed = container(picture).style(move |_| container::Style {
                    border: Border {
                        color: if current { accent } else { Color::TRANSPARENT },
                        width: 2.0,
                        radius: 2.0.into(),
                    },
                    ..Default::default()
                });
                mouse_area(
                    column![
                        framed,
                        text((page + 1).to_string())
                            .size(10)
                            .height(Length::Fixed(THUMB_LABEL - 2.0))
                            .color(c.text_dim),
                    ]
                    .spacing(2)
                    .align_x(iced::Alignment::Center),
                )
                .on_press(Msg::PdfTab(tab, Edit::Goto(page)))
                .interaction(iced::mouse::Interaction::Pointer)
                .into()
            });
            scrollable(
                iced::widget::Column::with_children(items)
                    .spacing(GAP)
                    .padding(Padding::from([PAD, 8.0]))
                    .align_x(iced::Alignment::Center)
                    .width(Length::Fill),
            )
            .id(THUMBS_ID)
            .on_scroll(move |viewport| {
                Msg::PdfTab(
                    tab,
                    Edit::ThumbsScrolled(viewport.absolute_offset().y, viewport.bounds().height),
                )
            })
            .height(Length::Fill)
            .into()
        }
        Side::Outline => match &pdf.outline {
            None => text("Caricamento…").size(11).color(c.text_dim).into(),
            Some(outline) if outline.is_empty() => {
                text("Nessun segnalibro").size(11).color(c.text_dim).into()
            }
            Some(outline) => scrollable(
                iced::widget::Column::with_children(outline.iter().map(|(level, title, page)| {
                    let indent = (*level).saturating_sub(1) as f32 * 10.0;
                    iced::widget::button(
                        row![
                            text(title.as_str())
                                .size(11)
                                .color(c.text)
                                .width(Length::Fill),
                            text((page + 1).to_string()).size(10).color(c.text_dim),
                        ]
                        .spacing(4),
                    )
                    .on_press(Msg::PdfTab(tab, Edit::Goto(*page)))
                    .padding(Padding {
                        top: 2.0,
                        bottom: 2.0,
                        left: 4.0 + indent,
                        right: 4.0,
                    })
                    .width(Length::Fill)
                    .style(chrome_button_style(c, 3.0))
                    .into()
                }))
                .spacing(1)
                .padding(Padding {
                    top: 4.0,
                    bottom: 4.0,
                    left: 4.0,
                    right: 14.0,
                }),
            )
            .height(Length::Fill)
            .into(),
        },
    };
    container(column![tabs, body].spacing(6))
        .width(Length::Fixed(SIDE_W))
        .height(Length::Fill)
        .padding(4)
        .style(move |_| container::Style {
            background: Some(Background::Color(c.panel)),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

pub fn view<'a>(state: &'a State, tab: TabId, pdf: &'a PdfTab) -> Element<'a, Msg> {
    let c = chrome(state);
    let msg = move |edit: Edit| Msg::PdfTab(tab, edit);
    let name = pdf.path.file_name().map_or_else(
        || pdf.path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let pages = pdf.page_count();
    let zoom_label = pdf.zoom.label();
    let bar = row![
        text(name).size(12).color(c.text),
        toggle(c, "Miniature", pdf.side.is_some(), msg(Edit::ToggleSide), "Mostra/nascondi pannello miniature e segnalibri"),
        toggle(c, "Continuo", pdf.continuous, msg(Edit::ToggleContinuous), "Scroll continuo / Pagina singola — in modalità pagina singola la rotella del mouse cambia pagina"),
        preview_button(c, "◀", msg(Edit::Step(-1)), Some("Pagina precedente".to_string())),
        text_input("", &pdf.page_input)
            .id(PAGE_ID)
            .on_input(move |value| Msg::PdfTab(tab, Edit::PageInput(value)))
            .on_submit(msg(Edit::PageSubmit))
            .size(11)
            .width(Length::Fixed(44.0))
            .padding(Padding::from([2.0, 4.0])),
        text(format!("/ {pages}")).size(11).color(c.text_dim),
        preview_button(c, "▶", msg(Edit::Step(1)), Some("Pagina successiva".to_string())),
        toggle(c, "Link", pdf.links_visible, msg(Edit::ToggleLinks), "Mostra/nascondi hyperlink nel documento"),
        iced::widget::pick_list(ZOOMS, ZOOMS.iter().copied().find(|z| *z == zoom_label), move |choice| {
            Msg::PdfTab(tab, Edit::Zoom(choice.to_string()))
        })
        .placeholder(zoom_label.clone())
        .text_size(11)
        .padding(Padding::from([2.0, 6.0]))
        .width(Length::Fixed(130.0)),
        preview_button(c, "−", msg(Edit::ZoomStep(-1)), Some("Riduci (Ctrl+-)".to_string())),
        preview_button(c, "+", msg(Edit::ZoomStep(1)), Some("Ingrandisci (Ctrl++)".to_string())),
        preview_button(c, "Stampa", msg(Edit::Print), Some("Stampa il documento PDF".to_string())),
        toggle(c, "Cerca", pdf.search_open, msg(Edit::SearchToggle), "Cerca nel documento (Ctrl+F)"),
        toggle(c, "Lente", pdf.magnifier, msg(Edit::ToggleMagnifier), "Lente di ingrandimento: clicca per attivare, passa il mouse sul PDF per zoommare sui dettagli. Clicca di nuovo per disattivare."),
        preview_button(c, "Apri esterno ↗", msg(Edit::OpenExternal), Some("Apri il PDF con il visualizzatore esterno predefinito".to_string())),
        text(format!("{pages} pagine")).size(11).color(c.text_dim),
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center)
    .wrap();
    // Struttura fissa (barra, ricerca, corpo; laterale, pagine): iced lega
    // lo stato dello scorrimento alla posizione nell'albero, e aprire la
    // ricerca o le miniature riportava la vista alla prima pagina.
    let mut top = column![
        container(bar)
            .padding(Padding::from([4.0, 8.0]))
            .width(Length::Fill)
    ];
    if !pdf.search_open {
        top = top.push(Space::new().height(Length::Fixed(0.0)));
    } else {
        let count = if pdf.searching {
            "Ricerca…".to_string()
        } else if pdf.searched_query.is_empty() {
            String::new()
        } else if pdf.hits.is_empty() {
            "Nessun risultato".to_string()
        } else {
            format!("{}/{}", pdf.hit + 1, pdf.hits.len())
        };
        top = top.push(
            container(
                row![
                    text("Cerca").size(11).color(c.text_dim),
                    text_input("Trova nel PDF", &pdf.query)
                        .id(SEARCH_ID)
                        .on_input(move |value| Msg::PdfTab(tab, Edit::Query(value)))
                        .on_submit(msg(Edit::SearchRun))
                        .size(11)
                        .width(Length::Fixed(240.0))
                        .padding(Padding::from([2.0, 4.0])),
                    preview_button(
                        c,
                        "▲",
                        msg(Edit::SearchStep(-1)),
                        Some("Risultato precedente".to_string())
                    ),
                    preview_button(
                        c,
                        "▼",
                        msg(Edit::SearchStep(1)),
                        Some("Risultato successivo".to_string())
                    ),
                    text(count).size(11).color(c.text_dim),
                    preview_button(c, "✕", msg(Edit::SearchToggle), Some("Chiudi".to_string())),
                ]
                .spacing(6)
                .align_y(iced::Alignment::Center),
            )
            .padding(Padding::from([2.0, 8.0])),
        );
    }
    let body: Element<'a, Msg> = if let Some(error) = &pdf.error {
        container(
            text(format!("Impossibile aprire il PDF: {error}"))
                .size(13)
                .color(c.text),
        )
        .center(Length::Fill)
        .into()
    } else {
        let scale = pdf.scale();
        let (area_w, _) = pdf.area.unwrap_or((900.0, 700.0));
        let (widest, _) = pdf.widest();
        let content_w = (widest * scale + 2.0 * PAD).max(area_w - SCROLLBAR);
        let shown: Vec<usize> = if pdf.continuous {
            (0..pages).collect()
        } else {
            vec![pdf.page]
        };
        let wanted = pdf.wanted(scale);
        let items = shown.into_iter().map(|page| {
            // Fuori vista: solo lo spazio della pagina (niente stack di link).
            if pdf.continuous && !wanted.contains(&page) {
                let (pw, ph) = pdf.sizes[page];
                return Space::new()
                    .width(Length::Fixed(pw * scale))
                    .height(Length::Fixed(ph * scale))
                    .into();
            }
            page_view(tab, pdf, page, scale, c)
        });
        let column = iced::widget::Column::with_children(items)
            .spacing(GAP)
            .padding(PAD)
            .align_x(iced::Alignment::Center)
            .width(Length::Fixed(content_w));
        let scrollbar = || {
            iced::widget::scrollable::Scrollbar::new()
                .width(10.0)
                .scroller_width(8.0)
        };
        let pages_view = scrollable(column)
            .id(SCROLL_ID)
            .direction(iced::widget::scrollable::Direction::Both {
                vertical: scrollbar(),
                horizontal: scrollbar(),
            })
            .on_scroll(move |viewport| {
                Msg::PdfTab(
                    tab,
                    Edit::Scrolled(viewport.absolute_offset().y, viewport.bounds().height),
                )
            })
            .width(Length::Fill)
            .height(Length::Fill);
        let dark = state.settings.is_dark();
        let backdrop = if dark {
            Color::from_rgb(0.20, 0.21, 0.24)
        } else {
            Color::from_rgb(0.62, 0.64, 0.68)
        };
        let pages_area = iced::widget::sensor(
            container(pages_view)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(backdrop)),
                    ..Default::default()
                }),
        )
        .on_show(move |size| Msg::PdfTab(tab, Edit::Area(size)))
        .on_resize(move |size| Msg::PdfTab(tab, Edit::Area(size)));
        let side: Element<'a, Msg> = match pdf.side {
            Some(side) => side_view(tab, pdf, side, c),
            None => Space::new().width(Length::Fixed(0.0)).into(),
        };
        row![side, pages_area].height(Length::Fill).into()
    };
    column![top, body].height(Length::Fill).into()
}
