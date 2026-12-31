//! Anteprima PDF/Markdown, SyncTeX e scorrimento sincronizzato.
//!
//! Spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;
use iced::widget::column;

/// Dimensioni di una pagina in punti PDF, dal documento già aperto per
/// l'anteprima se è lo stesso file: prima ogni clic SyncTeX rileggeva e
/// riparsava l'intero PDF.
pub(crate) fn pdf_page_size(pdf: &Path, page: usize) -> Result<(f32, f32), String> {
    let stamp = pdf_stamp(pdf);
    let cached = PDF_DOC_CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .as_ref()
        .filter(|(path, cached_stamp, _)| path == pdf && Some(*cached_stamp) == stamp)
        .map(|(_, _, doc)| Arc::clone(doc));
    match cached {
        Some(doc) => doc.page_dimensions(page).map_err(|error| error.to_string()),
        None => {
            let bytes = fs::read(pdf).map_err(|error| error.to_string())?;
            oxi_pdf::page_dimensions(bytes, page).map_err(|error| error.to_string())
        }
    }
}

pub(crate) fn pdf_stamp(path: &Path) -> Option<(u64, u64, u64)> {
    let metadata = fs::metadata(path).ok()?;
    let modified = metadata
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    Some((
        modified.as_secs(),
        u64::from(modified.subsec_nanos()),
        metadata.len(),
    ))
}

/// PDF prodotto dalla build del progetto: per un capitolo incluso è quello
/// del root (`% !TEX root`, `.latexmkrc`, `main.tex`), non `capitolo.pdf`.
pub(crate) fn project_pdf_path(state: &State) -> Option<PathBuf> {
    let path = active_path(state)?;
    // Cache per (documento, mtime): la risoluzione del root rilegge
    // i file inclusi da disco e avviene a ogni frame in preview.
    let stamp = mtime_nanos(&path);
    let revision = state.profile_store.revision();
    let magic = state.settings.respect_magic_program();
    if let Some((cached_path, cached_stamp, cached_revision, cached_magic, cached)) =
        state.pdf_root_cache.borrow().as_ref()
        && *cached_path == path
        && *cached_stamp == stamp
        && *cached_revision == revision
        && *cached_magic == magic
    {
        return cached.clone();
    }
    let resolved = project_pdf_path_uncached(state, &path);
    *state.pdf_root_cache.borrow_mut() = Some((path, stamp, revision, magic, resolved.clone()));
    resolved
}

pub(crate) fn project_pdf_path_uncached(state: &State, path: &Path) -> Option<PathBuf> {
    let extension = path
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "typ" => Some(path.with_extension("pdf")),
        "tex" | "ltx" | "latex" => {
            let text = state.active_editor().map(Editor::text);
            let root = resolve_project_root(path, text);
            let output_dir =
                effective_latex_output_dir(state, Some(path), &root, text.unwrap_or(""));
            let stem = root.file_stem()?.to_string_lossy();
            Some(output_dir.join(format!("{stem}.pdf")))
        }
        _ => None,
    }
}

pub(crate) fn preview_panel_width(state: &State) -> f32 {
    // Col layout ad aree la larghezza vera è quella dell'area che
    // contiene l'anteprima; i campi legacy restano solo di riserva.
    if state.panels.has_dock_layout()
        && let Some((area, _, _)) = state.panels.panel_location(oxi_session::PANEL_PREVIEW)
    {
        return match area {
            DockArea::Left | DockArea::Right => {
                f32::from(state.panels.dock_layout.areas[area.index()].size_or(area))
            }
            DockArea::Top | DockArea::Bottom => state.window_size.0,
        };
    }
    if state.settings.preview_position() == "bottom" {
        state.window_size.0
    } else {
        f32::from(state.panels.right_width.max(240))
    }
}

/// Geometria della pagina nel pannello: larghezza = punti PDF × zoom
/// (1.0 = 100%), altezza proporzionale. Con lo zoom di fit la larghezza
/// coincide col pannello; oltre, il pannello scorre in orizzontale.
pub(crate) fn pdf_page_metrics(preview: &PdfPreview, panel_w: f32) -> (f32, f32) {
    let _fit_w = (panel_w - 16.0).max(120.0);
    let zoom = preview.zoom.clamp(0.1, 4.0);
    let page_w = (preview.page_size.0 * zoom).max(40.0);
    let page_h = (page_w * preview.page_size.1.max(1.0) / preview.page_size.0.max(1.0)).max(40.0);
    (page_w, page_h)
}

pub(crate) fn preview_panel_height(state: &State) -> f32 {
    if state.panels.has_dock_layout()
        && let Some((area, _, _)) = state.panels.panel_location(oxi_session::PANEL_PREVIEW)
    {
        return match area {
            DockArea::Top | DockArea::Bottom => {
                f32::from(state.panels.dock_layout.areas[area.index()].size_or(area))
            }
            DockArea::Left | DockArea::Right => (state.window_size.1 - 170.0).max(200.0),
        };
    }
    if state.settings.preview_position() == "bottom" {
        f32::from(state.settings.preview_height())
    } else {
        (state.window_size.1 - 170.0).max(200.0)
    }
}

/// Finestra di pagine da tenere renderizzate attorno all'ancora:
pub(crate) fn pdf_window_indices(page: usize, continuous: bool, pages: usize) -> Vec<usize> {
    if pages == 0 {
        return Vec::new();
    }
    let page = page.min(pages - 1);
    if continuous {
        let lo = page.saturating_sub(2);
        let hi = (page + 2).min(pages - 1);
        (lo..=hi).collect()
    } else {
        vec![page]
    }
}

/// Cache dell'ultima `PdfDocument` parsata (chiave: percorso+stamp):
/// le finestre successive dell'anteprima non rileggono né riparsano
/// il PDF (su file grandi erano secondi a ogni movimento di scroll).
pub(crate) type PdfDocCacheEntry = (PathBuf, (u64, u64, u64), Arc<oxi_pdf::PdfDocument>);

pub(crate) static PDF_DOC_CACHE: std::sync::Mutex<Option<PdfDocCacheEntry>> =
    std::sync::Mutex::new(None);

pub(crate) fn request_pdf_preview(state: &mut State) -> Task<Msg> {
    let Some(tab) = state.active() else {
        return Task::none();
    };
    let pdf = project_pdf_path(state);
    let Some(pdf) = pdf else {
        return Task::none();
    };
    let Some(stamp) = pdf_stamp(&pdf) else {
        return Task::none();
    };
    // Zoom esplicito solo se già scelto (pulsanti/percentuale); al primo
    // render si adatta alla larghezza del pannello, nota la pagina.
    let (wanted_page, zoom_opt) = match state.pdf_views.get(&tab).copied() {
        Some((page, zoom)) => (page, Some(zoom)),
        None => (0, None),
    };
    let display_w = (preview_panel_width(state) - 28.0).max(120.0);
    let continuous = state.settings.preview_continuous();
    let crop_enabled = state.settings.preview_crop_enabled();
    let crop = if crop_enabled {
        state.settings.preview_crop_margins()
    } else {
        (0.0, 0.0, 0.0, 0.0)
    };
    // Cache valida: renderizzare solo gli slot mancanti della finestra.
    let (have, known_pages) = match state.pdf_previews.get(&tab) {
        Some(preview)
            if preview.stamp == stamp
                && zoom_opt.is_none_or(|zoom| (preview.zoom - zoom).abs() < 0.001)
                && preview.continuous == continuous
                && preview.crop_requested == crop =>
        {
            (
                preview
                    .handles
                    .iter()
                    .enumerate()
                    .filter_map(|(index, slot)| slot.is_some().then_some(index))
                    .collect::<Vec<usize>>(),
                Some(preview.pages),
            )
        }
        _ => (Vec::new(), None),
    };
    if let Some(pages) = known_pages {
        let window = pdf_window_indices(wanted_page, continuous, pages);
        if window.iter().all(|index| have.contains(index)) {
            return Task::none();
        }
    }
    if state.pdf_pending.contains(&tab) {
        return Task::none();
    }
    state.pdf_pending.insert(tab);
    state.status = "Rendering anteprima PDF...".to_string();
    // Scelta backend (ambiente vince sull'impostazione), fuori dal task.
    let use_poppler_renderer = match std::env::var_os("OXIPAD_PDF_RENDERER") {
        Some(value) if value == "hayro" => false,
        Some(value) if value == "pdftoppm" => true,
        _ => state.settings.preview_renderer() == "pdftoppm",
    } && oxi_pdf::pdftoppm_available();
    Task::perform(
        async move {
            // Documento parsato in cache tra le finestre (re-parse a
            // ogni scroll era la voce dominante su PDF grandi).
            let doc = {
                let mut slot = PDF_DOC_CACHE
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                match slot.take() {
                    Some((cached_path, cached_stamp, cached))
                        if cached_path == pdf && cached_stamp == stamp =>
                    {
                        *slot = Some((pdf.clone(), stamp, Arc::clone(&cached)));
                        cached
                    }
                    _ => {
                        let bytes = fs::read(&pdf).map_err(|error| error.to_string())?;
                        let opened =
                            Arc::new(oxi_pdf::PdfDocument::open(bytes).map_err(|e| e.to_string())?);
                        *slot = Some((pdf.clone(), stamp, Arc::clone(&opened)));
                        opened
                    }
                }
            };
            let pages = doc.page_count();
            if pages == 0 {
                return Err("il PDF non contiene pagine".to_string());
            }
            let page = wanted_page.min(pages - 1);
            let page_size = doc.page_dimensions(page).map_err(|e| e.to_string())?;
            // Raster alla risoluzione di schermo effettiva: le pagine
            // si mostrano sempre a larghezza pannello (Fill), quindi
            // renderizzare oltre il fit si paga a ogni frame nel
            // ridimensionamento del rasterizer software (~1s/frame
            // su documenti grandi). Fit con margine x1.25.
            // Scala rispetto ai punti PDF (1.0 = 100%). Al primo render
            // adatta alla larghezza; il raster non viene più bloccato al
            // fit, altrimenti ingrandire non mostrava alcun dettaglio.
            let zoom =
                zoom_opt.unwrap_or_else(|| (display_w / page_size.0.max(1.0)).clamp(0.1, 4.0));
            let eff_zoom = zoom.clamp(0.1, 3.0);
            let indices: Vec<usize> = pdf_window_indices(page, continuous, pages)
                .into_iter()
                .filter(|index| !have.contains(index))
                .collect();
            // Una cache hayro per tutta la finestra (font/immagini
            // condivisi decodificati una volta sola). In alternativa,
            // su richiesta, Poppler via pdftoppm (stessa interfaccia);
            // in caso di errore si ripiega su hayro.
            let use_poppler = use_poppler_renderer;
            let window = if use_poppler {
                match doc.render_window_pdftoppm(&pdf, &indices, eff_zoom, crop, crop_enabled) {
                    Ok(window) => window,
                    Err(error) => {
                        if std::env::var_os("OXIPAD_PDF_DEBUG").is_some() {
                            eprintln!("[pdf] pdftoppm fallito ({error}), ripiego su hayro");
                        }
                        doc.render_window(&indices, eff_zoom, crop, crop_enabled)
                            .map_err(|error| error.to_string())?
                    }
                }
            } else {
                doc.render_window(&indices, eff_zoom, crop, crop_enabled)
                    .map_err(|error| error.to_string())?
            };
            let mut rendered = Vec::with_capacity(window.len());
            let mut links_pending = false;
            for (index, page, eff) in window {
                // I link servono anche solo per il clic: l'impostazione
                // «Link» controlla l'evidenziazione, non l'estrazione.
                let links = doc.page_links_if_ready(index).unwrap_or_else(|| {
                    links_pending = true;
                    Vec::new()
                });
                if std::env::var_os("OXIPAD_PDF_DEBUG").is_some() {
                    let dark = page
                        .pixels
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .filter(|px| (px[0] as u32) + (px[1] as u32) + (px[2] as u32) < 300)
                        .count();
                    eprintln!(
                        "[pdf] task page={index} zoom={eff_zoom} size={}x{} dark={dark}",
                        page.width, page.height
                    );
                }
                let handle = image::Handle::from_rgba(page.width, page.height, page.pixels);
                rendered.push((index, handle, eff, links));
            }
            let links_doc = links_pending.then_some(doc);
            Ok((rendered, stamp, page, pages, zoom, page_size, links_doc))
        },
        move |result| Msg::PdfRendered(tab, result),
    )
}

/// Legge in sottofondo l'indice SyncTeX di un PDF appena mostrato: il primo
/// salto non aspetta più la lettura (mezzo secondo su un manuale da 569
/// pagine). Una volta per PDF e data di modifica.
pub(crate) fn prewarm_synctex(state: &State, tab: TabId, stamp: (u64, u64, u64)) {
    let shown = state
        .pdf_previews
        .get(&tab)
        .is_some_and(|preview| preview.stamp == stamp);
    if shown || state.active() != Some(tab) {
        return;
    }
    let (Some(tex), Some(pdf)) = (active_path(state), project_pdf_path(state)) else {
        return;
    };
    let latex = tex.extension().and_then(OsStr::to_str).is_some_and(|ext| {
        ["tex", "ltx", "latex"]
            .iter()
            .any(|known| ext.eq_ignore_ascii_case(known))
    });
    if latex {
        std::thread::spawn(move || {
            let _ = SyncTex::new(tex, pdf).index();
        });
    }
}

pub(crate) fn sync_tex_forward(state: &mut State) -> Task<Msg> {
    let Some(tab) = state.active() else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    let Some(path) = active_path(state) else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    if !path
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "tex" | "ltx" | "latex"
            )
        })
    {
        state.status = "SyncTeX è disponibile per i file .tex/.ltx/.latex".to_string();
        return Task::none();
    }
    let Some(pdf) = project_pdf_path(state) else {
        state.status = format!("PDF non trovato per {}", path.display());
        return Task::none();
    };
    let Some(editor) = state.documents.get(&tab) else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    let selection = editor.selection();
    let (anchor, head) = (selection.anchor.0, selection.head.0);
    let (line, column, from_selection) = if anchor != head {
        let (line, column) = editor.cursor_position_of(oxi_editor::ByteOffset(anchor.min(head)));
        (line, column, true)
    } else {
        let (line, column) = editor.source_position();
        (line, column, false)
    };
    state.status = if from_selection {
        "SyncTeX (selezione): cerco la pagina...".to_string()
    } else {
        "SyncTeX: cerco la pagina...".to_string()
    };
    Task::perform(
        async move {
            SyncTex::new(path, pdf)
                .tex_to_pdf((line + 1) as usize, (column + 1) as usize)
                .ok_or_else(|| "nessun risultato SyncTeX (compila con -synctex=1)".to_string())
        },
        move |result| Msg::SyncTexForwardDone(tab, result),
    )
}

pub(crate) fn sync_tex_click(
    state: &mut State,
    page: usize,
    x_ratio: f32,
    y_ratio: f32,
) -> Task<Msg> {
    let Some(tab) = state.active() else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    let Some(path) = active_path(state) else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    if path
        .extension()
        .and_then(OsStr::to_str)
        .is_none_or(|extension| {
            !matches!(
                extension.to_ascii_lowercase().as_str(),
                "tex" | "ltx" | "latex"
            )
        })
    {
        state.status = "SyncTeX è disponibile per i file .tex/.ltx/.latex".to_string();
        return Task::none();
    }
    let Some(pdf) = project_pdf_path(state) else {
        state.status = format!("PDF non trovato per {}", path.display());
        return Task::none();
    };
    state.status = "SyncTeX: cerco la riga...".to_string();
    Task::perform(
        async move {
            let (width, height) = pdf_page_size(&pdf, page)?;
            let x = (x_ratio.clamp(0.0, 1.0) * width).max(0.0);
            let y = (y_ratio.clamp(0.0, 1.0) * height).max(0.0);
            SyncTex::new(path, pdf)
                .pdf_to_tex(page + 1, x, y)
                .ok_or_else(|| "nessun risultato SyncTeX per questo punto".to_string())
        },
        move |result| Msg::SyncTexBackwardDone(tab, result),
    )
}

/// Pulsante della barra anteprima con tooltip nella lingua attiva.
pub(crate) fn preview_button<'a>(
    c: Chrome,
    label: &'static str,
    message: Msg,
    tip: Option<String>,
) -> Element<'a, Msg> {
    let button = iced::widget::button(text(label).size(11).color(c.text))
        .on_press(message)
        .padding(Padding::from([3.0, 6.0]))
        .style(chrome_button_style(c, 4.0));
    match tip {
        Some(tip) => iced::widget::tooltip::<Msg, iced::Theme, iced::Renderer>(
            button,
            menu_view::tooltip_box(&tip, c.panel_alt, c.border, c.text),
            iced::widget::tooltip::Position::Bottom,
        )
        .delay(std::time::Duration::from_millis(500))
        .into(),
        None => button.into(),
    }
}

pub(crate) fn preview_button_dyn<'a>(
    c: Chrome,
    label: &str,
    message: Msg,
    tip: Option<String>,
) -> Element<'a, Msg> {
    let button = iced::widget::button(text(label.to_string()).size(11).color(c.text))
        .on_press(message)
        .padding(Padding::from([3.0, 5.0]))
        .style(chrome_button_style(c, 4.0));
    match tip {
        Some(tip) => iced::widget::tooltip::<Msg, iced::Theme, iced::Renderer>(
            button,
            menu_view::tooltip_box(&tip, c.panel_alt, c.border, c.text),
            iced::widget::tooltip::Position::Bottom,
        )
        .delay(std::time::Duration::from_millis(500))
        .into(),
        None => button.into(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum ImageDim {
    Percent(f32),
    Pixel(f32),
}

fn parse_image_dim(value: &str) -> Option<ImageDim> {
    let value = value.trim();
    if let Some(percent) = value.strip_suffix('%') {
        let number: f32 = percent.trim().parse().ok()?;
        (number > 0.0 && number <= 10_000.0).then_some(ImageDim::Percent(number / 100.0))
    } else {
        let pixels: f32 = value
            .strip_suffix("px")
            .unwrap_or(value)
            .trim()
            .parse()
            .ok()?;
        (pixels > 0.0).then_some(ImageDim::Pixel(pixels))
    }
}

fn image_dimensions(title: &str) -> (Option<ImageDim>, Option<ImageDim>) {
    let mut width = None;
    let mut height = None;
    for part in title.split([';', ',', '&']) {
        let Some((key, value)) = part.split_once('=') else {
            continue;
        };
        match key.trim().to_ascii_lowercase().as_str() {
            "width" => width = parse_image_dim(value),
            "height" => height = parse_image_dim(value),
            _ => {}
        }
    }
    (width, height)
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let Ok(value) = u8::from_str_radix(&input[index + 1..index + 3], 16)
        {
            decoded.push(value);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

fn resolve_markdown_image(url: &str, base: Option<&Path>) -> Option<PathBuf> {
    let raw = url.trim();
    if raw.is_empty()
        || raw.starts_with("http://")
        || raw.starts_with("https://")
        || raw.starts_with("data:")
    {
        return None;
    }
    let stripped = raw.strip_prefix("file://").unwrap_or(raw);
    let path = PathBuf::from(percent_decode(stripped));
    let path = if path.is_absolute() {
        path
    } else {
        base?.join(path)
    };
    path.is_file().then_some(path)
}

fn markdown_image<'a>(
    path: PathBuf,
    width: Option<ImageDim>,
    height: Option<ImageDim>,
) -> Element<'a, Msg> {
    let handle = image::Handle::from_path(path);
    if matches!(width, Some(ImageDim::Percent(_))) || matches!(height, Some(ImageDim::Percent(_))) {
        return iced::widget::responsive(move |size| {
            let mut widget =
                iced::widget::image(handle.clone()).content_fit(iced::ContentFit::Contain);
            match width {
                Some(ImageDim::Percent(ratio)) => {
                    widget = widget.width(Length::Fixed((size.width * ratio).max(1.0)));
                }
                Some(ImageDim::Pixel(pixels)) => {
                    widget = widget.width(Length::Fixed(pixels));
                }
                None => {}
            }
            match height {
                Some(ImageDim::Percent(ratio)) => {
                    widget = widget.height(Length::Fixed((size.height * ratio).max(1.0)));
                }
                Some(ImageDim::Pixel(pixels)) => {
                    widget = widget.height(Length::Fixed(pixels));
                }
                None => {}
            }
            container(widget).width(Length::Fill).into()
        })
        .height(Length::Shrink)
        .into();
    }
    let mut widget = iced::widget::image(handle).content_fit(iced::ContentFit::Contain);
    match width {
        Some(ImageDim::Pixel(pixels)) => widget = widget.width(Length::Fixed(pixels)),
        _ if width.is_none() && height.is_none() => widget = widget.width(Length::Fill),
        _ => {}
    }
    if let Some(ImageDim::Pixel(pixels)) = height {
        widget = widget.height(Length::Fixed(pixels));
    }
    container(widget).width(Length::Fill).into()
}

struct MarkdownImageViewer {
    base: Option<PathBuf>,
}

impl<'a> markdown::Viewer<'a, Msg> for MarkdownImageViewer {
    fn on_link_click(_url: markdown::Uri) -> Msg {
        Msg::Nothing
    }

    fn image(
        &self,
        settings: markdown::Settings,
        url: &'a markdown::Uri,
        title: &'a str,
        alt: &markdown::Text,
    ) -> Element<'a, Msg> {
        let alt_text: String = alt
            .spans(settings.style)
            .iter()
            .map(|span| span.text.as_ref())
            .collect();
        match resolve_markdown_image(url, self.base.as_deref()) {
            Some(path) => {
                let (width, height) = image_dimensions(title);
                markdown_image(path, width, height)
            }
            None => container(
                text(if alt_text.trim().is_empty() {
                    format!("[{url}]")
                } else {
                    alt_text
                })
                .size(12),
            )
            .padding(Padding::from([2.0, 0.0]))
            .into(),
        }
    }
}

pub(crate) fn preview_view<'a>(state: &'a State) -> Element<'a, Msg> {
    let Some(path) = active_path(state) else {
        return text("Nessun documento attivo").size(12).into();
    };
    let extension = path
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    if extension == "md" || extension == "markdown" {
        let Some(tab) = state.active() else {
            return text("Nessun documento attivo").size(12).into();
        };
        let Some(cache) = state.markdown_cache.get(&tab) else {
            return text("Anteprima in aggiornamento...").size(12).into();
        };
        // Documento grande: barra delle parti sopra la parte mostrata.
        let part_bar = (!cache.parts.is_empty()).then(|| {
            let c = chrome(state);
            let first = cache.parts[cache.part].0 + 1;
            let last = cache.parts.get(cache.part + 1).map_or_else(
                || state.active_editor().map_or(first, Editor::line_count),
                |next| next.0,
            );
            // ◀ ▶ affiancati e prima dell'etichetta: con ▶ dopo il testo il
            // pulsante si spostava quando «righe 1–229» diventava «righe
            // 230–443», e il clic successivo nello stesso punto cadeva
            // sul testo (serviva cliccare due volte).
            row![
                preview_button(
                    c,
                    "◀",
                    Msg::MarkdownPart(-1),
                    Some(
                        "Mostra il blocco precedente: un documento Markdown lungo viene \
                         mostrato a blocchi e questo torna al blocco precedente (l'etichetta \
                         indica parte e righe attualmente visibili)."
                            .to_string(),
                    )
                ),
                preview_button(
                    c,
                    "▶",
                    Msg::MarkdownPart(1),
                    Some(
                        "Mostra il blocco successivo: un documento Markdown lungo viene \
                         mostrato a blocchi e questo avanza al blocco seguente (l'etichetta \
                         indica parte e righe attualmente visibili)."
                            .to_string(),
                    )
                ),
                text(format!(
                    "Parte {} di {} · righe {first}–{last}",
                    cache.part + 1,
                    cache.parts.len()
                ))
                .size(11)
                .color(c.text_dim),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center)
            .padding(Padding::from([4.0, 8.0]))
        });
        let with_bar = |body: Element<'a, Msg>| -> Element<'a, Msg> {
            match part_bar {
                Some(bar) => column![bar, body].height(Length::Fill).into(),
                None => body,
            }
        };
        let theme = if state.settings.is_dark() {
            Theme::Dark
        } else {
            Theme::Light
        };
        let mermaid_on = state.settings.preview_mermaid();
        let has_mermaid = mermaid_on
            && cache.items.iter().any(|item| {
                matches!(item, markdown::Item::CodeBlock { language: Some(language), .. } if language == "mermaid")
            });
        let image_viewer = MarkdownImageViewer {
            base: path.parent().map(Path::to_path_buf),
        };
        if !has_mermaid {
            // Via veloce: una sola vista per tutti gli item (quella
            // per-item ricostruisce migliaia di viste a ogni frame).
            return with_bar(
                scrollable(
                    container(
                        markdown::view_with(cache.items.iter(), theme, &image_viewer)
                            .map(|_uri| Msg::Nothing),
                    )
                    .padding(Padding::from(8)),
                )
                .id(MD_PREVIEW_ID)
                .direction(iced::widget::scrollable::Direction::Vertical(
                    iced::widget::scrollable::Scrollbar::new()
                        .width(12.0)
                        .scroller_width(10.0),
                ))
                .height(Length::Fill)
                .width(Length::Fill)
                .into(),
            );
        }
        let mut blocks = column![].spacing(8);
        for item in &cache.items {
            let mermaid_handle = match item {
                markdown::Item::CodeBlock {
                    language: Some(language),
                    code,
                    ..
                } if mermaid_on && language == "mermaid" => state.mermaid_cache.get(code),
                _ => None,
            };
            if let Some(handle) = mermaid_handle {
                blocks = blocks.push(
                    iced::widget::svg(handle.clone())
                        .width(Length::Fill)
                        .height(Length::Fixed(320.0)),
                );
            } else {
                blocks = blocks.push(
                    markdown::view_with(std::iter::once(item), theme.clone(), &image_viewer)
                        .map(|_uri| Msg::Nothing),
                );
            }
        }
        return with_bar(
            scrollable(container(blocks).padding(Padding::from(8)))
                .id(MD_PREVIEW_ID)
                .direction(iced::widget::scrollable::Direction::Vertical(
                    iced::widget::scrollable::Scrollbar::new()
                        .width(12.0)
                        .scroller_width(10.0),
                ))
                .height(Length::Fill)
                .width(Length::Fill)
                .into(),
        );
    }
    let pdf = project_pdf_path(state).unwrap_or_else(|| path.with_extension("pdf"));

    if pdf.is_file() {
        let Some(tab) = state.active() else {
            return text("Nessun documento attivo").size(12).into();
        };
        if let Some(preview) = state.pdf_previews.get(&tab) {
            let c = chrome(state);
            let lang = i18n::effective_language(&state.settings);
            let tip = |key: &str| Some(i18n::translate_key(&lang, key));
            // Si traduce qui: col pallino davanti l'etichetta non è più una voce.
            let on_off = |on: bool, label: &str| {
                format!("{} {}", if on { "●" } else { "○" }, crate::i18n::tr(label))
            };
            let mut controls = column![
                row![
                    preview_button(
                        c,
                        "⟳",
                        Msg::PdfRefresh,
                        tip("oxipad.tooltip.preview_refresh")
                    ),
                    preview_button(
                        c,
                        "▶",
                        Msg::PreviewCompile,
                        tip("oxipad.tooltip.preview_compile")
                    ),
                    preview_button(c, "◀", Msg::PdfPage(-1), tip("tooltip.preview_prev")),
                    iced::widget::tooltip::<Msg, iced::Theme, iced::Renderer>(
                        text_input("", &state.pdf_page_text)
                            .style(qt_line_edit_style(c))
                            .on_input(Msg::PdfPageInput)
                            .on_submit(Msg::PdfPageSubmit)
                            .padding(Padding::from([2.0, 4.0]))
                            .size(11.0)
                            .width(Length::Fixed(46.0)),
                        menu_view::tooltip_box(
                            "Scrivi il numero di pagina e premi Invio per andare a quella \
                             pagina (1 = prima pagina); il numero a destra è il totale delle \
                             pagine del PDF.",
                            c.panel_alt,
                            c.border,
                            c.text,
                        ),
                        iced::widget::tooltip::Position::Bottom,
                    )
                    .delay(std::time::Duration::from_millis(500)),
                    text(format!("/ {}", preview.pages))
                        .size(11)
                        .color(c.text_dim),
                    preview_button(c, "▶", Msg::PdfPage(1), tip("tooltip.preview_next")),
                    preview_button(c, "−", Msg::PdfZoom(-0.25), tip("tooltip.preview_zoom_out")),
                    iced::widget::tooltip::<Msg, iced::Theme, iced::Renderer>(
                        dynamic_button(
                            c,
                            &format!("{:.0}%", preview.zoom * 100.0),
                            Msg::PdfZoomCustom
                        ),
                        menu_view::tooltip_box(
                            "Apre una richiesta per impostare lo zoom a una percentuale \
                             precisa (da 10 a 400); la percentuale sul pulsante è lo zoom \
                             corrente.",
                            c.panel_alt,
                            c.border,
                            c.text,
                        ),
                        iced::widget::tooltip::Position::Bottom,
                    )
                    .delay(std::time::Duration::from_millis(500)),
                    preview_button(c, "+", Msg::PdfZoom(0.25), tip("tooltip.preview_zoom_in")),
                    preview_button(
                        c,
                        "1:1",
                        Msg::PdfZoomReset,
                        tip("tooltip.preview_zoom_reset")
                    ),
                    preview_button(c, "↔", Msg::PdfFitWidth, tip("tooltip.preview_fit_width")),
                    preview_button(c, "⛶", Msg::PdfFitPage, tip("tooltip.preview_fit_page")),
                    preview_button(
                        c,
                        "↗",
                        Msg::PdfOpenExternal,
                        tip("tooltip.preview_open_external")
                    ),
                ]
                .spacing(3)
                .padding(Padding::from([3.0, 6.0]))
                .align_y(iced::Alignment::Center)
                .wrap()
                .vertical_spacing(3.0),
                row![
                    preview_button_dyn(
                        c,
                        &on_off(state.settings.preview_crop_enabled(), "Taglio"),
                        Msg::PdfToggleCrop,
                        Some(
                            "Attiva o disattiva il ritaglio dei margini del PDF: quando è \
                             attivo, sotto i pulsanti compaiono i quattro margini (alto, \
                             basso, sinistra, destra) regolabili a passi di 5 punti. ● = \
                             ritaglio attivo."
                                .to_string(),
                        ),
                    ),
                    preview_button_dyn(
                        c,
                        &on_off(state.settings.preview_continuous(), "Continuo"),
                        Msg::PdfToggleContinuous,
                        Some(
                            "Mostra le pagine una sotto l'altra in scorrimento continuo \
                             (si sfoglia con la rotella) invece di una sola pagina per \
                             volta. ● = scorrimento continuo attivo."
                                .to_string(),
                        ),
                    ),
                    preview_button_dyn(
                        c,
                        &on_off(state.settings.preview_sync_cursor(), "Sync"),
                        Msg::PdfToggleSync,
                        Some(
                            "Fa seguire l'anteprima al cursore dell'editor: spostando il \
                             cursore, dopo una breve pausa la pagina mostrata si sposta sul \
                             punto corrispondente (con SyncTeX, solo documenti .tex). ● = \
                             attivo."
                                .to_string(),
                        ),
                    ),
                    // ↩ di upstream: clic nel PDF → riga del sorgente.
                    preview_button_dyn(
                        c,
                        &on_off(state.settings.preview_sync_reverse(), "Inverso"),
                        Msg::SettingToggle(SettingKind::PreviewSyncReverse),
                        Some(
                            "Permette il percorso inverso: un clic su un punto del PDF \
                             sposta il cursore alla riga corrispondente nel sorgente \
                             (SyncTeX, solo .tex). Senza questa opzione il clic sul PDF \
                             non ha questo effetto. ● = attivo."
                                .to_string(),
                        ),
                    ),
                    preview_button_dyn(
                        c,
                        &on_off(state.settings.preview_sync_highlight(), "Evidenzia"),
                        Msg::PdfToggleSyncHighlight,
                        Some(
                            "Mostra un segno sulla pagina nel punto trovato da SyncTeX \
                             quando il cursore viene seguito nel PDF; senza, la \
                             posizione viene cercata ma non evidenziata \
                             graficamente. ● = attivo."
                                .to_string(),
                        ),
                    ),
                    // 🔗 di upstream: l'emoji qui diventava un quadratino.
                    preview_button_dyn(
                        c,
                        &on_off(state.settings.preview_links_highlight(), "Link"),
                        Msg::PdfToggleLinks,
                        Some(
                            "Mostra o nasconde l'evidenziazione dei link cliccabili nella \
                             pagina; i link restano cliccabili anche con l'evidenziazione \
                             spenta. ● = attiva."
                                .to_string(),
                        ),
                    ),
                ]
                .spacing(3)
                .padding(Padding::from([0.0, 6.0]))
                .align_y(iced::Alignment::Center)
                // Pannello stretto: si va a capo invece di tagliare.
                .wrap()
                .vertical_spacing(3.0),
            ]
            .spacing(3);

            if state.settings.preview_crop_enabled() {
                let margins = state.settings.preview_crop_margins();
                let values = [margins.0, margins.1, margins.2, margins.3];
                let mut crop_row = row![].spacing(4).padding(Padding::from([0.0, 8.0]));
                for (edge, label) in ["Alto", "Basso", "Sinistra", "Destra"].iter().enumerate() {
                    let edge_name = label.to_lowercase();
                    let current = values[edge] as i64;
                    let crop_tip = |delta: i64, verb: &str| -> Element<'static, Msg> {
                        iced::widget::tooltip::<Msg, iced::Theme, iced::Renderer>(
                            setting_button(
                                if delta < 0 { "−" } else { "+" },
                                Msg::PdfCropStep(edge as u8, delta as i32),
                            ),
                            menu_view::tooltip_box(
                                &format!(
                                    "{verb} di 5 punti il margine {edge_name} ritagliato \
                                     dal PDF (attuale: {current} pt, intervallo 0–500): \
                                     la pagina mostrata si allarga o si restringe su \
                                     questo lato."
                                ),
                                c.panel_alt,
                                c.border,
                                c.text,
                            ),
                            iced::widget::tooltip::Position::Bottom,
                        )
                        .delay(std::time::Duration::from_millis(500))
                        .into()
                    };
                    crop_row = crop_row
                        .push(text(label.to_string()).size(10).color(c.text_dim))
                        .push(crop_tip(-5, "Diminuisce"))
                        .push(text(format!("{current}")).size(10))
                        .push(crop_tip(5, "Aumenta"));
                }
                controls = controls.push(crop_row);
            }
            let marker_for = |index: usize| -> Option<(f32, f32)> {
                if !state.settings.preview_sync_highlight() {
                    return None;
                }
                preview.sync_marker.and_then(|(marker_page, x, y)| {
                    (marker_page == index).then_some((
                        x / preview.page_size.0.max(1.0),
                        y / preview.page_size.1.max(1.0),
                    ))
                })
            };
            let link_hits = |index: usize| -> Vec<PdfLinkHit> {
                let slot = index;
                let Some(page_links) = preview.links.get(slot) else {
                    return Vec::new();
                };
                let eff = preview.crops.get(slot).copied().unwrap_or(preview.crop);
                let (top, bottom, left, right) = eff;
                let (pw, ph) = preview.page_size;
                let vis_w = (pw - left - right).max(1.0);
                let vis_h = (ph - top - bottom).max(1.0);
                page_links
                    .iter()
                    .filter_map(|link| {
                        let [x0, y0, x1, y1] = link.rect;
                        let hit = PdfLinkHit {
                            x0: ((x0 - left) / vis_w).clamp(0.0, 1.0),
                            y0: (((ph - top) - y1) / vis_h).clamp(0.0, 1.0),
                            x1: ((x1 - left) / vis_w).clamp(0.0, 1.0),
                            y1: (((ph - top) - y0) / vis_h).clamp(0.0, 1.0),
                            uri: link.uri.clone(),
                            dest_page: link.dest_page,
                        };
                        // Coordinate NaN/inf dal PDF romperebbero il
                        // path di disegno: scarta il link.
                        (hit.x0.is_finite()
                            && hit.y0.is_finite()
                            && hit.x1.is_finite()
                            && hit.y1.is_finite())
                        .then_some(hit)
                    })
                    .collect()
            };
            let body: Element<'_, Msg> = if preview.continuous && preview.pages > 1 {
                let panel_w = (preview_panel_width(state) - 16.0).max(120.0);
                let (page_w, page_h) = pdf_page_metrics(preview, preview_panel_width(state));
                // Sopra la larghezza del pannello si scorre anche in
                // orizzontale (zoom > fit).
                let needs_hscroll = page_w > panel_w + 0.5;
                let total_pages = preview.pages;
                // Solo la finestra attorno alla pagina ancora come
                // elementi veri; il resto e' spazio (geometria totale
                // invariata): una colonna da centinaia di pagine
                // rendeva lo scroll a rotella lentissimo (layout
                // completo a ogni evento).
                let first = preview
                    .page
                    .saturating_sub(2)
                    .min(total_pages.saturating_sub(1));
                let last = (preview.page + 3).min(total_pages).max(first + 1);
                let mut pages = column![].spacing(8).padding(Padding::from(8));
                if first > 0 {
                    pages = pages.push(
                        Space::new()
                            .width(Length::Fill)
                            .height(Length::Fixed(first as f32 * (page_h + 8.0))),
                    );
                }
                for (index, slot) in preview.handles[first..last].iter().enumerate() {
                    let index = first + index;
                    match slot {
                        Some(handle) => {
                            let img = image(handle.clone())
                                .content_fit(iced::ContentFit::Fill)
                                .width(Length::Fixed(page_w))
                                .height(Length::Fixed(page_h));
                            let overlay = Canvas::new(PdfClickProgram {
                                page: index,
                                marker: marker_for(index),
                                links: link_hits(index),
                                highlight_links: state.settings.preview_links_highlight(),
                            })
                            .width(Length::Fixed(page_w))
                            .height(Length::Fixed(page_h));
                            let page_el: Element<'_, Msg> =
                                stack![img, overlay].height(Length::Fixed(page_h)).into();
                            pages = pages.push(
                                container(page_el)
                                    .width(Length::Fill)
                                    .align_x(iced::Alignment::Center),
                            );
                        }
                        None => {
                            // Slot non ancora renderizzato: scatola
                            // delle stesse dimensioni (geometria stabile).
                            pages = pages.push(
                                container(text("…").size(14).color(c.text_dim))
                                    .width(Length::Fill)
                                    .height(Length::Fixed(page_h))
                                    .align_x(iced::Alignment::Center)
                                    .align_y(iced::Alignment::Center)
                                    .style(move |_| container::Style {
                                        background: Some(Background::Color(c.panel_alt)),
                                        ..Default::default()
                                    }),
                            );
                        }
                    }
                }
                if last < total_pages {
                    pages = pages.push(
                        Space::new()
                            .width(Length::Fill)
                            .height(Length::Fixed((total_pages - last) as f32 * (page_h + 8.0))),
                    );
                }
                let scrollbar = || {
                    iced::widget::scrollable::Scrollbar::new()
                        .width(12.0)
                        .scroller_width(10.0)
                };
                let direction = if needs_hscroll {
                    iced::widget::scrollable::Direction::Both {
                        vertical: scrollbar(),
                        horizontal: scrollbar(),
                    }
                } else {
                    iced::widget::scrollable::Direction::Vertical(scrollbar())
                };
                // Con scroll orizzontale la larghezza del contenuto deve
                // essere quella della pagina (+ padding colonna): coi
                // soli Fill il layout la stringeva al viewport e la
                // pagina usciva interamente dal clip (anteprima vuota).
                let pages: Element<'_, Msg> = if needs_hscroll {
                    container(pages).width(Length::Fixed(page_w + 16.0)).into()
                } else {
                    pages.into()
                };
                scrollable(pages)
                    .id(pdf_preview_scroll_id(preview.zoom))
                    .direction(direction)
                    .on_scroll(move |viewport| {
                        let offset = viewport.absolute_offset().y;
                        let first = ((offset - 8.0).max(0.0) / (page_h + 8.0)).floor() as usize;
                        Msg::PdfVisiblePage(
                            first.min(total_pages.saturating_sub(1)),
                            offset.max(0.0),
                        )
                    })
                    .height(Length::Fill)
                    .width(Length::Fill)
                    .into()
            } else {
                let page = preview.page;
                match preview.handles.get(page).and_then(|slot| slot.as_ref()) {
                    Some(handle) => {
                        let img = image(handle.clone())
                            .content_fit(iced::ContentFit::Contain)
                            .width(Length::Fill);
                        let overlay = Canvas::new(PdfClickProgram {
                            page,
                            marker: marker_for(page),
                            links: link_hits(page),
                            highlight_links: state.settings.preview_links_highlight(),
                        })
                        .width(Length::Fill)
                        .height(Length::Fill);
                        stack![
                            scrollable(img)
                                .direction(iced::widget::scrollable::Direction::Vertical(
                                    iced::widget::scrollable::Scrollbar::new()
                                        .width(12.0)
                                        .scroller_width(10.0),
                                ))
                                .height(Length::Fill)
                                .width(Length::Fill),
                            overlay,
                        ]
                        .height(Length::Fill)
                        .width(Length::Fill)
                        .into()
                    }
                    None => text("Rendering pagina...").size(12).into(),
                }
            };
            let body: Element<'_, Msg> =
                match crate::themes::parse_hex_color(&state.settings.preview_pdf_canvas()) {
                    Some((r, g, b)) => container(body)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(Color::from_rgb8(r, g, b))),
                            ..Default::default()
                        })
                        .into(),
                    None => body,
                };
            return column![controls, body].height(Length::Fill).into();
        }
        let size = fs::metadata(&pdf).map_or(0, |meta| meta.len());
        return column![
            text(format!("PDF: {}", pdf.display())).size(12),
            text(format!(
                "{:.1} KB · rendering della prima pagina...",
                size as f64 / 1024.0
            ))
            .size(11),
        ]
        .spacing(6)
        .padding(Padding::from(10))
        .into();
    }
    let Some(editor) = state.active().and_then(|tab| state.documents.get(&tab)) else {
        return text("Nessun documento attivo").size(12).into();
    };
    // Come upstream: senza PDF un documento LaTeX mostra la sua struttura.
    let (title, body): (&str, Element<'_, Msg>) = if editor.highlight_mode() == HighlightMode::Latex
    {
        (
            "Struttura del documento (compila per vedere il PDF)",
            latex_structure_view(state),
        )
    } else {
        (
            "Nessuna anteprima per questo tipo di file",
            Space::new().height(Length::Fill).into(),
        )
    };
    column![text(title).size(11), body]
        .spacing(4)
        .padding(Padding::from(6))
        .height(Length::Fill)
        .into()
}

/// Pianifica (con debounce da `preview/delay_ms`) il SyncTeX in
/// avanti quando il cursore si muove e il follow è attivo.
/// Scroll proporzionale dell'anteprima Markdown alla riga del
/// cursore (frazione sul totale righe: gli item non conservano la
/// riga sorgente, quindi sync per posizione relativa).
pub(crate) fn markdown_scroll_sync_task(state: &State) -> Option<Task<Msg>> {
    if !state.panels.right_open {
        return None;
    }
    let path = active_path(state)?;
    let extension = path
        .extension()
        .and_then(OsStr::to_str)?
        .to_ascii_lowercase();
    if !matches!(extension.as_str(), "md" | "markdown") {
        return None;
    }
    let editor = state.active_editor()?;
    let total = editor.line_count().max(1) as f32;
    let (line, _) = editor.cursor_position();
    let frac = ((line + 1) as f32 / total).clamp(0.0, 1.0);
    Some(operation::snap_to(
        MD_PREVIEW_ID,
        iced::widget::scrollable::RelativeOffset {
            x: None,
            y: Some(frac),
        },
    ))
}

/// Task di scroll alla pagina `page` nell'anteprima PDF continua.
/// Id dello scrollable continuo, unico per zoom: a cambio zoom lo
/// stato interno (offset in pixel) riparte da zero invece di puntare
/// allo spazio vuoto sopra la finestra renderizzata.
pub(crate) fn pdf_preview_scroll_id(zoom: f32) -> iced::widget::Id {
    iced::widget::Id::from(format!("{PDF_PREVIEW_ID}-{}", zoom.to_bits()))
}

pub(crate) fn pdf_page_scroll_task(state: &State, tab: TabId, page: usize) -> Option<Task<Msg>> {
    let preview = state.pdf_previews.get(&tab)?;
    if !preview.continuous {
        return None;
    }
    // Stessa geometria della vista (`pdf_page_metrics`): con zoom diversi
    // da fit-width (es. "adatta alla pagina") l'altezza stimata dalla sola
    // larghezza pannello mandava lo scroll oltre la finestra renderizzata.
    let (_, page_h) = pdf_page_metrics(preview, preview_panel_width(state));
    let y = 8.0 + page as f32 * (page_h + 8.0);
    Some(operation::scroll_to(
        pdf_preview_scroll_id(preview.zoom),
        iced::widget::scrollable::AbsoluteOffset {
            x: None,
            y: Some(y),
        },
    ))
}

/// Offset Y da ripristinare per la tab: quello salvato dallo scroll
/// continuo, oppure la cima della pagina ancorata in `pdf_views`.
pub(crate) fn pdf_restore_y(state: &State, tab: TabId) -> Option<f32> {
    let preview = state.pdf_previews.get(&tab)?;
    if !preview.continuous {
        return None;
    }
    if let Some(y) = state.pdf_scrolls.get(&tab) {
        return Some((*y).max(0.0));
    }
    let page = state.pdf_views.get(&tab).map_or(0, |(page, _)| *page);
    let (_, page_h) = pdf_page_metrics(preview, preview_panel_width(state));
    Some(8.0 + page as f32 * (page_h + 8.0))
}

/// Task di ripristino dello scroll continuo PDF per `tab` all'offset
/// salvato (fallback: cima della pagina ancorata). Da usare quando il
/// pannello viene rimontato e lo stato del widget è andato perso
/// (riapertura anteprima, uscita dalla modalità senza distrazioni).
pub(crate) fn pdf_scroll_restore_task(state: &State, tab: TabId) -> Option<Task<Msg>> {
    let preview = state.pdf_previews.get(&tab)?;
    let y = pdf_restore_y(state, tab)?;
    Some(operation::scroll_to(
        pdf_preview_scroll_id(preview.zoom),
        iced::widget::scrollable::AbsoluteOffset {
            x: None,
            y: Some(y),
        },
    ))
}

/// Come `pdf_scroll_restore_task` per la scheda attiva.
pub(crate) fn pdf_scroll_restore_active_task(state: &State) -> Option<Task<Msg>> {
    pdf_scroll_restore_task(state, state.active()?)
}

pub(crate) fn maybe_schedule_sync_follow(state: &mut State) -> Option<Task<Msg>> {
    if !state.settings.preview_sync_cursor() || !state.panels.right_open {
        return None;
    }
    let tab = state.active()?;
    if !state.pdf_previews.contains_key(&tab) {
        return None;
    }
    let snapshot = state.model.snapshot();
    let path = snapshot
        .tabs
        .iter()
        .find(|entry| entry.id == tab)?
        .path
        .as_ref()?;
    let is_tex = path
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "tex" | "ltx" | "latex"));
    if !is_tex {
        return None;
    }
    state.preview_sync_generation += 1;
    let generation = state.preview_sync_generation;
    // Il follow del cursore non aspetta l'intero debounce build:
    // al massimo 150 ms (il setting resta per build/pannelli).
    let delay = Duration::from_millis(state.settings.preview_delay_ms().min(150));
    Some(Task::perform(tokio::time::sleep(delay), move |()| {
        Msg::PreviewSyncTick(generation)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_image_dimensions_and_paths_resolve() {
        assert_eq!(
            image_dimensions("width=80%"),
            (Some(ImageDim::Percent(0.8)), None)
        );
        assert_eq!(
            image_dimensions("width=120px;height=50%"),
            (Some(ImageDim::Pixel(120.0)), Some(ImageDim::Percent(0.5)))
        );
        assert_eq!(percent_decode("a%20b.png"), "a b.png");
        assert!(resolve_markdown_image("https://example.com/a.png", None).is_none());
        let dir = std::env::temp_dir().join(format!("oxipad-md-img-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let image = dir.join("fig.png");
        fs::write(&image, b"png").unwrap();
        assert_eq!(
            resolve_markdown_image("fig.png", Some(&dir)),
            Some(image.clone())
        );
        assert_eq!(
            resolve_markdown_image(&image.to_string_lossy(), None),
            Some(image)
        );
        let _ = fs::remove_dir_all(dir);
    }
}
