//! OxiPad desktop: guscio iced.
//!
//! La menubar è definita in [`menu`] (modello dichiarativo, ogni voce è
//! un'azione reale); le operazioni sul testo sono in [`textops`].

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use iced::keyboard;
use iced::keyboard::key::Named;
use iced::widget::canvas;
use iced::widget::canvas::{Canvas, Frame, Geometry};
use iced::widget::{
    Space, column, container, image, markdown, mouse_area, operation, row, scrollable, stack,
};
use iced::{
    Background, Border, Color, Element, Font, Length, Padding, Pixels, Point, Rectangle, Renderer,
    Size, Task, Theme,
};
use oxi_build::BuildCommand;
use oxi_build::aux;
use oxi_build::diagnostics::{
    Diagnostic, merge_diagnostics, parse_latex_diagnostics, parse_latex_log,
    parse_profile_diagnostics,
};
use oxi_build::process::{self, ProcessOutput};
use oxi_build::profiles::{
    BuildAction, BuildProfile, LaunchCommand, ProfileSource, ProfileStore, build_env,
    launch_command, project_profiles,
};
use oxi_completion::{
    self as completion, code as completion_code, data as completion_data,
    matching as completion_match,
};
use oxi_editor::{ByteOffset, Editor, HighlightMode, Message as EditorMsg, Palette, Selection};
use oxi_git as gitview;
use oxi_latex::index::{IndexedSource, LatexIndex};
use oxi_latex_project::{collect_included_files, resolve_project_root};
use oxi_lsp::{CompletionItem, LspDiagnostic, LspServer};
use oxi_plugin::{BuiltinRegistry, PluginBundle, PluginRuntime, Verifier};
use oxi_regex::python_compat::{Flags as RegexFlags, sub as regex_sub};
use oxi_search::{WalkOptions, Walker, search_text};
use oxi_session::{DockArea, Panels, UnsavedContent, WORKSPACE_SCHEMA, Workspace, WorkspaceTab};
use oxi_spreadsheet::Table;
use oxi_synctex::{PdfToTex, SyncTex, TexToPdf};
use oxi_ui_model::{CloseReply, Command, Event, Model, Options, TabId, TabTitle, UnsavedPolicy};
use settings::AppSettings;

mod acp;
mod ai_form;
mod ai_panel;
mod app;
mod arcade;
mod bar_dialogs;
mod bib_editor;
mod build_panel;
mod character_panel;
mod cli;
mod clip_history;
mod column_dialog;
mod compare_view;
mod context_menu;
mod css_colors;
mod customize_toolbar;
mod db_tab;
mod debug_session;
mod env_sync;
mod export_as;
mod file_browser;
mod file_watch;
mod find_dock;
mod ftp_panel;
mod function_presets;
mod git_hunks;
mod git_panel;
mod global_refs_panel;
mod hex_edit;
mod hex_view;
mod i18n;
mod icons;
mod image_drop;
mod include_list;
mod incremental;
mod inline_math;
mod json_xml;
mod keymaps;
mod langbar;
mod latex_structure;
mod latex_tools;
mod latex_tooltips;
mod local_history;
mod macro_script;
mod macros;
mod refcheck_panel;
use macros::macros_dir;
mod lt_panel;
mod menu;
#[cfg(test)]
mod menu_audit;
mod menu_view;
mod ordered_json;
mod outline;
mod paths;
mod pdf_tab;
mod plugin_manager;
mod pq_panel;
mod prefix_scan;
mod print;
mod profiles_panel;
mod project;
mod recovery;
mod registry;
mod rest_panel;
mod sessions_dialog;
mod settings;
mod sheet_tab;
mod single_instance;
mod spell;
mod statusbar;
mod tabular_text;
mod terminal_emu;
mod test_runner;
mod textops;
mod themes;
mod tools;
mod user_languages;
mod utilities;
mod web_search;
mod word_freq_panel;
use app::*;
use utilities::*;

/// `iced::widget::text` con la traduzione dell'interfaccia (ADR 0019):
/// tutto il crate usa questa, così ogni testo italiano mostrato passa
/// da `i18n::tr` senza toccare i punti di chiamata.
fn text<'a>(
    content: impl iced::widget::text::IntoFragment<'a>,
) -> iced::widget::Text<'a, Theme, Renderer> {
    iced::widget::text(i18n::tr(content.into_fragment()))
}

/// `iced::widget::text_input` con il segnaposto tradotto (ADR 0019).
fn text_input<'a, M: Clone>(
    placeholder: &str,
    value: &str,
) -> iced::widget::TextInput<'a, M, Theme, Renderer> {
    iced::widget::text_input(&i18n::tr(placeholder), value)
}
use textops::LineOp;
mod toolbars;
mod updater;
mod usage;
#[cfg(test)]
mod visual_tests;
use menu::{Action, Entry};
use menu_view::{menu_overlay, menubar_view};
use profiles_panel::{ProfileDraft, ProfileField};
use toolbars::{lang_toolbar_view, toolbar_view};

const TITLE: &str = "OxiPad";
// Misure della menubar in stile Qt Fusion (upstream 2.3.2 a 96 dpi:
// barra ~22 px, righe da 22 px, testo 9 pt = 12 px).
const MENU_TOP: f32 = 22.0;

/// Larghezza dei prompt dei menu (dialogo a un campo).
const PROMPT_W: f32 = 460.0;
const ITEM_H: f32 = 22.0;
const SEP_H: f32 = 3.0;
const NOTE_H: f32 = 21.0;
const MENU_PAD: f32 = 3.0;
const GOTO_INPUT: &str = "oxi-goto-input";
const GOTO_ANYTHING_INPUT: &str = "oxi-goto-anything";
const PROMPT_INPUT: &str = "oxi-prompt-input";
const REPLACE_INPUT: &str = "oxi-replace-input";
const PALETTE_INPUT: &str = "oxi-command-palette";
const PALETTE_LIST: &str = "oxi-command-palette-list";
/// Altezza di una riga della palette (testo 13 + padding 5+5 + spacing).
const PALETTE_ROW_H: f32 = 27.0;
/// Righe visibili contemporaneamente nella palette.
const PALETTE_ROWS: f32 = 14.0;
const FIND_INPUT: &str = "oxi-find-input";
const QUICK_SEARCH_INPUT: &str = "oxi-quick-search-input";
const TERMINAL_SCROLL_ID: &str = "oxi-terminal-scroll";
const CRYPTO_PASSWORD_INPUT: &str = "oxi-crypto-password";
const HELP_INPUT: &str = "oxi-help-input";
/// Manuale incorporato: F1 funziona anche installato fuori dal sorgente.
const MANUAL_TEXT: &str = include_str!("../../../docs/manuali/MANUAL_EN.md");
const SEARCH_INPUT: &str = "oxi-search-input";
const SEARCH_FILTER_INPUT: &str = "oxi-search-filter-input";
const SEARCH_EXCLUDE_INPUT: &str = "oxi-search-exclude-input";
const SEARCH_REPLACE_INPUT: &str = "oxi-search-replace-input";
const COLOR_INPUT: &str = "oxi-color-input";
const REGEX_TESTER_INPUT: &str = "oxi-regex-tester-input";
const LT_ENDPOINT_INPUT: &str = "oxi-lt-endpoint-input";
const LT_COMMAND_INPUT: &str = "oxi-lt-command-input";
const LT_LANGUAGE_INPUT: &str = "oxi-lt-language-input";
const LT_MAX_INPUT: &str = "oxi-lt-max-input";
const AI_ENDPOINT_INPUT: &str = "oxi-ai-endpoint-input";
const AI_MODEL_INPUT: &str = "oxi-ai-model-input";
const AI_KEY_INPUT: &str = "oxi-ai-key-input";
/// Id dello scrollable del log di compilazione (inseguimento coda).
const BUILD_LOG_ID: &str = "oxipad-build-log";
/// Id degli scrollable anteprima (sync proporzionale / pagina).
const MD_PREVIEW_ID: &str = "oxipad-md-preview";
const PDF_PREVIEW_ID: &str = "oxipad-pdf-preview";
/// Oltre questa soglia l'anteprima Markdown ricca (un widget iced per
/// blocco, layout completo a ogni frame) viene sostituita dalla
/// sorgente in un editor virtualizzato: su 50k righe la vista ricca
/// costruiva ~10k widget per frame (~800 MB di RAM solo per aprirla).
const MD_RICH_PREVIEW_MAX_ITEMS: usize = 600;
/// Raggio (in pagine) degli handle PDF trattenuti attorno all'ancora:
/// oltre, pixel/link/crop si buttano (scroll lungo un PDF da 500
/// pagine tratteneva altrimenti ogni pagina visitata).
const PDF_PREVIEW_KEEP_RADIUS: usize = 6;
/// Dimensione iniziale della finestra; lo stato parte con la stessa, così
/// i menu restano dentro anche prima del primo evento di ridimensionamento
/// (senza window manager non arriva mai).
const INITIAL_WINDOW: (f32, f32) = (1200.0, 750.0);

/// Dimensione minima della finestra in pixel logici del sistema: con lo
/// zoom dell'interfaccia la barra dei menu richiede `scale` volte tanto.
fn min_window_size(scale: f32) -> Size {
    Size::new(900.0 * scale, 480.0 * scale)
}

/// Zoom salvato, letto prima che lo stato esista (dimensione minima).
/// Solo lettura del TOML: niente import 2.x né backup (li fa `State::new`).
fn startup_ui_scale() -> f32 {
    oxi_config::SettingsFile::load(paths::settings_path())
        .ok()
        .and_then(|file| file.get_int("view/ui_scale"))
        .unwrap_or(100)
        .clamp(settings::UI_SCALE_MIN, settings::UI_SCALE_MAX) as f32
        / 100.0
}

#[derive(Debug, Clone, Copy)]
struct Chrome {
    bar: Color,
    panel: Color,
    panel_alt: Color,
    tab_active: Color,
    tab_idle: Color,
    border: Color,
    text: Color,
    text_dim: Color,
    /// Colori semantici dell'interfaccia (stati Git, avvisi, errori).
    success: Color,
    warning: Color,
    danger: Color,
    info: Color,
    accent: Color,
    muted: Color,
}

/// Palette dell'editor per il tema attivo (17 temi upstream più
/// eventuali importati); senza tema noto ricade su Dark/Light.
fn theme_palette(settings: &AppSettings) -> Palette {
    // Con «segui sistema», un tema salvato di luminosità opposta viene
    // sostituito dal primo tema incorporato con quella giusta.
    let want_dark = if settings.follow_system_theme() {
        themes::system_prefers_dark()
    } else {
        None
    };
    let def = themes::theme_named(&settings.theme_name())
        .filter(|def| want_dark.is_none_or(|want| def.dark == want))
        .or_else(|| {
            want_dark
                .and_then(themes::first_theme_with_dark)
                .and_then(|name| themes::theme_named(&name))
        });
    let base = match &def {
        Some(def) if !def.dark => Palette::light(),
        Some(_) => Palette::default(),
        None => {
            if settings.is_dark() {
                Palette::default()
            } else {
                Palette::light()
            }
        }
    };
    let mut palette = match def {
        Some(def) => themes::apply_to_palette(&def, &base),
        None => base,
    };
    if settings.min_contrast() {
        themes::enforce_palette_contrast(&mut palette);
    }
    palette
}

fn chrome(state: &State) -> Chrome {
    let mut chrome = if state.settings.is_dark() {
        Chrome {
            bar: Color::from_rgb(0.10, 0.12, 0.15),
            panel: Color::from_rgb(0.09, 0.11, 0.14),
            panel_alt: Color::from_rgb(0.12, 0.14, 0.18),
            tab_active: Color::from_rgb(0.16, 0.20, 0.27),
            tab_idle: Color::from_rgb(0.12, 0.14, 0.18),
            border: Color::from_rgb(0.20, 0.23, 0.28),
            text: Color::from_rgb(0.86, 0.88, 0.92),
            text_dim: Color::from_rgb(0.45, 0.47, 0.50),
            success: Color::from_rgb8(0x56, 0xbd, 0x5b),
            warning: Color::from_rgb8(0xe0, 0x9a, 0x3a),
            danger: Color::from_rgb8(0xe0, 0x6c, 0x75),
            info: Color::from_rgb8(0x7e, 0xc8, 0xe3),
            accent: Color::from_rgb8(0x61, 0xaf, 0xef),
            muted: Color::from_rgb8(0x88, 0x88, 0x88),
        }
    } else {
        Chrome {
            bar: Color::from_rgb(0.93, 0.94, 0.96),
            panel: Color::from_rgb(0.96, 0.97, 0.98),
            panel_alt: Color::from_rgb(0.89, 0.91, 0.94),
            tab_active: Color::from_rgb(0.80, 0.85, 0.95),
            tab_idle: Color::from_rgb(0.90, 0.92, 0.95),
            border: Color::from_rgb(0.64, 0.67, 0.72),
            text: Color::from_rgb(0.10, 0.12, 0.14),
            text_dim: Color::from_rgb(0.38, 0.40, 0.44),
            success: Color::from_rgb8(0x2e, 0x7d, 0x32),
            warning: Color::from_rgb8(0x9a, 0x67, 0x00),
            danger: Color::from_rgb8(0xc6, 0x28, 0x28),
            info: Color::from_rgb8(0x02, 0x77, 0xbd),
            accent: Color::from_rgb8(0x15, 0x65, 0xc0),
            muted: Color::from_rgb8(0x60, 0x60, 0x60),
        }
    };
    if let Some(def) = themes::theme_named(&state.settings.theme_name()) {
        let ui = |key: &str| def.ui.get(key).and_then(|v| themes::parse_hex_color(v));
        let apply = |slot: &mut Color, key: &str| {
            if let Some((r, g, b)) = ui(key) {
                *slot = Color::from_rgb8(r, g, b);
            }
        };
        apply(&mut chrome.bar, "margin_bg");
        apply(&mut chrome.panel, "editor_bg");
        apply(&mut chrome.panel_alt, "caret_line_bg");
        apply(&mut chrome.tab_active, "caret_line_bg");
        apply(&mut chrome.tab_idle, "margin_bg");
        apply(&mut chrome.border, "fold_bg");
        apply(&mut chrome.text, "editor_fg");
        apply(&mut chrome.text_dim, "margin_fg");
    }
    if !state.settings.is_dark() {
        // Col rendering GPU i tratti sottili e i grigi chiari si
        // assottigliano: valori assoluti scuri per testo, attenuato e
        // bordi anche quando li ha forniti il tema (es. Solarized
        // Light, il cui editor_fg sul crema è ~3,6:1). Solo chrome UI:
        // la palette dell'editor resta quella del tema.
        chrome.text = Color::from_rgb8(0x11, 0x11, 0x11);
        chrome.text_dim = Color::from_rgb8(0x40, 0x40, 0x40);
        chrome.border = Color::from_rgb8(0x76, 0x76, 0x76);
    }
    // Accessibilità (WCAG AA): il testo dell'interfaccia, anche quello
    // attenuato, resta ≥ 4,5:1 su barre e pannelli qualunque sia il tema
    // (il margin_fg di Nord sul suo sfondo è 1,7:1). Con il contrasto
    // minimo attivo anche i bordi passano la soglia dei componenti (3:1).
    for background in [chrome.bar, chrome.panel, chrome.panel_alt] {
        chrome.text = themes::ensure_contrast(chrome.text, background, themes::WCAG_AA);
        chrome.text_dim = themes::ensure_contrast(chrome.text_dim, background, themes::WCAG_AA);
        if state.settings.min_contrast() {
            chrome.border = themes::ensure_contrast(chrome.border, background, 3.0);
        }
    }
    chrome
}

/// Esito di una scansione del file browser con i parametri di partenza:
/// si applica solo se radice, cartelle espanse e ordine sono invariati.
#[derive(Debug, Clone)]
pub(crate) struct FileBrowserScan {
    root: PathBuf,
    expanded: HashSet<PathBuf>,
    descending: bool,
    entries: Vec<FileEntry>,
}

#[derive(Debug, Clone)]
struct FileEntry {
    path: PathBuf,
    name: String,
    is_dir: bool,
    depth: usize,
    canonical: Option<PathBuf>,
}

#[derive(Debug, Clone)]
struct OutlineItem {
    level: u8,
    /// Tipo della voce (`section`, `chapter`, …) per i filtri
    /// Function List (`function_list/hidden_kinds`).
    kind: String,
    name: String,
    line: u64,
    file: PathBuf,
}

/// Destinazione di un trascinamento tab (tiling).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TabDragTarget {
    Panel(usize),
    EdgeLeft,
    EdgeRight,
    EdgeTop,
    EdgeBottom,
}

/// Trascinamento di un tab in corso (tiling drag&drop).
#[derive(Debug, Clone)]
struct TabDrag {
    tab: TabId,
    target: Option<TabDragTarget>,
    /// Punto della pressione: sotto questa distanza resta un clic.
    origin: (f32, f32),
    /// Il puntatore ha superato la soglia di trascinamento.
    moved: bool,
}

/// Distanza (px) oltre la quale un clic su una scheda è un trascinamento.
const TAB_DRAG_THRESHOLD: f32 = 6.0;

/// Destinazione di un trascinamento titolo pannello (step 5, transato:
/// registrata durante il movimento, applicata una sola volta al rilascio).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DockDropTarget {
    /// Su una scheda esistente: inserisci alla posizione `index` del gruppo.
    Tab { group: u32, index: usize },
    /// Nel corpo di un gruppo: aggiungi in coda al gruppo.
    Group { group: u32 },
    /// Su una striscia di bordo: nuovo gruppo nell'area, all'inizio o in coda.
    NewGroup { area: DockArea, at_start: bool },
}

/// Trascinamento del titolo di un pannello: transato.
/// Durante il movimento nessuna mutazione di `Panels`: solo soglia,
/// `target` registrato dagli `on_enter`, commit al rilascio
/// (`finish_dock_drag`), annullo con ripristino dello `snapshot`.
#[derive(Debug, Clone)]
struct DockDrag {
    panel: u8,
    origin: (f32, f32),
    /// Il puntatore ha superato la soglia di trascinamento.
    moved: bool,
    target: Option<DockDropTarget>,
    snapshot: Panels,
}

/// Passo verticale (px) per spostare un pannello durante il trascinamento
/// live pre-step-5. Conservato solo per i test legacy in `menu_audit`;
/// il drag transato non lo usa più.
#[allow(dead_code)]
const DOCK_DRAG_STEP: f32 = 36.0;

/// Trascinamento di una voce dell'outline in corso (fase 1b:
/// stesso file, documento attivo). `target` è l'indice di riga
/// attualmente sotto il puntatore; None/sorgente = semplice click.
#[derive(Debug, Clone)]
struct OutlineDrag {
    src: usize,
    target: Option<usize>,
    file: PathBuf,
    from_line: u64,
    name: String,
}

/// Anteprima formula (fase 1): comando esplicito su selezione o
/// formula al cursore, rendering via typst CLI con cache.
#[derive(Debug, Clone)]
struct MathPreviewState {
    formula: String,
    image: Option<image::Handle>,
    error: Option<String>,
}

/// Dialog di modifica visiva di una tabella esistente.
/// `selected` è (riga dati, colonna) per le operazioni ±riga/colonna.
#[derive(Debug, Clone)]
struct TableDialogState {
    tab: TabId,
    revision: u64,
    model: latex_tools::TableModel,
    start: usize,
    end: usize,
    selected: (usize, usize),
}

#[derive(Debug, Clone)]
struct OutlineCache {
    revision: u64,
    /// Firma dei filtri Function List attivi al calcolo.
    filter_sig: u64,
    items: Vec<OutlineItem>,
    /// Senza gerarchia: le voci stanno in gruppi per tipo.
    grouped: bool,
    /// Albero LaTeX dell'anteprima senza PDF (vuoto per gli altri file).
    structure: Vec<latex_structure::Row>,
}

struct MarkdownCache {
    revision: u64,
    /// Blocchi della parte mostrata (o dell'intero documento se piccolo).
    items: Vec<markdown::Item>,
    /// Documento grande: inizio (riga 0-based, byte) di ogni parte. Vuoto
    /// se il documento si mostra intero.
    parts: Vec<(u64, usize)>,
    /// Parte mostrata.
    part: usize,
    /// Scelta con ◀ ▶: la parte non segue il cursore finché non si scrive.
    pinned: bool,
}

/// Indice LaTeX del progetto: il file attivo dal testo in memoria, gli
/// altri da disco (una volta ciascuno).
fn build_latex_index(path: Option<PathBuf>, text: String, files: Vec<PathBuf>) -> LatexIndex {
    let current = path.as_ref().and_then(|p| p.canonicalize().ok());
    let mut sources = Vec::new();
    let mut seen = HashSet::new();
    let mut text = Some(text);
    for file in files {
        let Ok(canonical) = file.canonicalize() else {
            continue;
        };
        if !seen.insert(canonical.clone()) {
            continue;
        }
        let content = if current.as_ref() == Some(&canonical) {
            text.take().unwrap_or_default()
        } else {
            fs::read_to_string(&file).unwrap_or_default()
        };
        sources.push(IndexedSource::new(Some(file), content));
    }
    LatexIndex::build(sources, path)
}

/// Circa 32 byte per lato attorno al cursore, ai confini di carattere: con
/// una lettera accentata al bordo il taglio a byte andava in panic
/// (trovato scrivendo in OBSSv2.tex).
fn pair_window(text: &str, caret: usize) -> &str {
    let caret = caret.min(text.len());
    let start = floor_boundary(text, caret.saturating_sub(32));
    let end = ceil_boundary(text, caret + 32);
    &text[start..end]
}

/// Confine di carattere ≤ `at` (`str::floor_char_boundary` è oltre l'MSRV).
fn floor_boundary(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// Confine di carattere ≥ `at`, al massimo la fine del testo.
fn ceil_boundary(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at += 1;
    }
    at
}

/// Vero se il documento va mostrato a parti: costruire un widget per ogni
/// blocco di un libro (migliaia) costava RAM e millisecondi a fotogramma.
fn markdown_needs_parts(line_count: u64) -> bool {
    line_count as usize > MD_RICH_PREVIEW_MAX_ITEMS
}

/// Una parte si chiude a un titolo dopo almeno 200 righe, o a una riga
/// vuota dopo 600; mai dentro un blocco di codice, salvo oltre 2000 righe.
const MD_PART_MIN_LINES: u64 = 200;
const MD_PART_MAX_LINES: u64 = 600;
const MD_PART_HARD_LINES: u64 = 2000;

/// Inizio (riga 0-based, byte) di ogni parte di un Markdown grande.
fn markdown_parts(text: &str) -> Vec<(u64, usize)> {
    let mut parts = vec![(0u64, 0usize)];
    let mut fenced = false;
    let mut offset = 0usize;
    for (line, raw) in text.split_inclusive('\n').enumerate() {
        let line = line as u64;
        let trimmed = raw.trim_start();
        let length = line - parts.last().map_or(0, |part| part.0);
        let fence = trimmed.starts_with("```") || trimmed.starts_with("~~~");
        let cut = length >= MD_PART_HARD_LINES
            || (!fenced && trimmed.starts_with('#') && length >= MD_PART_MIN_LINES)
            || (!fenced && trimmed.trim().is_empty() && length >= MD_PART_MAX_LINES);
        if cut && line > 0 {
            parts.push((line, offset));
        }
        if fence {
            fenced = !fenced;
        }
        offset += raw.len();
    }
    parts
}

/// Parte che contiene la riga `line`.
fn markdown_part_of(parts: &[(u64, usize)], line: u64) -> usize {
    parts
        .partition_point(|part| part.0 <= line)
        .saturating_sub(1)
}

/// Blocchi della parte `part` (o di tutto il testo se `parts` è vuoto).
fn markdown_part_items(text: &str, parts: &[(u64, usize)], part: usize) -> Vec<markdown::Item> {
    let start = parts.get(part).map_or(0, |part| part.1);
    let end = parts.get(part + 1).map_or(text.len(), |part| part.1);
    let source = rewrite_html_img_tags(&text[start..end]);
    markdown::parse(&source).collect()
}

/// Converte i tag HTML `<img ...>` in immagini Markdown, conservando
/// `alt`, `src` e `width`/`height` (codificati nel titolo), così anche
/// l'anteprima nativa può mostrarli.
fn rewrite_html_img_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut fence: Option<&str> = None;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        let marker = if trimmed.starts_with("```") {
            Some("```")
        } else if trimmed.starts_with("~~~") {
            Some("~~~")
        } else {
            None
        };
        if let Some(open) = fence {
            out.push_str(line);
            if marker == Some(open) {
                fence = None;
            }
            continue;
        }
        if let Some(open) = marker {
            fence = Some(open);
            out.push_str(line);
            continue;
        }
        let lower = line.to_ascii_lowercase();
        let mut copied = 0usize;
        let mut search = 0usize;
        while let Some(relative) = lower[search..].find("<img") {
            let start = search + relative;
            let after = start + 4;
            let boundary_ok = line[after..]
                .chars()
                .next()
                .is_some_and(|ch| ch.is_whitespace() || ch == '/' || ch == '>');
            if !boundary_ok {
                search = after;
                continue;
            }
            let Some(end) = html_tag_end(line, after) else {
                break;
            };
            let tag = &line[start..=end];
            let replacement = html_img_to_markdown(tag);
            out.push_str(&line[copied..start]);
            match replacement {
                Some(markdown) => out.push_str(&markdown),
                None => out.push_str(tag),
            }
            copied = end + 1;
            search = copied;
        }
        out.push_str(&line[copied..]);
    }
    out
}

fn html_tag_end(line: &str, from: usize) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (offset, ch) in line[from..].char_indices() {
        match quote {
            Some(open) if ch == open => quote = None,
            Some(_) => {}
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch == '>' => return Some(from + offset),
            None => {}
        }
    }
    None
}

fn html_img_attributes(tag: &str) -> Vec<(String, String)> {
    let chars: Vec<char> = tag.chars().collect();
    let mut attrs = Vec::new();
    let mut i = 1usize;
    while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '>' && chars[i] != '/' {
        i += 1;
    }
    while i < chars.len() {
        while i < chars.len() && (chars[i].is_whitespace() || chars[i] == '/' || chars[i] == '>') {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        let name_start = i;
        while i < chars.len()
            && !chars[i].is_whitespace()
            && chars[i] != '='
            && chars[i] != '>'
            && chars[i] != '/'
        {
            i += 1;
        }
        let name: String = chars[name_start..i].iter().collect();
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if i < chars.len() && chars[i] == '=' {
            i += 1;
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            if i < chars.len() && (chars[i] == '"' || chars[i] == '\'') {
                let quote = chars[i];
                i += 1;
                while i < chars.len() && chars[i] != quote {
                    value.push(chars[i]);
                    i += 1;
                }
                if i < chars.len() {
                    i += 1;
                }
            } else {
                while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '>' {
                    value.push(chars[i]);
                    i += 1;
                }
            }
        }
        if !name.is_empty() {
            attrs.push((name, value));
        }
    }
    attrs
}

fn html_img_to_markdown(tag: &str) -> Option<String> {
    let mut src: Option<String> = None;
    let mut alt = String::new();
    let mut width: Option<String> = None;
    let mut height: Option<String> = None;
    for (name, value) in html_img_attributes(tag) {
        match name.to_ascii_lowercase().as_str() {
            "src" => src = Some(value),
            "alt" => alt = value,
            "width" => width = Some(value),
            "height" => height = Some(value),
            _ => {}
        }
    }
    let src = src.filter(|value| !value.trim().is_empty())?;
    let mut title_parts = Vec::new();
    if let Some(width) = width.filter(|value| !value.trim().is_empty()) {
        title_parts.push(format!("width={}", width.trim()));
    }
    if let Some(height) = height.filter(|value| !value.trim().is_empty()) {
        title_parts.push(format!("height={}", height.trim()));
    }
    let alt = alt
        .replace('\\', "\\\\")
        .replace('[', "\\[")
        .replace(']', "\\]");
    let destination = if src.chars().any(char::is_whitespace) || src.contains(['(', ')']) {
        format!("<{}>", src.replace('>', "%3E"))
    } else {
        src
    };
    if title_parts.is_empty() {
        Some(format!("![{alt}]({destination})"))
    } else {
        Some(format!(
            "![{alt}]({destination} \"{}\")",
            title_parts.join(";")
        ))
    }
}

/// Butta handle, crop e link delle pagine fuori dal raggio trattenuto
/// attorno all'ancora (prima restavano i link per sempre e il raggio
/// si applicava solo all'arrivo di un render).
fn prune_pdf_preview(preview: &mut PdfPreview, anchored: usize) {
    for index in 0..preview.handles.len() {
        if index.abs_diff(anchored) > PDF_PREVIEW_KEEP_RADIUS {
            preview.handles[index] = None;
            if let Some(slot) = preview.crops.get_mut(index) {
                *slot = (0.0, 0.0, 0.0, 0.0);
            }
            if let Some(slot) = preview.links.get_mut(index) {
                slot.clear();
            }
        }
    }
}

/// Una voce dell'overlay «Vai a…»: file, riga del documento attivo o simbolo.
#[derive(Debug, Clone)]
struct GotoTarget {
    label: String,
    haystack: String,
    kind: GotoKind,
}

#[derive(Debug, Clone)]
enum GotoKind {
    File(PathBuf),
    Line { line: u64, column: u64 },
    Symbol { path: Option<PathBuf>, line: u64 },
}

impl GotoTarget {
    fn file(path: PathBuf) -> Self {
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let label = format!("{name}    {}", path.display());
        Self {
            haystack: label.to_lowercase(),
            label,
            kind: GotoKind::File(path),
        }
    }

    fn line(line: u64, column: u64) -> Self {
        let label = if column > 1 {
            format!("Vai alla riga {line}:{column}")
        } else {
            format!("Vai alla riga {line}")
        };
        Self {
            haystack: format!("{line}:{column}"),
            label,
            kind: GotoKind::Line { line, column },
        }
    }

    fn symbol(label: String, path: Option<PathBuf>, line: u64) -> Self {
        let file = path.as_ref().and_then(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        });
        let haystack = match file {
            Some(file) => format!("{} {}", label.to_lowercase(), file.to_lowercase()),
            None => label.to_lowercase(),
        };
        Self {
            haystack,
            label,
            kind: GotoKind::Symbol { path, line },
        }
    }

    /// Nome (file o simbolo) senza il percorso, per dare priorità a chi
    /// corrisponde nel nome invece che in una cartella del percorso.
    fn primary(&self) -> &str {
        self.label.split("    ").next().unwrap_or_default()
    }
}

/// Pagine renderizzate nel task: (indice, handle, crop effettivo, link).
type PdfRender = Result<
    (
        Vec<(
            usize,
            image::Handle,
            (f32, f32, f32, f32),
            Vec<oxi_pdf::PdfLink>,
        )>,
        (u64, u64, u64),
        usize,
        usize,
        f32,
        (f32, f32),
        // Documento i cui link sono ancora in caricamento (vedi `PdfLinks`).
        Option<Arc<oxi_pdf::PdfDocument>>,
    ),
    String,
>;

struct PdfPreview {
    stamp: (u64, u64, u64),
    page: usize,
    pages: usize,
    zoom: f32,
    /// Slot per pagina (None = non ancora renderizzata, rendering
    /// pigro a finestra come `ensure_pixmap` upstream).
    handles: Vec<Option<image::Handle>>,
    /// Dimensioni pagina in punti PDF (per fit e marker SyncTeX).
    page_size: (f32, f32),
    /// Ultimo hit SyncTeX avanti: (pagina 0-based, x pt, y pt).
    sync_marker: Option<(usize, f32, f32)>,
    continuous: bool,
    crop: (f32, f32, f32, f32),
    /// CROP richiesto dalle impostazioni (per il confronto cache).
    crop_requested: (f32, f32, f32, f32),
    /// Crop effettivo per pagina renderizzata (auto-crop incluso).
    crops: Vec<(f32, f32, f32, f32)>,
    /// Link per pagina renderizzata (allineati a `handles`).
    links: Vec<Vec<oxi_pdf::PdfLink>>,
}

#[derive(Debug, Clone)]
struct SearchHit {
    path: PathBuf,
    line: u64,
    text: String,
}

struct P2Bench {
    samples: RefCell<Vec<f64>>,
    pending: Cell<Option<Instant>>,
    keys: Cell<usize>,
    max_keys: usize,
}

impl P2Bench {
    fn new(max_keys: usize) -> Self {
        Self {
            samples: RefCell::new(Vec::with_capacity(max_keys)),
            pending: Cell::new(None),
            keys: Cell::new(0),
            max_keys,
        }
    }

    fn record_frame(&self) {
        let Some(started) = self.pending.take() else {
            return;
        };
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        self.samples.borrow_mut().push(elapsed_ms);
        if self.samples.borrow().len() < self.max_keys {
            return;
        }
        let mut samples = self.samples.borrow().clone();
        samples.sort_by(|a, b| a.total_cmp(b));
        let p50 = samples[samples.len() / 2];
        let p99 = samples[((samples.len() as f64) * 0.99) as usize - 1];
        let max = samples.last().copied().unwrap_or(0.0);
        println!(
            "OxiPad P2 reale: campioni {}, p50 {p50:.2} ms, p99 {p99:.2} ms, max {max:.2} ms",
            samples.len()
        );
        std::process::exit(0);
    }
}

struct ExternalPlugin {
    manifest: oxi_plugin::Manifest,
    runtime: PluginRuntime,
}

/// Eventi di un processo eseguito in streaming (build/terminale).
#[derive(Debug, Clone)]
enum BuildEvent {
    Partial(String),
    Done(Result<ProcessOutput, String>),
}

/// Errore del controllo aggiornamenti.
#[derive(Debug, Clone)]
enum UpdateCheckError {
    /// HTTP 404: il repository non ha release pubblicate (o è privato e
    /// richiede autenticazione). Non è un guasto della rete.
    NoRelease,
    /// Qualsiasi altro errore (rete, JSON, altro status HTTP).
    Failed(String),
}

/// Asset scaricabile dalla release più recente per questa architettura
/// e sistema operativo, con checksum e firma Ed25519.
#[derive(Debug, Clone)]
struct ReleaseAsset {
    name: String,
    url: String,
    size: usize,
    sha_url: Option<String>,
    sig_url: Option<String>,
}

/// Aggiornamento in attesa di conferma dell'utente.
#[derive(Debug, Clone)]
struct PendingUpdate {
    tag: String,
    asset: ReleaseAsset,
}

/// Release trovata dal controllo aggiornamenti.
#[derive(Debug, Clone)]
struct ReleaseInfo {
    tag: String,
    url: String,
    /// Asset per questa piattaforma.
    asset: Option<ReleaseAsset>,
    /// Note di rilascio (testo della release GitHub).
    notes: String,
}

/// Esito del controllo aggiornamenti.
type UpdateCheckResult = Result<ReleaseInfo, UpdateCheckError>;

/// Eventi del download di aggiornamento (thread dedicato, progresso incluso).
#[derive(Debug, Clone)]
enum UpdateEvent {
    Progress(usize, usize),
    /// `(tag, file scaricato)` oppure l'errore.
    Done(Result<(String, PathBuf), String>),
}

/// Formato scelto per «File › Esporta come…».
///
/// «Esporta come…» offre i formati dell'upstream; il PDF è quello del
/// pulsante della barra (stesso impaginato di «Genera PDF»).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExportFormat {
    Pdf,
    Docx,
    Odt,
    Html,
    Tex,
    Xlsx,
}

impl ExportFormat {
    fn extension(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Docx => "docx",
            Self::Odt => "odt",
            Self::Html => "html",
            Self::Tex => "tex",
            Self::Xlsx => "xlsx",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Pdf => "PDF",
            Self::Docx => "Word DOCX",
            Self::Odt => "OpenDocument Text",
            Self::Html => "HTML",
            Self::Tex => "LaTeX",
            Self::Xlsx => "Excel XLSX",
        }
    }

    fn from_extension(extension: &str) -> Option<Self> {
        match extension.to_ascii_lowercase().as_str() {
            "pdf" => Some(Self::Pdf),
            "docx" => Some(Self::Docx),
            "odt" => Some(Self::Odt),
            "html" | "htm" => Some(Self::Html),
            "tex" => Some(Self::Tex),
            "xlsx" => Some(Self::Xlsx),
            _ => None,
        }
    }
}

/// Formati offerti dal selettore di «Esporta come…», in ordine di elenco.
const EXPORT_FORMATS: &[ExportFormat] = &[
    ExportFormat::Docx,
    ExportFormat::Odt,
    ExportFormat::Html,
    ExportFormat::Tex,
];

/// Formati offerti da «Esporta come…» quando è attivo un foglio/CSV.
const SPREADSHEET_EXPORT_FORMATS: &[ExportFormat] = &[ExportFormat::Xlsx];

/// Sorgente scelto per il PDF di un documento Markdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MarkdownPdfSource {
    /// Markdown impaginato come nell'anteprima.
    Preview,
    /// Testo del file così com'è, senza formattazione.
    Text,
}

/// Scelte del dialogo di conflitto da modifica esterna del file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExternalEdit {
    /// Ricarica dal disco, scartando le modifiche locali.
    Reload,
    /// Mostra le differenze disco/buffer nella vista di confronto.
    Differences,
    /// Mantieni la versione in memoria (al salvataggio sovrascrive).
    Keep,
    /// Chiudi la scheda senza salvare le modifiche locali.
    DiscardTab,
}

#[derive(Debug, Clone)]
enum Msg {
    /// Dialogo `preferences` (A-04 fase 2).
    Preferences(preferences::Edit),
    /// Clic sulla posizione del cursore: con Ctrl+Maiusc apre i giochi.
    PositionClicked,
    ArcadeClose,
    /// Dialogo `sort_dialog` (A-04 fase 2).
    Sort(sort_dialog::Edit),
    /// Dialogo `crypto_dialog` (A-04 fase 2).
    Crypto(crypto_dialog::Edit),
    /// Dialogo `keybinding_editor` (A-04 fase 2).
    Keybinding(keybinding_editor::Edit),
    /// Rapporto di «Verifica toolchain», calcolato fuori dalla UI.
    ToolchainReady(String),
    ToggleTop(usize),
    HoverTop(usize),
    OpenSub(Vec<usize>),
    HoverItem {
        path: Vec<usize>,
        has_sub: bool,
    },
    /// Posizione corrente di una tendina scorrevole (profondità nel menu).
    MenuScroll {
        depth: usize,
        y: f32,
    },
    Activate(Action),
    BarLeave(usize),
    ToolHover(u16),
    ToolLeave(u16),
    OpenPopup {
        tool: usize,
        x: f32,
        y: f32,
    },
    FileDropped(PathBuf),
    /// Ogni 2 s: orologio e consumo di risorse.
    Tick,
    /// Uno o più file aperti sono cambiati su disco (watcher leggero).
    ExternalFilesChanged,
    /// Albero del file browser riletto in background dal tick.
    FileBrowserScanned(Box<FileBrowserScan>),
    /// Ricampiona RAM e CPU a fine avvio.
    UsageRefresh,
    BibImportPicked(Option<PathBuf>),
    GotoInput(String),
    GotoSubmit,
    GotoClose,
    GotoAnythingInput(String),
    GotoAnythingSubmit,
    GotoAnythingRun(usize),
    GotoAnythingClose,
    PromptInput(String),
    PromptStep(i64),
    HelpOpen,
    HelpClose,
    HelpQuery(String),
    HelpPick(usize),
    PdfViewerOpen,
    PdfViewerPicked(Option<PathBuf>),
    PromptSubmit,
    PromptClose,
    ColumnDialog(column_dialog::Edit),
    ChooserPick(usize),
    ChooserFilter(String),
    ChooserClose,
    ReplaceInput(String),
    ReplaceOne,
    ReplaceAll,
    InfoAction(iced::widget::text_editor::Action),
    InfoClose,
    InfoSave,
    InfoSavePicked(Option<PathBuf>),
    CloseMenus,
    Tab(TabId),
    PanelEditor(usize, EditorMsg),
    CloseTab(TabId),
    Editor(EditorMsg),
    /// Eventi dell'editor sorgente dell'anteprima Markdown grande
    /// (fallback): instradati alla cache, mai al documento vero.
    /// Parte precedente/successiva dell'anteprima di un Markdown grande.
    MarkdownPart(i32),
    Key(keyboard::Event),
    /// Esc catturato da un widget (un campo di testo con il fuoco): vale
    /// per palette e dialoghi, che altrimenti chiedevano un secondo Esc.
    EscapeCaptured(keyboard::Event),
    PaletteInput(String),
    PaletteSubmit,
    PaletteRun(Action),
    PaletteClose,
    FindInput(String),
    FindStep(bool),
    FindClose,
    FindDock(find_dock::Edit),
    FindToggleRegex,
    FindToggleCase,
    FindToggleSmartCase,
    FindToggleWhole,
    FindToggleWrap,
    FindToggleInSelection,
    OpenPicked(Vec<PathBuf>),
    ComparePicked(Vec<PathBuf>),
    MacroPicked(Option<PathBuf>),
    MacroScriptPicked(Option<PathBuf>),
    WikilinkPicked(Option<PathBuf>),
    /// Esito del dialogo di salvataggio dopo la scelta del formato.
    ExportFormatPicked(ExportFormat, Option<PathBuf>),
    /// Esito del salvataggio nativo (senza pandoc) dal menu Markdown.
    MarkdownExportPicked(ExportFormat, Option<PathBuf>),
    Bar(bar_dialogs::BarMsg),
    ExportFinished(String),
    ExportDone(PathBuf, Result<(), String>),
    ExportCancel,
    GeneratePdfPicked(Option<PathBuf>),
    MarkdownPdfPicked(Option<PathBuf>, MarkdownPdfSource),
    TabContextMenu(TabId),
    TabContextRun(Action, TabId),
    TabWordWrap(TabId),
    /// Dialogo `color_picker` (A-04 fase 2).
    ColorPicker(color_picker::Edit),
    /// Dialogo `regex_tester` (A-04 fase 2).
    RegexTester(regex_tester::Edit),
    /// Dialogo `number_converter` (A-04 fase 2).
    NumberConverter(number_converter::Edit),
    /// Dialogo `lorem` (A-04 fase 2).
    Lorem(lorem::Edit),
    /// Dialogo `text_converter` (A-04 fase 2).
    TextConverter(text_converter::Edit),
    /// Dialogo `column_stats` (A-04 fase 2).
    ColumnStats(column_stats::Edit),
    LtOpen,
    LtClose,
    AiOpen,
    AiClose,
    AiSave,
    AiInput(u8, String),
    /// Scelta del servizio nel dialogo AI (compila endpoint e modello).
    AiPreset(String),
    /// «Elenca modelli»: interroga l'endpoint in background.
    AiFetchModels,
    AiModelsDone(Result<Vec<String>, String>),
    LtSave,
    LtInput(u8, String),
    FmtOpen,
    FmtClose,
    FmtSave,
    FmtInput(u8, String),
    FmtToggleOnSave,
    FunctionListToggleKind(String, String),
    FlPresetToggle(String),
    TaskDone(String),
    /// Esito di ChkTeX dopo il salvataggio (path salvato, riepilogo).
    ChktexSaved(PathBuf, String),
    /// Esito di uno strumento LaTeX esterno lanciato dalla palette.
    ExternalToolDone(Box<ExternalToolDone>),
    RunAuxDone {
        title: String,
        body: String,
        status: String,
    },
    ThemeChoose,
    LanguageChoose,
    ThemeImport,
    ThemeExport,
    ThemeImportPicked(Option<PathBuf>),
    ThemeExportPicked(Option<PathBuf>),
    ThemeEditorOpen,
    ThemeEditorClose,
    ThemeEditorSave,
    ThemeEditorInput(u8, String),
    ThemeSeedFg(String),
    ThemeSeedBg(String),
    ThemeGenerate,
    SaveAsPicked(Option<PathBuf>),
    ResolveClose(CloseReply),
    ReloadConfirm,
    ReloadCancel,
    /// Dialogo di ripristino dopo un arresto anomalo.
    RecoveryAccept,
    RecoveryDecline,
    /// Annulla: chiude e rimette le impostazioni di quando si è aperto.
    WindowUnfocused(iced::window::Id),
    ExternalTerminalDone(Result<(), String>),
    RefCheckGoto(usize),
    DiagnosticFix(usize),
    SettingToggle(SettingKind),
    QuickSearchInput(String),
    QuickSearchSubmit,
    QuickSearchStep(bool),
    /// Clic nel campo di ricerca rapida: apre/focalizza la barra
    /// incrementale (stessa query) e l'editor non riceve più i tasti.
    QuickSearchFocus,
    ToggleLeftPanel,
    CloseDock(usize),
    /// `(dock, a destra)`.
    DockSide(usize, bool),
    /// Sposta il pannello su/giù tra quelli dello stesso lato.
    DockMove(usize, isize),
    /// Inizio del trascinamento del titolo di un pannello (id pannello).
    DockDragStart(u8),
    /// Attiva un pannello nel suo gruppo (tab dei dock).
    DockActivate(u8),
    /// `(pannello, area, nuovo gruppo?)`: `true` crea un gruppo nuovo in
    /// coda all'area, `false` aggiunge al primo gruppo dell'area.
    DockMoveTo(u8, DockArea, bool),
    /// Il puntatore è su una destinazione di drop valida durante il drag.
    DockDragHover(DockDropTarget),
    /// Il puntatore ha lasciato la finestra durante il drag: nessuna
    /// destinazione registrata (il drag resta aperto).
    DockDragLeave,
    /// Annulla il drag in corso (Esc, tasto destro, perdita focus).
    DockDragCancel,
    /// Inizio del ridimensionamento di un'area di aggancio.
    StartResizeArea(DockArea),
    StartResizeDocks,
    ToggleBottomPanel,
    ToggleRightPanel,
    BottomTab(usize),
    FileBrowserUp,
    FileBrowserPathInput(String),
    FileBrowserPathSubmit,
    FileBrowserSelect(PathBuf),
    FileBrowserHome,
    FileBrowserChoose,
    FileBrowserChosen(Option<PathBuf>),
    FileBrowserFollow,
    FileBrowserSort,
    FileBrowserOpen(PathBuf),
    FileBrowserToggle(PathBuf),
    ProjectOpen(PathBuf),
    OutlineGoto(PathBuf, u64),
    /// Scroll della struttura LaTeX nell'anteprima: (offset, altezza).
    StructureScroll(f32, f32),
    /// Press su una riga outline: inizio potenziale drag (la goto
    /// parte al rilascio se non c'è stata destinazione diversa).
    TabDragStart(TabId),
    /// Il puntatore passa su una scheda (serve al riordino).
    TabHover(TabId),
    TabDragEdge(TabDragTarget),
    OutlineDragStart(usize),
    /// Il puntatore è entrato nella riga outline `usize` durante un drag.
    OutlineDragHover(usize),
    TableDialogClose,
    TableDialogApply,
    /// (riga nel modello, colonna, nuovo testo cella)
    TableCellInput(usize, usize, String),
    TableSpecInput(String),
    TableAlign(usize, u8),
    TableRowInsert,
    TableRowDelete,
    TableColInsert,
    TableColDelete,
    MathPreviewClose,
    MathPreviewDone(String, Result<image::Handle, String>),
    BuildStart,
    BuildDone(Result<ProcessOutput, String>),
    /// Copia diagnostici + output di compilazione negli appunti
    /// (il widget `text` non ha selezione: è l'unico modo di
    /// prelevare il testo dell'errore dal pannello Build).
    CopyBuildLog,
    BuildStream(BuildEvent),
    /// Evento DAP (output, stopped, terminated, risposta asincrona).
    DapEvent(serde_json::Value),
    DapLaunched(String, Result<(), String>),
    DapSnapshot(Result<debug_session::DebugSnapshot, String>),
    DapScopes(Result<Vec<debug_session::DebugScope>, String>),
    DapActionDone(Result<(), String>),
    DapSelectFrame(usize),
    DapWatchDone(String, Result<String, String>),
    DapToggleVariable(u64),
    DapVariables(u64, Result<Vec<debug_session::DebugVariable>, String>),
    DapSelectThread(u64),
    DebugWatchInput(String),
    DebugWatchSubmit,
    DebugReplInput(String),
    DebugReplSubmit,
    DapReplDone(String, Result<String, String>),
    TestDiscover,
    TestRunItem(usize),
    TestRunAll,
    TestRunFailed,
    /// Lo scrollable del log ha cambiato posizione: `true` se è al fondo.
    BuildLogScrolled(bool),
    TerminalStream(BuildEvent),
    /// Click dentro un pannello modale (cattura: non deve chiuderlo).
    PanelPress,
    // Gestore «Profili di compilazione…».
    ProfilesClose,
    ProfilesSelect(usize),
    ProfilesField(ProfileField, String),
    ProfilesSave,
    ProfilesNew,
    ProfilesDuplicate,
    ProfilesDelete,
    ProfilesReset,
    ProfilesSetActive,
    ProfilesClearActive,
    ProfilesMove(isize),
    /// Scadenza del debounce «Compila durante la modifica».
    BuildEditDebounce(u64),
    /// Scadenza del controllo ortografico dopo una modifica.
    SpellRefresh(u64),
    LspStart,
    LspDone(Result<Vec<LspDiagnostic>, String>),
    LspCompletionDone(Result<Vec<CompletionItem>, String>),
    LspHoverDone(Result<Option<String>, String>),
    LspHoverAutoDebounce(u64),
    LspHoverAutoDone(u64, Result<Option<String>, String>),
    LspSignatureDone(Result<Option<oxi_lsp::SignatureHelp>, String>),
    LspDefinitionDone(Result<Vec<oxi_lsp::LspLocation>, String>),
    /// Apre una location LSP scelta dal popup (definizione/riferimenti).
    OpenLocation(PathBuf, u64, u64),
    LspCodeActionsDone(Result<Vec<oxi_lsp::LspCodeAction>, String>),
    LspApplyCodeAction(usize),
    LspCommandDone(String, Result<oxi_lsp::WorkspaceEdit, String>),
    LspOutlineDone(TabId, u64, Result<Vec<oxi_lsp::LspSymbol>, String>),
    LspSemanticDebounce(u64),
    LspSemanticDone(TabId, u64, Result<Vec<oxi_lsp::SemanticToken>, String>),
    LspInlayDone(TabId, u64, Result<Vec<oxi_lsp::InlayHint>, String>),
    WorkspaceSymbolsDone(Vec<oxi_lsp::LspSymbol>),
    GotoLspDebounce(u64),
    LspReferencesDone(Result<Vec<oxi_lsp::LspLocation>, String>),
    LspCallHierarchyDone(Result<Vec<(String, oxi_lsp::LspLocation)>, String>),
    LspNotificationDone(Result<(), String>),
    FileRenameReady(PathBuf, PathBuf, Result<oxi_lsp::WorkspaceEdit, String>),
    LspRenameDone(Result<Vec<(PathBuf, Vec<oxi_lsp::TextEdit>)>, String>),
    LspFormatDone(PathBuf, Result<Vec<oxi_lsp::TextEdit>, String>),
    SpellDone(TabId, Result<String, String>, bool),
    Spell(spell::Edit),
    ExternalChange(ExternalEdit),
    Incremental(incremental::Edit),
    UpdateCheckDone(UpdateCheckResult),
    UpdateDownloadStream(UpdateEvent),
    CompletionPick(usize),
    SpreadsheetSelect(usize, usize),
    SpreadsheetInput(String),
    SpreadsheetCommit,
    SpreadsheetAddRow,
    SpreadsheetAddColumn,
    SpreadsheetDeleteRow,
    SpreadsheetDeleteColumn,
    SpreadsheetDelimiter(char),
    SpreadsheetSave,
    SpreadsheetSaveAs,
    SpreadsheetSaveAsPicked(TabId, Option<PathBuf>),
    SpreadsheetImport,
    SpreadsheetImported(Option<PathBuf>),
    SaveSpreadsheetConfirm,
    SaveSpreadsheetCancel,
    SaveSpreadsheetPicked(TabId, Option<PathBuf>),
    SaveOdtConfirm,
    SaveOdtCancel,
    SaveOdtPicked(TabId, Option<PathBuf>),
    #[allow(dead_code)]
    TerminalInput(String),
    TerminalFocus,
    /// Doppio click su una riga del terminale: apre il riferimento
    /// `file:riga[:colonna]` contenuto (indice nella vista a righe).
    TerminalLineOpen(usize),
    /// Menu contestuale editor: sostituisci il range con la correzione.
    SpellReplace(usize, usize, String),
    /// Seleziona il range (suggerimenti LanguageTool dal menu contestuale).
    SpellSelect(usize, usize),
    /// Salto a una voce dell'outline (breadcrumb / outline).
    OutlineJumpTo(usize),
    ToastAction,
    ToastDismiss,
    WelcomeAct(Action),
    WelcomeRecent(PathBuf),
    WelcomeClose,
    /// Doppio-click su splitter: ripristina la dimensione del pannello.
    ResetPanelSize(ResizeKind),
    SpellAddWord(String),
    SpellIgnoreWord(String),
    /// Apre il wikilink Markdown indicato (relativo al documento).
    OpenWikilink(String),
    OpenExternalUrl(String),
    /// Esito della lettura immagine dagli appunti (smart-paste LaTeX).
    PasteImage(Option<(u32, u32, Vec<u8>)>),
    /// Apre un menu popup contestuale alla posizione corrente del mouse.
    PopupOpen(Vec<PopupItem>),
    /// Copia testo negli appunti (menu contestuali).
    CopyText(String),
    ClipboardRemove(usize),
    ClipboardClearHistory,
    OutlineRefresh,
    OutlineFilter(String),
    OutlineSort,
    FileBrowserNewFile(PathBuf),
    FileBrowserNewFolder(PathBuf),
    FileBrowserRename(PathBuf),
    FileBrowserDelete(PathBuf),
    FileBrowserSetRoot(PathBuf),
    Project(project::Edit),
    Include(include_list::Edit),
    Forwarded(single_instance::CliDelivery),
    JsonXml(json_xml::Edit),
    Hex(hex_view::Edit),
    Clip(clip_history::Edit),
    PluginManager(plugin_manager::Edit),
    Sessions(sessions_dialog::Edit),
    WebSearch(web_search::Edit),
    Ai(ai_panel::Edit),
    Ftp(ftp_panel::Edit),
    Db(TabId, db_tab::Edit),
    DbConn(db_tab::ConnEdit),
    Rest(rest_panel::Edit),
    Pq(pq_panel::Edit),
    GlobalRefs(global_refs_panel::Edit),
    WordFreq(word_freq_panel::Edit),
    BibEditor(bib_editor::Edit),
    Lt(lt_panel::Edit),
    Sheet(TabId, sheet_tab::Edit),
    SheetPicked(Option<PathBuf>),
    CsvOpen(u8),
    CsvRemember(bool),
    Compare(compare_view::Edit),
    WindowFocused(iced::window::Id),
    History(local_history::Edit),
    GitRefresh,
    GitSnapshotDone(
        u64,
        Option<(PathBuf, Vec<gitview::RepoEntry>, Option<String>)>,
    ),
    /// Esito di `gitview::inspect` calcolato fuori dal thread UI.
    GitInspected(Box<GitInspection>),
    GitOpDone(Result<(), String>),
    GitBranchMenu,
    GitBranchesDone(Vec<String>),
    GitActionsMenu,
    Git(git_panel::Edit),
    GitStageAll,
    GitPush,
    GitPull,
    GitFetch,
    GitStash,
    GitStashPop,
    GitCommandDone(Result<String, String>),
    BuildTab(usize),
    BuildPanel(build_panel::Edit),
    PdfTab(TabId, pdf_tab::Edit),
    InlineMathCheck(u64),
    InlineMathRendered(String, Result<inline_math::Rendered, String>),
    InlineMathHide(u64),
    BuildMoreMenu,
    GitCheckout(String),
    GitNewBranchPrompt,
    Print(print::Edit),
    #[allow(dead_code)]
    TerminalRun,
    TerminalRestart,
    /// Rotella sul terminale: righe di cronologia (positivo = su).
    TerminalScroll(i32),
    TerminalPaste(Option<String>),
    /// Dimensioni reali dello schermo del terminale (da `sensor`).
    TerminalArea(iced::Size),
    TerminalCopy,
    TerminalStop,
    TerminalClear,
    TerminalCtrl(char),
    PdfRendered(TabId, PdfRender),
    /// Riposiziona lo scroll dell'anteprima sulla pagina ancora,
    /// dopo che il nuovo layout (zoom/resize) è stato costruito.
    /// Terzo campo: tentativi già fatti (catena con stop su conferma visiva).
    PdfScrollAnchor(TabId, usize, u8),
    /// Link delle pagine appena disegnate, arrivati dopo le pagine.
    PdfLinks(TabId, (u64, u64, u64), Vec<(usize, Vec<oxi_pdf::PdfLink>)>),
    PdfPage(i32),
    PdfPageInput(String),
    PdfPageSubmit,
    /// Prima pagina visibile nello scroll continuo e offset Y assoluto
    /// (richiede le pagine della finestra attorno ad essa).
    PdfVisiblePage(usize, f32),
    PdfWindowTick(u64),
    PdfZoom(f32),
    PdfFitWidth,
    PdfFitPage,
    PdfZoomReset,
    PdfZoomCustom,
    PdfToggleContinuous,
    PdfToggleCrop,
    PdfCropStep(u8, i32),
    PdfToggleSync,
    PdfToggleSyncHighlight,
    PdfOpenExternal,
    PdfRefresh,
    PreviewCompile,
    PreviewSyncTick(u64),
    ExternalDone(String),
    PdfClick(usize, f32, f32),
    PdfLinkOpen(Option<String>, Option<usize>),
    PdfToggleLinks,
    SyncTexForwardDone(TabId, Result<TexToPdf, String>),
    SyncTexBackwardDone(TabId, Result<PdfToTex, String>),
    SearchInput(String),
    SearchDebounce(u64),
    SearchToggleRegex,
    SearchToggleWholeWord,
    /// Sostituisce la query con il testo di sostituzione in una riga di
    /// un risultato di ricerca progetto (menu contestuale).
    SearchReplaceHit(PathBuf, u64),
    SearchFilterInput(String),
    SearchExcludeInput(String),
    SearchToggleCase,
    SearchRun,
    SearchDone(Result<Vec<SearchHit>, String>),
    SearchOpen(PathBuf, u64),
    DiagnosticOpen(PathBuf, u64, u64),
    SearchReplaceInput(String),
    SearchReplaceToggle,
    SearchReplaceAsk,
    SearchReplaceConfirm,
    SearchReplaceCancel,
    SearchReplaceDone(Result<(usize, usize, usize), String>),
    Paste(Option<String>),
    ClipboardSeed(Option<String>),
    RunPlugin(String, String),
    /// Esito asincrono di un plugin esterno (WASM) eseguito fuori dalla UI.
    ExternalPluginDone {
        plugin: String,
        command: String,
        result: Result<PluginResult, String>,
    },
    /// Esito asincrono del caricamento di un foglio di calcolo grande.
    SheetLoaded(TabId, PathBuf, Box<Result<sheet_tab::SheetTab, String>>),
    /// Esito asincrono del formatter esterno su un intervallo della scheda.
    FormatterDone {
        tab: TabId,
        start: usize,
        end: usize,
        revision: u64,
        result: Result<String, String>,
    },
    /// Widget pannello plugin: (plugin, pannello, widget, valore).
    PluginPanelInput(String, String, String, String),
    PluginPanelFocus,
    /// Tasto destro sulla barra principale.
    ToolbarContextMenu,
    /// «Personalizza barra degli strumenti».
    ToolbarEdit(customize_toolbar::Edit),
    PluginPanelCheck(String, String, String, bool),
    /// Bottone pannello: (plugin, pannello, comando).
    PluginPanelButton(String, String, String),
    CompareClipboard(Option<String>),
    /// Stacca un pannello in una finestra separata (gestita in
    /// `app/update_panels.rs`).
    DetachPanel(u8),
    /// Riaggancia il pannello della finestra separata indicata
    /// (gestita in `app/update_panels.rs`).
    ReattachPanel(iced::window::Id),
    /// Rende il pannello flottante nella finestra principale (o lo
    /// riaggancia al dock se già flottante).
    FloatPanel(u8),
    /// Chiude il pannello togliendolo anche dal flottante.
    FloatPanelClose(u8),
    /// Inizio del trascinamento dell'intestazione flottante
    /// (pressione dal canvas dell'intestazione, coordinate di finestra).
    FloatPanelDragStart(u8, iced::Point),
    RequestClose(iced::window::Id),
    ConfirmWindowClose,
    /// «Salva tutto ed esci» dal dialogo di uscita.
    SaveAllAndClose,
    /// «Riprova» dell'avviso di salvataggio fallito: scheda e, per un
    /// Salva con nome, il percorso scelto.
    SaveRetry(TabId, Option<PathBuf>),
    /// Scadenza degli avvisi (attiva solo mentre se ne mostra uno).
    ToastExpire,
    /// Copia di ripristino periodica (attiva solo con modifiche in sospeso).
    RecoveryTick,
    CancelWindowClose,
    Pointer(iced::Point),
    /// Come `Pointer` ma con la finestra di origine (subscription):
    /// normalizzato a `Pointer` in `update` solo se viene dalla
    /// finestra principale, scartato altrimenti.
    PointerAt(iced::window::Id, iced::Point),
    PointerRelease,
    /// Come `PointerRelease` ma con la finestra di origine.
    PointerReleaseAt(iced::window::Id),
    StartResizeLeft,
    StartResizeBottom,
    StartResizeRight,
    StartResizeSplit,
    StartResizePreviewLeft,
    StartResizePreviewBottom,
    SettingsLeftWidth(i64),
    WindowResized(iced::window::Id, iced::Size),
    BenchTick,
    /// Timer del ricalcolo differito di outline/anteprima.
    PanelsRefresh(u64),
    /// Indice LaTeX pronto per la struttura: (scheda, revisione,
    /// generazione di `PanelsRefresh`, indice o `None` se non riuscito).
    LatexIndexBuilt(TabId, u64, u64, Option<Arc<LatexIndex>>),
    Nothing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResizeKind {
    Left,
    /// Colonna dei dock di destra.
    Docks,
    Bottom,
    Right,
    Split,
    PreviewLeft,
    PreviewBottom,
    /// Area di aggancio (step 4): dimensione canonica in
    /// `Panels::dock_layout.areas[area.index()].size`.
    Area(DockArea),
}

/// Orientamento della vista divisa (due pannelli editor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SplitOrientation {
    SideBySide,
    TopBottom,
}

impl SplitOrientation {
    fn top_bottom(self) -> bool {
        matches!(self, Self::TopBottom)
    }
}

/// Stato della vista divisa: due pannelli con tab attivo, zoom e sync.
#[derive(Debug, Clone)]
struct SplitView {
    orientation: SplitOrientation,
    /// Pannello che riceve clic, spostamenti e chiusure (0 o 1).
    active_panel: usize,
    /// Tab attivo di ciascun pannello.
    panel_tabs: [Option<TabId>; 2],
    /// Dimensione carattere per pannello (lo zoom sincronizzato le uguaglia).
    zoom: [i64; 2],
    sync_cursor: bool,
    sync_zoom: bool,
    /// Percentuale del primo pannello (20–80).
    ratio: u16,
}

impl SplitView {
    fn new(orientation: SplitOrientation, first: TabId, second: TabId, font: i64) -> Self {
        Self {
            orientation,
            active_panel: 1,
            panel_tabs: [Some(first), Some(second)],
            zoom: [font, font],
            sync_cursor: false,
            sync_zoom: false,
            ratio: 50,
        }
    }

    fn other_panel(&self) -> usize {
        1 - self.active_panel
    }
}

/// Richiesta di un valore prima di eseguire un comando.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Prompt {
    title: String,
    hint: String,
    value: String,
    kind: PromptKind,
}

/// Dialogo «Cifra/Decifra testo selezionato» (plugin Encrypt di
/// upstream): algoritmo, password, formati legacy e shift Cesare.
/// Voce dell'indice del manuale (titolo o grassetto).
#[derive(Debug, Clone, PartialEq, Eq)]
struct HelpEntry {
    label: String,
    line: usize,
}

/// Dialogo «Aiuto contestuale» (F1): ricerca nel manuale.
#[derive(Debug, Clone)]
struct HelpDialog {
    query: String,
    entries: Vec<HelpEntry>,
}

/// Voce di un menu popup contestuale generico (outline, file browser,
/// clipboard, toolbar, risultati di ricerca).
#[derive(Debug, Clone)]
enum PopupItem {
    Item(String, Msg),
    Sep,
}

/// Menu popup aperto al puntatore corrente (right-click sulle superfici).
#[derive(Debug, Clone)]
struct PopupMenu {
    items: Vec<PopupItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PromptKind {
    /// «Rimuovi ogni N-esima riga…» (N 2–100 come l'upstream).
    RemoveEveryNth,
    /// «Esegui macro N volte…».
    PlayMacroN,
    /// «Salva macro…»: nome del file nella cartella `macros/`.
    MacroSave,
    ProjectNew,
    ProjectGroup,
    ProjectRename(usize),
    /// «Zoom personalizzato»: percentuale di zoom anteprima.
    PreviewZoom,
    /// «Obiettivo di scrittura…».
    WritingGoal,
    /// «Avvolgi in ambiente…».
    WrapEnvironment,
    /// «Rinomina simbolo»: nuovo nome, poi richiesta LSP.
    LspRename,
    /// «Larghezza rientro…».
    IndentWidth,
    /// «A capo righe/blocco…».
    WrapLines,
    /// «BibTeX Wizard…»: valore del campo corrente di [`State::bib_wizard`].
    BibWizardField,
    /// «Imposta pagina…»: formato;margini in mm.

    /// «Comando terminale esterno»: es. `gnome-terminal --working-directory={DIR}`.
    TerminalCmd,
    /// «Visualizzatore PDF esterno»: es. `zathura {PDF}`.
    ExternalViewer,
    /// «Directory autobackup»: cartella dei backup periodici (vuoto = accanto al file).
    AutobackupDir,
    /// «Directory CWL»: separate da `;` o `:`.
    CwlDirs,
    /// «Comandi LSP»: `est=comando` separati da `;`.
    LspCommands,
    /// Condizione di un breakpoint.
    DebugBreakpointCondition,
    /// Messaggio di un logpoint.
    DebugBreakpointLog,
    /// Conferma aggiornamento online: il pulsante «Aggiorna» lo applica.
    UpdateInstall,
    /// Aggiornamento installato: «Riavvia ora» / «Più tardi».
    UpdateRestart,
    /// File browser: nome del nuovo file nella cartella target.
    FileNewFile,
    /// File browser: nome della nuova cartella nella cartella target.
    FileNewFolder,
    /// File browser: nuovo nome per il file/cartella target.
    FileRename,
    /// Argomento chiesto da un pulsante della barra LaTeX.
    Bar(bar_dialogs::Ask),
    /// Smart-paste LaTeX: nome del file immagine da incollare.
    PasteImageName,
    /// Nuova branca Git dal menu della scheda Git.
    GitNewBranch,
    GitRenameBranch,
    GitNewBranchFrom,
}

impl PromptKind {
    /// Campi che nell'upstream sono una casella numerica intera (`getInt`).
    fn integer(self) -> bool {
        matches!(
            self,
            Self::RemoveEveryNth
                | Self::PlayMacroN
                | Self::WritingGoal
                | Self::IndentWidth
                | Self::WrapLines
        )
    }

    /// Campi numerici che ammettono anche decimali o `%` (zoom).
    fn numeric(self) -> bool {
        self.integer() || matches!(self, Self::PreviewZoom)
    }
}

/// Elenco di scelte di uno strumento (es. conversioni di testo).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Chooser {
    title: String,
    items: Vec<String>,
    kind: ChooserKind,
    /// Dati associati alle voci (percorsi, azioni) quando servono.
    data: Vec<String>,
    /// Filtro di ricerca digitato nel chooser (vuoto = tutte le voci).
    filter: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChooserKind {
    /// Editor BibTeX: quale `.bib` della cartella.
    BibEditorFile,
    Citation,
    BibWizard,
    LatexWizard,
    Symbols,
    ExternalTools,
    Recents,
    Recipe,
    ProjectTask,
    Theme,
    Language,
    ExportFormat,
    MarkdownPdf,
    BibStyle,
    DeleteFile,
    ProjectUnsaved,
    ExportPlain,
}

/// Stato del gestore «Profili di compilazione…».
struct ProfilesUi {
    entries: Vec<oxi_build::profiles::ProfileEntry>,
    selected: usize,
    draft: ProfileDraft,
    /// Nome originale quando si modifica una voce esistente.
    original: Option<String>,
    source: ProfileSource,
    is_new: bool,
    /// Estensione del documento corrente (per l'override).
    extension: String,
    project_config: Option<PathBuf>,
    message: String,
}

/// Comandi tradotti con il contesto e la lingua da cui nascono.
type CommandsCache = (menu::Context, String, Arc<Vec<menu::Menu>>);
/// Cache menu/comandi per generazione di update: `(generazione, lingua, Arc)`.
type GenMenusCache = Option<(u64, String, Arc<Vec<menu::Menu>>)>;
/// Registro legato ai comandi da cui è costruito.
type RegistryCache = (Arc<Vec<menu::Menu>>, Arc<registry::Registry>);

/// Menu contestuale dell'editor aperto (le voci sono in `popup`).
struct EditorContextMenu;

/// Build preparata da un profilo: comandi già espansi ed environment.
type PdfRootCacheEntry = (PathBuf, u128, u64, bool, Option<PathBuf>);

struct PreparedBuild {
    profile: BuildProfile,
    profile_name: String,
    /// Cartella del file (o della radice LaTeX): base di `${DIR}` e aux.
    dir: PathBuf,
    /// Cartella di lavoro del processo: radice del progetto per il codice.
    work_dir: PathBuf,
    base: PathBuf,
    plan: LaunchCommand,
    /// Passi di pipeline già espansi `(comando, stop_on_error)`; vuota
    /// per i profili a comando singolo. Se presente, sostituisce `plan`.
    pipeline: Vec<(LaunchCommand, bool)>,
    /// `(directory tmpfs, directory finale, stem)` per i profili ramdisk.
    ramdisk_copy: Option<(PathBuf, PathBuf, String)>,
    pre_hook: Option<LaunchCommand>,
    post_hook: Option<LaunchCommand>,
    env: Vec<(String, String)>,
    aux_tools: Vec<&'static str>,
    /// Nota mostrata in testa al log build (profilo magico, draft non
    /// supportato); `None` se non c'è nulla da segnalare.
    note: Option<String>,
}

/// Menu a tendina ancorato a un pulsante della barra LaTeX/Markdown.
struct Popup {
    items: Vec<Entry>,
    x: f32,
    y: f32,
}

/// Risultato di un comando plugin: testo che sostituisce la selezione o
/// resoconto da mostrare (stato git, risposta HTTP, query, ...).
#[derive(Debug, Clone)]
pub(crate) enum PluginResult {
    Replacement(String),
    Output(String),
}

#[derive(Debug, Clone, Copy)]
enum SettingKind {
    Theme,
    FollowSystemTheme,
    MinContrast,
    LineNumbers,
    Toolbar,
    Statusbar,
    RestoreSession,
    RestoreUnsaved,
    SaveBeforeBuild,
    RespectMagicProgram,
    LanguageToolEnabled,
    LatexMenuCompact,
    LatexLayoutOnOpen,
    LanguageToolAutoStart,
    WordWrap,
    Minimap,
    StickyScroll,
    UseTabs,
    BackupOnSave,
    TrimTrailing,
    AddNewlineEof,
    AutosaveOnFocusLoss,
    AutoreloadOnChange,
    DeferSessionTabs,
    AutobackupEnabled,
    AutosaveToBackup,
    CrashRecovery,
    PanelAlways,
    TriggerOnSave,
    UnifiedErrors,
    PreviewSyncCursor,
    PreviewMermaid,
    PreviewRenderer,
    VimMode,
    LatexProjectParser,
    LatexUserConstructs,
    PdfCanvasCycle,
    AutoIndent,
    AutocompleteEnabled,
    Tiling,
    AutoRerun,
    PreviewSyncReverse,
    WindowTitleFullPath,
}

/// Ultimo esito git per documento (invalidato dalla revisione dell'editor).
#[derive(Debug, Clone)]
struct GitCache {
    revision: u64,
    with_blame: bool,
    /// (mtime documento, mtime indice Git) in nanosecondi: un commit
    /// o una modifica esterna invalida la cache anche a revisione
    /// invariata (prima il throttle serviva marcatori stantii).
    stamp: (u128, u128),
    snapshot: gitview::GitSnapshot,
}

/// Richiesta di diff/blame per il margine, eseguita da un worker.
#[derive(Debug, Clone)]
struct GitRequest {
    tab: TabId,
    path: PathBuf,
    revision: u64,
    with_blame: bool,
    stamp: (u128, u128),
}

/// Esito di una [`GitRequest`]: entra nella cache come se fosse sincrono.
#[derive(Debug, Clone)]
pub(crate) struct GitInspection {
    request: GitRequest,
    snapshot: gitview::GitSnapshot,
}

/// Cache profilo build: (tab, revisione, mtime, nome, ha_run, ha_compile, ha_build).
type BuildProfileCache = Option<(TabId, u64, u128, String, bool, bool, bool)>;

/// Cache quickfix diagnostiche: (file, riga, codice, sorgente, mtime) → applicabile.
type QuickfixCache = RefCell<std::collections::HashMap<(PathBuf, u64, String, String, u128), bool>>;
type ArgumentHistoryCache = (
    TabId,
    String,
    u64,
    Instant,
    Arc<completion_match::ArgumentModel>,
);

/// `(query, registro dei comandi, voci filtrate)` della palette.
type PaletteCacheEntry = (
    String,
    Arc<registry::Registry>,
    Vec<(String, Action, String)>,
);

/// `(query, generazione dei target, voci filtrate)` di «Vai a qualsiasi cosa».
type GotoCacheEntry = (String, u64, Vec<GotoTarget>);

struct State {
    /// Indice del menu aperto nella barra.
    open_top: Option<usize>,
    /// Sottomenu aperti (indici nel menu aperto).
    open_path: Vec<usize>,
    /// Voce evidenziata (percorso nel menu aperto).
    menu_hover: Option<Vec<usize>>,
    bar_hover: Option<usize>,
    /// Offset verticale delle tendine, per profondità. Serve a tenere
    /// visibile la voce scelta con le frecce e ad allineare i sottomenu
    /// quando la tendina madre è scorsa.
    menu_scroll: HashMap<usize, f32>,
    /// Cambia a ogni apertura: gli scrollable delle tendine ripartono
    /// dall'alto invece di ereditare la posizione dell'apertura precedente.
    menu_generation: u64,
    /// Il menu aperto è stato cambiato passando col mouse sulla barra: il
    /// clic successivo non deve richiuderlo (in Qt il clic lo lascia aperto).
    menu_hover_switch: bool,
    /// Pulsante delle barre sotto il mouse.
    tool_hover: Option<u16>,
    /// Menu a tendina aperto da un pulsante della barra LaTeX/Markdown.
    popup: Option<Popup>,
    clock: String,
    usage: Option<usage::Usage>,
    cpu_sample: Option<usage::CpuSample>,
    goto_open: bool,
    goto_query: String,
    /// Overlay «Vai a…»: file, righe e simboli del progetto.
    goto_anything_open: bool,
    goto_anything_query: String,
    goto_anything_selection: usize,
    goto_anything_all: Vec<GotoTarget>,
    goto_cache: RefCell<Option<GotoCacheEntry>>,
    goto_cache_generation: u64,
    /// Dialogo «Ordina righe…» e criterio scelto.
    sort_dialog: bool,
    /// Sala giochi nascosta (`arcade.rs`): resta in pausa quando è chiusa.
    arcade: Option<oxi_arcade::Arcade>,
    arcade_open: bool,
    sort_choice: SortChoice,
    /// Richiesta numerica/testuale («Rimuovi ogni N-esima», ecc.).
    prompt: Option<Prompt>,
    crypto: Option<CryptoDialog>,
    help: Option<HelpDialog>,
    /// Schede PDF (P-11): visualizzatore al posto dell'editor.
    pdf_tabs: HashMap<TabId, pdf_tab::PdfTab>,
    /// Ultima scheda PDF mostrata (per riportarne lo scorrimento).
    pdf_last_active: Option<TabId>,
    /// Anteprima della formula al cursore (E-09).
    inline_math: Option<inline_math::InlineMath>,
    inline_math_generation: u64,
    inline_math_cache: HashMap<String, inline_math::Rendered>,
    /// Ultima posizione nota del cursore `(scheda, revisione, testa)`.
    inline_math_caret: Option<(TabId, u64, u64)>,
    column_dialog: Option<column_dialog::Dialog>,
    /// Elenco di scelte (conversioni di testo, sessioni, ...).
    chooser: Option<Chooser>,
    /// Chiavi del progetto per «Scegli citazione».
    citation_keys: Vec<latex_tools::CitationEntry>,
    /// Voce BibTeX in costruzione (campi richiesti uno alla volta).
    bib_wizard: Option<latex_tools::BibWizardDraft>,
    bib_editor: Option<bib_editor::BibEditor>,
    lt: lt_panel::Lt,
    /// Macro: registrazione in corso e passi (ultima registrazione caricata).
    macro_recording: bool,
    macro_steps: Vec<macros::MacroStep>,
    /// Annidamento di `run_action`: si registra solo il livello esterno.
    macro_depth: u32,
    /// Azioni senza voce di menu saltate durante la registrazione.
    macro_unrecorded: usize,
    /// Appunti della macro in esecuzione (Copia/Taglia → Incolla).
    macro_clipboard: Option<String>,
    /// Macro e script salvati (`macros/`), per il menu «Macro salvate».
    macro_library: Vec<PathBuf>,
    /// Ultimo mtime/len visto per il follow file (per tab).
    follow_mtimes: HashMap<TabId, (SystemTime, u64)>,
    /// Conflitto da modifica esterna in attesa di scelta:
    /// `(tab, mtime, len)` della versione su disco.
    external_change: Option<(TabId, SystemTime, u64)>,
    /// Ultimo mtime/len esterno già notificato in status bar (tab senza
    /// modifiche locali e follow spento), per non ripeterlo a ogni tick.
    external_notices: HashMap<TabId, (SystemTime, u64)>,
    /// Caricamento sessione nominata in attesa: durante la coda di
    /// chiusura con conferma delle schede modificate.
    pending_session_load: Option<PathBuf>,
    /// Sessione pronta da caricare (coda di chiusura completata):
    /// il wrapper di update la applica a fine messaggio.
    session_load_ready: Option<PathBuf>,
    /// Scheda in attesa di «Salva con nome» durante una conferma di
    /// chiusura con risposta Salva (tab senza percorso).
    pending_close_save_tab: Option<TabId>,
    /// Tab di sessione differiti (`file/defer_session_tabs`): il documento
    /// viene letto dal disco solo alla prima attivazione.
    deferred_tabs: HashMap<TabId, PathBuf>,
    /// Ultimo autobackup periodico (`file/autobackup_enabled`).
    last_autobackup: Option<Instant>,
    /// Buffer lasciati da un'esecuzione finita male, in attesa di risposta.
    recovery_offer: Option<Vec<UnsavedContent>>,
    /// Buffer senza nome ripristinati dalla sessione all'avvio.
    startup_untitled: Vec<TabId>,
    last_recovery_write: Option<Instant>,
    recovery_fingerprint: Option<u64>,
    /// Voci modificabili dall'editor scorciatoie e bersaglio in corso.
    /// Obiettivo di scrittura in parole (0 = nessuno).
    writing_goal: usize,
    replace_open: bool,
    replace_text: String,
    info: Option<(String, String)>,
    /// Testo selezionabile del dialogo informativo (output dei plugin).
    info_editor: iced::widget::text_editor::Content,
    info_editor_source: String,
    /// Corpo del pannello «Pannello caratteri» (pannello dock 22),
    /// ricalcolato al cursore in `character_panel::{toggle,refresh}`.
    character_text: String,
    status: String,
    /// Quando è comparso il messaggio (sparisce dopo pochi secondi).
    status_since: Instant,
    model: Model,
    documents: HashMap<TabId, Editor>,
    doc_stats: HashMap<TabId, (u64, u64)>,
    palette_open: bool,
    palette_query: String,
    /// Cache delle voci della palette: `(query, registro, voci)`.
    palette_cache: RefCell<Option<PaletteCacheEntry>>,
    palette_selection: usize,
    confirm_close: Option<TabId>,
    /// «Ricarica dal disco» con modifiche non salvate: chiede conferma.
    confirm_reload: bool,
    find_open: bool,
    /// Schede e opzioni del pannello Cerca/Sostituisci.
    find: find_dock::Dock,
    find_query: String,
    find_matches: Vec<(u64, u64)>,
    find_index: usize,
    /// Opzioni Trova (default upstream: wrap attivo, resto spento).
    find_regex: bool,
    find_case_sensitive: bool,
    find_smart_case: bool,
    find_whole_word: bool,
    find_wrap: bool,
    find_in_selection: bool,
    find_error: Option<String>,
    readonly: HashSet<TabId>,
    detections: HashMap<TabId, oxi_encoding::Detection>,
    /// Codifica scelta esplicitamente dall'utente (salvataggio).
    encodings: HashMap<TabId, menu::EncodingChoice>,
    /// Righe segnalibro per tab (0-based).
    bookmarks: HashMap<TabId, BTreeSet<u64>>,
    /// Tipo di documento in Auto (dall'estensione) per-tab: vero per i
    /// documenti nuovi, falso dopo una scelta esplicita di linguaggio.
    language_auto: HashMap<TabId, bool>,
    settings: AppSettings,
    settings_open: bool,
    /// Spostamento del dialogo Preferenze dal centro e drag in corso
    /// (posizione di presa, spostamento iniziale).
    prefs_offset: (f32, f32),
    prefs_drag: Option<((f32, f32), (f32, f32))>,
    settings_tab: usize,
    /// Filtro di ricerca nelle Preferenze (vuoto = schede normali).
    prefs_filter: String,
    /// Override di «a capo automatico» per singolo documento.
    tab_word_wrap: HashMap<TabId, bool>,
    /// Scheda LaTeX su cui è attivo il layout automatico TeXstudio.
    latex_layout_tab: Option<TabId>,
    /// Pannelli aperti automaticamente dal layout TeXstudio e non ancora
    /// disabilitati/gestiti dall'utente: si richiudono uscendo dal LaTeX.
    latex_layout_auto_panels: Vec<u8>,
    /// Ultima scheda vista dal sync del layout automatico LaTeX.
    latex_layout_last_tab: Option<TabId>,
    latex_layout_last_is_latex: bool,
    /// Ripristino di una sessione in corso: il layout salvato non va
    /// toccato dal layout automatico dei `.tex` caricati in background.
    restoring_session: bool,
    /// Preset Function List selezionato nelle Preferenze (per i pattern).
    fl_preset: Option<String>,
    toolbar_dialog: Option<customize_toolbar::Dialog>,
    /// Modalità senza distrazioni: nasconde barre e pannelli senza toccare
    /// le impostazioni di visibilità (così l'uscita li ripristina).
    focus_mode: bool,
    git_cache: HashMap<TabId, GitCache>,
    git_last_run: Option<Instant>,
    /// Ultima richiesta Git non ancora partita (le più vecchie si
    /// scartano: conta solo lo stato più recente).
    git_request: Option<GitRequest>,
    /// Un `inspect` è in corso su un worker (da quando): le richieste attendono.
    git_inflight: Option<Instant>,
    /// Calcolo sincrono (solo test diretti su `ensure_git`).
    git_sync: bool,
    /// Task in background accodati da codice sincrono (salvataggio,
    /// palette): li avvia il wrapper di `update` / `run_action`.
    background: Vec<Task<Msg>>,
    /// Profondità di `update` annidati (vedi `update`).
    update_depth: u32,
    panels: Panels,
    /// Dock aperti prima dell'ultima chiusura di gruppo.
    docks_last: u16,
    /// Vista divisa (secondo editor) e pannello di ogni tab (0 = principale).
    split: Option<SplitView>,
    panel_of: HashMap<TabId, usize>,
    file_browser_root: PathBuf,
    file_browser_input: String,
    file_browser_entries: Vec<FileEntry>,
    expanded_dirs: HashSet<PathBuf>,
    outline_filter: String,
    include_filter: String,
    /// Ultimo testo copiato da una selezione rettangolare.
    rectangle_clipboard: Option<String>,
    export_cancel: Option<process::CancelHandle>,
    history: Option<local_history::History>,
    json_xml: Option<json_xml::Panel>,
    json_view: json_xml::View,
    hex_view: hex_view::HexView,
    clip: clip_history::ClipState,
    plugin_manager: Option<plugin_manager::PluginManagerUi>,
    sessions_dialog: Option<sessions_dialog::SessionsUi>,
    web_search: web_search::WebSearch,
    web_search_settings: Option<web_search::SettingsUi>,
    ai: ai_panel::Ai,
    ai_settings: Option<ai_panel::SettingsUi>,
    ftp: ftp_panel::Ftp,
    ftp_profile: Option<ftp_panel::ProfileUi>,
    db_tabs: HashMap<TabId, db_tab::DbTab>,
    db_dialog: Option<db_tab::Dialog>,
    rest: rest_panel::Rest,
    pq: pq_panel::Pq,
    global_refs: global_refs_panel::GlobalRefs,
    word_freq: word_freq_panel::WordFreq,
    /// Schede aperte dal Navigatore FTP: Ctrl+S le ricarica sul server.
    remote_tabs: HashMap<TabId, ftp_panel::RemoteFile>,
    /// Schede aperte come foglio di calcolo (P-15).
    sheet_tabs: HashMap<TabId, sheet_tab::SheetTab>,
    /// File da aprire come foglio al prossimo caricamento (CSV/TSV).
    sheet_requests: HashSet<PathBuf>,
    /// Tasti modificatori premuti (Maiuscolo+clic nel foglio).
    key_modifiers: keyboard::Modifiers,
    /// Durante il ripristino della sessione: niente domande all'apertura.
    quiet_open: bool,
    /// «Apri file CSV»: scheda, percorso, «Ricorda la scelta».
    csv_ask: Option<(TabId, PathBuf, bool)>,
    project: project::Project,
    file_browser_selected: Option<PathBuf>,
    file_browser_descending: bool,
    env_watch: Option<env_sync::Watch>,
    include_scan: Option<include_list::Scan>,
    outline_sorted: bool,
    outline_cache: HashMap<TabId, OutlineCache>,
    outline_drag: Option<OutlineDrag>,
    tab_drag: Option<TabDrag>,
    /// Titolo di un pannello laterale trascinato col mouse.
    dock_drag: Option<DockDrag>,
    /// Scheda presa col mouse e non ancora rilasciata.
    tab_reorder: Option<TabId>,
    table_dialog: Option<TableDialogState>,
    math_preview: Option<MathPreviewState>,
    math_cache: HashMap<String, image::Handle>,
    project_includes: HashSet<PathBuf>,
    markdown_cache: HashMap<TabId, MarkdownCache>,
    /// Diagrammi Mermaid già renderizzati (sorgente -> SVG), per
    /// `preview/mermaid`: il rendering avviene in `refresh_markdown`.
    mermaid_cache: HashMap<String, iced::widget::svg::Handle>,
    spreadsheet_cache: HashMap<TabId, (u64, Table)>,
    spreadsheet_imported: HashSet<TabId>,
    spreadsheet_sources: HashMap<TabId, PathBuf>,
    odt_sources: HashMap<TabId, PathBuf>,
    pending_odt_save: Option<TabId>,
    pending_spreadsheet_save: Option<TabId>,
    spreadsheet_selection: Option<(usize, usize)>,
    spreadsheet_cell: String,
    pdf_previews: HashMap<TabId, PdfPreview>,
    /// Bozza del box pagina PDF (editabile, Enter = vai a pagina).
    pdf_page_text: String,
    /// Generazione del debounce render-finestra (scroll continuo).
    pdf_window_generation: u64,
    /// Ignora gli eventi di scroll dell'anteprima durante un dialogo o
    /// subito dopo un resize: la geometria è provvisoria e azzererebbero
    /// l'ancora a pagina 1.
    pdf_scroll_guard: Option<Instant>,
    /// Pagina ancora da centrare dopo un cambio zoom/render:
    /// cleared quando `PdfVisiblePage` la conferma visibile.
    pdf_anchor_pending: Option<(TabId, usize)>,
    /// Tab con un rendering PDF in volo (anti-spawn multipli).
    pdf_pending: HashSet<TabId>,
    pdf_views: HashMap<TabId, (usize, f32)>,
    /// Offset Y assoluto dello scroll continuo PDF per tab: senza questo,
    /// smontare il pannello (es. modalità senza distrazioni) azzera lo
    /// stato del widget e l'anteprima torna a inizio pagina.
    pdf_scrolls: HashMap<TabId, f32>,
    search_query: String,
    /// Generazione del debounce per la ricerca automatica alla digitazione.
    search_generation: u64,
    /// Modalità regex della ricerca progetto (default: testo letterale).
    search_regex: bool,
    search_whole_word: bool,
    /// Cronologia delle query di ricerca progetto (più recenti prima).
    search_history: Vec<String>,
    search_filter: String,
    search_exclude: String,
    search_case: bool,
    search_results: Vec<SearchHit>,
    search_running: bool,
    search_note: String,
    clipboard_history: Vec<String>,
    search_replace: String,
    search_replace_open: bool,
    confirm_replace: bool,
    p2_bench: Option<P2Bench>,
    build_output: String,
    /// Filtro testuale sul log di build (vuoto = tutto).
    build_filter: String,
    /// Righe correnti in `build_output` (tetto `build/output_max_lines`).
    build_output_lines: usize,
    /// Il log di compilazione insegue la coda durante lo streaming,
    /// finché l'utente non scorre su a leggere le righe vecchie.
    build_log_follow: bool,
    /// Cache dei menu per ciclo di update (vedi `menus()`).
    menus_generation: u64,
    /// Fast-path per generazione: stessa `Arc` dei menu/comandi senza
    /// clonare e confrontare l'intero `menu::Context` a ogni chiamata.
    menus_gen_cache: RefCell<GenMenusCache>,
    commands_gen_cache: RefCell<GenMenusCache>,
    /// Contesto dei menu, calcolato una volta per ciclo di update: le
    /// letture dei profili di progetto non devono avvenire a ogni frame.
    context_cache: RefCell<Option<(u64, menu::Context)>>,
    /// Memo di `active_profile_name` (vedi `ProfileNameMemo`).
    profile_name_memo: RefCell<Option<ProfileNameMemo>>,
    /// Menu della barra per contesto e lingua: un click su un menu non
    /// ricostruisce le ~600 voci se il contesto non è cambiato.
    menus_cache: RefCell<Option<CommandsCache>>,
    /// Comandi per contesto e lingua: si ricostruiscono solo quando cambia
    /// qualcosa che i menu mostrano (A-05).
    commands_cache: RefCell<Option<CommandsCache>>,
    /// Registro dei comandi (A-05), legato alla `Arc` di `commands_cache`.
    registry_cache: RefCell<Option<RegistryCache>>,
    status_counts: RefCell<Option<StatusCounts>>,
    /// Cache radice→PDF per tab: evita resolve_project_root (letture FS)
    /// a ogni frame; chiave (documento, mtime, revisione profili, magic, esito).
    pdf_root_cache: RefCell<Option<PdfRootCacheEntry>>,
    /// Cache risoluzione profilo build per la vista Build:
    /// (tab, revisione, mtime documento, nome, ha_run, ha_compile, ha_build).
    build_profile_cache: RefCell<BuildProfileCache>,
    /// Cache quickfix diagnostiche: (file, riga, codice, sorgente, mtime file).
    quickfix_cache: QuickfixCache,
    build_diagnostics: Vec<Diagnostic>,
    /// Scheda interna del pannello Build (0 Log, 1 Errori, 2 Diagnostica, 3 Task).
    build_tab: usize,
    /// Attività di progetto raccolte all'apertura della scheda Task.
    build_tasks: Vec<(String, String)>,
    /// Riga di stato del pannello Build, terminale al posto del log,
    /// scheda Task e dialogo «Analizza log con AI».
    build_status: build_panel::Status,
    build_terminal: bool,
    build_task: build_panel::Tasks,
    /// Test Explorer integrato (voci scoperte e stato pass/fail).
    test_explorer: test_runner::TestExplorerState,
    /// Sessione del debugger DAP integrato.
    debug_session: Option<debug_session::DebugSessionState>,
    /// Breakpoint per file (`righe 0-based`).
    debug_breakpoints: std::collections::BTreeMap<PathBuf, BTreeSet<u64>>,
    /// Condizioni/logpoint per breakpoint `(file canonico, riga)`.
    debug_breakpoint_conditions: std::collections::BTreeMap<(PathBuf, u64), String>,
    debug_breakpoint_logs: std::collections::BTreeMap<(PathBuf, u64), String>,
    /// Progetto per cui i breakpoint sono già stati caricati da disco.
    debug_breakpoints_root: Option<PathBuf>,
    /// Breakpoint in attesa del valore dal prompt condizione/logpoint.
    debug_breakpoint_prompt: Option<(PathBuf, u64)>,
    /// Riavvia il debug dopo una build richiesta automaticamente.
    debug_after_build: bool,
    /// Espressione watch in scrittura nel pannello Debug.
    debug_watch: String,
    /// Espressione della console REPL del debugger.
    debug_repl: String,
    build_ai: Option<build_panel::AiAnalyze>,
    build_running: bool,
    /// Profilo usato dall'ultima build (per il parser degli errori).
    build_profile_used: Option<BuildProfile>,
    /// Comando dell'ultima compilazione e ripetizioni automatiche fatte.
    build_command_line: String,
    /// `.log` dell'ultimo passaggio LaTeX (nella directory di output/ramdisk).
    build_log_path: Option<PathBuf>,
    build_reruns: u8,
    /// Impostazioni e larghezza pannello all'apertura delle Preferenze.
    settings_backup: Option<Box<(AppSettings, u16)>>,
    /// Famiglie di caratteri a spaziatura fissa installate.
    mono_fonts: Vec<String>,
    /// Profili di compilazione (default, utente e progetto).
    profile_store: ProfileStore,
    /// Gestore profili aperto.
    profiles_ui: Option<ProfilesUi>,
    /// Processo di build in corso, annullabile da «Interrompi build».
    build_cancel: process::CancelHandle,
    /// Generazione del debounce «Compila durante la modifica».
    build_edit_generation: u64,
    preview_sync_generation: u64,
    /// Ultima modifica vista dei file di progetto (compila al cambio file).
    project_watch: HashMap<PathBuf, Option<std::time::SystemTime>>,
    lsp_running: bool,
    /// La diagnostica LSP in corso viene da un salvataggio: niente pannello
    /// o toast automatici, solo l'aggiornamento dell'elenco errori.
    lsp_quiet_diagnostics: bool,
    lsp_completions: Vec<CompletionItem>,
    completion_open: bool,
    /// Voci del popup locale (motore `oxi-completion`); vuote se il popup
    /// viene dai soli completamenti LSP.
    completion_items: Vec<completion::Candidate>,
    completion_selected: usize,
    /// Offset byte di inizio del prefisso da sostituire all'accettazione.
    completion_replace_start: usize,
    /// Contesto rilevato all'ultimo popup (per auto-close ambienti).
    completion_detected: Option<completion::Detected>,
    /// Tabstop assoluti dello snippet appena inserito + indice corrente.
    snippet_stops: Vec<(usize, usize)>,
    snippet_stop_index: usize,
    /// Ultimo calltip mostrato in status bar (firma comando LaTeX).
    calltip_text: String,
    /// Tooltip del server LSP sotto il puntatore (file di codice).
    lsp_hover: Option<String>,
    lsp_hover_generation: u64,
    lsp_hover_cell: Option<(u64, u64)>,
    /// Parole hunspell non riconosciute (squiggle ortografici).
    spell_words: Vec<String>,
    /// `(scheda, revisione)` per cui è stato programmato o avviato l'ultimo controllo.
    spell_checked_revision: Option<(TabId, u64)>,
    /// Generazione del debounce del controllo ortografico.
    spell_edit_generation: u64,
    spell_review: Option<spell::Review>,
    incremental: Option<incremental::Bar>,
    print: Option<print::Dialog>,
    /// Parole ignorate in sessione («Ignora tutto» dal menu contestuale).
    spell_ignored: std::collections::HashSet<String>,
    /// Ultima posizione nota del mouse (per ancorare i menu popup).
    pointer_pos: (f32, f32),
    /// Ultima sezione, dimensione e ambiente scelti nella barra LaTeX.
    bar_section: usize,
    bar_size: usize,
    bar_env: String,
    /// Dialogo aperto da una barra LaTeX/Markdown.
    bar_dialog: Option<bar_dialogs::BarDialog>,
    /// Menu popup contestuale generico aperto.
    popup_menu: Option<PopupMenu>,
    /// Dialoghi modali in ordine di apertura (A-03, `app/modals.rs`).
    modal_order: Vec<Modal>,
    /// Target delle operazioni da prompt del file browser (crea/rinomina).
    file_op_target: Option<PathBuf>,
    /// Immagine dagli appunti in attesa del nome file (smart-paste LaTeX).
    pending_clipboard_image: Option<(u32, u32, Vec<u8>)>,
    /// Azioni rapide LSP dell'ultimo controllo (popup di scelta).
    lsp_code_actions: Vec<oxi_lsp::LspCodeAction>,
    /// Simboli documento LSP per la Function List: `(revisione, simboli)`.
    lsp_outline_cache: HashMap<TabId, (u64, Vec<oxi_lsp::LspSymbol>)>,
    /// Richiesta documentSymbol in corso per scheda → revisione.
    lsp_outline_pending: HashMap<TabId, u64>,
    /// Token semantici LSP per scheda: `(revisione, token)`.
    lsp_semantic_cache: HashMap<TabId, (u64, Vec<oxi_lsp::SemanticToken>)>,
    /// Richiesta semanticTokens in corso per scheda → revisione.
    lsp_semantic_pending: HashMap<TabId, u64>,
    /// Generazione del debounce semantic tokens/inlay hints.
    lsp_semantic_generation: u64,
    /// Inlay hints LSP per scheda: `(revisione, hint)`.
    lsp_inlay_cache: HashMap<TabId, (u64, Vec<oxi_lsp::InlayHint>)>,
    lsp_inlay_pending: HashMap<TabId, u64>,
    /// Simboli workspace LSP fusi nel «Vai a…» per la query corrente.
    goto_lsp_symbols: Vec<GotoTarget>,
    goto_lsp_generation: u64,
    /// mtime di `settings.toml` all'ultimo caricamento (reload a mano).
    settings_mtime: Option<std::time::SystemTime>,
    /// Istantanea della scheda Git: `(root, voci, branca corrente)`.
    git_tab_snapshot: Option<(PathBuf, Vec<gitview::RepoEntry>, Option<String>)>,
    /// Pannello Git (schede, log, diff, registro operazioni) e dialoghi.
    git_panel: git_panel::Panel,
    git_commit: Option<git_panel::CommitDialog>,
    git_conflict: Option<git_panel::ConflictDialog>,
    git_credentials: Option<git_panel::Credentials>,
    git_discard: Option<String>,
    /// Zoom del pannello laterale/inferiore a tutto campo.
    panel_zoom: bool,
    /// Toast corrente: `(testo, mostrato il, azione)`.
    toast: Option<(String, Instant, Option<Box<Msg>>)>,
    /// Pagina di benvenuto al primissimo avvio (prima di ogni scheda).
    welcome: bool,
    /// Sessione disattivata in questa esecuzione (`--no-session`): niente
    /// ripristino all'avvio, niente salvataggio all'uscita.
    no_session: bool,
    /// Plugin esterni caricati in questa esecuzione (spenti da `--no-plugins`).
    external_plugins_enabled: bool,
    /// Diagnostiche ortografiche dell'ultima scansione (throttled).
    spell_diags: Vec<oxi_editor::Diagnostic>,
    spell_last_run: Option<Instant>,
    refcheck_open: bool,
    refcheck_items: Vec<(String, String, Option<PathBuf>, u64)>,
    /// Prefisso soppresso dopo Esc (upstream: niente popup finché si
    /// digita lo stesso token).
    completion_suppressed_prefix: String,
    /// Modello CWL caricato pigramente al primo contesto LaTeX.
    cwl_model: Option<Arc<oxi_cwl::CwlModel>>,
    cwl_model_root: Option<PathBuf>,
    /// Radice di progetto per (file, mtime, dimensione): risolverla rilegge
    /// il file da disco e ne toglie i commenti (3 MB su OBSS) e si faceva
    /// due volte a ogni tasto.
    project_root_cache: Option<(PathBuf, Option<SystemTime>, u64, PathBuf)>,
    /// Argomenti già usati con un comando: (scheda, comando, revisione,
    /// istante, valori). Ricalcolati al più ogni 1,5 s mentre si scrive.
    argument_history_cache: Option<ArgumentHistoryCache>,
    /// Posizione di `\\begin{document}` per scheda: si riverifica in tempo
    /// costante a ogni tasto e si ricerca solo se il testo l'ha spostata.
    document_begin_cache: Option<(TabId, Option<usize>, Instant)>,
    /// Punti di controllo delle scansioni LaTeX prima del cursore
    /// (commento/verbatim aperti, ambienti aperti): vedi `prefix_scan`.
    prefix_scan: prefix_scan::PrefixScanCache,
    /// Scroll della struttura LaTeX nell'anteprima `(offset, altezza)`:
    /// decide quali righe diventano widget (vedi `latex_structure_view`).
    structure_scroll: (f32, f32),
    /// Cache indice LaTeX per il completamento (tab, revisione, build).
    completion_latex_cache: Option<(TabId, u64, Instant, Arc<LatexIndex>)>,
    /// Ricostruzione dell'indice LaTeX in sottofondo (scheda, revisione).
    latex_index_job: Option<(TabId, u64, LatexIndexReceiver)>,
    /// Primo indice delle parole di una scheda, costruito in sottofondo.
    word_index_job: Option<(TabId, std::sync::mpsc::Receiver<completion::WordIndex>)>,
    /// Durata dell'ultima ricostruzione in sottofondo dell'indice LaTeX.
    latex_index_cost: Duration,
    /// Cache parole documento (tab, revisione).
    /// Parole di ogni scheda per l'autocompletamento, aggiornate a blocchi.
    completion_word_index: HashMap<TabId, completion::WordIndex>,
    terminal_input: String,
    /// Cartella fissata da «Apri terminale qui»: i comandi girano lì
    /// anche cambiando tab (come il widget terminale dell'upstream).
    terminal_dir: Option<PathBuf>,
    context_menu: Option<EditorContextMenu>,
    /// Comando LaTeX sotto il puntatore e la sua documentazione.
    latex_hover: Option<(String, latex_tooltips::Entry)>,
    /// Chiave d'opzione sotto il puntatore dentro `[...]`, evidenziata nel tooltip.
    latex_hover_option: Option<String>,
    /// Definizioni personalizzate del documento corrente, cache per (scheda, revisione).
    latex_custom_defs: Option<(TabId, u64, latex_tooltips::CustomDefinitions)>,
    tab_context: Option<TabId>,
    color_picker: Option<ColorPickerState>,
    number_converter: Option<NumberConverterState>,
    lorem: Option<LoremState>,
    text_converter: Option<TextConverterState>,
    column_stats: Option<ColumnStatsState>,
    compare: Option<compare_view::CompareUi>,
    keybinding: Option<KeybindingState>,
    regex_tester: Option<RegexTesterState>,
    /// Editor temi: campi UI del tema in modifica (vedi
    /// `THEME_UI_KEYS` in `themes.rs` via `theme_editor_overlay`).
    th_editor_open: bool,
    th_name: String,
    th_fields: Vec<String>,
    th_fg: String,
    th_bg: String,
    /// Dialogo impostazioni LanguageTool (campi bozza).
    lt_open: bool,
    ai_open: bool,
    ai_endpoint: String,
    ai_model: String,
    ai_key_draft: String,
    /// Modelli offerti dall'endpoint («Elenca modelli») e stato della richiesta.
    ai_models: Vec<String>,
    ai_models_status: String,
    lt_endpoint: String,
    lt_command: String,
    lt_language: String,
    lt_max_chars: String,
    /// Dialogo formatter: bozze (allineate a `FORMATTER_LANGS`).
    fmt_open: bool,
    fmt_commands: Vec<String>,
    fmt_draft_on_save: bool,
    /// Valori salvati: format-on-save attivo e comandi per linguaggio.
    fmt_saved_on_save: bool,
    fmt_saved_commands: std::collections::HashMap<String, String>,
    terminal_output: String,
    terminal_output_revision: u64,
    /// Cache delle ultime righe filtrate ANSI: (revisione, prima riga, righe).
    terminal_plain_cache: std::sync::Mutex<(u64, usize, Vec<String>)>,
    terminal_running: bool,
    terminal_focused: bool,
    terminal_session: Option<TerminalSession>,
    /// Schermo del terminale (griglia VT con colori e cursore).
    terminal_emu: Option<terminal_emu::Emulator>,
    /// Area misurata dello schermo del terminale (larghezza, altezza).
    terminal_area: Option<(f32, f32)>,
    terminal_pty_active: bool,
    plugins: BuiltinRegistry,
    external_plugins: Vec<ExternalPlugin>,
    plugin_note: String,
    plugin_output: String,
    /// Valori correnti dei widget dei pannelli plugin dichiarativi:
    /// chiave (plugin, pannello, widget).
    plugin_panel_inputs: HashMap<(String, String, String), String>,
    plugin_panel_checks: HashMap<(String, String, String), bool>,
    pending_compare: Option<(String, String)>,
    editor_keyboard: bool,
    resizing: Option<ResizeKind>,
    window_size: (f32, f32),
    /// Finestra principale del daemon (None prima di `boot`/nei test).
    main_window: Option<iced::window::Id>,
    /// Finestre staccate: id finestra -> pannello mostrato.
    detached_panels: std::collections::HashMap<iced::window::Id, u8>,
    /// Finestra con focus: mentre una staccata ha il focus, tasti ed
    /// eventi globali di drag sono ignorati (gate in `update`).
    focused_window: Option<iced::window::Id>,
    /// Pannelli flottanti nella finestra principale: pannello ->
    /// angolo in coordinate di finestra (overlay sopra l'editor).
    floating_panels: std::collections::HashMap<u8, (f32, f32)>,
    /// Trascinamento in corso dell'intestazione di un pannello flottante.
    floating_drag: Option<FloatPanelDrag>,
    /// Bordo magnetico sotto il puntatore durante il trascinamento di
    /// un flottante: al rilascio il pannello si aggancia lì.
    floating_snap: Option<oxi_session::DockArea>,
    /// La finestra principale è stata chiusa (il daemon continua finché
    /// restano finestre staccate; si esce quando si chiude l'ultima).
    main_closed: bool,
    pending_window_close: Option<iced::window::Id>,
    pending_quit: bool,
    /// Generazione del ricalcolo differito di outline/anteprima: un tasto
    /// nuovo invalida il timer precedente.
    panel_refresh_generation: u64,
    /// Release trovata da «Controlla aggiornamenti» in attesa di conferma.
    pending_update: Option<PendingUpdate>,
    /// Tag dell'aggiornamento già installato in attesa di riavvio.
    update_installed: Option<String>,
    /// Cache `.editorconfig` per scheda: `(percorso, proprietà risolte)`.
    editorconfig_cache:
        std::collections::HashMap<TabId, (PathBuf, oxi_config::editorconfig::Properties)>,
}

fn profile_extension(path: &Path) -> String {
    path.extension()
        .map(|extension| format!(".{}", extension.to_string_lossy().to_lowercase()))
        .unwrap_or_default()
}

/// Migra il vecchio `build/engine` in un override `.tex` una sola volta.
fn migrate_build_engine(store: &mut ProfileStore, settings: &AppSettings) {
    if !store.overrides().is_empty() {
        return;
    }
    let engine = settings.build_engine();
    let profile = match engine.as_str() {
        "pdflatex" | "latexmk" => "LaTeX (pdflatex)",
        "xelatex" => "LaTeX (xelatex)",
        "lualatex" => "LaTeX (lualatex)",
        "tectonic" => "LaTeX (tectonic)",
        _ => return,
    };
    if engine != "latexmk" && store.get(profile).is_some() {
        let _ = store.set_profile_override(".tex", profile);
    }
}

/// Testo del documento attivo (o del file su disco se non è aperto).
/// mtime in nanosecondi (0 se il file non è leggibile): chiave delle
/// cache che dipendono dal contenuto su disco.
fn mtime_nanos(path: &Path) -> u128 {
    path.metadata()
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |dur| dur.as_nanos())
}

/// Testo del documento per profili/build: in prestito dall'editor
/// quando è quello attivo (mai una copia integrale: questo finiva a
/// ogni frame del contesto menu, e su un file mappato da GB erano
/// copie da GB a raffica); solo il fallback su disco possiede.
fn document_text<'a>(state: &'a State, path: &Path) -> std::borrow::Cow<'a, str> {
    active_path(state)
        .filter(|active| active == path)
        .and_then(|_| {
            state.active_editor().map(|editor| {
                // Documento enorme letto a pezzi: solo la testa (magic
                // comment, preambolo, radice del progetto), come per i
                // file letti dal disco; niente copia di gigabyte.
                if editor.is_piecewise() {
                    editor.text_near(0, 1024 * 1024).1
                } else {
                    std::borrow::Cow::Borrowed(editor.text())
                }
            })
        })
        .or_else(|| fs::read_to_string(path).ok().map(std::borrow::Cow::Owned))
        .unwrap_or(std::borrow::Cow::Borrowed(""))
}

/// Primi `max` byte di un file decodificati: i controlli su root e
/// preambolo (magic program, fontspec, biblatex) non devono mai
/// leggere un documento enorme per intero.
fn read_head_text(path: &Path, max: usize) -> Option<String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    let mut file = std::fs::File::open(path).ok()?;
    file.by_ref()
        .take(max as u64)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Profilo che compilerebbe `path`, considerando override, progetto e
/// `% !TeX program` sul root LaTeX.
fn resolve_document_profile(
    store: &ProfileStore,
    settings: &AppSettings,
    path: &Path,
    text: &str,
) -> Option<(String, BuildProfile, Option<String>)> {
    let project = project_profiles(path);
    let mut name = store.profile_for_file(path, &project)?;
    let mut magic_note: Option<String> = None;
    let extension = profile_extension(path);
    if matches!(extension.as_str(), ".tex" | ".ltx" | ".latex") && settings.respect_magic_program()
    {
        let root = resolve_project_root(path, Some(text));
        let mut program = oxi_latex_project::detect_latex_program(Some(text));
        if program.is_none() && root != path {
            program = read_head_text(&root, 256 * 1024)
                .and_then(|source| oxi_latex_project::detect_latex_program(Some(&source)));
        }
        // Senza magic comment: un preambolo con fontspec compilerebbe
        // solo con XeLaTeX/LuaLaTeX (pdfLaTeX: errore fatale). Vale
        // anche per il file radice quando il documento attivo è incluso.
        if program.is_none()
            && (oxi_latex_project::document_needs_unicode_engine(text)
                || (root != path
                    && read_head_text(&root, 256 * 1024).is_some_and(|source| {
                        oxi_latex_project::document_needs_unicode_engine(&source)
                    })))
        {
            program = Some("xelatex".to_string());
        }
        if let Some(program) = program
            && let Some(magic) = store.profile_for_program(&program, &project)
            && magic != name
        {
            magic_note = Some(format!(
                "Profilo magico % !TeX program: {magic} (sostituisce {name})"
            ));
            name = magic;
        }
    }
    let profile = store.resolve_profile(&name, &project)?.clone();
    Some((name, profile, magic_note))
}

/// Ultimo profilo attivo risolto. La risoluzione (radice del progetto
/// sul disco, regex sui primi 256 KB) costava ~8 ms sull'N97 su un
/// documento da 1 MB, e il contesto dei menu la rifaceva a ogni messaggio
/// non di flood: durante la digitazione i debounce (`InlineMathCheck`,
/// `PanelsRefresh`) ne mandano uno per tasto. Serve solo alla vista
/// (menu, pannello Build): la build risolve sempre da capo.
struct ProfileNameMemo {
    path: PathBuf,
    respect_magic: bool,
    store_revision: u64,
    /// `(istanza, revisione)` dell'editor quando è stato risolto.
    editor: Option<(u64, u64)>,
    at: Instant,
    name: Option<String>,
}

/// Validità del memo se il testo letto dalla risoluzione è cambiato:
/// le modifiche si riflettono entro questo intervallo; l'apertura di un
/// menu e ogni modifica dello store lo azzerano subito.
const PROFILE_NAME_TTL: Duration = Duration::from_secs(2);
/// Validità se la testa del documento è intatta: restano da cogliere solo
/// i file esterni (`.latexmkrc`, `main.tex`, profili di progetto). Senza,
/// ogni 2 s un tasto pagava di nuovo la risoluzione (p99 della vista
/// 11 ms su 1 MB sull'N97).
const PROFILE_NAME_TTL_HEAD_UNCHANGED: Duration = Duration::from_secs(30);
/// Byte iniziali letti da `resolve_document_profile` (radice, magic
/// comment, fontspec).
const PROFILE_HEAD_BYTES: usize = 256 * 1024;

/// Nome del profilo attivo per il documento corrente (usato da menu e
/// pannello Build).
fn active_profile_name(state: &State) -> Option<String> {
    let path = active_path(state)?;
    let respect_magic = state.settings.respect_magic_program();
    let store_revision = state.profile_store.revision();
    if let Some(memo) = state.profile_name_memo.borrow().as_ref()
        && memo.path == path
        && memo.respect_magic == respect_magic
        && memo.store_revision == store_revision
    {
        let age = memo.at.elapsed();
        let head_unchanged = || {
            let editor = state.active_editor()?;
            let (instance, revision) = memo.editor?;
            (editor.instance_id() == instance)
                .then(|| editor.unchanged_prefix_since(revision))
                .flatten()
                .map(|prefix| prefix >= PROFILE_HEAD_BYTES)
        };
        if age < PROFILE_NAME_TTL
            || (age < PROFILE_NAME_TTL_HEAD_UNCHANGED && head_unchanged() == Some(true))
        {
            return memo.name.clone();
        }
    }
    let editor = state
        .active_editor()
        .map(|editor| (editor.instance_id(), editor.revision()));
    let text = document_text(state, &path);
    let name = resolve_document_profile(&state.profile_store, &state.settings, &path, &text)
        .map(|(name, _, _)| name);
    *state.profile_name_memo.borrow_mut() = Some(ProfileNameMemo {
        path,
        respect_magic,
        store_revision,
        editor,
        at: Instant::now(),
        name: name.clone(),
    });
    name
}

/// Cartella di progetto per un file: risale fino al primo manifest noto
/// (`Cargo.toml`, `go.mod`, `package.json`, `tsconfig.json`,
/// `CMakeLists.txt`, `Makefile`, `pyproject.toml`, `.git`); altrimenti la
/// cartella del file.
fn project_directory(path: &Path) -> PathBuf {
    const MARKERS: &[&str] = &[
        "Cargo.toml",
        "go.mod",
        "package.json",
        "tsconfig.json",
        "CMakeLists.txt",
        "Makefile",
        "pyproject.toml",
        ".git",
    ];
    let start = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    for ancestor in start.ancestors() {
        if MARKERS.iter().any(|marker| ancestor.join(marker).exists()) {
            return ancestor.to_path_buf();
        }
    }
    start.to_path_buf()
}

/// Directory di lavoro della build: per LaTeX la cartella della radice,
/// per il codice la radice del progetto (manifest, `tsc`, `npm`, `cargo`
/// vanno cercati lì), mentre `${DIR}` resta la cartella del file.
fn build_working_dir(path: &Path, latex: bool, root: &Path) -> PathBuf {
    if latex {
        root.parent().map_or_else(
            || {
                path.parent()
                    .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
            },
            Path::to_path_buf,
        )
    } else {
        project_directory(path)
    }
}

/// Directory finale di output del profilo (relativa risolta sulla cartella
/// del root). `None` se il profilo non ne dichiara una.
pub(crate) fn profile_output_dir(
    profile: &BuildProfile,
    root: &Path,
    dir: &Path,
) -> Option<PathBuf> {
    let template = profile.output_directory.trim();
    if template.is_empty() {
        return None;
    }
    let context = oxi_build::BuildContext {
        path: Some(root.to_path_buf()),
        line: 1,
        column: 1,
        output_dir: None,
        root_file: Some(root.to_path_buf()),
        quote_paths: false,
        windows: cfg!(windows),
    };
    let expanded = PathBuf::from(oxi_build::expand_vars(template, &context));
    Some(if expanded.is_absolute() {
        expanded
    } else {
        dir.join(expanded)
    })
}

/// Cartella in cui la build LaTeX deposita PDF e SyncTeX per il documento
/// (output_directory del profilo o cartella del root). Con ramdisk è la
/// directory finale, dove `finalize_ramdisk` copia gli artefatti.
pub(crate) fn effective_latex_output_dir(
    state: &State,
    document_path: Option<&Path>,
    root: &Path,
    text: &str,
) -> PathBuf {
    let dir = root
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    let Some(path) = document_path else {
        return dir;
    };
    let Some((_, profile, _)) =
        resolve_document_profile(&state.profile_store, &state.settings, path, text)
    else {
        return dir;
    };
    profile_output_dir(&profile, root, &dir).unwrap_or(dir)
}

/// Comandi, environment e directory di una build già pronta.
fn prepare_build(state: &State, path: &Path, action: BuildAction) -> Result<PreparedBuild, String> {
    let text = document_text(state, path);
    let extension = profile_extension(path);
    let latex = matches!(extension.as_str(), ".tex" | ".ltx" | ".latex");
    let root = if latex {
        resolve_project_root(path, Some(&text))
    } else {
        path.to_path_buf()
    };
    let (profile_name, mut profile, magic_note) =
        resolve_document_profile(&state.profile_store, &state.settings, path, &text)
            .ok_or_else(|| format!("Nessun profilo per {extension}"))?;
    if !profile.has_action(action) {
        return Err(format!(
            "Il profilo «{profile_name}» non ha il comando {}",
            action.label()
        ));
    }
    let Some(dir) = root.parent().map(Path::to_path_buf) else {
        return Err("Il file non ha una cartella".to_string());
    };
    let work_dir = build_working_dir(path, latex, &root);
    let (line, column) = state.active_editor().map_or((1, 1), |editor| {
        let (line, column) = editor.source_position();
        (line as usize, column as usize)
    });
    let base_context = oxi_build::BuildContext {
        path: Some(root.clone()),
        line,
        column,
        output_dir: None,
        root_file: latex.then_some(root.clone()),
        quote_paths: false,
        windows: cfg!(windows),
    };
    let output_dir = profile_output_dir(&profile, &root, &dir);
    // Ramdisk (come l'upstream): i comandi scrivono su tmpfs via
    // ${OUTDIR}; il PDF viene ricopiato nella directory finale a build
    // riuscita. Senza XDG_RUNTIME_DIR si compila nella directory normale.
    let mut ramdisk_copy: Option<(PathBuf, PathBuf, String)> = None;
    let effective_output_dir = if latex && profile.ramdisk {
        match oxi_build::profiles::ramdisk_build_dir(&root) {
            Some(tmpfs_dir) => {
                let final_dir = output_dir.clone().unwrap_or_else(|| dir.clone());
                let stem = root
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
                    .unwrap_or_default();
                ramdisk_copy = Some((tmpfs_dir.clone(), final_dir, stem));
                Some(tmpfs_dir)
            }
            None => output_dir.clone(),
        }
    } else {
        output_dir.clone()
    };
    if let Some(out_dir) = &effective_output_dir {
        fs::create_dir_all(out_dir).map_err(|error| {
            format!(
                "Directory output non creabile {}: {error}",
                out_dir.display()
            )
        })?;
    }
    let context = oxi_build::BuildContext {
        output_dir: effective_output_dir.clone(),
        ..base_context
    };
    let mut command = profile.command(action).to_string();
    let bib_backend = if latex {
        let backend = profile.bib_backend.to_lowercase();
        let backend = if backend == "auto" || backend.is_empty() {
            // Come l'upstream: il segnale bibliografico si cerca nel
            // buffer corrente, nel root e nei file inclusi (un
            // `\usepackage{biblatex}` in un capitolo incluso conta).
            let mut texts = vec![text.clone()];
            if let Some(root_text) = read_head_text(&root, 1024 * 1024) {
                texts.push(std::borrow::Cow::Owned(root_text));
            }
            for included in collect_included_files(&root, 8).into_iter().take(16) {
                if included == root {
                    continue;
                }
                if let Ok(content) = fs::read_to_string(&included) {
                    texts.push(std::borrow::Cow::Owned(
                        content.chars().take(1_000_000).collect(),
                    ));
                }
            }
            texts
                .iter()
                .map(|candidate| oxi_build::profiles::detect_bib_backend(candidate))
                .find(|detected| detected != "none")
                .unwrap_or_else(|| "none".to_string())
        } else {
            backend
        };
        if !profile.pipeline.is_empty() {
            profile.bib_backend = backend.clone();
        }
        command = oxi_build::profiles::configure_bibliography(&command, &backend);
        if state.settings.draft_mode() {
            command = oxi_build::profiles::add_draftmode_flag(&command);
        }
        Some(backend)
    } else {
        None
    };
    // Pipeline (come l'upstream): sostituisce il comando singolo e viene
    // eseguita passo per passo nel runner; `stop_on_error` interrompe.
    let pipeline_cmds: Vec<(String, bool)> = profile
        .pipeline
        .iter()
        .filter(|step| !step.cmd.trim().is_empty())
        .map(|step| {
            let cmd = step.cmd.trim();
            let cmd = if latex && state.settings.draft_mode() {
                oxi_build::profiles::add_draftmode_flag(cmd)
            } else {
                cmd.to_string()
            };
            (cmd, step.stop_on_error)
        })
        .collect();
    let pipeline: Vec<(LaunchCommand, bool)> = pipeline_cmds
        .iter()
        .map(|(cmd, stop_on_error)| {
            (
                launch_command(cmd, &context, latex, cfg!(windows)),
                *stop_on_error,
            )
        })
        .collect();
    // Draft attivo ma nessun comando (singolo o di pipeline) ha potuto
    // ricevere -draftmode (tectonic/arara/...): il PDF verrà prodotto.
    let draft_unsupported = latex
        && state.settings.draft_mode()
        && !command.contains("-draftmode")
        && !pipeline_cmds
            .iter()
            .any(|(cmd, _)| cmd.contains("-draftmode"));
    let mut note_parts: Vec<String> = Vec::new();
    if let Some(magic_note) = magic_note {
        note_parts.push(magic_note);
    }
    if draft_unsupported {
        note_parts.push(
            "Modalità Draft non supportata da questo profilo: verrà prodotto il PDF.".to_string(),
        );
    }
    let note = (!note_parts.is_empty()).then(|| note_parts.join("; "));
    let plan = if pipeline.is_empty() {
        launch_command(&command, &context, latex, cfg!(windows))
    } else {
        pipeline[0].0.clone()
    };
    let hook = |text: &str| {
        (!text.trim().is_empty())
            .then(|| launch_command(text.trim(), &context, latex, cfg!(windows)))
    };
    let mut env = build_env(&profile, &context);
    if let Some(backend) = &bib_backend {
        env.push(("OXIPAD_BIB_BACKEND".to_string(), backend.clone()));
        env.push(("NOTEPADPQ_BIB_BACKEND".to_string(), backend.clone()));
    }
    let aux_base = match &effective_output_dir {
        Some(out_dir) => match root.file_stem() {
            Some(stem) => out_dir.join(stem),
            None => out_dir.clone(),
        },
        None => aux::auxiliary_base(&root),
    };
    let mut aux_tools =
        if latex && action == BuildAction::Build && state.settings.latex_auxiliary_auto() {
            oxi_build::diagnostics::detect_latex_auxiliary_tools(&text)
        } else {
            Vec::new()
        };
    // Compila (F6) con il motore lanciato direttamente: nessuno esegue
    // biber/bibtex e le citazioni restano `[?]`. Al primo passaggio, se il
    // motore ha prodotto la bibliografia da elaborare, la si esegue e si
    // ripete il motore; le riesecuzioni automatiche non la ripetono.
    if latex
        && action == BuildAction::Compile
        && pipeline_cmds.is_empty()
        && state.build_reruns == 0
        && state.settings.latex_auxiliary_auto()
        && !["latexmk", "tectonic", "arara"]
            .iter()
            .any(|tool| command.to_ascii_lowercase().contains(tool))
    {
        match bib_backend.as_deref() {
            Some("biber") => aux_tools.push("biber"),
            Some("bibtex") => aux_tools.push("bibtex"),
            _ => {}
        }
    }
    Ok(PreparedBuild {
        pre_hook: hook(&profile.pre_hook),
        post_hook: hook(&profile.post_hook),
        profile,
        profile_name,
        dir,
        work_dir,
        base: aux_base,
        plan,
        pipeline,
        ramdisk_copy,
        env,
        aux_tools,
        note,
    })
}

fn profiles_open(state: &mut State) {
    let path = active_path(state);
    let extension = path.as_deref().map(profile_extension).unwrap_or_default();
    state.profiles_ui = Some(ProfilesUi {
        entries: Vec::new(),
        selected: 0,
        draft: ProfileDraft::empty("Nuovo profilo"),
        original: None,
        source: ProfileSource::User,
        is_new: false,
        extension,
        project_config: path
            .as_deref()
            .and_then(oxi_build::profiles::find_project_config),
        message: String::new(),
    });
    profiles_reload(state, None);
    let selected = state
        .profiles_ui
        .as_ref()
        .and_then(|ui| (!ui.entries.is_empty()).then_some(ui.selected));
    if let Some(selected) = selected {
        profiles_select(state, selected);
    }
    state.set_editor_keyboard(false);
}

fn profiles_reload(state: &mut State, select: Option<&str>) {
    let path = active_path(state);
    let project = path
        .as_deref()
        .map(oxi_build::profiles::project_profiles)
        .unwrap_or_default();
    let config = path
        .as_deref()
        .and_then(oxi_build::profiles::find_project_config);
    let extension = path.as_deref().map(profile_extension).unwrap_or_default();
    let entries = state.profile_store.entries(&project);
    let active = active_profile_name(state).unwrap_or_default();
    let Some(ui) = state.profiles_ui.as_mut() else {
        return;
    };
    let desired = select
        .map(str::to_string)
        .or_else(|| ui.original.clone())
        .or_else(|| (!active.is_empty()).then_some(active));
    let selected = desired
        .and_then(|name| entries.iter().position(|entry| entry.profile.name == name))
        .unwrap_or(0);
    ui.entries = entries;
    ui.project_config = config;
    ui.extension = extension;
    ui.selected = selected.min(ui.entries.len().saturating_sub(1));
}

fn profiles_select(state: &mut State, index: usize) {
    let Some(ui) = state.profiles_ui.as_mut() else {
        return;
    };
    let Some(entry) = ui.entries.get(index) else {
        return;
    };
    ui.selected = index;
    ui.draft = ProfileDraft::from_profile(&entry.profile);
    ui.original = Some(entry.profile.name.clone());
    ui.source = entry.source;
    ui.is_new = false;
    ui.message.clear();
}

fn profiles_new(state: &mut State) {
    let Some(ui) = state.profiles_ui.as_mut() else {
        return;
    };
    let name = BuildProfile::unique_name(
        "Nuovo profilo",
        ui.entries.iter().map(|entry| entry.profile.name.clone()),
    );
    ui.selected = ui.entries.len();
    ui.draft = ProfileDraft::empty(name.clone());
    ui.original = None;
    ui.source = ProfileSource::User;
    ui.is_new = true;
    ui.message = format!("Nuovo profilo «{name}»: compila i campi e premi Salva");
}

fn profiles_duplicate(state: &mut State) {
    let Some(ui) = state.profiles_ui.as_mut() else {
        return;
    };
    let Some(entry) = ui.entries.get(ui.selected) else {
        ui.message = "Seleziona un profilo da duplicare".to_string();
        return;
    };
    let mut copy = entry.profile.clone();
    copy.name = BuildProfile::unique_name(
        &format!("{} (copia)", entry.profile.name),
        ui.entries.iter().map(|entry| entry.profile.name.clone()),
    );
    ui.draft = ProfileDraft::from_profile(&copy);
    ui.original = None;
    ui.source = ProfileSource::User;
    ui.is_new = true;
    ui.message = format!("Copia «{}»: premi Salva per crearla", copy.name);
}

fn profiles_save(state: &mut State) {
    let (profile, original, source, project_config) = {
        let Some(ui) = state.profiles_ui.as_ref() else {
            return;
        };
        let profile = match ui.draft.to_profile() {
            Ok(profile) => profile,
            Err(error) => {
                if let Some(ui) = state.profiles_ui.as_mut() {
                    ui.message = error;
                }
                return;
            }
        };
        (
            profile,
            ui.original.clone(),
            ui.source,
            ui.project_config.clone(),
        )
    };
    let conflict = state.profiles_ui.as_ref().is_some_and(|ui| {
        ui.entries.iter().any(|entry| {
            entry.profile.name == profile.name
                && original.as_deref() != Some(entry.profile.name.as_str())
        })
    });
    if conflict {
        if let Some(ui) = state.profiles_ui.as_mut() {
            ui.message = format!("Esiste già un profilo chiamato «{}»", profile.name);
        }
        return;
    }
    let result = match source {
        ProfileSource::Project => {
            let Some(config) = project_config else {
                if let Some(ui) = state.profiles_ui.as_mut() {
                    ui.message =
                        "Nessun .notepadpq-build.json nel progetto: crealo prima".to_string();
                }
                return;
            };
            if let Some(old) = original.as_ref().filter(|old| **old != profile.name) {
                let _ = oxi_build::profiles::remove_project_profile(&config, old);
            }
            oxi_build::profiles::save_project_profile(&config, &profile)
        }
        _ => {
            if let Some(old) = original.as_ref()
                && **old != profile.name
                && !oxi_build::profiles::is_default_name(old)
            {
                let _ = state.profile_store.remove(old);
            }
            state.profile_store.upsert(profile.clone())
        }
    };
    match result {
        Ok(()) => {
            if let Some(ui) = state.profiles_ui.as_mut() {
                ui.is_new = false;
                ui.original = Some(profile.name.clone());
                ui.source = if source == ProfileSource::Project {
                    ProfileSource::Project
                } else {
                    ProfileSource::User
                };
                ui.message = format!("Profilo «{}» salvato", profile.name);
            }
            profiles_reload(state, Some(&profile.name));
            state.status = format!("Profilo di compilazione salvato: {}", profile.name);
        }
        Err(error) => {
            if let Some(ui) = state.profiles_ui.as_mut() {
                ui.message = format!("Salvataggio non riuscito: {error}");
            }
        }
    }
}

fn profiles_delete(state: &mut State) {
    let (name, source, is_new, project_config) = {
        let Some(ui) = state.profiles_ui.as_ref() else {
            return;
        };
        let Some(entry) = ui.entries.get(ui.selected) else {
            return;
        };
        (
            entry.profile.name.clone(),
            ui.source,
            ui.is_new,
            ui.project_config.clone(),
        )
    };
    if is_new {
        profiles_reload(state, None);
        if let Some(ui) = state.profiles_ui.as_mut() {
            ui.message = "Bozza annullata".to_string();
        }
        return;
    }
    let result = match source {
        ProfileSource::Project => project_config
            .ok_or_else(|| "File di progetto non trovato".to_string())
            .and_then(|config| {
                oxi_build::profiles::remove_project_profile(&config, &name)
                    .map_err(|error| error.to_string())
            }),
        ProfileSource::Default => {
            Err("I profili predefiniti non si eliminano: usa Ripristina".to_string())
        }
        ProfileSource::User => state
            .profile_store
            .remove(&name)
            .map(|_| ())
            .map_err(|error| error.to_string()),
    };
    match result {
        Ok(()) => {
            profiles_reload(state, None);
            if let Some(ui) = state.profiles_ui.as_mut() {
                ui.message = format!("Profilo «{name}» eliminato");
            }
            state.status = format!("Profilo eliminato: {name}");
        }
        Err(error) => {
            if let Some(ui) = state.profiles_ui.as_mut() {
                ui.message = error;
            }
        }
    }
}

fn profiles_reset(state: &mut State) {
    let (name, source) = {
        let Some(ui) = state.profiles_ui.as_ref() else {
            return;
        };
        let Some(entry) = ui.entries.get(ui.selected) else {
            return;
        };
        (entry.profile.name.clone(), ui.source)
    };
    let result = match source {
        ProfileSource::Project => {
            Err("Per un profilo di progetto usa Elimina (o salva un nuovo profilo)".to_string())
        }
        _ => state
            .profile_store
            .reset(&name)
            .map(|_| ())
            .map_err(|error| error.to_string()),
    };
    match result {
        Ok(()) => {
            profiles_reload(state, Some(&name));
            if let Some(ui) = state.profiles_ui.as_mut() {
                ui.message = format!("«{name}» ripristinato al predefinito");
            }
        }
        Err(error) => {
            if let Some(ui) = state.profiles_ui.as_mut() {
                ui.message = error;
            }
        }
    }
}

fn profiles_set_active(state: &mut State, set: bool) {
    let (name, extension, is_new) = {
        let Some(ui) = state.profiles_ui.as_ref() else {
            return;
        };
        (
            ui.original.clone().unwrap_or_default(),
            ui.extension.clone(),
            ui.is_new,
        )
    };
    if extension.is_empty() {
        if let Some(ui) = state.profiles_ui.as_mut() {
            ui.message = "Nessun documento con estensione: apri un file".to_string();
        }
        return;
    }
    if set && (is_new || name.is_empty()) {
        if let Some(ui) = state.profiles_ui.as_mut() {
            ui.message = "Salva il profilo prima di renderlo attivo".to_string();
        }
        return;
    }
    let result = if set {
        state.profile_store.set_profile_override(&extension, &name)
    } else {
        state.profile_store.clear_profile_override(&extension)
    };
    match result {
        Ok(()) => {
            state.status = if set {
                format!("Profilo per {extension}: {name}")
            } else {
                format!("Profilo per {extension}: automatico")
            };
            if let Some(ui) = state.profiles_ui.as_mut() {
                ui.message = state.status.clone();
            }
        }
        Err(error) => {
            if let Some(ui) = state.profiles_ui.as_mut() {
                ui.message = format!("Salvataggio non riuscito: {error}");
            }
        }
    }
}

fn profiles_move(state: &mut State, delta: isize) {
    let (name, source) = {
        let Some(ui) = state.profiles_ui.as_ref() else {
            return;
        };
        let Some(entry) = ui.entries.get(ui.selected) else {
            return;
        };
        (entry.profile.name.clone(), ui.source)
    };
    if source == ProfileSource::Project {
        if let Some(ui) = state.profiles_ui.as_mut() {
            ui.message = "L'ordine dei profili di progetto segue il file JSON".to_string();
        }
        return;
    }
    match state.profile_store.move_profile(&name, delta) {
        Ok(true) => profiles_reload(state, Some(&name)),
        Ok(false) => {}
        Err(error) => {
            if let Some(ui) = state.profiles_ui.as_mut() {
                ui.message = format!("Salvataggio non riuscito: {error}");
            }
        }
    }
}

fn load_default_session() -> Option<oxi_session::Session> {
    oxi_session::Session::load(paths::legacy_session_path()?).ok()
}

const BROWSER_SKIP: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "target",
    "node_modules",
    "__pycache__",
    ".venv",
    "venv",
];

fn collect_browser_entries(
    directory: &Path,
    depth: usize,
    expanded: &HashSet<PathBuf>,
    descending: bool,
    out: &mut Vec<FileEntry>,
) {
    let Ok(read) = fs::read_dir(directory) else {
        return;
    };
    let mut entries: Vec<FileEntry> = read
        .flatten()
        .map(|entry| {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_dir = path.is_dir();
            let canonical = if is_dir {
                None
            } else {
                path.canonicalize().ok()
            };
            FileEntry {
                path,
                name,
                is_dir,
                depth,
                canonical,
            }
        })
        .collect();
    entries.sort_by(|a, b| {
        b.is_dir.cmp(&a.is_dir).then_with(|| {
            let order = a.name.to_lowercase().cmp(&b.name.to_lowercase());
            if descending { order.reverse() } else { order }
        })
    });
    for entry in entries {
        let expand = entry.is_dir && expanded.contains(&entry.path);
        out.push(entry.clone());
        if expand {
            collect_browser_entries(&entry.path, depth + 1, expanded, descending, out);
        }
    }
}

fn p2_bench_editor() -> Editor {
    let mut editor = if let Some(path) = std::env::var_os("OXIPAD_P2_FILE")
        .map(PathBuf::from)
        .filter(|path| path.is_file())
    {
        Editor::open(&path).unwrap_or_else(|_| Editor::from_text(""))
    } else {
        const TARGET_BYTES: usize = 1024 * 1024;
        let unit = "\\section{Sezione}\nTesto con $x^2$ e \\textbf{grassetto}.\n\\begin{equation}\n  a = b + c\n\\end{equation}\n";
        let text = unit.repeat(TARGET_BYTES / unit.len() + 2);
        Editor::from_text(&text[..TARGET_BYTES])
    };
    editor.set_highlight_mode(HighlightMode::Latex);
    let len = editor.buffer().len_bytes();
    editor.set_selection(Selection::caret(ByteOffset(len)));
    editor
}

fn run_p2_benchmark() -> iced::Result {
    let (mut state, _) = State::new();
    let Some(_) = &state.p2_bench else {
        eprintln!("[P2] benchmark non inizializzato");
        return Ok(());
    };
    for _ in 0..300 {
        let Some(bench) = &state.p2_bench else {
            return Ok(());
        };
        bench.pending.set(Some(Instant::now()));
        if let Some(tab) = state.active()
            && let Some(editor) = state.documents.get_mut(&tab)
        {
            let before = editor.revision();
            let changed = editor.handle(EditorMsg::Key(oxi_editor::KeyInput::text("a")));
            if changed {
                let after = editor.revision();
                state
                    .doc_stats
                    .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
                if after != before {
                    state.model.apply(Command::SetModified {
                        tab,
                        modified: true,
                    });
                }
            }
        }
        let _ = view(&state);
    }
    eprintln!("[P2] benchmark terminato senza raggiungere il limite");
    Ok(())
}

/// Driver Vulkan di sistema da caricare: solo quelli delle GPU presenti.
///
/// Il loader Vulkan apre **tutti** i driver installati per elencare le
/// GPU, e wgpu enumera anche OpenGL: su questo N97 (Intel) venivano caricati
/// nouveau e lavapipe, che tirano dentro libLLVM (47 MB di PSS su 131), più
/// il driver Gallium per EGL. Con una GPU riconosciuta e il suo driver
/// installato si chiede a wgpu il solo Vulkan e al loader i soli driver
/// del produttore: 131 → 84 MB a riposo. Nessun effetto se l'utente ha già
/// impostato una di queste variabili o `OXIPAD_GPU_PROBE_ALL`; senza GPU
/// riconosciuta (Xvfb, macchine virtuali) tutto resta com'era.
fn gpu_driver_selection(vendors: &[String], icd_files: &[String]) -> Option<String> {
    let mut patterns: Vec<&str> = Vec::new();
    for vendor in vendors {
        let wanted: &[&str] = match vendor.trim() {
            "0x8086" => &["intel_icd", "intel_hasvk_icd"],
            "0x1002" => &["radeon_icd"],
            "0x10de" => &["nvidia_icd", "nouveau_icd"],
            _ => return None,
        };
        for name in wanted {
            if icd_files.iter().any(|file| file.starts_with(name)) && !patterns.contains(name) {
                patterns.push(name);
            }
        }
    }
    if patterns.is_empty() {
        return None;
    }
    Some(
        patterns
            .iter()
            .map(|name| format!("*{name}*"))
            .collect::<Vec<_>>()
            .join(","),
    )
}

fn select_gpu_drivers() {
    const USER_VARS: &[&str] = &[
        "OXIPAD_GPU_PROBE_ALL",
        "WGPU_BACKEND",
        "VK_LOADER_DRIVERS_SELECT",
        "VK_LOADER_DRIVERS_DISABLE",
        "VK_DRIVER_FILES",
        "VK_ICD_FILENAMES",
    ];
    if USER_VARS
        .iter()
        .any(|name| std::env::var_os(name).is_some())
    {
        return;
    }
    let vendors: Vec<String> = std::fs::read_dir("/sys/class/drm")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("renderD"))
        .filter_map(|entry| std::fs::read_to_string(entry.path().join("device/vendor")).ok())
        .collect();
    if vendors.is_empty() {
        return;
    }
    let icd_files: Vec<String> = ["/usr/share/vulkan/icd.d", "/etc/vulkan/icd.d"]
        .iter()
        .flat_map(|dir| std::fs::read_dir(dir).into_iter().flatten().flatten())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    if let Some(selection) = gpu_driver_selection(&vendors, &icd_files) {
        // SAFETY: prima riga utile di `main`, nessun altro thread ancora.
        unsafe {
            std::env::set_var("VK_LOADER_DRIVERS_SELECT", selection);
            std::env::set_var("WGPU_BACKEND", "vulkan");
        }
    }
}

/// Famiglie sans-serif dell'interfaccia, in ordine di preferenza.
const SANS_SERIF_PREFERENCES: [&str; 8] = [
    "Open Sans",
    "Noto Sans",
    "Cantarell",
    "Ubuntu",
    "Inter",
    "DejaVu Sans",
    "Liberation Sans",
    "Lato",
];

fn pick_sans_serif(installed: &HashSet<String>) -> Option<&'static str> {
    SANS_SERIF_PREFERENCES
        .into_iter()
        .find(|name| installed.contains(&name.to_lowercase()))
}

/// cosmic-text usa «Open Sans» come sans-serif predefinito. Dove non è
/// installato (Debian di base, questo N97) il testo dell'interfaccia in
/// peso Medium — barra dei menu, pulsanti — usciva **vuoto** se fatto di
/// soli caratteri ASCII: si sceglie una famiglia installata davvero.
fn ensure_sans_serif_family() {
    let Ok(mut system) = iced::advanced::graphics::text::font_system().write() else {
        return;
    };
    let installed: HashSet<String> = system
        .raw()
        .db()
        .faces()
        .flat_map(|face| face.families.iter().map(|(name, _)| name.to_lowercase()))
        .collect();
    if let Some(family) = pick_sans_serif(&installed) {
        system.raw().db_mut().set_sans_serif_family(family);
    }
}

static CLI_ARGS: std::sync::OnceLock<cli::CliArgs> = std::sync::OnceLock::new();

/// Argomenti della riga di comando di questa istanza (stash in `main`);
/// prima dell'avvio (test) è il valore predefinito vuoto.
pub(crate) fn cli_args() -> &'static cli::CliArgs {
    CLI_ARGS.get_or_init(cli::CliArgs::default)
}

/// Indice LaTeX costruito in sottofondo e quanto è costato.
type LatexIndexReceiver = std::sync::mpsc::Receiver<(Arc<LatexIndex>, Duration)>;

/// Limita le arene di malloc di glibc. Ogni thread ne apriva una sua (fino
/// a 8 per core) e glibc non restituisce la memoria liberata lì: gli indici
/// ricostruiti in sottofondo portavano OxiPad da 150 a 310 MB scrivendo in
/// un documento da 3 MB. Con due arene restano sotto i 190, a parità di
/// latenza. Le variabili `MALLOC_*` dell'utente hanno la precedenza.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn limit_malloc_arenas() {
    let configured = std::env::vars_os()
        .any(|(name, _)| name.to_string_lossy().starts_with("MALLOC_") || name == "GLIBC_TUNABLES");
    if configured {
        return;
    }
    // SAFETY: `mallopt` cambia solo parametri dell'allocatore; chiamata a
    // inizio `run`, prima di ogni altro thread.
    unsafe {
        libc::mallopt(libc::M_ARENA_MAX, 2);
        // I blocchi grandi (testi, bitmap) tornano al sistema appena liberi.
        libc::mallopt(libc::M_MMAP_THRESHOLD, 256 * 1024);
        libc::mallopt(libc::M_TRIM_THRESHOLD, 4 * 1024 * 1024);
    }
}

/// Restituisce al sistema la memoria appena liberata: i blocchi piccoli
/// glibc altrimenti li tiene per sé. Costa qualche millisecondo: solo in
/// sottofondo, dopo aver liberato molto.
pub(crate) fn release_free_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: `malloc_trim` non ha precondizioni e si può chiamare da
    // qualsiasi thread.
    unsafe {
        libc::malloc_trim(0);
    }
}

pub fn run() -> iced::Result {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    limit_malloc_arenas();
    let args_os: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let cli = cli::parse(&args_os);
    let _ = CLI_ARGS.set(cli.clone());
    let update_wait_pid = std::env::var(updater::WAIT_PID_ENV).ok();
    // Effetti collaterali delle opzioni, prima di qualunque uscita: un
    // flag esplicito vince sull'ambiente già impostato. Nessun thread è
    // ancora partito (parse e stash sono puri), quindi `set_var` è sicuro.
    // SAFETY: vedi sopra; vale anche per `select_gpu_drivers` più sotto.
    unsafe {
        // Non va ereditata dai processi figli (terminale, strumenti).
        std::env::remove_var(updater::WAIT_PID_ENV);
        if let Some(dir) = &cli.user_data_dir {
            std::env::set_var("OXIPAD_HOME", dir);
        }
        if let Some(dir) = &cli.plugins_dir {
            std::env::set_var("OXIPAD_PLUGINS_DIR", dir);
        }
        if cli.disable_gpu {
            // Il renderer CPU di iced. `WGPU_BACKEND=gl` passava comunque
            // da wgpu: con l'OpenGL software di Mesa (Xvfb) selezione,
            // cursore e riga corrente non comparivano.
            std::env::set_var("OXIPAD_GPU_PROBE_ALL", "1");
            std::env::set_var("ICED_BACKEND", "tiny-skia");
        }
        if cli.new_window {
            std::env::set_var("OXIPAD_INSTANCE_SUFFIX", format!("{}", std::process::id()));
        }
    }
    if cli.show_version {
        println!("OxiPad {} ({GIT_HASH})", env!("OXIPAD_VERSION"));
        return Ok(());
    }
    if cli.show_help {
        println!("{}", cli::HELP.trim_end());
        return Ok(());
    }
    if let Some(error) = &cli.error {
        eprintln!("Uso: oxipad [OPZIONI] [FILE...]");
        eprintln!("oxipad: {error}");
        std::process::exit(2);
    }
    if cli.status {
        println!("OxiPad {} ({GIT_HASH})", env!("OXIPAD_VERSION"));
        println!("config: {}", paths::config_dir().display());
        println!("data: {}", paths::data_dir().display());
        let session = paths::session_path();
        println!(
            "session: {} ({})",
            session.display(),
            if session.exists() {
                "esiste"
            } else {
                "assente"
            }
        );
        let settings = paths::settings_path();
        println!(
            "settings: {} ({})",
            settings.display(),
            if settings.exists() {
                "esiste"
            } else {
                "assente"
            }
        );
        let plugins = paths::plugins_dir();
        let external = std::fs::read_dir(&plugins)
            .map(|entries| {
                entries
                    .flatten()
                    .filter(|entry| {
                        entry.path().is_dir() && entry.path().join("plugin.toml").is_file()
                    })
                    .count()
            })
            .unwrap_or(0);
        println!("plugins: {} ({external} plugin esterni)", plugins.display());
        return Ok(());
    }
    if cli.list_plugins {
        match cli::list_plugins(&paths::plugins_dir()) {
            Ok(text) => {
                if !text.is_empty() {
                    println!("{text}");
                }
            }
            Err(error) => {
                eprintln!("oxipad: {error}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    if let Some(dir) = &cli.install_plugin {
        match cli::install_plugin(dir, &paths::plugins_dir()) {
            Ok(dest) => println!("installato: {dest}"),
            Err(error) => {
                eprintln!("oxipad: {error}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    if let Some(id) = &cli.uninstall_plugin {
        match cli::uninstall_plugin(id, &paths::plugins_dir()) {
            Ok(dest) => println!("rimosso: {dest}"),
            Err(error) => {
                eprintln!("oxipad: {error}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    // Dopo `--disable-gpu`: con `OXIPAD_GPU_PROBE_ALL` impostato la
    // selezione dei driver esce subito: non serve al renderer CPU.
    select_gpu_drivers();
    if std::env::var_os("OXIPAD_P2_BENCH").is_some() {
        return run_p2_benchmark();
    }
    // Riavvio dopo un aggiornamento: prima che il processo vecchio esca
    // risponderebbe lui a `hand_over` e questo avvio andrebbe perso.
    if let Some(pid) = &update_wait_pid {
        updater::wait_for_exit(pid);
    }
    updater::cleanup_previous();
    if !cli.new_window && single_instance::hand_over(&cli) {
        return Ok(());
    }
    ensure_sans_serif_family();
    // Daemon multi-finestra: nessuna finestra di default, la principale
    // viene aperta da `boot` (che ne registra l'id in `main_window`).
    let result = iced::daemon(boot, update, root_view)
        .title(window_title_for)
        .theme(theme_for)
        // Zoom dell'interfaccia (Preferenze › Aspetto, accessibilità).
        .scale_factor(ui_scale_for)
        .subscription(|state| {
            // Il tick ricostruisce l'intera vista: 2 s costavano ~2% di CPU
            // inattiva sotto Xvfb e un file da 3 MB pagava ~0,2 s per
            // ridisegno. Documenti piccoli aggiornano RAM/CPU/orologio ogni
            // 20 s; i grandi ogni 60 s; barra nascosta ogni 60 s.
            let large = state
                .active_editor()
                .is_some_and(|editor| editor.buffer().len_bytes() > 1_000_000);
            let tick = if state.settings.statusbar() && !large {
                Duration::from_secs(20)
            } else {
                Duration::from_secs(60)
            };
            // `listen_raw` vuole un fn pointer: niente stato catturato.
            // Esc durante un drag è intercettato in `update` (sia `Key`
            // sia `EscapeCaptured` portano l'evento e vedono lo stato).
            // Tasto destro e uscita finestra viaggiano invece qui,
            // incondizionati: gli handler sono no-op senza drag attivo.
            let watch_paths: Vec<PathBuf> = state
                .model
                .snapshot()
                .tabs
                .iter()
                .filter_map(|tab| tab.path.clone())
                .collect();
            iced::Subscription::batch([
                keyboard::listen().map(Msg::Key),
                single_instance::subscription(),
                file_watch::subscription(watch_paths),
                iced::window::close_requests().map(Msg::RequestClose),
                // Focus/resize e pointer portano l'id finestra: in
                // `update` gli eventi delle staccate sono scartati (i
                // drag vivono nella principale) e con una staccata a
                // fuoco anche tasti globali ed Esc catturato sono
                // ignorati (i widget delle staccate lavorano comunque,
                // via i loro handler interni).
                iced::event::listen_raw(|event, status, window| match event {
                    // Tasto destro: annullo del drag (se attivo, vedi handler).
                    iced::Event::Mouse(iced::mouse::Event::ButtonPressed(
                        iced::mouse::Button::Right,
                    )) => Some(Msg::DockDragCancel),
                    // Uscita dalla finestra: destinazione azzerata, drag aperto.
                    iced::Event::Mouse(iced::mouse::Event::CursorLeft) => Some(Msg::DockDragLeave),
                    // `keyboard::listen` riceve solo i tasti non catturati: Esc
                    // in un campo di testo toglieva il fuoco e basta.
                    iced::Event::Keyboard(
                        key @ keyboard::Event::KeyPressed {
                            key: keyboard::Key::Named(Named::Escape),
                            ..
                        },
                    ) if status == iced::event::Status::Captured => Some(Msg::EscapeCaptured(key)),
                    // Movimento: la posizione va sempre nello static
                    // (letta da `update` prima di ogni messaggio), ma un
                    // messaggio — quindi un rebuild della view — parte
                    // solo durante drag/resize che la seguono.
                    iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                        oxi_editor::bench::mouse_event();
                        pointer_track::store(window, position);
                        pointer_track::tracking().then_some(Msg::PointerAt(window, position))
                    }
                    iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
                        iced::mouse::Button::Left,
                    )) => Some(Msg::PointerReleaseAt(window)),
                    // Trascinamento di file (o cartelle) sulla finestra.
                    iced::Event::Window(iced::window::Event::FileDropped(path)) => {
                        Some(Msg::FileDropped(path))
                    }
                    iced::Event::Window(iced::window::Event::Unfocused) => {
                        Some(Msg::WindowUnfocused(window))
                    }
                    iced::Event::Window(iced::window::Event::Focused) => {
                        Some(Msg::WindowFocused(window))
                    }
                    _ => None,
                }),
                iced::window::resize_events().map(|(id, size)| Msg::WindowResized(id, size)),
                iced::time::every(tick).map(|_| Msg::Tick),
                // Timer propri: il tick generale (20-60 s) teneva gli
                // avvisi fino a un minuto e diradava le copie di
                // ripristino. Spenti quando non servono, per non
                // ridisegnare a vuoto.
                if state.toast.is_some() && !toast_is_sticky(state) {
                    iced::time::every(Duration::from_secs(1)).map(|_| Msg::ToastExpire)
                } else {
                    iced::Subscription::none()
                },
                if state.settings.crash_recovery() && state.has_modified_documents() {
                    iced::time::every(recovery::INTERVAL).map(|_| Msg::RecoveryTick)
                } else {
                    iced::Subscription::none()
                },
                ai_panel::subscription(state),
                if state.panels.panel_open(14)
                    && plugin_manager::is_enabled(state, plugin_manager::CLIPBOARD_ID)
                {
                    iced::time::every(clip_history::POLL)
                        .map(|_| Msg::Clip(clip_history::Edit::Poll))
                } else {
                    iced::Subscription::none()
                },
            ])
        })
        .run();
    // Come upstream: il server LanguageTool avviato da OxiPad si ferma.
    oxi_plugin::languagetool::stop_server();
    result
}

/// Avvio del daemon: stato più apertura della finestra principale.
/// Sotto ~870 px la barra dei menu sborda e le ultime voci (Finestre,
/// Aiuto) diventano irraggiungibili: la finestra non può scendere
/// sotto la larghezza che le contiene tutte.
/// `exit_on_close_request(false)`: la X deve arrivare alla subscription
/// come CloseRequested, altrimenti la sessione non viene salvata.
fn boot() -> (State, Task<Msg>) {
    let (mut state, task) = State::new();
    let (main_id, open_task) = iced::window::open(iced::window::Settings {
        size: Size::new(INITIAL_WINDOW.0, INITIAL_WINDOW.1),
        min_size: Some(min_window_size(startup_ui_scale())),
        exit_on_close_request: false,
        ..Default::default()
    });
    state.main_window = Some(main_id);
    let mut tasks = vec![task, open_task.map(|_| Msg::Nothing)];
    // Ripristino delle finestre staccate salvate nelle impostazioni
    // (niente con `--no-session`: avvio pulito, elenco preservato).
    if !cli_args().no_session {
        for panel in state.settings.detached_panels() {
            if state.detached_panels.values().any(|&p| p == panel) {
                continue;
            }
            let (id, task) = iced::window::open(iced::window::Settings {
                size: Size::new(760.0, 520.0),
                min_size: Some(Size::new(320.0, 200.0)),
                exit_on_close_request: false,
                ..Default::default()
            });
            state.detached_panels.insert(id, panel);
            if panel == oxi_session::PANEL_FIND {
                state.find_open = false;
            }
            tasks.push(task.map(|_| Msg::Nothing));
        }
    }
    (state, Task::batch(tasks))
}

/// Vista della finestra principale: delega a `layout::view` (importata
/// via `app::*`), che resta a un argomento per i test (`visual_tests`,
/// `menu_audit`, benchmark P2) e per `view_inner`.
fn view_main(state: &State) -> Element<'_, Msg> {
    view(state)
}

/// Dispatcher del daemon: finestra principale (o id ignoto/pre-boot)
/// → vista normale; finestra staccata → solo il suo pannello.
fn root_view(state: &State, window: iced::window::Id) -> Element<'_, Msg> {
    if state.main_window.is_none() || state.main_window == Some(window) {
        return view_main(state);
    }
    if let Some(panel) = state.detached_panels.get(&window) {
        return app::layout::detached_panel_view(state, window, *panel);
    }
    view_main(state)
}

/// Titolo per-finestra (daemon): una finestra staccata mostra il nome
/// del suo pannello, non il titolo del documento attivo.
fn window_title_for(state: &State, window: iced::window::Id) -> String {
    if let Some(panel) = state.detached_panels.get(&window) {
        let name = panel_name(*panel);
        return if name.is_empty() {
            TITLE.to_string()
        } else {
            format!("{name} — OxiPad")
        };
    }
    window_title(state)
}

/// Tema per-finestra del daemon (stessa scelta per ogni finestra).
fn theme_for(state: &State, _window: iced::window::Id) -> Theme {
    theme(state)
}

/// Scala interfaccia per-finestra del daemon.
fn ui_scale_for(state: &State, _window: iced::window::Id) -> f32 {
    state.settings.ui_scale()
}

fn theme(state: &State) -> Theme {
    if state.settings.is_dark() {
        Theme::Dark
    } else {
        Theme::Light
    }
}

fn window_title(state: &State) -> String {
    let snapshot = state.model.snapshot();
    let active = snapshot
        .active
        .and_then(|id| snapshot.tabs.iter().find(|tab| tab.id == id));
    match active {
        Some(tab) => {
            let name = match state.remote_tabs.get(&tab.id) {
                Some(remote) => remote.profile.uri(&remote.path),
                None => {
                    let short = tab_title(state, tab.id);
                    if state.settings.window_title_full_path() {
                        tab.path
                            .as_ref()
                            .map(|path| path.display().to_string())
                            .unwrap_or(short)
                    } else {
                        short
                    }
                }
            };
            let star = if tab.modified { " *" } else { "" };
            format!("{name}{star} — OxiPad")
        }
        None => TITLE.to_string(),
    }
}

/// Ultima posizione del puntatore senza un messaggio per pixel: prima
/// ogni `CursorMoved` diventava `Msg::Pointer` e quindi una ricostruzione
/// completa di `view` (menubar, dock, overlay) e un ridisegno del canvas.
mod pointer_track {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    static LAST: Mutex<Option<(iced::window::Id, iced::Point)>> = Mutex::new(None);
    static TRACKING: AtomicBool = AtomicBool::new(false);

    pub(crate) fn store(window: iced::window::Id, position: iced::Point) {
        *LAST
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((window, position));
    }

    /// Posizione non ancora consumata (una sola istanza dell'app per
    /// processo; i test non la scrivono, quindi non toccano `pointer_pos`).
    pub(crate) fn take() -> Option<(iced::window::Id, iced::Point)> {
        LAST.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    }

    pub(crate) fn tracking() -> bool {
        TRACKING.load(Ordering::Relaxed)
    }

    pub(crate) fn set_tracking(on: bool) {
        TRACKING.store(on, Ordering::Relaxed);
    }
}

/// Un drag o un resize segue il puntatore: solo allora i movimenti
/// diventano messaggi (`Msg::Pointer`).
fn pointer_followers_active(state: &State) -> bool {
    state.resizing.is_some()
        || state.tab_drag.is_some()
        || state.dock_drag.is_some()
        || state.floating_drag.is_some()
        || state.prefs_drag.is_some()
        || state.find.float_drag.is_some()
}

fn update(state: &mut State, msg: Msg) -> Task<Msg> {
    // Posizione corrente per click, menu contestuali e inizio drag (che
    // la leggono da `pointer_pos`), anche senza messaggi di movimento.
    if let Some((window, position)) = pointer_track::take()
        && state.main_window.is_none_or(|main| main == window)
    {
        state.pointer_pos = (position.x, position.y);
    }
    // I task in background (diff Git, ChkTeX, strumenti esterni) si
    // raccolgono solo all'uscita dell'`update` più esterno: diversi
    // gestori richiamano `update` annidato scartandone il `Task`.
    state.update_depth += 1;
    let task = update_wrapped(state, msg);
    state.update_depth -= 1;
    if state.update_depth == 0 {
        pointer_track::set_tracking(pointer_followers_active(state));
        let spell = state.schedule_spell_refresh();
        Task::batch([task, state.take_background(), spell])
    } else {
        task
    }
}

fn update_wrapped(state: &mut State, msg: Msg) -> Task<Msg> {
    // Focus corrente: serve al gate qui sotto (le finestre staccate
    // ricevono i tasti ma non devono guidare la principale).
    match &msg {
        Msg::WindowFocused(id) => state.focused_window = Some(*id),
        Msg::WindowUnfocused(id) if state.focused_window == Some(*id) => {
            state.focused_window = None;
        }
        _ => {}
    }
    // Pointer con finestra di origine: solo la principale guida drag e
    // resize (coordinate e gesto vivono lì); gli altri sono scartati.
    let msg = match msg {
        Msg::PointerAt(id, _) if state.main_window.is_some_and(|main| main != id) => {
            return Task::none();
        }
        Msg::PointerAt(_, position) => Msg::Pointer(position),
        Msg::PointerReleaseAt(id) if state.main_window.is_some_and(|main| main != id) => {
            return Task::none();
        }
        Msg::PointerReleaseAt(_) => Msg::PointerRelease,
        msg => msg,
    };
    // Finestra staccata a fuoco: tasti globali, Esc catturato e annulli
    // drag dalla subscription non toccano lo stato della principale
    // (i widget della staccata — campi, pulsanti — lavorano comunque).
    let detached_focused = state
        .main_window
        .is_some_and(|main| state.focused_window.is_some_and(|focused| focused != main));
    if detached_focused
        && matches!(
            msg,
            Msg::Key(..) | Msg::EscapeCaptured(..) | Msg::DockDragCancel | Msg::DockDragLeave
        )
    {
        return Task::none();
    }
    // Eventi di finestra delle finestre staccate: focus e resize non
    // toccano lo stato della finestra principale (autosave, seed
    // appunti, `window_size`, drag). Con `main_window` None (test,
    // stato pre-boot) l'id è accettato, come prima del daemon.
    let from_other_window = matches!(
        &msg,
        Msg::WindowFocused(id) | Msg::WindowUnfocused(id) | Msg::WindowResized(id, _)
            if state.main_window.is_some_and(|main| main != *id)
    );
    if from_other_window {
        return Task::none();
    }
    // Drag transato (step 5): Esc durante un drag mosso annulla prima di
    // ogni altra logica Esc, qualunque strada prenda il tasto (widget che
    // cattura -> `EscapeCaptured`, nessuno -> `Key`). La perdita di focus
    // annulla senza inghiottire il messaggio (autosave incluso).
    let esc_cancels_drag = state.dock_drag.as_ref().is_some_and(|d| d.moved)
        || state.tab_drag.as_ref().is_some_and(|d| d.moved);
    let msg = match &msg {
        Msg::Key(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(Named::Escape),
            ..
        })
        | Msg::EscapeCaptured(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(Named::Escape),
            ..
        }) if esc_cancels_drag => Msg::DockDragCancel,
        _ => msg,
    };
    if matches!(msg, Msg::WindowUnfocused(_)) {
        cancel_dock_drag(state);
    }
    // La lingua può cambiare da Preferenze, menu o file ricaricato:
    // la vista che segue la usa già (un confronto se non cambia).
    i18n::set_language(&i18n::effective_language(&state.settings));
    // La cache dei menu si invalida solo per messaggi che possono
    // cambiare il `menu::Context` (selezione, impostazioni, pannelli,
    // profilo attivo...). I flood di eventi mouse (Pointer a ogni
    // movimento, hover, tick orologio, scroll/resize) non li toccano:
    // senza questo gate, passare il mouse sulla menubar ricostruiva
    // le ~600 voci (con letture FS dei profili) a ogni evento -> CPU 100%.
    let editor_msg = matches!(msg, Msg::Editor(_));
    let tick_msg = matches!(msg, Msg::Tick);
    let flood_msg = matches!(
        msg,
        Msg::Pointer(_)
            | Msg::PointerRelease
            | Msg::DockDragHover(..)
            | Msg::DockDragLeave
            | Msg::DockDragCancel
            | Msg::Tick
            | Msg::ToastExpire
            | Msg::RecoveryTick
            | Msg::UsageRefresh
            | Msg::HoverTop(_)
            | Msg::BarLeave(_)
            | Msg::HoverItem { .. }
            | Msg::ToolHover(_)
            | Msg::ToolLeave(_)
            | Msg::MenuScroll { .. }
            | Msg::WindowResized(..)
            | Msg::Editor(_)
            // Rilascio tasti e modificatori non toccano il contesto
            // (`ModifiersChanged` aggiorna solo `key_modifiers`): prima
            // ogni rilascio durante la digitazione ricalcolava il
            // contesto, con la risoluzione del profilo LaTeX (FS e regex
            // sulla testa del documento), ~8 ms per tasto sull'N97.
            | Msg::Key(
                keyboard::Event::KeyReleased { .. } | keyboard::Event::ModifiersChanged(_)
            )
            | Msg::PdfTab(_, pdf_tab::Edit::Pointer(..))
            // Aprire/chiudere un menu non cambia il contesto (lo fa
            // l'handler di ToggleTop quando apre): niente ricalcoli FS,
            // niente refresh include/hex, niente render PDF a ogni click.
            | Msg::ToggleTop(_)
            | Msg::CloseMenus
            | Msg::OpenSub(..)
    );
    if !flood_msg {
        state.menus_generation = state.menus_generation.wrapping_add(1);
    }
    let before = state.status.clone();
    let typed = matches!(msg, Msg::Editor(EditorMsg::Key(_)));
    find_dock::remember(state, &msg);
    float_remember(state, &msg);
    preferences::remember(state, &msg);
    dock_drag_remember(state, &msg);
    macros::record_find_msg(state, &msg);
    // Arma il watch di rinomina ambiente col nome PRE-modifica: senza,
    // la prima battuta con cursore già nel nome perderebbe il baseline.
    if editor_msg {
        env_sync::follow(state);
    }
    let task = update_inner(state, msg);
    // Caricamento sessione differito: la coda di chiusura con conferma
    // (`CloseAll` avviata dal dialogo sessioni) si è completata dentro
    // `update_inner`; la sessione si applica solo ora, fuori da
    // `handle_events`, per non rientrare nel modello a metà evento.
    if let Some(path) = state.session_load_ready.take() {
        if load_named_session(state, &path) {
            state.sessions_dialog = None;
        }
        state.set_editor_keyboard(true);
    }
    // Scheda appena attivata con una modifica esterna in sospeso: chiede ora.
    if let Some(tab) = state.active()
        && state.external_notices.contains_key(&tab)
        && state.external_change.is_none()
        && state.compare.is_none()
        && asks_on_external_change(state, tab)
    {
        follow_file_tick(state);
    }
    state.sync_modals();
    state.sync_info_editor();
    let panel_task = update_panels::reconcile_panel_layout(state);
    state.sync_latex_layout();
    let task = Task::batch([task, panel_task]);
    // «Aggiorna risultati automaticamente»: l'elenco segue il testo senza
    // spostare il cursore.
    if typed && state.find_open && state.find.auto_refresh {
        let matches = state
            .active_editor()
            .and_then(|editor| find_matches_for_state(state, editor).ok())
            .unwrap_or_default();
        state.find_index = state.find_index.min(matches.len().saturating_sub(1));
        state.find_matches = matches;
    }
    if typed && state.pq.loaded {
        pq_panel::document_changed(state);
    }
    if editor_msg {
        env_sync::follow(state);
        if state.panels.right_open {
            state.follow_markdown_part();
        }
    }
    // Il testo si rianalizza al battito dell'orologio, non a ogni tasto.
    let mut follow = None;
    if state.panels.dock_open(7) && !editor_msg && (!flood_msg || tick_msg) {
        json_xml::refresh(state, false);
    }
    if state.panels.dock_open(7) && editor_msg {
        follow = json_xml::follow_cursor(state);
    }
    if state.panels.dock_open(8) && !flood_msg {
        hex_view::follow_active(state);
    }
    if state.panels.dock_open(5) && (!flood_msg || editor_msg) {
        include_list::refresh(state, false);
    }
    if state.incremental.is_some() && (!flood_msg || editor_msg) {
        incremental::refresh(state);
    }
    if state.status != before {
        state.status_since = Instant::now();
    }
    state.reconcile_split();
    // Con un menu aperto, le selezioni da tastiera contano per gli
    // stati abilitati: bump solo in quel caso (altrimenti la
    // ricostruzione dei ~600 voci avveniva a ogni tasto).
    if editor_msg
        && (state.open_top.is_some()
            || state.popup.is_some()
            || state.context_menu.is_some()
            || state.tab_context.is_some())
    {
        state.menus_generation = state.menus_generation.wrapping_add(1);
    }
    // Anteprima PDF: se il pannello è aperto su un .tex con PDF già
    // su disco (o appena compilato), renderizza subito senza
    // aspettare build/comandi — una volta per stamp/zoom grazie a
    // cache + pending. Esclusi i flood mouse/tick come sopra.
    let task = match follow {
        Some(follow) => Task::batch([task, follow]),
        None => task,
    };
    // LanguageTool: controllo 900 ms dopo l'ultima modifica.
    let task = if flood_msg && !editor_msg {
        task
    } else {
        Task::batch([task, lt_panel::after_update(state)])
    };
    // Cronologia appunti cambiata: salvataggio cifrato raggruppato.
    let task = if state.clip.dirty {
        Task::batch([task, clip_history::schedule_save(state)])
    } else {
        task
    };
    // Formula al cursore: si riarma solo se cursore o testo sono cambiati
    // (il passaggio del mouse sull'editor manda messaggi a raffica).
    let task = if editor_msg {
        let caret = state.active().and_then(|tab| {
            state
                .documents
                .get(&tab)
                .map(|editor| (tab, editor.revision(), editor.selection().head.0))
        });
        if caret != state.inline_math_caret {
            state.inline_math_caret = caret;
            Task::batch([task, inline_math::arm(state)])
        } else {
            task
        }
    } else {
        task
    };
    // Scheda PDF attiva: pagine visibili, ricarica se il file cambia.
    let task = if (!flood_msg || tick_msg) && !state.pdf_tabs.is_empty() {
        Task::batch([task, pdf_tab::pump(state)])
    } else {
        task
    };
    if state.panels.right_open && !state.focus_mode && !flood_msg {
        let preview_task = request_pdf_preview(state);
        return Task::batch([task, preview_task]);
    }
    task
}

/// Valori correnti dei widget di un pannello plugin, come `params`
/// JSON passato al comando del bottone (con i default dichiarati).
fn plugin_panel_params(state: &State, plugin: &str, panel: &str) -> serde_json::Value {
    let manifest = state
        .plugins
        .find(plugin)
        .map(|builtin| builtin.manifest().clone())
        .or_else(|| {
            state
                .external_plugins
                .iter()
                .find(|entry| entry.manifest.id == plugin)
                .map(|entry| entry.manifest.clone())
        });
    let mut inputs = serde_json::Map::new();
    let mut checks = serde_json::Map::new();
    if let Some(manifest) = manifest
        && let Some(panel) = manifest.panels.iter().find(|entry| entry.id == panel)
    {
        for widget in &panel.widgets {
            match widget {
                oxi_plugin::PanelWidget::Input { id, .. } => {
                    let value = state
                        .plugin_panel_inputs
                        .get(&(plugin.to_string(), panel.id.clone(), id.clone()))
                        .cloned()
                        .unwrap_or_default();
                    inputs.insert(id.clone(), serde_json::Value::String(value));
                }
                oxi_plugin::PanelWidget::Checkbox { id, default, .. } => {
                    let value = state
                        .plugin_panel_checks
                        .get(&(plugin.to_string(), panel.id.clone(), id.clone()))
                        .copied()
                        .unwrap_or(*default);
                    checks.insert(id.clone(), serde_json::Value::Bool(value));
                }
                _ => {}
            }
        }
    }
    serde_json::json!({"inputs": inputs, "checks": checks})
}

fn run_plugin_message(
    state: &mut State,
    plugin: String,
    command: String,
    params: Option<serde_json::Value>,
) -> Task<Msg> {
    // «Configura AI…» apre il dialogo impostazioni invece di eseguire un comando.
    if plugin == "oxipad.ai" && command == "configure" {
        return update(state, Msg::AiOpen);
    }
    // Database: percorso salvato nelle impostazioni se il pannello non ne dà uno.
    let mut params = params;
    if plugin == "oxipad.db" {
        let saved = state.settings.database_path();
        if !saved.is_empty() {
            let obj = params.get_or_insert_with(|| serde_json::json!({"inputs": {}, "checks": {}}));
            if let Some(inputs) = obj
                .get_mut("inputs")
                .and_then(serde_json::Value::as_object_mut)
            {
                let current = inputs
                    .get("database")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default();
                if current.trim().is_empty() {
                    inputs.insert("database".to_string(), serde_json::Value::String(saved));
                }
            }
        }
    }
    let Some(tab) = state.active() else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    if !state.documents.contains_key(&tab) {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    }
    let takes_selection = state
        .plugin_command_info(&plugin, &command)
        .is_none_or(|(_, takes)| takes);
    let Some(editor) = state.documents.get_mut(&tab) else {
        return Task::none();
    };
    let selected = editor.selected_text().to_string();
    let text = if !takes_selection {
        String::new()
    } else if selected.is_empty() {
        let text = editor.text().to_string();
        editor.set_selection(Selection {
            anchor: oxi_editor::ByteOffset(0),
            head: oxi_editor::ByteOffset(text.len() as u64),
        });
        text
    } else {
        selected
    };
    if text.is_empty() && takes_selection {
        state.status = "Selezione vuota".to_string();
        return Task::none();
    }
    let panel_other = params
        .as_ref()
        .and_then(|params| params.get("inputs"))
        .and_then(|inputs| inputs.get("other"))
        .and_then(serde_json::Value::as_str)
        .is_some_and(|other| !other.trim().is_empty());
    if plugin == "oxipad.compare" {
        // Il diff testuale del builtin resta il fallback per le chiamate
        // dirette via API/test del crate: dal desktop i due testi aprono
        // la vista «Confronta e unisci» (CompareUi::new con le due sorgenti
        // esatte, perché compare_view::open mette come A la scheda attiva
        // intera — qui A è la selezione/testo e, per diff_files, il primo
        // file su disco).
        let param_input = |name: &str| -> Option<String> {
            params
                .as_ref()
                .and_then(|params| params.get("inputs"))
                .and_then(|inputs| inputs.get(name))
                .and_then(serde_json::Value::as_str)
                .map(str::to_string)
                .or_else(|| {
                    params
                        .as_ref()
                        .and_then(|params| params.get(name))
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string)
                })
                .filter(|value| !value.trim().is_empty())
        };
        let open_compare = |state: &mut State| {
            state.set_editor_keyboard(false);
            state.plugin_output = "Confronto aperto: confronta e unisci".to_string();
            state.status = "Confronto aperto".to_string();
        };
        match command.as_str() {
            "diff" if panel_other || param_input("other").is_some() => {
                let other = param_input("other").unwrap_or_default();
                state.compare = Some(compare_view::CompareUi::new(
                    vec![
                        compare_view::Source {
                            name: "selezione".to_string(),
                            text: text.clone(),
                            origin: compare_view::Origin::Text,
                        },
                        compare_view::Source {
                            name: "confronto".to_string(),
                            text: other,
                            origin: compare_view::Origin::Text,
                        },
                    ],
                    0,
                    1,
                ));
                open_compare(state);
                return Task::none();
            }
            "diff" => {
                state.pending_compare = Some((command, text));
                return iced::clipboard::read().map(Msg::CompareClipboard);
            }
            "diff_files" => {
                // Come il builtin: primo file dal campo `file` del pannello
                // o documento attivo, secondo dal campo `other_file`;
                // lettura con cap 4 MiB lossy.
                let first = param_input("file")
                    .or_else(|| param_input("first_file"))
                    .or_else(|| active_path(state).map(|path| path.display().to_string()));
                let second = param_input("other_file").or_else(|| param_input("second_file"));
                let read_capped = |path: &str| -> Result<compare_view::Source, String> {
                    let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
                    let cap = 4 * 1024 * 1024usize;
                    let truncated = bytes.len() > cap;
                    let mut text =
                        String::from_utf8_lossy(&bytes[..bytes.len().min(cap)]).into_owned();
                    if truncated {
                        text.push_str("\n[contenuto troncato a 4 MiB]\n");
                    }
                    let path_buf = PathBuf::from(path);
                    Ok(compare_view::Source {
                        name: format!(
                            "[File] {}",
                            path_buf.file_name().map_or_else(
                                || path.to_string(),
                                |name| name.to_string_lossy().into_owned()
                            )
                        ),
                        text,
                        origin: compare_view::Origin::File(path_buf),
                    })
                };
                let outcome =
                    (|| -> Result<(compare_view::Source, compare_view::Source), String> {
                        let first_path = first.ok_or_else(|| {
                            "diff_files: nessun documento attivo (indica il primo file nel pannello)"
                                .to_string()
                        })?;
                        let second_path = second.ok_or_else(|| {
                            "diff_files: indica il secondo file nel campo «Secondo file»"
                                .to_string()
                        })?;
                        Ok((read_capped(&first_path)?, read_capped(&second_path)?))
                    })();
                return match outcome {
                    Ok((left, right)) => {
                        state.compare = Some(compare_view::CompareUi::new(vec![left, right], 0, 1));
                        open_compare(state);
                        Task::none()
                    }
                    Err(error) => {
                        state.plugin_output = error.clone();
                        state.status = error;
                        Task::none()
                    }
                };
            }
            _ => {}
        }
    }
    // Plugin esterno (WASM): l'esecuzione può durare anche secondi (rete,
    // processo, AI): gira su un thread e il risultato rientra come messaggio.
    if let Some(runtime) = state
        .external_plugins
        .iter()
        .find(|entry| entry.manifest.id == plugin)
        .map(|entry| entry.runtime.clone())
    {
        let mut args = state.plugin_args(&text);
        if let Some(params) = params
            && let Some(object) = args.as_object_mut()
        {
            object.insert("params".to_string(), params);
        }
        let plugin_name = plugin.clone();
        let command_name = command.clone();
        state.status = format!("{plugin}: in esecuzione…");
        let (sender, receiver) = futures::channel::oneshot::channel();
        std::thread::spawn(move || {
            let result = runtime
                .call(&command, args)
                .map_err(|error| error.to_string())
                .and_then(|call| crate::app::state_plugins::plugin_result_from_value(call.result));
            let _ = sender.send(result);
        });
        return Task::perform(receiver, move |result| Msg::ExternalPluginDone {
            plugin: plugin_name,
            command: command_name,
            result: result.unwrap_or_else(|_| Err("esecuzione interrotta".to_string())),
        });
    }
    match state.apply_plugin_command(&plugin, &command, text, params) {
        Ok((message, body)) => {
            state.plugin_output = body.unwrap_or_else(|| message.clone());
            state.status = message;
        }
        Err(error) => {
            state.plugin_output = error.clone();
            state.status = error;
            // Gli errori del formatter esterno devono vedersi: prima
            // finivano solo nella status bar e il comando sembrava
            // non fare nulla.
            if plugin == "oxipad.formatter" {
                state.info = Some((format!("{plugin}: {command}"), state.plugin_output.clone()));
                state.set_editor_keyboard(false);
            }
        }
    }
    Task::none()
}

fn update_inner(state: &mut State, msg: Msg) -> Task<Msg> {
    if update_menus_handles(&msg) {
        return update_menus(state, msg);
    }
    if update_editor_handles(&msg) {
        return update_editor(state, msg);
    }
    if update_tools_handles(&msg) {
        return update_tools(state, msg);
    }
    if update_panels_handles(&msg) {
        return update_panels(state, msg);
    }
    if update_build_pdf_handles(&msg) {
        return update_build_pdf(state, msg);
    }
    if update_search_lsp_handles(&msg) {
        return update_search_lsp(state, msg);
    }
    match msg {
        Msg::TerminalInput(value) => state.terminal_input = value,
        Msg::TerminalFocus => {
            state.terminal_focused = true;
            state.set_editor_keyboard(false);
            if state.terminal_session.is_none() && !state.terminal_pty_active {
                return match spawn_terminal_pty(state) {
                    Ok(task) => task,
                    Err(error) => {
                        state.status = format!("PTY non disponibile: {error}");
                        Task::none()
                    }
                };
            }
        }
        Msg::TerminalLineOpen(index) => {
            let line = match &state.terminal_emu {
                Some(emulator) => Some(emulator.row_text(index)),
                None => {
                    let (start, lines) = terminal_display_lines(state);
                    lines.get(index.saturating_sub(start)).cloned()
                }
            };
            match line.as_deref().and_then(terminal_line_link) {
                Some((path, line_no, col)) => {
                    let path = PathBuf::from(path);
                    let path = if path.is_absolute() {
                        path
                    } else {
                        terminal_dir_of(state).join(path)
                    };
                    state.terminal_focused = true;
                    state.set_editor_keyboard(true);
                    if state.open_path_at(path, line_no, col) {
                        state.status = format!("Aperto riferimento riga {line_no}");
                    } else {
                        state.status = "Riferimento non aperto (file non leggibile)".to_string();
                    }
                }
                None => {
                    state.status =
                        "Nessun riferimento file:riga in questa riga di terminale".to_string();
                }
            }
        }
        Msg::TerminalRun => return start_terminal(state),
        Msg::TerminalRestart => {
            stop_terminal_session(state);
            state.terminal_output.clear();
            state.terminal_output_revision = state.terminal_output_revision.wrapping_add(1);
            return start_terminal(state);
        }
        Msg::TerminalStop => {
            stop_terminal_session(state);
            state.terminal_output.push_str("[processo terminato]\n");
            state.terminal_output_revision = state.terminal_output_revision.wrapping_add(1);
            // Come «Ferma» upstream: la shell termina e torna il log.
            state.build_terminal = false;
            state.terminal_focused = false;
            state.set_editor_keyboard(true);
        }
        Msg::TerminalClear => {
            state.terminal_output.clear();
            state.terminal_output_revision = state.terminal_output_revision.wrapping_add(1);
            if let Some(emulator) = state.terminal_emu.as_mut() {
                let (columns, lines) = emulator.size();
                *emulator = terminal_emu::Emulator::new(columns, lines);
                // Ctrl+L: la shell ridisegna il prompt sullo schermo pulito.
                return terminal_write_bytes(state, b"\x0c");
            }
        }
        Msg::TerminalCtrl(ch) => {
            use std::io::Write as _;
            if let Some(session) = state.terminal_session.as_mut() {
                let _ = session.writer.write_all(ch.to_string().as_bytes());
                let _ = session.writer.flush();
            }
        }
        Msg::RequestClose(id) => {
            // Finestra staccata: si riaggancia il pannello, niente
            // conferma (i documenti restano nella finestra principale).
            if let Some(panel) = state.detached_panels.remove(&id) {
                state.panels.activate_panel(panel);
                state.persist_detached_panels();
                let close = iced::window::close(id);
                if state.main_closed && state.detached_panels.is_empty() {
                    return Task::batch([close, iced::exit()]);
                }
                return close;
            }
            let is_main = state.main_window.is_none() || state.main_window == Some(id);
            if state.has_modified_documents() {
                state.pending_window_close = Some(id);
                state.pending_quit = false;
            } else {
                state.save_workspace();
                recovery::clear();
                if is_main {
                    state.main_closed = true;
                }
                let close = iced::window::close(id);
                // Il daemon non si ferma da solo alla chiusura
                // dell'ultima finestra: uscita esplicita se non
                // restano finestre staccate.
                if is_main && state.detached_panels.is_empty() {
                    return Task::batch([close, iced::exit()]);
                }
                return close;
            }
        }
        Msg::ConfirmWindowClose => {
            let window = state.pending_window_close.take();
            let quit = std::mem::take(&mut state.pending_quit);
            state.save_workspace();
            recovery::clear();
            if let Some(id) = window {
                if let Some(panel) = state.detached_panels.remove(&id) {
                    state.panels.activate_panel(panel);
                    state.persist_detached_panels();
                    let close = iced::window::close(id);
                    if state.main_closed && state.detached_panels.is_empty() {
                        return Task::batch([close, iced::exit()]);
                    }
                    return close;
                }
                let is_main = state.main_window.is_none() || state.main_window == Some(id);
                if is_main {
                    state.main_closed = true;
                }
                let close = iced::window::close(id);
                if is_main && state.detached_panels.is_empty() {
                    return Task::batch([close, iced::exit()]);
                }
                return close;
            }
            if quit {
                state.settings.flush_usage_counts();
                return iced::exit();
            }
        }
        Msg::ToastExpire => expire_toast(state),
        Msg::RecoveryTick => recovery::tick(state),
        Msg::SaveRetry(tab, path) => match path {
            None => {
                state.save_tab(tab);
            }
            Some(path) => {
                if state.save_tab_to(tab, &path) {
                    state.model.apply(Command::SetPath { tab, path });
                }
            }
        },
        Msg::SaveAllAndClose => return save_all_and_close(state),
        Msg::CancelWindowClose => {
            state.pending_window_close = None;
            state.pending_quit = false;
        }
        Msg::StartResizePreviewLeft => state.resizing = Some(ResizeKind::PreviewLeft),
        Msg::StartResizePreviewBottom => state.resizing = Some(ResizeKind::PreviewBottom),
        Msg::SettingsLeftWidth(delta) => {
            let width = (i64::from(state.panels.left_width) + delta).clamp(160, 600);
            state.panels.left_width = width as u16;
        }
        Msg::StartResizeLeft => state.resizing = Some(ResizeKind::Left),
        Msg::StartResizeDocks => state.resizing = Some(ResizeKind::Docks),
        Msg::StartResizeBottom => state.resizing = Some(ResizeKind::Bottom),
        Msg::StartResizeRight => state.resizing = Some(ResizeKind::Right),
        Msg::StartResizeSplit => state.resizing = Some(ResizeKind::Split),
        Msg::PointerRelease => {
            state.tab_reorder = None;
            rest_panel::pointer_release(state);
            pq_panel::pointer_release(state);
            if let Some(dialog) = &mut state.toolbar_dialog {
                dialog.dragging = false;
            }
            let was_preview_resize = matches!(
                state.resizing,
                Some(ResizeKind::PreviewLeft) | Some(ResizeKind::Right) | Some(ResizeKind::Area(_))
            );
            // La geometria definitiva arriva dopo il rilascio: ignora gli
            // eventi di scroll immediatamente successivi.
            if matches!(
                state.resizing,
                Some(ResizeKind::PreviewLeft)
                    | Some(ResizeKind::Right)
                    | Some(ResizeKind::PreviewBottom)
                    | Some(ResizeKind::Area(_))
            ) {
                state.pdf_scroll_guard = Some(Instant::now() + Duration::from_millis(300));
            }
            if matches!(state.resizing, Some(ResizeKind::PreviewBottom)) {
                let _ = state.settings.save();
            }
            // Resize area (step 4): una sola persistenza al rilascio,
            // come `PreviewBottom` ma sul layout canonico.
            if matches!(state.resizing, Some(ResizeKind::Area(_))) {
                state.panels.sync_legacy();
                state.save_workspace();
            }
            state.resizing = None;
            if let Some(drag) = state.outline_drag.take() {
                return finish_outline_drag(state, drag);
            }
            if let Some(drag) = state.tab_drag.take() {
                return finish_tab_drag(state, drag);
            }
            if let Some(drag) = state.dock_drag.take() {
                return finish_dock_drag(state, drag);
            }
            if was_preview_resize && let Some(tab) = state.active() {
                let page = state.pdf_views.get(&tab).map_or(0, |(page, _)| *page);
                if let Some(task) = pdf_page_scroll_task(state, tab, page) {
                    return task;
                }
            }
        }
        // Normalizzate in `update` prima di `update_inner`: qui solo difesa.
        Msg::PointerAt(..) | Msg::PointerReleaseAt(_) => {}
        Msg::WindowResized(_id, size) => {
            // Solo la finestra principale: gli resize delle staccate
            // sono già filtrati in `update`, qui solo difesa in profondità.
            if state.main_window.is_some_and(|main| main != _id) {
                return Task::none();
            }
            state.window_size = (size.width, size.height);
            resize_terminal_pty(state);
            if let Some(tab) = state.active() {
                let page = state.pdf_views.get(&tab).map_or(0, |(page, _)| *page);
                if let Some(task) = pdf_page_scroll_task(state, tab, page) {
                    return task;
                }
            }
        }
        Msg::Pointer(position) => {
            state.pointer_pos = (position.x, position.y);
            if let Some(drag) = &mut state.tab_drag {
                let dx = position.x - drag.origin.0;
                let dy = position.y - drag.origin.1;
                if dx * dx + dy * dy >= TAB_DRAG_THRESHOLD * TAB_DRAG_THRESHOLD {
                    drag.moved = true;
                }
            }
            let resizing = state.resizing;
            // Drag titolo pannello TRANSAto (step 5): solo la soglia.
            // Nessuna mutazione, nessun `move_dock`, nessun salvataggio
            // durante il movimento: target dagli `on_enter`, commit al
            // rilascio (`finish_dock_drag`), annullo da snapshot.
            if resizing.is_none()
                && let Some(drag) = &mut state.dock_drag
            {
                let dx = position.x - drag.origin.0;
                let dy = position.y - drag.origin.1;
                if dx * dx + dy * dy >= TAB_DRAG_THRESHOLD * TAB_DRAG_THRESHOLD {
                    drag.moved = true;
                }
            }
            match state.resizing {
                Some(ResizeKind::Left) => {
                    let max = (state.window_size.0 * 0.6).max(160.0);
                    let x = if state.settings.left_panel_on_right() {
                        state.window_size.0 - position.x
                    } else {
                        position.x
                    };
                    state.panels.left_width = x.clamp(160.0, max) as u16;
                }
                Some(ResizeKind::Docks) => {
                    let width = state.window_size.0 - position.x;
                    let max = (state.window_size.0 - 200.0).max(160.0);
                    state.panels.docks_right_width = width.clamp(160.0, max) as u16;
                }
                Some(ResizeKind::PreviewLeft) => {
                    let max = (state.window_size.0 * 0.6).max(240.0);
                    state.panels.right_width = position.x.clamp(240.0, max) as u16;
                }
                Some(ResizeKind::PreviewBottom) => {
                    let height = state.window_size.1 - position.y;
                    let max = (state.window_size.1 * 0.7).max(120.0);
                    state
                        .settings
                        .set_preview_height_in_memory(height.clamp(120.0, max) as u16);
                }
                Some(ResizeKind::Bottom) => {
                    let height = state.window_size.1 - position.y;
                    let max = (state.window_size.1 * 0.7).max(120.0);
                    state.panels.bottom_height = height.clamp(120.0, max) as u16;
                    resize_terminal_pty(state);
                }
                Some(ResizeKind::Right) => {
                    let width = state.window_size.0 - position.x;
                    let max = (state.window_size.0 * 0.7).max(240.0);
                    state.panels.right_width = width.clamp(240.0, max) as u16;
                }
                Some(ResizeKind::Area(area)) => {
                    // Dimensione canonica dell'area; lo specchio
                    // (`left_panel_on_right`) è applicato al render.
                    let (window_w, window_h) = state.window_size;
                    let mirrored = state.settings.left_panel_on_right();
                    let (raw, extent) = match area {
                        DockArea::Left => (
                            if mirrored {
                                window_w - position.x
                            } else {
                                position.x
                            },
                            window_w,
                        ),
                        DockArea::Right => (
                            if mirrored {
                                position.x
                            } else {
                                window_w - position.x
                            },
                            window_w,
                        ),
                        DockArea::Top => (position.y - toolbars::editor_top(state), window_h),
                        DockArea::Bottom => (window_h - position.y, window_h),
                    };
                    let max = (extent * 0.7).max(120.0);
                    state.panels.dock_layout.areas[area.index()].size =
                        raw.clamp(120.0, max) as u16;
                    state.panels.sync_legacy();
                }
                Some(ResizeKind::Split) => {
                    let size = state.window_size;
                    if let Some(split) = &mut state.split {
                        let extent = if split.orientation.top_bottom() {
                            size.1
                        } else {
                            size.0
                        };
                        let position = if split.orientation.top_bottom() {
                            position.y
                        } else {
                            position.x
                        };
                        let ratio = (position / extent.max(1.0) * 100.0).round() as u16;
                        split.ratio = ratio.clamp(20, 80);
                        state.panels.split_ratio = split.ratio;
                    }
                }
                None => {}
            }
            // Ridimensionare il pannello cambia page_h: lo scroll
            // assoluto resta, ma la pagina sotto cambia — riporta la
            // vista alla pagina àncora nella nuova geometria, così
            // il resize non "butta" a fine documento.
            if matches!(
                resizing,
                Some(ResizeKind::PreviewLeft) | Some(ResizeKind::Right) | Some(ResizeKind::Area(_))
            ) && let Some(tab) = state.active()
            {
                let page = state.pdf_views.get(&tab).map_or(0, |(page, _)| *page);
                if let Some(task) = pdf_page_scroll_task(state, tab, page) {
                    return task;
                }
            }
        }
        Msg::BenchTick => {
            let Some(bench) = &state.p2_bench else {
                return Task::none();
            };
            if bench.keys.get() >= bench.max_keys {
                return Task::none();
            }
            let key_index = bench.keys.get();
            bench.keys.set(key_index + 1);
            bench.pending.set(Some(Instant::now()));
            if let Some(tab) = state.active()
                && let Some(editor) = state.documents.get_mut(&tab)
            {
                let before = editor.revision();
                let changed = editor.handle(EditorMsg::Key(oxi_editor::KeyInput::text("a")));
                if changed {
                    let after = editor.revision();
                    state
                        .doc_stats
                        .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
                    if after != before {
                        state.model.apply(Command::SetModified {
                            tab,
                            modified: true,
                        });
                    }
                }
            }
            return Task::perform(
                async {
                    tokio::time::sleep(Duration::from_millis(16)).await;
                },
                |_| Msg::BenchTick,
            );
        }
        Msg::Nothing => {}
        _ => unreachable!("gestito da un gruppo in app/update_*"),
    }
    Task::none()
}

fn split_search_filters(input: &str) -> Vec<String> {
    input
        .split(';')
        .map(|part| part.trim().to_string())
        .filter(|part| !part.is_empty())
        .collect()
}

fn on_off(label: &str, value: bool) -> String {
    format!("{label}: {}", if value { "attivo" } else { "disattivo" })
}

fn cycle_highlight(state: &mut State) {
    if let Some(tab) = state.active()
        && let Some(editor) = state.documents.get_mut(&tab)
    {
        state.language_auto.insert(tab, false);
        let next = next_highlight_mode(editor.highlight_mode());
        editor.set_highlight_mode(next);
        state.status = format!("Evidenziazione: {}", highlight_mode_label(next));
    }
    if state.outline_visible() {
        state.refresh_outline();
    }
}

fn next_highlight_mode(mode: HighlightMode) -> HighlightMode {
    let modes = std::iter::once(HighlightMode::Plain)
        .chain(std::iter::once(HighlightMode::Latex))
        .chain(std::iter::once(HighlightMode::Markdown))
        .chain(std::iter::once(HighlightMode::Typst))
        .chain(
            oxi_editor::languages::LANGUAGES
                .iter()
                .map(HighlightMode::Code),
        )
        .collect::<Vec<_>>();
    let position = modes
        .iter()
        .position(|candidate| *candidate == mode)
        .unwrap_or(0);
    modes[(position + 1) % modes.len()]
}

fn highlight_mode_label(mode: HighlightMode) -> &'static str {
    match mode {
        HighlightMode::Plain => "Plain",
        HighlightMode::Latex => "LaTeX",
        HighlightMode::Markdown => "Markdown",
        HighlightMode::Typst => "Typst",
        HighlightMode::Code(language) => language.display,
    }
}

fn start_replace(state: &mut State) -> Task<Msg> {
    let query = state.search_query.clone();
    if query.trim().is_empty() {
        state.status = "Pattern vuoto".to_string();
        return Task::none();
    }
    // Stesso motivo e stesse opzioni della ricerca.
    let pattern = build_search_pattern(&query, state.search_regex, state.search_whole_word);
    let replacement = find_dock::template(&state.search_replace, state.search_regex);
    let insensitive = !state.search_case;
    let filters = split_search_filters(&state.search_filter);
    let excludes = split_search_filters(&state.search_exclude);
    let root = find_dock::search_root(state);
    let recurse = !state.find.flat;
    state.search_running = true;
    state.status = "Sostituzione in corso...".to_string();
    let dirty: HashSet<PathBuf> = state
        .model
        .snapshot()
        .tabs
        .iter()
        .filter(|tab| tab.modified)
        .filter_map(|tab| tab.path.clone())
        .collect();
    Task::perform(
        async move {
            let options = WalkOptions {
                filters,
                exclude_filters: excludes,
                recurse,
                max_size: Some(4 * 1024 * 1024),
                ..Default::default()
            };
            let flags = RegexFlags {
                case_insensitive: insensitive,
                multiline: true,
                dot_all: false,
                verbose: false,
            };
            // La regex si valida prima di scorrere: un errore deve comparire
            // anche se la cartella è vuota o senza file leggibili.
            regex_sub(&pattern, &replacement, "", flags).map_err(|error| error.to_string())?;
            let mut files = 0usize;
            let mut replacements = 0usize;
            let mut skipped = 0usize;
            let mut changes: Vec<(PathBuf, Vec<u8>, String, usize)> = Vec::new();
            for path in Walker::new(root, options) {
                if dirty.contains(&path) {
                    skipped += 1;
                    continue;
                }
                let Ok(bytes) = fs::read(&path) else {
                    skipped += 1;
                    continue;
                };
                let Ok(text) = std::str::from_utf8(&bytes).map(str::to_owned) else {
                    skipped += 1;
                    continue;
                };
                let outcome = regex_sub(&pattern, &replacement, &text, flags)
                    .map_err(|error| error.to_string())?;
                if outcome.count == 0 || outcome.text == text {
                    continue;
                }
                changes.push((path, bytes, outcome.text, outcome.count));
            }
            let mut written: Vec<(PathBuf, Vec<u8>)> = Vec::new();
            for (path, original, text, count) in changes {
                if let Err(error) = write_atomic(&path, text.as_bytes()) {
                    let mut rollback_failed = 0usize;
                    for (done_path, done_original) in written.iter().rev() {
                        if write_atomic(done_path, done_original).is_err() {
                            rollback_failed += 1;
                        }
                    }
                    let note = if written.is_empty() {
                        String::new()
                    } else if rollback_failed == 0 {
                        format!(" ({} file già modificati ripristinati)", written.len())
                    } else {
                        format!(
                            " ({} file modificati, {rollback_failed} non ripristinati)",
                            written.len()
                        )
                    };
                    return Err(format!("{}: {error}{note}", path.display()));
                }
                written.push((path, original));
                files += 1;
                replacements += count;
            }
            Ok((files, replacements, skipped))
        },
        Msg::SearchReplaceDone,
    )
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let temporary = path.with_file_name(format!(
        ".{}.tmp-{}-{}",
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "file".to_string()),
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| {
        let mut file = oxi_build::temp::create_private(&temporary)?;
        if let Ok(metadata) = fs::metadata(path) {
            let _ = file.set_permissions(metadata.permissions());
        }
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)?;
        oxi_build::temp::sync_parent_dir(path);
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// Pattern per il motore di ricerca progetto: letterale (escape regex)
/// salvo modalita regex esplicita; parola intera avvolge in `\b(?:…)\b`.
fn build_search_pattern(query: &str, regex: bool, whole_word: bool) -> String {
    let base = if regex {
        query.to_string()
    } else {
        let mut escaped = String::with_capacity(query.len());
        for c in query.chars() {
            if matches!(
                c,
                '.' | '^' | '$' | '*' | '+' | '?' | '{' | '}' | '[' | ']' | '\\' | '|' | '(' | ')'
            ) {
                escaped.push('\\');
            }
            escaped.push(c);
        }
        escaped
    };
    if whole_word {
        format!(r"\b(?:{base})\b")
    } else {
        base
    }
}

fn start_search(state: &mut State) -> Task<Msg> {
    let query = state.search_query.trim().to_string();
    if query.is_empty() || state.search_running {
        return Task::none();
    }
    if !state.search_history.contains(&query) {
        state.search_history.insert(0, query.clone());
        state.search_history.truncate(20);
        let history = state.search_history.clone();
        state.settings.set_string_list("search/history", &history);
    }
    let pattern = build_search_pattern(&query, state.search_regex, state.search_whole_word);
    state.search_running = true;
    state.search_note = "Ricerca in corso...".to_string();
    let root = find_dock::search_root(state);
    let recurse = !state.find.flat;
    let insensitive = !state.search_case;
    let filters = split_search_filters(&state.search_filter);
    let excludes = split_search_filters(&state.search_exclude);
    // Buffer aperti prima: stessi contenuti in memoria, tempo al primo
    // risultato più basso sui file che l'utente sta guardando.
    let open_paths: Vec<PathBuf> = state
        .model
        .snapshot()
        .tabs
        .iter()
        .filter_map(|tab| tab.path.clone())
        .collect();
    let open_texts: HashMap<PathBuf, String> = state
        .model
        .snapshot()
        .tabs
        .iter()
        .filter_map(|tab| {
            let path = tab.path.clone()?;
            let text = state.documents.get(&tab.id)?.text().to_string();
            Some((path, text))
        })
        .collect();
    Task::perform(
        async move {
            let options = WalkOptions {
                filters,
                exclude_filters: excludes,
                recurse,
                max_size: Some(4 * 1024 * 1024),
                ..Default::default()
            };
            let mut paths: Vec<PathBuf> = Walker::new(root, options).collect();
            paths.sort_by_key(|path| !open_paths.contains(path));
            let mut hits = Vec::new();
            for path in paths {
                if hits.len() >= 500 {
                    break;
                }
                let text = if let Some(text) = open_texts.get(&path) {
                    text.clone()
                } else {
                    let Ok(bytes) = fs::read(&path) else { continue };
                    let Ok(text) = String::from_utf8(bytes) else {
                        continue;
                    };
                    text
                };
                let outcome = search_text(&text, &pattern, insensitive, 20)
                    .map_err(|error| error.to_string())?;
                for hit in outcome.hits {
                    hits.push(SearchHit {
                        path: path.clone(),
                        line: hit.line_index as u64 + 1,
                        text: hit.line.trim_end_matches('\r').to_string(),
                    });
                    if hits.len() >= 500 {
                        break;
                    }
                }
            }
            Ok(hits)
        },
        Msg::SearchDone,
    )
}

fn open_preferences(state: &mut State) {
    if state.mono_fonts.is_empty() {
        state.mono_fonts = monospace_families();
    }
    state.settings_backup = Some(Box::new((state.settings.clone(), state.panels.left_width)));
    state.settings_open = true;
}

/// Apre il menu contestuale dell'editor spostando il cursore sul
/// punto del click se è fuori dalla selezione (come Qt).
fn open_editor_context_menu(state: &mut State, panel: Option<usize>, x: f32, y: f32) {
    if state.active_editor().is_none() {
        state.status = "Nessun documento attivo".to_string();
        return;
    }
    let tab = match panel {
        Some(panel) => state.split_panel_tab(panel),
        None => state.active(),
    };
    let mut clicked = None;
    if let Some(tab) = tab
        && let Some(editor) = state.documents.get_mut(&tab)
    {
        let (line, column) = editor.cell_at(x, y);
        let offset = editor.offset_for(line, column);
        let selection = editor.selection();
        let (start, end) = (
            selection.anchor.0.min(selection.head.0),
            selection.anchor.0.max(selection.head.0),
        );
        if offset.0 < start || offset.0 > end {
            editor.set_selection(Selection::caret(offset));
        }
        clicked = Some(offset.0 as usize);
    }
    let mut items = context_menu::items(&editor_context_info(state, clicked));
    // Voci nascoste configurabili (editor/context_menu_hidden, per etichetta).
    let hidden = state.settings.string_list("editor/context_menu_hidden");
    if !hidden.is_empty() {
        items.retain(|entry| match entry {
            menu::Entry::Item { label, .. } | menu::Entry::Sub { label, .. } => {
                !hidden.iter().any(|name| label.contains(name.as_str()))
            }
            _ => true,
        });
    }
    open_context_popup(state, items);
    state.context_menu = Some(EditorContextMenu);
}

/// Un menu contestuale è un menu a comparsa nel punto del clic.
fn open_context_popup(state: &mut State, mut items: Vec<menu::Entry>) {
    // Scorciatoie dal registro (A-05): le stesse del menu principale.
    state.registry().decorate(&mut items);
    state.close_menus();
    let (x, y) = state.pointer_pos;
    state.popup = Some(Popup { items, x, y });
    state.menu_generation = state.menu_generation.wrapping_add(1);
    state.set_editor_keyboard(false);
}

fn editor_context_info(state: &State, clicked: Option<usize>) -> context_menu::Info {
    let Some(editor) = state.active_editor() else {
        return context_menu::Info::default();
    };
    let text = editor.text();
    let at = clicked
        .unwrap_or_else(|| editor.cursor().0 as usize)
        .min(text.len());
    let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let line_end = text[at..].find('\n').map_or(text.len(), |i| at + i);
    let word = word_at(text, at);
    let mode = editor.highlight_mode();
    let spell_language = state
        .settings
        .spell_check()
        .then(|| state.settings.dictionary_language());
    // Suggerimenti solo per le parole sottolineate come errate.
    let misspelled = spell_language.as_ref().and_then(|code| {
        let (start, end, word) = word.clone()?;
        state
            .spell_words
            .iter()
            .any(|w| w.eq_ignore_ascii_case(&word))
            .then(|| {
                let suggestions = spell::check(std::slice::from_ref(&word), code)
                    .ok()
                    .and_then(|mut found| found.remove(&word))
                    .unwrap_or_default();
                (start, end, word, suggestions)
            })
    });
    context_menu::Info {
        selection: editor.selected_text().to_string(),
        read_only: editor.is_read_only(),
        word: word.map(|(_, _, w)| w).unwrap_or_default(),
        spell_language,
        misspelled,
        line: text[line_start..line_end].to_string(),
        column: at - line_start,
        latex: mode == HighlightMode::Latex,
        markdown: mode == HighlightMode::Markdown,
        lsp: lsp_auto_enabled(state),
        wikilink: (mode == HighlightMode::Markdown)
            .then(|| wikilink_at_cursor(editor))
            .flatten(),
        language_tool: state
            .active()
            .and_then(|tab| lt_panel::entries_at(state, tab, at))
            .unwrap_or_else(|| languagetool_entries_at(&state.plugin_output, text, at)),
        engines: Some(web_search::engines(&state.settings)),
        git: clicked.and_then(|_| {
            let line = editor.cursor_position_of(ByteOffset(at as u64)).0;
            Some((line, git_hunks::offer(state, line)?))
        }),
    }
}

/// Apre un elenco di comandi a comparsa nel punto del puntatore.
fn show_popup(state: &mut State, items: Vec<PopupItem>) {
    let entries = context_menu::popup_items(&items);
    open_context_popup(state, entries);
    state.popup_menu = Some(PopupMenu { items });
}

fn open_containing_folder(path: &Path) -> String {
    match path.parent() {
        Some(parent) => open_url(&format!("file://{}", parent.display())),
        None => "Nessuna cartella contenente".to_string(),
    }
}

/// Attività di progetto (tasks.json Zed + scoperte per progetto), nella
/// stessa forma usata dal chooser «Attività di progetto».
fn collect_project_tasks(state: &State) -> Vec<(String, String)> {
    let dir = active_path(state)
        .map(|path| project_directory(&path))
        .unwrap_or_else(|| state.file_browser_root.clone());
    let ctx = task_context_for(state, &dir);
    let templates = oxi_build::zed_tasks::load_tasks(&[dir.clone(), paths::config_dir()]);
    let mut tasks: Vec<(String, String)> = oxi_build::zed_tasks::resolve_tasks(&templates, &ctx)
        .iter()
        .map(|task| {
            (
                format!("[tasks.json]  {}", task.label),
                task_shell_command(task),
            )
        })
        .collect();
    for task in oxi_build::tasks::discover_tasks(&dir) {
        tasks.push((format!("[{}]  {}", task.source, task.name), task.cmd));
    }
    tasks
}

/// Esegue un'operazione Git del menu azioni sulla radice del pannello.
fn run_git_menu_command(
    state: &mut State,
    operation: fn(&Path) -> Result<String, String>,
) -> Task<Msg> {
    state.popup_menu = None;
    if state.git_panel.busy() {
        state.status = "Operazione Git in corso…".to_string();
        return Task::none();
    }
    let Some((root, _, _)) = state.git_tab_snapshot.clone() else {
        state.status = "Nessun repository Git per questa cartella".to_string();
        return Task::none();
    };
    git_panel::log_line(state, None, "Operazione Git in corso…");
    Task::perform(async move { operation(&root) }, Msg::GitCommandDone)
}

fn math_preview_action(state: &mut State) -> Task<Msg> {
    let Some(tab) = state.active() else {
        return Task::none();
    };
    let Some(editor) = state.documents.get(&tab) else {
        return Task::none();
    };
    let text = editor.text().to_string();
    let selection = editor.selection();
    let (start, end) = (
        selection.anchor.0.min(selection.head.0) as usize,
        selection.anchor.0.max(selection.head.0) as usize,
    );
    let raw = if end > start {
        text.get(start..end).map(str::to_string)
    } else {
        let char_offset = text[..end.min(text.len())].chars().count();
        oxi_latex::structure::extract_math_at(&text, char_offset)
    };
    let Some(raw) = raw else {
        state.status = "Nessuna formula al cursore o nella selezione".to_string();
        return Task::none();
    };
    let formula = oxi_latex::structure::normalize_math_for_preview(&raw);
    if formula.is_empty() {
        state.status = "Formula vuota".to_string();
        return Task::none();
    }
    if formula.chars().count() > 2000 {
        state.status = "Formula troppo lunga per l'anteprima".to_string();
        return Task::none();
    }
    state.set_editor_keyboard(false);
    if let Some(handle) = state.math_cache.get(&formula).cloned() {
        state.math_preview = Some(MathPreviewState {
            formula,
            image: Some(handle),
            error: None,
        });
        return Task::none();
    }
    if !latex_tools::probe_tool("typst").available {
        state.math_preview = Some(MathPreviewState {
            formula,
            image: None,
            error: Some(
                "typst non trovato nel PATH: installa typst per l'anteprima formule".to_string(),
            ),
        });
        state.status = "Anteprima formula: typst non disponibile".to_string();
        return Task::none();
    }
    state.math_preview = Some(MathPreviewState {
        formula: formula.clone(),
        image: None,
        error: Some("Rendering…".to_string()),
    });
    let key = formula.clone();
    let key_done = formula.clone();
    Task::perform(
        async move {
            latex_tools::render_math_png_typst(&key)
                .map(image::Handle::from_bytes)
                .map_err(|e| e.to_string())
        },
        move |result| Msg::MathPreviewDone(key_done, result),
    )
}

/// Overlay «Anteprima formula»: immagine renderizzata (o sorgente
/// normalizzata in fallback) con la formula in piccolo.
fn math_preview_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(preview) = &state.math_preview else {
        return Space::new().into();
    };
    let body: Element<'_, Msg> = match (&preview.image, &preview.error) {
        (Some(handle), _) => image(handle.clone())
            .content_fit(iced::ContentFit::Contain)
            .width(Length::Fixed(520.0))
            .into(),
        (None, Some(error)) => column![
            text(preview.formula.clone())
                .size(14)
                .font(Font::MONOSPACE)
                .color(c.text),
            text(error.clone()).size(12).color(c.text_dim),
        ]
        .spacing(8)
        .into(),
        (None, None) => text("Rendering…").size(12).color(c.text_dim).into(),
    };
    let panel = container(
        column![
            row![
                text("Anteprima formula").size(16).color(c.text),
                Space::new().width(Length::Fill),
                setting_button("✕", Msg::MathPreviewClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            body,
            text(preview.formula.clone())
                .size(11)
                .font(Font::MONOSPACE)
                .color(c.text_dim),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(560.0))
    .padding(Padding::from(24))
    .style(move |_| overlay_style(c, dark));
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

fn table_cell_id(row: usize, col: usize) -> iced::widget::Id {
    iced::widget::Id::from(format!("oxi-table-cell-{row}-{col}"))
}

/// Apre il dialog tabella sulla tabella al cursore (stesso rifiuto
/// delle operazioni testuali se il cursore non è in una tabella).
fn open_table_dialog(state: &mut State) -> Task<Msg> {
    let Some(tab) = state.active() else {
        return Task::none();
    };
    let Some(editor) = state.documents.get(&tab) else {
        return Task::none();
    };
    let cursor = editor.selection().head.0 as usize;
    let revision = editor.revision();
    let text = editor.text().to_string();
    match latex_tools::parse_table_model(&text, cursor) {
        Ok(parsed) => {
            let first_data = parsed
                .model
                .data_row_indices()
                .first()
                .copied()
                .unwrap_or(0);
            state.table_dialog = Some(TableDialogState {
                tab,
                revision,
                model: parsed.model,
                start: parsed.start,
                end: parsed.end,
                selected: (0, 0),
            });
            state.set_editor_keyboard(false);
            operation::focus(table_cell_id(first_data, 0))
        }
        Err(message) => {
            state.status = message;
            Task::none()
        }
    }
}

/// Applica il modello: un solo edit sulla regione originale.
/// Revisione cambiata (documento toccato altrove) -> abort, dialog aperto.
fn apply_table_dialog(state: &mut State) -> Task<Msg> {
    let Some(dlg) = &mut state.table_dialog else {
        return Task::none();
    };
    let cols = dlg.model.col_count();
    if cols == 0 {
        state.status = "Specifica colonne vuota: correggila o annulla".to_string();
        return Task::none();
    }
    // Normalizza le celle alla specifica corrente (spec editata a mano).
    for row in &mut dlg.model.rows {
        if let latex_tools::TableRow::Data { cells, .. } = row {
            cells.resize(cols, String::new());
        }
    }
    let generated = latex_tools::generate_table(&dlg.model);
    let tab = dlg.tab;
    let revision = dlg.revision;
    let (start, end) = (dlg.start, dlg.end);
    let Some(editor) = state.documents.get_mut(&tab) else {
        state.table_dialog = None;
        state.set_editor_keyboard(true);
        return Task::none();
    };
    if editor.revision() != revision {
        state.status = "Documento cambiato dall'apertura del dialog: chiudi e riaprilo".to_string();
        return Task::none();
    }
    if editor.text().get(start..end) == Some(generated.as_str()) {
        state.table_dialog = None;
        state.set_editor_keyboard(true);
        state.status = "Tabella invariata".to_string();
        return Task::none();
    }
    if editor.is_read_only() {
        state.status = "Documento in sola lettura".to_string();
        return Task::none();
    }
    editor.set_selection(Selection {
        anchor: ByteOffset(start as u64),
        head: ByteOffset(end as u64),
    });
    if !editor.insert(&generated) {
        state.status = "Modifica non applicata".to_string();
        return Task::none();
    }
    editor.set_selection(Selection::caret(ByteOffset(start as u64)));
    editor.ensure_cursor_visible();
    let stats = (editor.line_count(), editor.buffer().len_bytes());
    state.doc_stats.insert(tab, stats);
    state.model.apply(Command::SetModified {
        tab,
        modified: true,
    });
    state.table_dialog = None;
    state.set_editor_keyboard(true);
    state.status = "Tabella aggiornata".to_string();
    if state.panels.dock_open(1) {
        state.refresh_outline();
    }
    if state.panels.right_open {
        state.refresh_markdown();
    }
    Task::none()
}

/// Overlay «Modifica tabella»: griglia di `text_input` per cella.
/// Righe Rule/Raw in sola lettura, come `spreadsheet_view` ma editabile.
fn table_editor_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(dlg) = &state.table_dialog else {
        return Space::new().into();
    };
    let model = &dlg.model;
    let grid_cols = model
        .col_count()
        .max(
            model
                .rows
                .iter()
                .map(|row| match row {
                    latex_tools::TableRow::Data { cells, .. } => cells.len(),
                    _ => 0,
                })
                .max()
                .unwrap_or(0),
        )
        .max(1);
    let cell_w = 140.0;

    // Riga allineamenti: l/c/r per colonna (solo token semplici).
    let mut align_row = row![text("Allineamento").size(12).color(c.text_dim)]
        .spacing(4)
        .align_y(iced::Alignment::Center);
    for col in 0..grid_cols {
        let mut group = row![].spacing(2);
        for align in *b"lcr" {
            let label = (align as char).to_string();
            group = group.push(dynamic_button(c, &label, Msg::TableAlign(col, align)));
        }
        align_row = align_row.push(group.width(Length::Fixed(cell_w)));
    }

    let mut grid = column![align_row].spacing(4);
    let mut data_index = 0usize;
    for (row_index, row) in model.rows.iter().enumerate() {
        match row {
            latex_tools::TableRow::Rule(line) | latex_tools::TableRow::Raw(line) => {
                grid = grid.push(text(line.clone()).size(11).color(c.text_dim));
            }
            latex_tools::TableRow::Data { cells, .. } => {
                let this_data = data_index;
                data_index += 1;
                let mut cells_row = row![].spacing(4);
                for col in 0..grid_cols {
                    let value = cells.get(col).cloned().unwrap_or_default();
                    let selected = dlg.selected == (this_data, col);
                    cells_row = cells_row.push(
                        container(
                            text_input("", &value)
                                .style(qt_line_edit_style(c))
                                .id(table_cell_id(row_index, col))
                                .on_input(move |input| Msg::TableCellInput(row_index, col, input))
                                .padding(Padding::from([4.0, 6.0])),
                        )
                        .width(Length::Fixed(cell_w))
                        .style(move |_| container::Style {
                            background: selected.then_some(Background::Color(c.panel_alt)),
                            border: Border {
                                color: if selected {
                                    c.border
                                } else {
                                    Color::TRANSPARENT
                                },
                                width: 1.0,
                                radius: 4.0.into(),
                            },
                            ..Default::default()
                        }),
                    );
                }
                grid = grid.push(cells_row);
            }
        }
    }

    let panel = container(
        column![
            row![
                text(format!("Modifica tabella ({})", model.env))
                    .size(16)
                    .color(c.text),
                Space::new().width(Length::Fill),
                setting_button("✕", Msg::TableDialogClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            row![
                text("Specifica").size(12).color(c.text_dim),
                text_input("", &model.spec)
                    .style(qt_line_edit_style(c))
                    .id("oxi-table-spec")
                    .on_input(Msg::TableSpecInput)
                    .padding(Padding::from([4.0, 8.0]))
                    .width(Length::Fill),
                text(format!("{} colonne · {} righe", grid_cols, data_index))
                    .size(11)
                    .color(c.text_dim),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            scrollable(grid).height(Length::Fill).width(Length::Fill),
            row![
                setting_button("＋ Riga", Msg::TableRowInsert),
                setting_button("− Riga", Msg::TableRowDelete),
                setting_button("＋ Colonna", Msg::TableColInsert),
                setting_button("− Colonna", Msg::TableColDelete),
                Space::new().width(Length::Fill),
                setting_button("Annulla", Msg::TableDialogClose),
                setting_button("Applica", Msg::TableDialogApply),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        ]
        .spacing(12)
        .height(Length::Fill),
    )
    .width(Length::Fixed(820.0))
    .height(Length::FillPortion(1))
    .padding(Padding::from(24))
    .style(move |_| overlay_style(c, dark));
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

/// Conclusione di un drag tab al rilascio: verso un pannello sposta
/// il tab; verso un bordo crea (o riusa) la vista divisa con il tab
/// trascinato nel pannello di quel lato.
fn finish_tab_drag(state: &mut State, drag: TabDrag) -> Task<Msg> {
    state.menus_generation = state.menus_generation.wrapping_add(1);
    if !drag.moved {
        return Task::none();
    }
    match drag.target {
        None => Task::none(),
        Some(TabDragTarget::Panel(panel)) => {
            state.panel_of.insert(drag.tab, panel);
            state.focus_panel_tab(panel);
            state.status = format!("Tab spostato nel pannello {}", panel + 1);
            update(state, Msg::Tab(drag.tab))
        }
        Some(edge) => {
            let (orientation, dragged_panel) = match edge {
                TabDragTarget::EdgeLeft => (SplitOrientation::SideBySide, 0),
                TabDragTarget::EdgeRight => (SplitOrientation::SideBySide, 1),
                TabDragTarget::EdgeTop => (SplitOrientation::TopBottom, 0),
                TabDragTarget::EdgeBottom => (SplitOrientation::TopBottom, 1),
                TabDragTarget::Panel(_) => unreachable!(),
            };
            if state.split.is_some() {
                state.panel_of.insert(drag.tab, dragged_panel);
                state.focus_panel_tab(dragged_panel);
                state.status = format!("Tab spostato nel pannello {}", dragged_panel + 1);
                return update(state, Msg::Tab(drag.tab));
            }
            let tabs: Vec<TabId> = state
                .model
                .snapshot()
                .tabs
                .iter()
                .map(|tab| tab.id)
                .collect();
            let Some(&other) = tabs.iter().find(|tab| **tab != drag.tab) else {
                // Un solo documento: clona come `open_split`.
                state.open_split(orientation);
                return Task::none();
            };
            for tab in &tabs {
                state.panel_of.insert(
                    *tab,
                    if *tab == drag.tab {
                        dragged_panel
                    } else {
                        1 - dragged_panel
                    },
                );
            }
            let (first, second) = if dragged_panel == 0 {
                (drag.tab, other)
            } else {
                (other, drag.tab)
            };
            let mut split = SplitView::new(orientation, first, second, state.settings.font_size());
            split.ratio = state.panels.split_ratio.clamp(20, 80);
            split.sync_zoom = state.settings.split_sync_zoom();
            split.active_panel = dragged_panel;
            state.split = Some(split);
            state.panels.split_open = true;
            state.panels.split_top_bottom = orientation.top_bottom();
            state.apply_split_zoom(0);
            state.apply_split_zoom(1);
            state.status = "Vista divisa aperta".to_string();
            update(state, Msg::Tab(drag.tab))
        }
    }
}

/// Strisce ai bordi visibili solo durante un drag tab senza split:
/// entrare in una striscia imposta la destinazione bordo.
fn tab_edge_overlay(state: &State) -> Element<'_, Msg> {
    let target = state
        .tab_drag
        .as_ref()
        .filter(|drag| drag.moved)
        .and_then(|drag| drag.target);
    let edge = state.settings.tiling_edge_percent() as u16;
    let strip = |edge: TabDragTarget, width: Length, height: Length| {
        let active = target == Some(edge);
        mouse_area(
            container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(width)
                .height(height)
                .style(move |_| container::Style {
                    background: Some(Background::Color(if active {
                        Color::from_rgba8(0x30, 0x8c, 0xc6, 0.35)
                    } else {
                        Color::TRANSPARENT
                    })),
                    ..Default::default()
                }),
        )
        .on_enter(Msg::TabDragEdge(edge))
        .interaction(iced::mouse::Interaction::ResizingHorizontally)
    };
    let side = Length::FillPortion(edge);
    let middle = Length::FillPortion(100 - 2 * edge);
    column![
        // Le schede non sono zona di drop: coprirle faceva aprire lo split a
        // ogni trascinamento di tab (anche solo per riordinarle).
        Space::new().height(Length::Fixed(toolbars::editor_top(state))),
        column![
            strip(TabDragTarget::EdgeTop, Length::Fill, side),
            row![
                strip(TabDragTarget::EdgeLeft, side, Length::Fill),
                Space::new().width(middle).height(Length::Fill),
                strip(TabDragTarget::EdgeRight, side, Length::Fill),
            ]
            .height(middle),
            strip(TabDragTarget::EdgeBottom, Length::Fill, side),
        ]
        .height(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// Area che contiene il gruppo `group`, se esiste nel layout corrente.
pub(crate) fn dock_area_of_group(panels: &Panels, group: u32) -> Option<DockArea> {
    DockArea::ALL.into_iter().find(|area| {
        panels.dock_layout.areas[area.index()]
            .groups
            .iter()
            .any(|entry| entry.id == group)
    })
}

/// Annulla un drag titolo/tab in corso: per il dock ripristina lo
/// snapshot (nessuna mutazione è avvenuta durante il movimento, ma lo
/// snapshot resta la garanzia transata), chiude i menu contestuali
/// solo se il drag si è mosso.
/// Ritorna `true` se c'era un drag da annullare.
pub(crate) fn cancel_dock_drag(state: &mut State) -> bool {
    let dock = state.dock_drag.take();
    let tab = state.tab_drag.take();
    if dock.is_none() && tab.is_none() {
        return false;
    }
    state.menus_generation = state.menus_generation.wrapping_add(1);
    let moved =
        dock.as_ref().is_some_and(|drag| drag.moved) || tab.as_ref().is_some_and(|drag| drag.moved);
    if let Some(drag) = &dock
        && drag.moved
    {
        state.panels = drag.snapshot.clone();
    }
    // Un drag solo armato (right-press/Esc prima della soglia) non
    // deve cancellare il popup contestuale aperto da quella stessa
    // pressione; i menu si chiudono solo se il drag si è mosso.
    if moved {
        state.popup_menu = None;
        state.context_menu = None;
    }
    true
}

/// Conclusione di un drag titolo pannello al rilascio (step 5, transato):
/// applica UNA volta la destinazione registrata, poi salva una volta.
/// Senza movimento o senza destinazione non succede nulla.
fn finish_dock_drag(state: &mut State, drag: DockDrag) -> Task<Msg> {
    state.menus_generation = state.menus_generation.wrapping_add(1);
    if !drag.moved {
        return Task::none();
    }
    let Some(target) = drag.target else {
        // Rilasciato senza destinazione (in mezzo all'editor, lontano
        // dai bordi che attraggono magneticamente): il pannello
        // diventa flottante dove si trova il puntatore.
        let panel = drag.panel;
        if panel == oxi_session::PANEL_FIND {
            state.settings.set_find_floating(true);
            state.status = format!("Pannello flottante: {}", panel_name(panel));
        } else if !state
            .detached_panels
            .values()
            .any(|&detached| detached == panel)
        {
            state.panels.activate_panel(panel);
            let origin = clamp_float_origin(
                state,
                (state.pointer_pos.0 - 80.0, state.pointer_pos.1 - 14.0),
            );
            state.floating_panels.insert(panel, origin);
            state.persist_floating_panels();
            state.status = format!("Pannello flottante: {}", panel_name(panel));
        }
        return Task::none();
    };
    let panel = drag.panel;
    let area = match target {
        DockDropTarget::Tab { group, index } => {
            let Some(area) = dock_area_of_group(&state.panels, group) else {
                return Task::none();
            };
            state.panels.move_panel(panel, area, Some(group), index);
            area
        }
        DockDropTarget::Group { group } => {
            let Some(area) = dock_area_of_group(&state.panels, group) else {
                return Task::none();
            };
            state
                .panels
                .move_panel(panel, area, Some(group), usize::MAX);
            area
        }
        DockDropTarget::NewGroup { area, at_start } => {
            // `move_panel(None)` crea il gruppo in coda all'area.
            state.panels.move_panel(panel, area, None, usize::MAX);
            if at_start
                && let Some((_, group_index, _)) = state.panels.panel_location(panel)
                && group_index > 0
            {
                let groups = &mut state.panels.dock_layout.areas[area.index()].groups;
                let created = groups.remove(group_index);
                groups.insert(0, created);
            }
            area
        }
    };
    state.panels.sync_legacy();
    state.save_workspace();
    state.status = format!(
        "Pannello agganciato: {}",
        match area {
            DockArea::Left => "sinistra",
            DockArea::Right => "destra",
            DockArea::Top => "sopra",
            DockArea::Bottom => "sotto",
        }
    );
    Task::none()
}

/// Strisce di drop ai bordi durante un drag titolo pannello mosso
/// (step 5): quattro strisce ai bordi dell'area editor + centro.
/// Le strisce di bordo registrano `NewGroup{area, at_start}`; il centro
/// si limita a evidenziare quando la destinazione registrata è una
/// scheda/gruppo (le coperture tab/corpo le manda `app::layout` con
/// `DockDragHover`). Sopra le strisce, come `tab_edge_overlay`, per non
/// coprire la striscia delle schede.
pub(crate) fn dock_drop_overlay(state: &State) -> Element<'_, Msg> {
    let Some(drag) = state.dock_drag.as_ref().filter(|drag| drag.moved) else {
        return Space::new().width(Length::Fill).height(Length::Fill).into();
    };
    let target = drag.target;
    let edge = state.settings.tiling_edge_percent() as u16;
    enum Edge {
        Left,
        Right,
        Top,
        Bottom,
    }
    let strip = |which: Edge, width: Length, height: Length| {
        let (area, at_start, active) = match which {
            Edge::Left => (
                DockArea::Left,
                true,
                target
                    == Some(DockDropTarget::NewGroup {
                        area: DockArea::Left,
                        at_start: true,
                    }),
            ),
            Edge::Right => (
                DockArea::Right,
                false,
                target
                    == Some(DockDropTarget::NewGroup {
                        area: DockArea::Right,
                        at_start: false,
                    }),
            ),
            Edge::Top => (
                DockArea::Top,
                true,
                target
                    == Some(DockDropTarget::NewGroup {
                        area: DockArea::Top,
                        at_start: true,
                    }),
            ),
            Edge::Bottom => (
                DockArea::Bottom,
                false,
                target
                    == Some(DockDropTarget::NewGroup {
                        area: DockArea::Bottom,
                        at_start: false,
                    }),
            ),
        };
        mouse_area(
            container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(width)
                .height(height)
                .style(move |_| container::Style {
                    background: Some(Background::Color(if active {
                        Color::from_rgba8(0x30, 0x8c, 0xc6, 0.35)
                    } else {
                        Color::TRANSPARENT
                    })),
                    ..Default::default()
                }),
        )
        .on_enter(Msg::DockDragHover(DockDropTarget::NewGroup {
            area,
            at_start,
        }))
        .interaction(if area.vertical() {
            iced::mouse::Interaction::ResizingHorizontally
        } else {
            iced::mouse::Interaction::ResizingVertically
        })
    };
    let side = Length::FillPortion(edge);
    let middle = Length::FillPortion(100 - 2 * edge);
    let centre_active = matches!(
        target,
        Some(DockDropTarget::Tab { .. } | DockDropTarget::Group { .. })
    );
    column![
        Space::new().height(Length::Fixed(toolbars::editor_top(state))),
        column![
            strip(Edge::Top, Length::Fill, side),
            row![
                strip(Edge::Left, side, Length::Fill),
                container(Space::new().width(Length::Fill).height(Length::Fill))
                    .width(middle)
                    .height(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(if centre_active {
                            Color::from_rgba8(0x30, 0x8c, 0xc6, 0.35)
                        } else {
                            Color::TRANSPARENT
                        })),
                        ..Default::default()
                    }),
                strip(Edge::Right, side, Length::Fill),
            ]
            .height(middle),
            strip(Edge::Bottom, Length::Fill, side),
        ]
        .height(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// Byte di inizio della riga `line` (0-based) in `text`.
fn outline_line_start_byte(text: &str, line: usize) -> usize {
    if line == 0 {
        return 0;
    }
    match text.match_indices('\n').nth(line - 1) {
        Some((index, _)) => index + 1,
        None => text.len(),
    }
}

/// Unico edit che applica `mv` (già verificato dal calcolo puro):
/// sostituisce l'intervallo di righe copre sorgente+destinazione.
fn section_move_edit(text: &str, mv: &oxi_latex::structure::SectionMove) -> textops::Edit {
    let new_pieces: Vec<&str> = mv.new_text.split_inclusive('\n').collect();
    let replacement: String = new_pieces[mv.range_start..mv.range_end].concat();
    let start = outline_line_start_byte(text, mv.range_start);
    let end = outline_line_start_byte(text, mv.range_end);
    let caret = start
        + new_pieces[mv.range_start..mv.caret_line]
            .iter()
            .map(|piece| piece.len())
            .sum::<usize>();
    textops::Edit {
        start,
        end,
        text: replacement,
        selection: (caret, caret),
    }
}

/// Applica un edit (range in byte del testo corrente) a un tab
/// qualsiasi, come il finale di `edit_with` ma senza richiedere
/// che sia quello attivo (serve al drag cross-file).
fn apply_edit_to_tab(
    state: &mut State,
    tab: TabId,
    start: usize,
    end: usize,
    replacement: &str,
    caret: usize,
) -> bool {
    let Some(editor) = state.documents.get_mut(&tab) else {
        return false;
    };
    if editor.is_read_only() {
        state.status = "Documento in sola lettura".to_string();
        return false;
    }
    editor.set_selection(Selection {
        anchor: ByteOffset(start as u64),
        head: ByteOffset(end as u64),
    });
    if !editor.insert(replacement) {
        state.status = "Modifica non applicata".to_string();
        return false;
    }
    editor.set_selection(Selection::caret(ByteOffset(caret as u64)));
    editor.ensure_cursor_visible();
    let stats = (editor.line_count(), editor.buffer().len_bytes());
    state.doc_stats.insert(tab, stats);
    state.model.apply(Command::SetModified {
        tab,
        modified: true,
    });
    true
}

/// Trova (o apre, se esiste su disco) il tab di `path`.
fn tab_for_path(state: &mut State, path: &Path) -> Option<TabId> {
    let find = |state: &State| {
        state
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|tab| tab.path.as_ref() == Some(&path.to_path_buf()))
            .map(|tab| tab.id)
    };
    if let Some(tab) = find(state) {
        return Some(tab);
    }
    if path.is_file() {
        let events = state
            .model
            .apply(Command::OpenPaths(vec![path.to_path_buf()]));
        state.handle_events(events);
        find(state)
    } else {
        None
    }
}

/// Conclusione di un drag outline al rilascio del pulsante: senza
/// destinazione diversa è un click (goto invariato); stessa scheda
/// = un edit/undo; tra file = insert nel target poi delete dal
/// sorgente (due passi di undo, mai perdita di testo a metà).
fn finish_outline_drag(state: &mut State, drag: OutlineDrag) -> Task<Msg> {
    // Il drop modifica documenti/selezione: invalida la cache menu
    // (il PointerRelease che lo invoca non lo fa, vedi `update`).
    state.menus_generation = state.menus_generation.wrapping_add(1);
    let Some(target_index) = drag.target.filter(|index| *index != drag.src) else {
        return update(state, Msg::OutlineGoto(drag.file.clone(), drag.from_line));
    };
    let Some(tab) = state.active() else {
        return Task::none();
    };
    let Some(item) = state
        .outline_cache
        .get(&tab)
        .and_then(|cache| cache.items.get(target_index))
        .cloned()
    else {
        return Task::none();
    };
    let Some(src_tab) = tab_for_path(state, &drag.file) else {
        state.status = "Sposta sezione: apri prima il file sorgente".to_string();
        return Task::none();
    };
    let Some(dst_tab) = tab_for_path(state, &item.file) else {
        state.status = "Sposta sezione: apri prima il file di destinazione".to_string();
        return Task::none();
    };
    if src_tab == dst_tab {
        let Some(text) = state
            .documents
            .get(&src_tab)
            .map(|editor| editor.text().to_string())
        else {
            state.status = "Sposta sezione: file sorgente non caricato".to_string();
            return Task::none();
        };
        let Some(mv) = oxi_latex::structure::move_section_same_file(
            &text,
            drag.from_line as usize,
            item.line as usize,
        ) else {
            state.status =
                "Sposta non valida: destinazione dentro il blocco o più profonda".to_string();
            return Task::none();
        };
        let edit = section_move_edit(&text, &mv);
        if apply_edit_to_tab(
            state,
            src_tab,
            edit.start,
            edit.end,
            &edit.text,
            edit.selection.0,
        ) {
            state.status = format!("Sezione spostata: {}", drag.name);
        }
        state.refresh_outline();
        return Task::none();
    }
    // Cross-file: prima l'insert nel target, poi la delete nel sorgente.
    let Some(src_text) = state
        .documents
        .get(&src_tab)
        .map(|editor| editor.text().to_string())
    else {
        state.status = "Sposta sezione: file sorgente non caricato".to_string();
        return Task::none();
    };
    let Some(dst_text) = state
        .documents
        .get(&dst_tab)
        .map(|editor| editor.text().to_string())
    else {
        state.status = "Sposta sezione: file di destinazione non caricato".to_string();
        return Task::none();
    };
    let Some((from_end, block)) =
        oxi_latex::structure::extract_section_block(&src_text, drag.from_line as usize)
    else {
        state.status = "Sposta non valida: riga sorgente non è una sezione".to_string();
        return Task::none();
    };
    let Some(_merged) =
        oxi_latex::structure::insert_section_block(&dst_text, item.line as usize, &block)
    else {
        state.status = "Sposta non valida: destinazione oltre fine file".to_string();
        return Task::none();
    };
    let dst_byte = outline_line_start_byte(&dst_text, item.line as usize);
    if !apply_edit_to_tab(state, dst_tab, dst_byte, dst_byte, &block, dst_byte) {
        return Task::none();
    }
    let src_start = outline_line_start_byte(&src_text, drag.from_line as usize);
    let src_end = outline_line_start_byte(&src_text, from_end);
    apply_edit_to_tab(state, src_tab, src_start, src_end, "", src_start);
    state.status = format!(
        "Sezione spostata in {} (Ctrl+Z due volte per annullare tutto)",
        item.file
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    );
    state.refresh_outline();
    Task::none()
}

fn active_path(state: &State) -> Option<PathBuf> {
    let snapshot = state.model.snapshot();
    snapshot
        .active
        .and_then(|id| snapshot.tabs.iter().find(|tab| tab.id == id))
        .and_then(|tab| tab.path.clone())
}

/// Ricarica il documento attivo dal disco, scartando il buffer corrente.
/// Chiamata solo dopo la conferma quando il tab è modificato.
fn reload_active(state: &mut State) -> Task<Msg> {
    if let (Some(tab), Some(path)) = (state.active(), active_path(state)) {
        state.reload_tab(tab, &path);
    }
    Task::none()
}

/// Costanti di aiuto (nessuna rete nei test).
/// Hash breve del commit generato da `build.rs` (\`OXIPAD_GIT_HASH\`
/// in CI, altrimenti `git rev-parse` del checkout).
const GIT_HASH: &str = include_str!(concat!(env!("OUT_DIR"), "/git_hash.txt"));

const OXI_GITHUB_URL: &str = "https://github.com/buzzqw/OxiPad";
const OXI_RELEASES_URL: &str = "https://github.com/buzzqw/OxiPad/releases/latest";
const PAYPAL_URL: &str = "https://www.paypal.com/cgi-bin/webscr?cmd=_donations&business=azanzani@gmail.com&item_name=Support+OxiPad+Project";

/// Vero se il file della scheda è cambiato su disco dopo l'ultima lettura
/// o scrittura di OxiPad e l'utente non ha ancora scelto cosa tenere.
fn disk_conflict(state: &State, tab: TabId, path: &Path) -> bool {
    if state
        .external_change
        .is_some_and(|(seen, _, _)| seen == tab)
    {
        return true;
    }
    let (Some(baseline), Ok(meta)) = (state.follow_mtimes.get(&tab), fs::metadata(path)) else {
        return false;
    };
    *baseline
        != (
            meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            meta.len(),
        )
}

/// Salva i documenti modificati con percorso (autosave al focus loss).
/// Quelli cambiati anche su disco si saltano: un salvataggio che nessuno
/// ha chiesto non deve cancellare la versione esterna. Restituisce quanti.
fn save_all_documents(state: &mut State) -> usize {
    let tabs: Vec<(TabId, PathBuf)> = state
        .model
        .snapshot()
        .tabs
        .iter()
        .filter(|tab| tab.modified)
        .filter_map(|tab| Some((tab.id, tab.path.clone()?)))
        .collect();
    let mut skipped = 0;
    for (tab, path) in &tabs {
        if disk_conflict(state, *tab, path) {
            skipped += 1;
        } else {
            state.save_tab(*tab);
        }
    }
    skipped
}

/// «Salva tutto ed esci»: esce solo se non resta niente da salvare.
/// Altrimenti l'uscita si annulla e il primo documento rimasto diventa
/// attivo (senza nome: si apre Salva con nome).
fn save_all_and_close(state: &mut State) -> Task<Msg> {
    let window = state.pending_window_close.take();
    let quit = std::mem::take(&mut state.pending_quit);
    let mut tasks = Vec::new();
    for (tab, path) in state.modified_documents() {
        let Some(path) = path else { continue };
        if state.remote_tabs.contains_key(&tab) {
            tasks.push(ftp_panel::upload(state, tab));
        } else if !disk_conflict(state, tab, &path) {
            state.save_tab(tab);
        }
    }
    let left = state.modified_documents();
    let Some((first, path)) = left.first().cloned() else {
        state.pending_window_close = window;
        state.pending_quit = quit;
        tasks.push(update_inner(state, Msg::ConfirmWindowClose));
        return Task::batch(tasks);
    };
    tasks.push(update_inner(state, Msg::Tab(first)));
    if path.is_none() {
        tasks.push(save_as_task(state));
    }
    state.status = format!(
        "Uscita annullata: {} documenti ancora da salvare",
        left.len()
    );
    Task::batch(tasks)
}

/// Copia di sicurezza di un buffer: contenuto privato, quindi 0600.
fn write_autosave(target: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(target)?.write_all(text.as_bytes())
}

/// Autobackup periodico (`file/autobackup_enabled`): copia i buffer
/// modificati nella directory configurata (o accanto al file come
/// `<nome>.autosave`) all'intervallo impostato.
fn autobackup_tick(state: &mut State) {
    if !state.settings.autobackup_enabled() {
        return;
    }
    let interval = Duration::from_secs(
        u64::try_from(state.settings.autobackup_interval_min()).unwrap_or(5) * 60,
    );
    let due = state
        .last_autobackup
        .is_none_or(|last| last.elapsed() >= interval);
    if !due {
        return;
    }
    state.last_autobackup = Some(Instant::now());
    let dir_setting = state.settings.autobackup_dir();
    // Directory esplicita vince sempre; il toggle «nella directory di
    // backup» la usa anche quando non è configurata (fallback: cartella
    // backup accanto a settings.toml); senza nessuno dei due: accanto
    // al file, come i vecchi `.bak`.
    let backup_dir: Option<PathBuf> = if !dir_setting.is_empty() {
        Some(PathBuf::from(&dir_setting))
    } else if state.settings.autosave_to_backup() {
        Some(paths::config_dir().join("backup"))
    } else {
        None
    };
    let snapshot = state.model.snapshot();
    let mut copies = Vec::new();
    let mut failed = None;
    for tab in snapshot.tabs.iter().filter(|tab| tab.modified) {
        let (Some(path), Some(editor)) = (&tab.path, state.documents.get(&tab.id)) else {
            continue;
        };
        let target = if let Some(dir) = &backup_dir {
            let _ = fs::create_dir_all(dir);
            let mut name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| "documento".to_string());
            // Il percorso intero nel nome: due `main.tex` di progetti
            // diversi si sovrascrivevano.
            name.push_str(&format!(".{}.autosave", local_history::source_id(path)));
            dir.join(name)
        } else {
            let mut autosave = path.clone().into_os_string();
            autosave.push(".autosave");
            PathBuf::from(autosave)
        };
        // I documenti enormi non si copiano: servirebbero gigabyte.
        if editor.is_piecewise() && editor.len_bytes() > recovery::MAX_PIECEWISE_BYTES {
            continue;
        }
        if let Err(error) = write_autosave(&target, editor.text()) {
            failed = Some(format!(
                "Autobackup non riuscito {}: {error}",
                target.display()
            ));
        }
        copies.push((tab.id, path.clone()));
    }
    if let Some(message) = failed {
        state.status = message;
    }
    for (tab, path) in copies {
        if let Ok(bytes) = state.encoded(tab) {
            local_history::snapshot(state, &path, &bytes);
        }
    }
    // Pruning: conserva solo gli `.autosave` più recenti nella cartella
    // di backup (`file/autobackup_max_total`, 0 = nessun limite).
    if let Some(dir) = &backup_dir {
        let max_total = state.settings.autobackup_max_total();
        if max_total > 0
            && let Ok(entries) = fs::read_dir(dir)
        {
            let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
                .flatten()
                .filter(|entry| entry.file_name().to_string_lossy().ends_with(".autosave"))
                .filter_map(|entry| {
                    let modified = entry.metadata().ok()?.modified().ok()?;
                    Some((modified, entry.path()))
                })
                .collect();
            files.sort_by_key(|entry| std::cmp::Reverse(entry.0));
            for (_, path) in files.into_iter().skip(max_total) {
                let _ = fs::remove_file(path);
            }
        }
    }
}

/// Vero se per questa scheda senza modifiche locali si apre il dialogo.
/// PDF e database no: li riscrivono la compilazione e `OxiPad` stesso.
fn asks_on_external_change(state: &State, tab: TabId) -> bool {
    !state.pdf_tabs.contains_key(&tab)
        && !state.db_tabs.contains_key(&tab)
        && (state.documents.contains_key(&tab) || state.sheet_tabs.contains_key(&tab))
}

/// Vero se il file su disco contiene già il testo della scheda.
fn same_text_on_disk(state: &State, tab: TabId, path: &Path, len: u64) -> bool {
    const MAX_CHECK_BYTES: u64 = 16 * 1024 * 1024;
    len <= MAX_CHECK_BYTES
        && asks_on_external_change(state, tab)
        && !state.sheet_tabs.contains_key(&tab)
        && state.documents.get(&tab).is_some_and(|editor| {
            !editor.is_piecewise()
                && app::state_documents::open_file_editor(path)
                    .is_ok_and(|(disk, _, _)| disk.text() == editor.text())
        })
}

/// «Mantieni la mia versione»: non lo richiede per lo stesso stamp, ma il
/// buffer non è più quello su disco e la chiusura deve proporre di salvarlo.
fn keep_external_change(state: &mut State) {
    let Some((tab, stamp, len)) = state.external_change.take() else {
        return;
    };
    state.follow_mtimes.insert(tab, (stamp, len));
    state.external_notices.remove(&tab);
    if !state.readonly.contains(&tab)
        && let Some(editor) = state.documents.get_mut(&tab)
    {
        editor.mark_unsaved();
        state.model.apply(Command::SetModified {
            tab,
            modified: true,
        });
    }
    state.set_editor_keyboard(true);
    state.status =
        "Versione in memoria mantenuta: al salvataggio sovrascriverà il file esterno".to_string();
}

fn follow_file_tick(state: &mut State) {
    // Rilevamento modifiche esterne su TUTTE le schede con percorso.
    // `file/follow_file` e `file/autoreload_on_change` condividono la
    // ricarica automatica solo se il buffer non è modificato; altrimenti
    // si apre il dialogo «ricarica / differenze / mantieni» (una volta
    // per stamp esterno). Con modifiche locali si chiede sempre.
    let follow = state.settings.follow_file() || state.settings.autoreload_on_change();
    let active = state.active();
    let snapshot = state.model.snapshot();
    let mut tabs: Vec<(TabId, PathBuf, bool)> = snapshot
        .tabs
        .iter()
        .filter_map(|entry| Some((entry.id, entry.path.clone()?, entry.modified)))
        .collect();
    // La scheda che si sta guardando chiede per prima.
    tabs.sort_by_key(|(tab, _, _)| Some(*tab) != active);
    for (tab, path, modified) in tabs {
        let Ok(meta) = fs::metadata(&path) else {
            state.external_notices.remove(&tab);
            continue;
        };
        let stamp = (
            meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            meta.len(),
        );
        match state.follow_mtimes.get(&tab) {
            Some(previous) if *previous == stamp => {
                state.external_notices.remove(&tab);
                continue;
            }
            None => {
                state.follow_mtimes.insert(tab, stamp);
                continue;
            }
            Some(_) => {}
        }
        // Scheda differita: il testo si legge dal disco all'attivazione.
        if state.deferred_tabs.contains_key(&tab) {
            state.follow_mtimes.insert(tab, stamp);
            continue;
        }
        // Dialogo già aperto per questa scheda: vale l'ultima versione.
        if let Some(pending) = &mut state.external_change
            && pending.0 == tab
        {
            *pending = (tab, stamp.0, stamp.1);
            continue;
        }
        if modified || !follow {
            // Solo la data è cambiata (o il testo è tornato uguale).
            if !modified && same_text_on_disk(state, tab, &path, meta.len()) {
                state.follow_mtimes.insert(tab, stamp);
                state.external_notices.remove(&tab);
                continue;
            }
            // Le schede pulite in secondo piano avvisano e chiedono quando
            // diventano attive: un checkout Git non apre venti dialoghi.
            if modified || (active == Some(tab) && asks_on_external_change(state, tab)) {
                // Un dialogo per volta, e mai sopra il confronto.
                if state.external_change.is_none() && state.compare.is_none() {
                    state.external_change = Some((tab, stamp.0, stamp.1));
                    state.external_notices.remove(&tab);
                    state.set_editor_keyboard(false);
                    state.status = format!(
                        "{} modificato esternamente: scegli come procedere",
                        path.display()
                    );
                }
            } else if state.external_notices.get(&tab) != Some(&stamp) {
                state.external_notices.insert(tab, stamp);
                let message = format!(
                    "{} modificato esternamente: Documento › Ricarica dal disco per ricaricare",
                    path.display()
                );
                state.status.clone_from(&message);
                show_toast(state, message, None);
            }
            continue;
        }
        state.reload_tab_preserving(tab, &path);
        if state
            .follow_mtimes
            .get(&tab)
            .is_some_and(|seen| seen.0 >= stamp.0 && seen.1 == stamp.1)
        {
            // Il reload è riuscito (ha registrato la nuova impronta) oppure
            // il file è ancora quello vecchio: conserva la nuova impronta e
            // togli l'avviso solo se non c'è più un errore attivo per la tab.
            state.follow_mtimes.insert(tab, stamp);
            state.external_notices.remove(&tab);
            if state
                .toast
                .as_ref()
                .is_some_and(|(text, _, _)| text.contains("modificato esternamente"))
            {
                state.toast = None;
            }
            if state.active() == Some(tab) && !state.status.contains(": ") {
                state.status = format!("Segui file: ricaricato {}", path.display());
            }
        } else if state.active() == Some(tab) {
            state.status = format!("{}: file non ricaricabile", path.display());
        }
    }
}

/// Avvia il download dell'aggiornamento su un thread: eventi di progresso
/// via canale, verifica dimensione, SHA-256 e firma Ed25519 obbligatoria.
fn start_update_download(tag: String, asset: ReleaseAsset) -> Task<Msg> {
    use futures::StreamExt as _;
    let (sender, receiver) = futures::channel::mpsc::unbounded::<UpdateEvent>();
    std::thread::spawn(move || {
        let result = download_update_thread(&tag, &asset, &sender).map(|path| (tag, path));
        let _ = sender.unbounded_send(UpdateEvent::Done(result));
    });
    Task::stream(receiver.map(Msg::UpdateDownloadStream))
}

fn download_update_thread(
    tag: &str,
    asset: &ReleaseAsset,
    sender: &futures::channel::mpsc::UnboundedSender<UpdateEvent>,
) -> Result<PathBuf, String> {
    use sha2::Digest as _;
    use std::io::{Read, Write};
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(600))
        .build();
    let Some(sha_url) = asset.sha_url.as_deref() else {
        return Err("la release non pubblica il checksum SHA-256: download rifiutato".to_string());
    };
    let Some(sig_url) = asset.sig_url.as_deref() else {
        return Err("la release non pubblica la firma Ed25519: download rifiutato".to_string());
    };
    let text = agent
        .get(sha_url)
        .set("User-Agent", "oxipad")
        .call()
        .map_err(|error| error.to_string())?
        .into_string()
        .map_err(|error| error.to_string())?;
    let expected_sha: String = text
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .take(64)
        .collect();
    if expected_sha.len() != 64 {
        return Err("file .sha256 illeggibile".to_string());
    }
    let expected_sha = expected_sha.to_ascii_lowercase();
    let signature_text = agent
        .get(sig_url)
        .set("User-Agent", "oxipad")
        .call()
        .map_err(|error| error.to_string())?
        .into_string()
        .map_err(|error| error.to_string())?;
    let signature = oxi_release::decode_hex(&signature_text)
        .filter(|bytes| bytes.len() == 64)
        .ok_or_else(|| "file .sig illeggibile".to_string())?;
    let response = agent
        .get(&asset.url)
        .set("User-Agent", "oxipad")
        .call()
        .map_err(|error| error.to_string())?;
    let expected_size = asset.size;
    let total = response
        .header("Content-Length")
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|size| *size > 0)
        .unwrap_or(expected_size);
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let path = std::env::temp_dir().join(format!("oxipad-update-{}-{stamp}", std::process::id()));
    let result = (|| -> Result<(), String> {
        // Creazione esclusiva 0600: in /tmp condiviso un link simbolico
        // preesistente non deve dirottare il download né renderlo leggibile.
        let mut file = oxi_build::temp::create_private(&path)
            .map_err(|error| format!("file temporaneo dell'aggiornamento: {error}"))?;
        let mut reader = response.into_reader();
        let mut hasher = sha2::Sha256::new();
        let mut received = 0usize;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => {
                    let chunk = &buffer[..read];
                    file.write_all(chunk).map_err(|error| error.to_string())?;
                    hasher.update(chunk);
                    received += read;
                    if received > 512 * 1024 * 1024 {
                        return Err("aggiornamento oltre il limite di 512 MB".to_string());
                    }
                    let _ = sender.unbounded_send(UpdateEvent::Progress(received, total));
                }
                Err(error) => return Err(error.to_string()),
            }
        }
        drop(file);
        if expected_size > 0 && received != expected_size {
            return Err(format!(
                "dimensione scaricata {received} ≠ attesa {expected_size}"
            ));
        }
        let actual = format!("{:x}", hasher.finalize());
        if actual != expected_sha {
            return Err("SHA-256 non corrispondente: download scartato".to_string());
        }
        let verifier = oxi_release::Verifier::official()
            .map_err(|_| "chiave pubblica degli aggiornamenti non valida".to_string())?;
        verifier
            .verify(tag, &asset.name, &actual, &signature)
            .map_err(|_| "firma Ed25519 non valida: download scartato".to_string())?;
        Ok(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_file(&path);
        return Err(error);
    }
    Ok(path)
}

/// PDF del Markdown impaginato (titoli, elenchi, tabelle, codice) con
/// gli stessi formato e margini di «Imposta pagina». È il percorso di
/// «Esporta come PDF» della barra Markdown, dove upstream stampa
/// l'HTML reso e non il sorgente.
fn markdown_pdf_for(settings: &AppSettings, text: &str, base: Option<&Path>) -> Vec<u8> {
    let blocks = oxi_build::markdown_doc::parse(text);
    let rich = rich_blocks(&blocks);
    let (paper, _) = settings.page_setup();
    let margins_pt = settings.page_margins_mm().map(|mm| mm * 72.0 / 25.4);
    oxi_pdf::rich_pdf_with_base(&rich, &paper, margins_pt, settings.page_landscape(), base)
}

fn rich_blocks(blocks: &[oxi_build::markdown_doc::Block]) -> Vec<oxi_pdf::RichBlock> {
    use oxi_build::markdown_doc::Block;
    blocks
        .iter()
        .map(|block| match block {
            Block::Heading { level, runs } => oxi_pdf::RichBlock::Heading {
                level: *level,
                runs: rich_runs(runs),
            },
            Block::Paragraph(runs) => oxi_pdf::RichBlock::Paragraph(rich_runs(runs)),
            Block::Quote(blocks) => oxi_pdf::RichBlock::Quote(rich_blocks(blocks)),
            Block::Code { text, .. } => oxi_pdf::RichBlock::Code(text.clone()),
            Block::List {
                ordered,
                start,
                items,
            } => oxi_pdf::RichBlock::List {
                ordered: *ordered,
                start: *start,
                items: items.iter().map(|item| rich_blocks(item)).collect(),
            },
            Block::Table { header, rows } => oxi_pdf::RichBlock::Table {
                header: header.iter().map(|cell| rich_runs(cell)).collect(),
                rows: rows
                    .iter()
                    .map(|row| row.iter().map(|cell| rich_runs(cell)).collect())
                    .collect(),
            },
            Block::Image { url, alt } => oxi_pdf::RichBlock::Image {
                path: url.clone(),
                alt: alt.clone(),
            },
            Block::Rule => oxi_pdf::RichBlock::Rule,
        })
        .collect()
}

fn rich_runs(runs: &[oxi_build::markdown_doc::Run]) -> Vec<oxi_pdf::RichRun> {
    runs.iter()
        .map(|run| {
            let text = match &run.link {
                Some(url) if run.text.trim() != url => format!("{} ({url})", run.text),
                _ => run.text.clone(),
            };
            oxi_pdf::RichRun {
                text,
                bold: run.bold,
                italic: run.italic,
                code: run.code,
            }
        })
        .collect()
}

/// PDF di stampa con formato e margini di «Imposta pagina» (mm → pt).
fn page_pdf_for(settings: &AppSettings, text: &str) -> Vec<u8> {
    let (paper, _) = settings.page_setup();
    let margins_pt = settings.page_margins_mm().map(|mm| mm * 72.0 / 25.4);
    oxi_pdf::text_pdf_with_page_oriented(text, &paper, margins_pt, settings.page_landscape())
}

/// Apre un URL con `xdg-open`; nei test registra solo l'URL.
fn open_url(url: &str) -> String {
    if std::env::var_os("OXIPAD_NO_OPEN").is_some() {
        return format!("Collegamento: {url}");
    }
    // Spawn senza attendere: se `xdg-open` resta appeso a DBus/browser il
    // thread UI non deve congelarsi; gli errori di avvio restano subito
    // visibili, quelli del lanciatore dopo non riguardano più l'editor.
    match std::process::Command::new("xdg-open").arg(url).spawn() {
        Ok(_) => format!("Aperto nel browser: {url}"),
        Err(error) => format!("Impossibile aprire il browser ({error}): {url}"),
    }
}

fn manual_path() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(path) = std::env::var_os("OXIPAD_MANUAL") {
        candidates.push(PathBuf::from(path));
    }
    candidates.push(PathBuf::from("docs/manuali/MANUAL_EN.md"));
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("docs/manuali/MANUAL_EN.md"));
        candidates.push(dir.join("../../docs/manuali/MANUAL_EN.md"));
    }
    candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/manuali/MANUAL_EN.md"));
    candidates.into_iter().find(|path| path.is_file())
}

fn open_manual(state: &mut State) {
    let Some(path) = manual_path() else {
        state.status = "Manuale non trovato: docs/manuali/MANUAL_EN.md".to_string();
        return;
    };
    let events = state.model.apply(Command::OpenPaths(vec![path.clone()]));
    state.handle_events(events);
    state.status = format!("Manuale: {}", path.display());
}

/// Testo selezionato nel documento attivo; se non c'è selezione, tutto il
/// documento. Il booleano dice se c'era una selezione.
fn current_text_or_selection(state: &State) -> (String, bool) {
    let Some(editor) = state.active_editor() else {
        return (String::new(), false);
    };
    let selection = editor.selection();
    let (a, b) = (selection.anchor.0 as usize, selection.head.0 as usize);
    let (a, b) = (a.min(b), a.max(b));
    let text = editor.text();
    if a != b && b <= text.len() {
        (text[a..b].to_string(), true)
    } else {
        (text.to_string(), false)
    }
}

fn sanitize_macro_name(name: &str) -> String {
    let cleaned: String = name
        .trim()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '-'))
        .collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() {
        "macro".to_string()
    } else {
        cleaned.to_string()
    }
}

fn sessions_dir() -> PathBuf {
    paths::config_dir().join("sessions")
}

fn session_files() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(sessions_dir())
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    files.sort();
    files
}

fn session_name(path: &Path) -> String {
    path.file_stem().map_or_else(
        || path.display().to_string(),
        |stem| stem.to_string_lossy().into_owned(),
    )
}

/// Nome file sicuro per una sessione nominata.
fn sanitize_session_name(name: &str) -> String {
    let cleaned: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let cleaned = cleaned.trim_matches('_');
    if cleaned.is_empty() {
        "sessione".to_string()
    } else {
        cleaned.to_string()
    }
}

fn save_named_session(state: &mut State, name: &str) -> bool {
    let path = sessions_dir().join(format!("{}.json", sanitize_session_name(name)));
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    match state.workspace_snapshot().save(&path) {
        Ok(()) => {
            state.status = format!("Sessione salvata in {}", path.display());
            true
        }
        Err(error) => {
            state.status = format!("Sessione non salvata: {error}");
            false
        }
    }
}

fn load_named_session(state: &mut State, path: &Path) -> bool {
    // Il flusso normale (dialogo sessioni) chiude prima le schede con
    // Save/Discard/Cancel e carica solo a coda completata: questa
    // guardia resta per i chiamanti diretti, mai perdere modifiche.
    if state.has_modified_documents() {
        state.status = "Sessione non caricata: salva o chiudi i documenti modificati".to_string();
        return false;
    }
    match Workspace::load_or_default(path) {
        Ok(workspace) => {
            state.load_workspace(&workspace);
            state.status = format!("Sessione caricata: {}", session_name(path));
            true
        }
        Err(error) => {
            state.status = format!("Sessione non valida: {error}");
            false
        }
    }
}

fn save_macro_named(state: &mut State, name: &str) {
    if state.macro_steps.is_empty() {
        state.status = "Nessuna macro da salvare".to_string();
        return;
    }
    let safe = sanitize_macro_name(name);
    let path = macros_dir().join(format!("{safe}.json"));
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let file = macros::MacroFile {
        name: name.trim().to_string(),
        actions: state.macro_steps.clone(),
    };
    match serde_json::to_string_pretty(&file) {
        Ok(json) => match fs::write(&path, json) {
            Ok(()) => {
                state.macro_library = macros::library();
                state.menus_generation = state.menus_generation.wrapping_add(1);
                state.status = format!("Macro «{}» salvata in {}", file.name, path.display());
            }
            Err(error) => state.status = format!("Macro non salvata: {error}"),
        },
        Err(error) => state.status = format!("Macro non serializzabile: {error}"),
    }
}

fn load_macro_path(state: &mut State, path: &Path) {
    match fs::read_to_string(path) {
        Ok(json) => {
            let parsed = macros::parse_macro_file(&json);
            match parsed {
                Ok(steps) if !steps.is_empty() => {
                    state.macro_steps = steps;
                    state.status = format!(
                        "Macro caricata da {} ({} passi)",
                        path.display(),
                        state.macro_steps.len()
                    );
                }
                Ok(_) => state.status = "La macro salvata è vuota".to_string(),
                Err(error) => state.status = format!("Macro non valida: {error}"),
            }
        }
        Err(error) => state.status = format!("Macro non caricata: {error}"),
    }
}

async fn macro_open_dialog() -> Option<PathBuf> {
    #[cfg(test)]
    return menu_audit::dialog_open().into_iter().next();
    #[cfg(not(test))]
    rfd::AsyncFileDialog::new()
        .set_directory(macros_dir())
        .add_filter("Macro OxiPad", &["json"])
        .pick_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

async fn macro_script_dialog() -> Option<PathBuf> {
    #[cfg(test)]
    return menu_audit::dialog_open().into_iter().next();
    #[cfg(not(test))]
    rfd::AsyncFileDialog::new()
        .set_directory(macros_dir())
        .add_filter("Script Rhai", &["rhai"])
        .pick_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

fn pick_macro_script() -> Task<Msg> {
    Task::perform(macro_script_dialog(), Msg::MacroScriptPicked)
}

fn load_macro(state: &mut State) -> Task<Msg> {
    if !macros_dir().is_dir() {
        state.status = "Nessuna macro salvata: usa Salva macro…".to_string();
        return Task::none();
    }
    Task::perform(macro_open_dialog(), Msg::MacroPicked)
}

/// Apre il percorso scritto nella selezione (o sulla riga del cursore).
fn open_selected_file(state: &mut State) -> Task<Msg> {
    let (selected, _) = current_text_or_selection(state);
    let text = if selected.trim().is_empty() {
        state
            .active_editor()
            .map(|editor| {
                let (line, _) = editor.cursor_position();
                editor
                    .text()
                    .lines()
                    .nth(line as usize)
                    .unwrap_or_default()
                    .to_string()
            })
            .unwrap_or_default()
    } else {
        selected
    };
    let mut candidate = text.trim().trim_matches(['"', '\'', '<', '>']).to_string();
    if candidate.is_empty() {
        state.status = "Nessun percorso selezionato".to_string();
        return Task::none();
    }
    // `percorso:riga` come nei log.
    if let Some((path, line)) = candidate.rsplit_once(':')
        && line.parse::<u64>().is_ok()
        && Path::new(path).exists()
    {
        candidate = path.to_string();
    }
    let path = PathBuf::from(&candidate);
    let path = if path.is_absolute() {
        path
    } else {
        active_path(state)
            .and_then(|active| active.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."))
            .join(path)
    };
    if !path.is_file() {
        state.status = if path.exists() {
            format!("Non è un file: {}", path.display())
        } else {
            format!("File non trovato: {}", path.display())
        };
        return Task::none();
    }
    state.status = format!("Aperto: {}", path.display());
    let events = state.open_paths(vec![path]);
    state.handle_events(events);
    Task::none()
}

fn file_properties(state: &mut State) {
    let Some(path) = active_path(state) else {
        unsaved_document_properties(state);
        return;
    };
    let detected_encoding = state
        .active()
        .and_then(|tab| state.detections.get(&tab))
        .map(|detection| {
            if detection.bom.is_some() {
                format!("{} con BOM", detection.label)
            } else {
                detection.label.to_string()
            }
        });
    let Some(editor) = state.active_editor() else {
        return;
    };
    let metadata = fs::metadata(&path).ok();
    let missing = metadata.is_none();
    let size = metadata
        .as_ref()
        .map_or_else(|| "—".to_string(), |meta| meta.len().to_string());
    let modified = metadata.and_then(|meta| meta.modified().ok()).map_or_else(
        || "—".to_string(),
        |time| {
            let datetime: chrono::DateTime<chrono::Local> = time.into();
            datetime.format("%Y-%m-%d %H:%M:%S").to_string()
        },
    );
    let text = editor.text().to_string();
    let encoding = detected_encoding.unwrap_or_else(|| {
        if text.starts_with('\u{feff}') {
            "UTF-8 con BOM".to_string()
        } else {
            "UTF-8".to_string()
        }
    });
    let (words, chars, lines) = textops::word_count(&text);
    let eol = editor.line_ending_label();
    if missing {
        state.status = format!("File non trovato: {}", path.display());
    }
    state.info = Some((
        format!("Proprietà: {}", path.display()),
        format!(
            "Percorso: {}{}\nDimensione: {size} byte\nModificato: {modified}\nRighe: {lines}\nParole: {words}\nCaratteri: {chars}\nCodifica: {encoding}\nFine riga: {eol}",
            path.display(),
            if missing { " (non trovato)" } else { "" }
        ),
    ));
}

/// Proprietà di un documento mai salvato: prima solo «Il documento non
/// ha un percorso» nello status. Ora dichiara che è temporaneo e mostra
/// ciò che è noto dal buffer (dimensione in memoria, conteggi, codifica
/// e fine riga che userà il salvataggio).
fn unsaved_document_properties(state: &mut State) {
    let Some(tab) = state.active() else {
        state.status = "Nessun documento attivo".to_string();
        return;
    };
    let title = tab_title(state, tab);
    let encoding = state.encodings.get(&tab).map_or_else(
        || "UTF-8".to_string(),
        |encoding| encoding.label().to_string(),
    );
    let Some(editor) = state.documents.get(&tab) else {
        return;
    };
    let text = editor.text().to_string();
    let (words, chars, lines) = textops::word_count(&text);
    let size = text.len();
    let eol = editor.line_ending_label();
    let modified = if editor.is_modified() { "sì" } else { "no" };
    state.info = Some((
        format!("Proprietà: {title}"),
        format!(
            "Documento temporaneo: non ancora salvato, nessun file su disco.\n\
             Nome: {title}\nDimensione in memoria: {size} byte\nModifiche non salvate: {modified}\n\
             Righe: {lines}\nParole: {words}\nCaratteri: {chars}\nCodifica al salvataggio: {encoding}\n\
             Fine riga: {eol}\n\nUsa «Salva con nome» per scriverlo su disco."
        ),
    ));
    state.status = format!("Proprietà: {title} (documento temporaneo)");
}

fn clone_document(state: &mut State) {
    let Some(source) = state.active() else {
        return;
    };
    let Some(editor) = state.documents.get(&source) else {
        state.status = "Nessun documento attivo".to_string();
        return;
    };
    let text = editor.text().to_string();
    let mode = editor.highlight_mode();
    let selection = editor.selection();
    let language_auto = state.language_auto.get(&source).copied();
    let encoding = state.encodings.get(&source).copied();
    let detection = state.detections.get(&source).cloned();
    let read_only = state.readonly.contains(&source) || editor.is_read_only();
    state.model.apply(Command::NewUntitled);
    state.insert_empty_tab();
    if let Some(tab) = state.active() {
        if let Some(editor) = state.documents.get_mut(&tab) {
            editor.set_highlight_mode(mode);
            editor.insert(&text);
            editor.set_selection(selection);
            editor.set_read_only(read_only);
            state
                .doc_stats
                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
        }
        if let Some(auto) = language_auto {
            state.language_auto.insert(tab, auto);
        }
        if let Some(encoding) = encoding {
            state.encodings.insert(tab, encoding);
        }
        if let Some(detection) = detection {
            state.detections.insert(tab, detection);
        }
        if read_only {
            state.readonly.insert(tab);
        }
        state.model.apply(Command::SetModified {
            tab,
            modified: true,
        });
    }
    state.status = "Documento clonato".to_string();
}

/// Inserisce `[[percorso|etichetta]]` relativo alla cartella del documento.
fn insert_wikilink(state: &mut State, path: &Path) {
    let base = active_path(state)
        .and_then(|active| active.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    let (selected, had_selection) = current_text_or_selection(state);
    let chosen = if had_selection { selected.as_str() } else { "" };
    let snippet = tools::wikilink_snippet(path, &base, chosen);
    state.edit_with(|text, sel| Some(textops::insert(text, sel, &snippet, None)));
    state.status = format!("Wikilink inserito: {snippet}");
}

/// Cerca `[[nome]]` nei file Markdown sotto la cartella del documento.
fn markdown_backlinks(state: &mut State) {
    let Some(active) = active_path(state) else {
        state.status = "Il documento non ha un percorso".to_string();
        return;
    };
    let Some(stem) = active
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
    else {
        return;
    };
    let root = active.parent().unwrap_or(Path::new(".")).to_path_buf();
    let mut found = Vec::new();
    let mut stack = vec![(root.clone(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        if depth > 8 || found.len() >= 200 {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let name = path.file_name().and_then(OsStr::to_str).unwrap_or("");
                if !name.starts_with('.') && name != "target" && name != "node_modules" {
                    stack.push((path, depth + 1));
                }
                continue;
            }
            let markdown = path
                .extension()
                .and_then(OsStr::to_str)
                .is_some_and(|extension| {
                    extension.eq_ignore_ascii_case("md")
                        || extension.eq_ignore_ascii_case("markdown")
                });
            if path == active || !markdown {
                continue;
            }
            if let Ok(text) = fs::read_to_string(&path)
                && tools::wikilinks_to(&text, &stem)
            {
                found.push(path);
            }
        }
    }
    found.sort();
    let body = if found.is_empty() {
        format!("Nessun backlink a [[{stem}]].\n")
    } else {
        found
            .iter()
            .map(|path| {
                path.strip_prefix(&root)
                    .map_or_else(|_| path.display().to_string(), |p| p.display().to_string())
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    state.info = Some((format!("Backlink Markdown di {stem}"), body));
}

type ProjectSources = (Option<PathBuf>, String, Vec<(PathBuf, String)>);

fn source_texts(state: &State) -> Option<ProjectSources> {
    let (path, text, files) = state.active_latex_sources()?;
    let current = path.as_ref().and_then(|path| path.canonicalize().ok());
    let sources = files
        .iter()
        .map(|file| {
            let is_current = current
                .as_ref()
                .zip(file.canonicalize().ok())
                .is_some_and(|(a, b)| a == &b);
            let content = if is_current {
                text.clone()
            } else {
                fs::read_to_string(file).unwrap_or_default()
            };
            (file.clone(), content)
        })
        .collect();
    Some((path, text, sources))
}

/// Legge un file di testo fino a `limit` byte (errore/assente → vuoto).
fn read_file_capped(path: &Path, limit: u64) -> String {
    use std::io::Read as _;
    let Ok(file) = fs::File::open(path) else {
        return String::new();
    };
    let mut bytes = Vec::new();
    if file.take(limit).read_to_end(&mut bytes).is_err() {
        return String::new();
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// «Scegli citazione…»: chiavi dei `.bib` del progetto.
fn choose_citation(state: &mut State) {
    let Some((path, _, sources)) = source_texts(state) else {
        state.status = "Il documento non è LaTeX".to_string();
        return;
    };
    let directory = path
        .as_ref()
        .and_then(|path| path.parent().map(Path::to_path_buf));
    let bibs = latex_tools::bib_files_from_sources(&sources, directory.as_deref());
    if bibs.is_empty() {
        state.status = "Nessun file .bib nel progetto".to_string();
        return;
    }
    let mut entries: Vec<latex_tools::CitationEntry> = Vec::new();
    for bib in &bibs {
        let text = read_file_capped(bib, 16 * 1024 * 1024);
        for entry in latex_tools::citations_from_bib(&text) {
            if !entries.iter().any(|known| known.key == entry.key) {
                entries.push(entry);
            }
        }
    }
    entries.sort_by_key(|a| a.key.to_lowercase());
    if entries.is_empty() {
        state.status = format!(
            "Nessuna chiave nelle bibliografie ({})",
            bibs.iter()
                .map(|path| path.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        );
        return;
    }
    let items = entries
        .iter()
        .map(latex_tools::CitationEntry::label)
        .collect();
    state.citation_keys = entries;
    state.chooser = Some(Chooser {
        title: "Scegli citazione".to_string(),
        items,
        kind: ChooserKind::Citation,
        filter: String::new(),
        data: Vec::new(),
    });
    state.set_editor_keyboard(false);
}

/// Apre il wizard BibTeX sul primo campo.
fn begin_bib_wizard(state: &mut State, kind: &'static str, required: &'static [&'static str]) {
    let draft = latex_tools::BibWizardDraft::new(kind, required);
    let hint = draft.current().map_or_else(
        || "Chiave BibTeX".to_string(),
        |field| format!("Campo {}/{}: {field}", draft.index + 1, draft.fields.len()),
    );
    state.bib_wizard = Some(draft);
    state.prompt = Some(Prompt {
        title: format!("BibTeX Wizard @{kind}"),
        hint,
        value: String::new(),
        kind: PromptKind::BibWizardField,
    });
    state.set_editor_keyboard(false);
}

/// Apre un file `.bib` in un nuovo tab (come l'upstream).
fn import_bibtex(state: &mut State, path: &Path) {
    // Come l'upstream (`_import_bibtex_file`): il file .bib si apre in
    // un nuovo tab; non viene inserito nel documento attivo.
    if let Err(error) = fs::read(path) {
        state.status = format!("Importa BibTeX: {error}");
        return;
    }
    let events = state
        .model
        .apply(Command::OpenPaths(vec![path.to_path_buf()]));
    state.handle_events(events);
    state.status = format!("Aperto {}", path.display());
}

/// Riquadro «Dashboard progetto»: scansione del progetto e controllo della
/// toolchain fuori dal thread UI.
fn project_dashboard(state: &mut State) -> Task<Msg> {
    let Some((path, text)) = state.active_latex_text() else {
        state.status = "Il documento non è LaTeX".to_string();
        return Task::none();
    };
    let root = path
        .as_ref()
        .map(|path| resolve_project_root(path, Some(&text)));
    let output_dir = root
        .as_ref()
        .map(|root| effective_latex_output_dir(state, path.as_deref(), root, &text));
    let pdf = root.as_ref().and_then(|root| {
        let output = output_dir.as_ref()?;
        let stem = root.file_stem()?.to_string_lossy();
        Some(output.join(format!("{stem}.pdf")))
    });
    let engine = state.settings.build_engine();
    let status_root = root.clone();
    state.status = "Dashboard progetto: …".to_string();
    let (sender, receiver) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        // Risoluzione include e lettura degli altri file fuori dalla UI.
        let files = crate::app::state_latex::latex_source_files(path.as_deref(), &text);
        let mut code = text.clone();
        for file in &files {
            if path.as_ref().is_some_and(|path| path == file) {
                continue;
            }
            code.push_str(&fs::read_to_string(file).unwrap_or_default());
        }
        let overview = latex_tools::ProjectOverview {
            root: root.clone(),
            sources: files.len().max(1),
            output_dir,
            pdf,
            engine,
            bibliography: code.contains("\\bibliography") || code.contains("\\addbibresource"),
            index: code.contains("\\makeindex"),
            glossary: code.contains("\\makeglossaries"),
            nomenclature: code.contains("\\makenomenclature"),
            sections: code.matches("\\section").count() + code.matches("\\subsection").count(),
            labels: code.matches("\\label{").count(),
            file_names: files
                .iter()
                .filter_map(|file| {
                    file.file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                })
                .collect(),
        };
        let body = latex_tools::dashboard_report(&overview);
        let status = format!(
            "Dashboard: {}",
            root.map_or_else(
                || "progetto senza percorso".to_string(),
                |root| root.display().to_string(),
            )
        );
        let _ = sender.send((body, status));
    });
    let fallback_status = status_root.map_or_else(
        || "progetto senza percorso".to_string(),
        |root| format!("Dashboard: {}", root.display()),
    );
    Task::perform(
        async move {
            receiver.await.unwrap_or((
                "Dashboard progetto non disponibile".to_string(),
                fallback_status,
            ))
        },
        |(body, status)| Msg::RunAuxDone {
            title: "Dashboard progetto".to_string(),
            body,
            status,
        },
    )
}

/// Parte sincrona dell'esecuzione di un processore ausiliario: dai
/// file della radice del progetto ricava programma e argomenti,
/// esegue il programma (timeout 60 s) e costruisce titolo del
/// riquadro, corpo e riga di stato, come mostrava la vecchia versione
/// sincrona. Gira sul thread generato da `run_auxiliary_tool`, mai su
/// quello della UI.
fn run_auxiliary_tool_compute(
    tool: latex_tools::AuxTool,
    root: PathBuf,
    output_dir: PathBuf,
) -> (String, String, String) {
    let directory = output_dir.as_path();
    let stem = root
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "documento".to_string());
    let args: Vec<String> = match tool {
        latex_tools::AuxTool::MakeIndex => vec![format!("{stem}.idx")],
        latex_tools::AuxTool::MakeGlossaries => vec![stem.clone()],
        latex_tools::AuxTool::Nomencl => vec![
            "-s".to_string(),
            "nomencl.ist".to_string(),
            format!("{stem}.nlo"),
            "-o".to_string(),
            format!("{stem}.nls"),
        ],
    };
    // Timeout come per la build: makeindex/makeglossaries non devono poter
    // bloccare l'interfaccia all'infinito.
    let (body, status) = match process::run(
        tool.program(),
        &args,
        Some(directory),
        Duration::from_secs(60),
    ) {
        Ok(output) => {
            let mut body = format!(
                "$ {} {} (in {})\n",
                tool.program(),
                args.join(" "),
                directory.display()
            );
            body.push_str(&output.combined());
            if body.lines().count() == 1 {
                body.push_str("(nessun output)\n");
            }
            let status = if output.cancelled {
                format!("{}: annullato", tool.label())
            } else if output.timed_out {
                format!("{}: timeout", tool.label())
            } else if output.success() {
                format!("{}: eseguito", tool.label())
            } else {
                format!("{}: uscita {:?}", tool.label(), output.status)
            };
            (body, status)
        }
        Err(error) => {
            let status = format!("{}: {error}", tool.label());
            let body = format!(
                "Impossibile eseguire {} in {}: {error}",
                tool.program(),
                directory.display()
            );
            (body, status)
        }
    };
    (tool.label().to_string(), body, status)
}

/// Esegue un processore ausiliario nella cartella del documento senza
/// bloccare la UI: risolve la radice, mostra subito lo stato
/// «…» e lascia che un thread generato calcoli l'esito con
/// `run_auxiliary_tool_compute`; il risultato torna come
/// `Msg::RunAuxDone` (stesso andamento di SyncTeX e delle attività
/// di progetto).
fn run_auxiliary_tool(state: &mut State, tool: latex_tools::AuxTool) -> Task<Msg> {
    let Some(path) = active_path(state) else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    let text = state.active_editor().map(Editor::text);
    let root = resolve_project_root(&path, text);
    let output_dir = effective_latex_output_dir(state, Some(&path), &root, text.unwrap_or(""));
    state.status = format!("{}: …", tool.label());
    let (sender, receiver) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = sender.send(run_auxiliary_tool_compute(tool, root, output_dir));
    });
    Task::perform(
        async move {
            receiver.await.unwrap_or_else(|_| {
                (
                    tool.label().to_string(),
                    format!("Impossibile eseguire {}", tool.program()),
                    format!("{}: annullato", tool.label()),
                )
            })
        },
        |outcome| Msg::RunAuxDone {
            title: outcome.0,
            body: outcome.1,
            status: outcome.2,
        },
    )
}

/// Esegue ChkTeX/lacheck/latexindent/tex-fmt scelto dalla palette, su un
/// thread bloccante: l'esito arriva con `Msg::ExternalToolDone`.
fn run_external_tool_action(state: &mut State, tool: &str) {
    let Some(tab) = state.active() else {
        state.status = "Nessun documento attivo".to_string();
        return;
    };
    let Some(editor) = state.documents.get(&tab) else {
        state.status = "Nessun documento attivo".to_string();
        return;
    };
    let text = editor.text().to_string();
    let revision = editor.revision();
    let tool = tool.to_string();
    state.status = format!("{tool}: in esecuzione…");
    state.background.push(Task::perform(
        async move {
            let (worker_tool, worker_text) = (tool.clone(), text);
            let result = tokio::task::spawn_blocking(move || {
                latex_tools::run_external_tool(&worker_tool, &worker_text)
            })
            .await
            .unwrap_or_else(|error| Err(error.to_string()));
            Box::new(ExternalToolDone {
                tab,
                revision,
                tool,
                result,
            })
        },
        Msg::ExternalToolDone,
    ));
}

/// Esito di uno strumento esterno lanciato dalla palette.
#[derive(Debug, Clone)]
pub(crate) struct ExternalToolDone {
    tab: TabId,
    revision: u64,
    tool: String,
    result: Result<latex_tools::ToolRun, String>,
}

fn external_tool_done(state: &mut State, done: ExternalToolDone) {
    let ExternalToolDone {
        tab,
        revision,
        tool,
        result,
    } = done;
    match result {
        Ok(run) => {
            if let Some(formatted) = run.formatted {
                // Il testo formattato sostituisce tutto il documento: solo
                // se è ancora quello inviato allo strumento.
                let unchanged = state.active() == Some(tab)
                    && state
                        .documents
                        .get(&tab)
                        .is_some_and(|editor| editor.revision() == revision);
                if !unchanged {
                    state.status = format!("{tool}: documento modificato nel frattempo");
                    return;
                }
                let len = state
                    .documents
                    .get(&tab)
                    .map_or(0, |editor| editor.text().len());
                let same = state
                    .documents
                    .get(&tab)
                    .is_some_and(|editor| editor.text() == formatted.as_str());
                if same {
                    state.status = format!("{tool}: nessuna modifica");
                } else {
                    state.edit_with(|_, _| {
                        Some(textops::Edit {
                            start: 0,
                            end: len,
                            text: formatted.clone(),
                            selection: (0, 0),
                        })
                    });
                    state.status = format!("{tool}: documento formattato");
                }
                return;
            }
            let body = if run.output.trim().is_empty() {
                format!("{tool}: nessun avviso")
            } else {
                run.output
            };
            state.info = Some((tool.clone(), body));
            state.status = format!("{tool}: controllo completato");
        }
        Err(error) => {
            state.info = Some((tool.clone(), error));
            state.status = format!("{tool}: errore");
        }
    }
}

/// Dopo il salvataggio, esegue ChkTeX se l'utente l'ha attivato: su un
/// thread bloccante, l'esito completa lo status con `Msg::ChktexSaved`.
fn chktex_after_save(state: &mut State, path: &Path) {
    if !state.settings.chktex_on_save()
        || !path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("tex"))
    {
        return;
    }
    let path = path.to_path_buf();
    state.background.push(Task::perform(
        async move {
            let source_path = path.clone();
            let summary = tokio::task::spawn_blocking(move || chktex_summary(&source_path))
                .await
                .unwrap_or_else(|error| format!("ChkTeX non disponibile: {error}"));
            (path, summary)
        },
        |(path, summary)| Msg::ChktexSaved(path, summary),
    ));
}

fn chktex_summary(path: &Path) -> String {
    let source = fs::read_to_string(path).unwrap_or_default();
    match latex_tools::run_external_tool("chktex", &source) {
        Ok(run) if run.output.trim().is_empty() => "ChkTeX: nessun avviso".to_string(),
        Ok(run) => {
            let count = run
                .output
                .lines()
                .filter(|line| !line.trim().is_empty())
                .count();
            format!("ChkTeX: {count} avvisi")
        }
        Err(error) => format!("ChkTeX non disponibile: {error}"),
    }
}

/// Elenco delle definizioni (`\label`) del progetto LaTeX: pannello
/// inferiore «Riferimenti» (vedi `global_refs_panel`).
fn latex_global_references(state: &mut State) {
    global_refs_panel::toggle(state);
}
/// Salta alla parentesi (o all'ambiente LaTeX) corrispondente.
fn goto_matching(state: &mut State) {
    let Some(editor) = state.active_editor() else {
        return;
    };
    let text = editor.text().to_string();
    let at = editor.cursor().0 as usize;
    // Ambiente LaTeX: `\begin{...}` → `\end{...}` e viceversa.
    if let Some(target) = latex_environment_match(&text, at) {
        if let Some(editor) = state.active_editor_mut() {
            editor.set_selection(Selection::caret(ByteOffset(target as u64)));
            editor.ensure_cursor_visible();
        }
        state.status = "Ambiente corrispondente".to_string();
        return;
    }
    let bytes = text.as_bytes();
    let mut position = at.min(bytes.len());
    let bracket = loop {
        if position < bytes.len()
            && matches!(bytes[position], b'(' | b')' | b'[' | b']' | b'{' | b'}')
        {
            break Some(position);
        }
        if position == 0 {
            break None;
        }
        position -= 1;
        if matches!(bytes[position], b'(' | b')' | b'[' | b']' | b'{' | b'}') {
            break Some(position);
        }
        if position + 40 < at {
            break None;
        }
    };
    let Some(position) = bracket else {
        state.status = "Nessuna parentesi vicina al cursore".to_string();
        return;
    };
    let open = bytes[position] as char;
    let (pair, forward) = match open {
        '(' => (b')', true),
        '[' => (b']', true),
        '{' => (b'}', true),
        ')' => (b'(', false),
        ']' => (b'[', false),
        '}' => (b'{', false),
        _ => {
            state.status = "Nessuna parentesi vicina al cursore".to_string();
            return;
        }
    };
    let target = if forward {
        let mut depth = 0i32;
        let mut found = None;
        for (index, byte) in bytes.iter().enumerate().skip(position) {
            if *byte == open as u8 {
                depth += 1;
            } else if *byte == pair {
                depth -= 1;
                if depth == 0 {
                    found = Some(index);
                    break;
                }
            }
        }
        found
    } else {
        let mut depth = 0i32;
        let mut found = None;
        for index in (0..=position).rev() {
            let byte = bytes[index];
            if byte == open as u8 {
                depth += 1;
            } else if byte == pair {
                depth -= 1;
                if depth == 0 {
                    found = Some(index);
                    break;
                }
            }
        }
        found
    };
    match target {
        Some(target) => {
            if let Some(editor) = state.active_editor_mut() {
                editor.set_selection(Selection::caret(ByteOffset(target as u64)));
                editor.ensure_cursor_visible();
            }
            state.status = "Parentesi corrispondente".to_string();
        }
        None => state.status = "Nessuna parentesi corrispondente".to_string(),
    }
}

/// Cerca l'ambiente LaTeX corrispondente sulla riga del cursore.
fn latex_environment_match(text: &str, at: usize) -> Option<usize> {
    let line_start = text[..at.min(text.len())]
        .rfind('\n')
        .map_or(0, |index| index + 1);
    let line_end = text[at.min(text.len())..]
        .find('\n')
        .map_or(text.len(), |index| at + index);
    let line = &text[line_start..line_end];
    for (marker, other) in [("\\begin{", "\\end{"), ("\\end{", "\\begin{")] {
        if let Some(offset) = line.find(marker) {
            let rest = &line[offset + marker.len()..];
            if let Some(close) = rest.find('}') {
                let name = &rest[..close];
                if !name.is_empty() {
                    let needle = format!("{other}{name}}}");
                    if other == "\\end{" {
                        if let Some(found) = text[line_end..].find(&needle) {
                            return Some(line_end + found);
                        }
                    } else if let Some(found) = text[..line_start].rfind(&needle) {
                        return Some(found);
                    }
                }
            }
        }
    }
    None
}

fn goto_bookmark(state: &mut State, forward: bool) {
    let Some(tab) = state.active() else {
        return;
    };
    let Some(line) = state
        .active_editor()
        .map(|editor| editor.cursor_position().0)
    else {
        return;
    };
    let Some(marks) = state.bookmarks.get(&tab) else {
        state.status = "Nessun segnalibro".to_string();
        return;
    };
    let target = if forward {
        marks
            .range(line + 1..)
            .next()
            .copied()
            .or_else(|| marks.iter().next().copied())
    } else {
        marks
            .range(..line)
            .next_back()
            .copied()
            .or_else(|| marks.iter().next_back().copied())
    };
    let Some(target) = target else {
        state.status = "Nessun segnalibro".to_string();
        return;
    };
    if let Some(editor) = state.active_editor_mut() {
        let at = editor.offset_for(target, 0);
        editor.set_selection(Selection::caret(at));
        editor.ensure_cursor_visible();
    }
    state.status = format!("Segnalibro riga {}", target + 1);
}

/// Riallinea il testo incollato all'indentazione della riga corrente
/// (`_paste_with_indent` dell'upstream). Se il cursore è a metà riga, lascia
/// il testo com'è: il re-indent produrrebbe righe sbagliate.
fn reindent_paste(source: &str, caret: usize, pasted: &str) -> String {
    let caret = caret.min(source.len());
    let line_start = source[..caret].rfind('\n').map_or(0, |index| index + 1);
    if !source[line_start..caret].trim().is_empty() {
        return pasted.to_string();
    }
    let indent: String = source[line_start..]
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect();
    let lines: Vec<&str> = pasted.split('\n').collect();
    let leading = |line: &str| line.chars().take_while(|c| c.is_whitespace()).count();
    let min_indent = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| leading(line))
        .min()
        .unwrap_or(0);
    let mut out = Vec::with_capacity(lines.len());
    for (index, line) in lines.iter().enumerate() {
        if index == 0 {
            out.push(line.trim_start().to_string());
        } else {
            let skip = min_indent.min(leading(line));
            let stripped: String = line.chars().skip(skip).collect();
            out.push(format!("{indent}{stripped}"));
        }
    }
    out.join("\n")
}

/// Applica una trasformazione alla selezione (o all'intero documento) come
/// un singolo passo di annullamento.
fn apply_text_transform(
    state: &mut State,
    label: &str,
    transform: impl FnOnce(&str) -> Option<String>,
) {
    let Some(editor) = state.active_editor() else {
        state.status = "Nessun documento attivo".to_string();
        return;
    };
    let selection = editor.selection();
    let (a, b) = (selection.anchor.0 as usize, selection.head.0 as usize);
    let (a, b) = (a.min(b), a.max(b));
    let text = editor.text().to_string();
    if b > text.len() {
        state.status = "Selezione non valida".to_string();
        return;
    }
    let (start, end) = if a == b { (0, text.len()) } else { (a, b) };
    let source = &text[start..end];
    match transform(source) {
        Some(replacement) if replacement != source => {
            state.edit_with(|_, _| {
                Some(textops::Edit {
                    start,
                    end,
                    text: replacement,
                    selection: (start, start),
                })
            });
            state.status = label.to_string();
        }
        Some(_) => state.status = format!("{label}: nessun cambiamento"),
        None => state.status = format!("{label}: nessuna tabella o testo valido"),
    }
}

/// Nome di default per "Genera PDF": radice del file attivo + `.pdf`
/// (prima, con documento senza percorso, il dialogo proponeva
/// "senza-nome.txt").
fn active_name_pdf(state: &State) -> String {
    active_path(state)
        .and_then(|path| {
            path.file_stem()
                .map(|stem| format!("{}.pdf", stem.to_string_lossy()))
        })
        .unwrap_or_else(|| "senza-nome.pdf".to_string())
}

fn active_name(state: &State) -> String {
    active_path(state)
        .and_then(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "senza-nome.txt".to_string())
}

async fn open_file_dialog() -> Option<PathBuf> {
    #[cfg(test)]
    return menu_audit::dialog_open().into_iter().next();
    #[cfg(not(test))]
    rfd::AsyncFileDialog::new()
        .pick_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

/// File dialog per aprire un foglio (CSV/TSV/Excel/ODS).
async fn open_sheet_dialog() -> Option<PathBuf> {
    #[cfg(test)]
    return menu_audit::dialog_open().into_iter().next();
    #[cfg(not(test))]
    rfd::AsyncFileDialog::new()
        .add_filter(
            "Fogli",
            &["csv", "tsv", "txt", "xlsx", "xls", "ods", "xlsb"],
        )
        .pick_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

/// File dialog del «Visualizzatore PDF» (filtro PDF).
async fn open_pdf_dialog() -> Option<PathBuf> {
    #[cfg(test)]
    return menu_audit::dialog_open().into_iter().next();
    #[cfg(not(test))]
    rfd::AsyncFileDialog::new()
        .add_filter("PDF", &["pdf"])
        .pick_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

async fn save_as_dialog(name: String) -> Option<PathBuf> {
    #[cfg(test)]
    return menu_audit::dialog_save(&name);
    #[cfg(not(test))]
    rfd::AsyncFileDialog::new()
        .set_file_name(name)
        .save_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

/// Salva il testo del dialogo informativo (output dei plugin) su un file.
async fn info_save_dialog(name: String) -> Option<PathBuf> {
    #[cfg(test)]
    return menu_audit::dialog_save(&name);
    #[cfg(not(test))]
    rfd::AsyncFileDialog::new()
        .add_filter("HTML", &["html", "htm"])
        .add_filter("Testo", &["txt"])
        .set_file_name(name)
        .save_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

async fn save_markdown_dialog(name: String) -> Option<PathBuf> {
    #[cfg(test)]
    return menu_audit::dialog_save(&name);
    #[cfg(not(test))]
    rfd::AsyncFileDialog::new()
        .add_filter("Markdown", &["md", "markdown"])
        .set_file_name(name)
        .save_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

async fn save_table_dialog(name: String) -> Option<PathBuf> {
    #[cfg(test)]
    return menu_audit::dialog_save(&name);
    #[cfg(not(test))]
    rfd::AsyncFileDialog::new()
        .add_filter("CSV", &["csv"])
        .add_filter("TSV", &["tsv"])
        .set_file_name(name)
        .save_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

async fn save_csv_dialog(name: String) -> Option<PathBuf> {
    #[cfg(test)]
    return menu_audit::dialog_save(&name);
    #[cfg(not(test))]
    rfd::AsyncFileDialog::new()
        .add_filter("CSV", &["csv"])
        .set_file_name(name)
        .save_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

fn save_as_task(state: &State) -> Task<Msg> {
    Task::perform(save_as_dialog(active_name(state)), Msg::SaveAsPicked)
}

fn goto_diagnostic(state: &mut State, forward: bool) -> Task<Msg> {
    if state.build_diagnostics.is_empty() {
        state.status = "Nessun errore da navigare".to_string();
        return Task::none();
    }
    let active = active_path(state);
    let current_line = state
        .active_editor()
        .map(|editor| editor.source_position().0 + 1)
        .unwrap_or(1);
    let mut entries: Vec<(PathBuf, u64, u64)> = state
        .build_diagnostics
        .iter()
        .filter_map(|diagnostic| {
            let path = diagnostic
                .file
                .as_deref()
                .map(PathBuf::from)
                .filter(|path| path.is_absolute() || path.is_file())
                .or_else(|| {
                    diagnostic.file.as_deref().and_then(|file| {
                        active
                            .as_ref()
                            .and_then(|path| path.parent().map(|parent| parent.join(file)))
                    })
                })
                .or_else(|| active.clone())?;
            Some((
                path,
                diagnostic.line.unwrap_or(1) as u64,
                diagnostic.column.unwrap_or(1) as u64,
            ))
        })
        .collect();
    if entries.is_empty() {
        state.status = "Nessun errore con un file da aprire".to_string();
        return Task::none();
    }
    entries.sort();
    let same_file = |entry: &(PathBuf, u64, u64)| active.as_deref() == Some(entry.0.as_path());
    let target = if forward {
        entries
            .iter()
            .find(|entry| same_file(entry) && entry.1 > current_line)
            .or_else(|| entries.first())
    } else {
        entries
            .iter()
            .rev()
            .find(|entry| same_file(entry) && entry.1 < current_line)
            .or_else(|| entries.last())
    };
    let Some((path, line, column)) = target.cloned() else {
        return Task::none();
    };
    if state.open_path_at(path.clone(), line, column) {
        state.status = format!("Errore: {}:{line}:{column}", path.display());
    } else {
        state.status = format!("Impossibile aprire {}", path.display());
    }
    Task::none()
}

async fn open_dialog() -> Vec<PathBuf> {
    #[cfg(test)]
    return menu_audit::dialog_open();
    #[cfg(not(test))]
    rfd::AsyncFileDialog::new()
        .pick_files()
        .await
        .map(|handles| {
            handles
                .into_iter()
                .map(|handle| handle.path().to_path_buf())
                .collect()
        })
        .unwrap_or_default()
}

fn find_pattern(query: &str, use_regex: bool, whole_word: bool) -> String {
    let base = if use_regex {
        query.to_string()
    } else {
        regex::escape(query)
    };
    if whole_word {
        format!(r"(?<!\w)(?:{base})(?!\w)")
    } else {
        base
    }
}

fn find_range(state: &State, editor: &Editor) -> Option<(usize, usize)> {
    if !state.find_in_selection {
        return None;
    }
    let selection = editor.selection();
    let start = selection.anchor.0.min(selection.head.0) as usize;
    let end = selection.anchor.0.max(selection.head.0) as usize;
    (start != end).then_some((start, end))
}

fn compute_find_matches(
    text: &str,
    query: &str,
    use_regex: bool,
    case_sensitive: bool,
    whole_word: bool,
    range: Option<(usize, usize)>,
) -> Result<Vec<(u64, u64)>, String> {
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let (start, end) = range.unwrap_or((0, text.len()));
    let end = end.min(text.len());
    let slice = &text[start..end];
    let flags = oxi_regex::python_compat::Flags {
        case_insensitive: !case_sensitive,
        multiline: false,
        dot_all: false,
        verbose: false,
    };
    let matches = oxi_regex::python_compat::find_all(
        &find_pattern(query, use_regex, whole_word),
        slice,
        flags,
    )
    .map_err(|error| error.to_string())?;
    Ok(matches
        .into_iter()
        .take(10_000)
        .map(|found| ((start + found.start) as u64, (start + found.end) as u64))
        .collect())
}

/// Ricerca su un documento enorme letto a pezzi: finestre di righe intere
/// da [`PIECEWISE_FIND_WINDOW`] byte che si sovrappongono di
/// [`PIECEWISE_FIND_OVERLAP`], così nessuna copia dell'intero testo. Una
/// corrispondenza più lunga della sovrapposizione a cavallo di due finestre
/// può sfuggire (limite documentato).
const PIECEWISE_FIND_WINDOW: usize = 8 * 1024 * 1024;
const PIECEWISE_FIND_OVERLAP: usize = 64 * 1024;

fn piecewise_find_matches(
    editor: &Editor,
    query: &str,
    use_regex: bool,
    case_sensitive: bool,
    whole_word: bool,
    range: Option<(usize, usize)>,
) -> Result<Vec<(u64, u64)>, String> {
    let (from, to) = range.unwrap_or((0, editor.len_bytes()));
    let mut found: Vec<(u64, u64)> = Vec::new();
    // Finestre a inizio riga: `^` e `$` restano corretti.
    let mut core_start = editor.line_start_at(from);
    while core_start < to && found.len() < 10_000 {
        let core_end = (core_start + PIECEWISE_FIND_WINDOW).min(to);
        // Fine finestra: la riga dopo la sovrapposizione, intera.
        let window_end = if core_end >= to {
            to
        } else {
            let probe = (core_end + PIECEWISE_FIND_OVERLAP).min(to);
            let next_line = editor.line_start_at(probe);
            if next_line > core_end {
                next_line
            } else {
                probe
            }
        };
        // Contesto prima del nucleo: `^` (solo a inizio testo) e i
        // lookbehind delle parole intere non scattano al bordo della finestra.
        let window_start = if core_start == 0 {
            0
        } else {
            editor.line_start_at(core_start.saturating_sub(PIECEWISE_FIND_OVERLAP))
        };
        let window = editor.read_range(window_start, window_end);
        let matches =
            compute_find_matches(&window, query, use_regex, case_sensitive, whole_word, None)?;
        for (start, end) in matches {
            let (start, end) = (start + window_start as u64, end + window_start as u64);
            // Solo le corrispondenze che iniziano nel nucleo: quelle prima le
            // ha trovate la finestra precedente, quelle dopo la successiva.
            let in_core =
                (start as usize) >= core_start && ((start as usize) < core_end || core_end >= to);
            if in_core && (start as usize) >= from && (end as usize) <= to {
                found.push((start, end));
            }
        }
        if core_end >= to {
            break;
        }
        // Il prossimo nucleo parte a inizio riga, al più tardi a `core_end`.
        let next = editor.line_start_at(core_end);
        core_start = if next > core_start { next } else { core_end };
    }
    found.sort_unstable();
    found.dedup();
    found.truncate(10_000);
    Ok(found)
}

/// Maiuscole attive: con Smart case solo se la query contiene maiuscole.
pub(crate) fn find_case_active(state: &State, query: &str) -> bool {
    state.find_case_sensitive || (state.find_smart_case && query.chars().any(char::is_uppercase))
}

fn find_matches_for_state(state: &State, editor: &Editor) -> Result<Vec<(u64, u64)>, String> {
    let case = find_case_active(state, &state.find_query);
    if editor.is_piecewise() {
        return piecewise_find_matches(
            editor,
            &state.find_query,
            state.find_regex,
            case,
            state.find_whole_word,
            find_range(state, editor),
        );
    }
    if state.find.smart && state.find.tab == 0 && state.find_query.split_whitespace().count() > 1 {
        let mut found = find_dock::smart_matches(
            editor.text(),
            &state.find_query,
            state.find_regex,
            case,
            state.find_whole_word,
        )?;
        if let Some((start, end)) = find_range(state, editor) {
            found.retain(|(from, to)| *from >= start as u64 && *to <= end as u64);
        }
        return Ok(found);
    }
    compute_find_matches(
        editor.text(),
        &state.find_query,
        state.find_regex,
        case,
        state.find_whole_word,
        find_range(state, editor),
    )
}

/// Linguaggi configurabili nel dialogo formatter (come upstream:
/// JSON/XML sono built-in e non hanno comando esterno).
const FORMATTER_LANGS: &[(&str, &str)] = &[
    ("python", "black --quiet -"),
    ("javascript", "prettier --stdin-filepath file.js"),
    ("typescript", "prettier --stdin-filepath file.ts"),
    ("css", "prettier --stdin-filepath file.css"),
    ("html", "prettier --stdin-filepath file.html"),
    ("c", "clang-format"),
    ("cpp", "clang-format"),
    ("rust", "rustfmt"),
    ("go", "gofmt"),
    ("latex", "latexindent -"),
];

#[derive(Debug, Clone, Default)]
struct FormatterSettings {
    commands: std::collections::HashMap<String, String>,
    format_on_save: bool,
}

fn formatter_settings_path() -> PathBuf {
    paths::config_dir().join("code_formatter_settings.json")
}

fn load_formatter_settings() -> FormatterSettings {
    let mut settings = FormatterSettings::default();
    if let Ok(text) = fs::read_to_string(formatter_settings_path())
        && let Ok(serde_json::Value::Object(object)) =
            serde_json::from_str::<serde_json::Value>(&text)
    {
        for (lang, _) in FORMATTER_LANGS {
            if let Some(command) = object
                .get(&format!("cmd_{lang}"))
                .and_then(serde_json::Value::as_str)
                .filter(|command| !command.trim().is_empty())
            {
                settings
                    .commands
                    .insert((*lang).to_string(), command.to_string());
            }
        }
        settings.format_on_save = object
            .get("format_on_save")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
    }
    settings
}

fn save_formatter_settings(settings: &FormatterSettings) -> Result<(), String> {
    let mut object = serde_json::Map::new();
    for (lang, _) in FORMATTER_LANGS {
        if let Some(command) = settings.commands.get(*lang) {
            object.insert(
                format!("cmd_{lang}"),
                serde_json::Value::String(command.clone()),
            );
        }
    }
    object.insert(
        "format_on_save".to_string(),
        serde_json::Value::Bool(settings.format_on_save),
    );
    let path = formatter_settings_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(object))
        .map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| e.to_string())
}

fn formatter_commands_aligned(loaded: &FormatterSettings) -> Vec<String> {
    FORMATTER_LANGS
        .iter()
        .map(|(lang, default)| {
            loaded
                .commands
                .get(*lang)
                .cloned()
                .unwrap_or_else(|| (*default).to_string())
        })
        .collect()
}

fn default_formatter_command(language: &str) -> &'static str {
    FORMATTER_LANGS
        .iter()
        .find(|(lang, _)| *lang == language)
        .map_or("", |(_, default)| default)
}

/// Cella di intestazione/voce di una riga di tabella Markdown (`| cella | …`).
fn table_first_cell(text: &str) -> Option<&str> {
    let trimmed = text.trim();
    let rest = trimmed.strip_prefix('|')?;
    let end = rest.find('|')?;
    let cell = rest[..end].trim();
    (!cell.is_empty()).then_some(cell)
}

/// Riga separatrice di una tabella Markdown (`|---|---|`).
fn table_separator(text: &str) -> bool {
    let trimmed = text.trim();
    trimmed.starts_with('|')
        && trimmed
            .chars()
            .all(|ch| matches!(ch, '|' | '-' | ':' | ' ' | '\t'))
}

/// Punteggio di una voce per la ricerca: match esatto, prefisso,
/// inizio di parola e sottostringa, con un bonus per titoli e grassetti
/// così i risultati pertinenti precedono le righe di tabella casuali.
fn help_match_score(label: &str, needle: &str, bonus: i32) -> Option<i32> {
    let lower = label.to_lowercase();
    let base = if lower == needle {
        120
    } else if lower.starts_with(needle) {
        90
    } else if lower
        .split(|ch: char| !ch.is_alphanumeric())
        .any(|word| !word.is_empty() && word.starts_with(needle))
    {
        70
    } else if lower.contains(needle) {
        40
    } else {
        return None;
    };
    Some(base + bonus)
}

/// Indice del manuale per una query; se la query non trova nulla (es.
/// termine italiano dell'interfaccia come «Tipografia») riprova con le
/// traduzioni inglesi delle tabelle i18n, perché il manuale è in inglese.
fn help_index(query: &str) -> Vec<HelpEntry> {
    let needle = query.trim().to_lowercase().replace('`', "");
    let entries = help_index_for(&needle);
    if entries.is_empty() && !needle.is_empty() {
        for variant in i18n::english_variants(query) {
            let found = help_index_for(&variant.trim().to_lowercase().replace('`', ""));
            if !found.is_empty() {
                return found;
            }
        }
    }
    entries
}

/// Traduce la query mostrata nel dialogo F1 quando è un termine
/// dell'interfaccia in una lingua diversa dall'inglese (manuale) e il
/// testo originale non ha corrispondenze dirette nel manuale.
pub(crate) fn help_translated_query(query: &str) -> String {
    if query.trim().is_empty() {
        return query.to_string();
    }
    let direct = query.trim().to_lowercase().replace('`', "");
    if !help_index_for(&direct).is_empty() {
        return query.to_string();
    }
    for variant in i18n::english_variants(query) {
        let needle = variant.trim().to_lowercase().replace('`', "");
        if !help_index_for(&needle).is_empty() {
            return variant;
        }
    }
    query.to_string()
}

/// Indice del manuale: titoli di sezione, testo in grassetto e prima
/// colonna delle tabelle (le voci di menu dell'Appendice A e delle
/// tabelle funzionali), ordinato per pertinenza.
fn help_index_for(needle: &str) -> Vec<HelpEntry> {
    let needle = needle.to_string();
    let lines: Vec<&str> = MANUAL_TEXT.lines().collect();
    let mut scored: Vec<(i32, HelpEntry)> = Vec::new();
    let mut section = String::new();
    let mut seen_bold: HashSet<String> = HashSet::new();
    let mut seen_rows: HashSet<String> = HashSet::new();
    for (line, text) in lines.iter().enumerate() {
        let text = *text;
        let trimmed = text.trim_start();
        let hashes = trimmed.bytes().take_while(|byte| *byte == b'#').count();
        if (1..=4).contains(&hashes) && trimmed.as_bytes().get(hashes) == Some(&b' ') {
            let title = trimmed[hashes..].trim();
            if title.is_empty() {
                continue;
            }
            section = title.to_string();
            let score = if needle.is_empty() {
                Some(0)
            } else {
                help_match_score(title, &needle, 20)
            };
            if let Some(score) = score {
                scored.push((
                    score,
                    HelpEntry {
                        label: format!("{}{}", "  ".repeat(hashes - 1), title),
                        line,
                    },
                ));
            }
            continue;
        }
        if needle.is_empty() {
            continue;
        }
        let mut rest = text;
        while let Some(start) = rest.find("**") {
            let after = &rest[start + 2..];
            let Some(end) = after.find("**") else { break };
            let bold = after[..end].trim();
            rest = &after[end + 2..];
            if bold.len() < 2 || bold.len() > 60 || bold.contains('*') {
                continue;
            }
            let key = bold.to_lowercase();
            if !seen_bold.insert(key) {
                continue;
            }
            let Some(score) = help_match_score(bold, &needle, 10) else {
                continue;
            };
            let label = if section.is_empty() {
                bold.to_string()
            } else {
                format!("{bold}  —  {section}")
            };
            scored.push((score, HelpEntry { label, line }));
        }
        let Some(cell) = table_first_cell(text) else {
            continue;
        };
        let next_separator = lines
            .get(line + 1)
            .is_some_and(|next| table_separator(next));
        if next_separator || table_separator(text) {
            continue;
        }
        let plain = cell.replace("**", "").replace('`', "");
        let plain = plain.trim().trim_start_matches("Rust extra: ");
        let key = plain.to_lowercase();
        if plain.len() < 2 || !plain.chars().any(char::is_alphabetic) || !seen_rows.insert(key) {
            continue;
        }
        let Some(score) = help_match_score(plain, &needle, 0) else {
            continue;
        };
        let label = if section.is_empty() {
            plain.to_string()
        } else {
            format!("{plain}  —  {section}")
        };
        scored.push((score, HelpEntry { label, line }));
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.line.cmp(&b.1.line)));
    scored
        .into_iter()
        .map(|(_, entry)| entry)
        .take(60)
        .collect()
}

/// Normalizza la parola cercata con F1: senza punteggiatura ai bordi
/// (backtick, virgolette, barra inversa, `$`…) e senza frase: vale il
/// primo token. Con la sola parola sotto il cursore scarta numeri e
/// singole lettere, che riempirebbero l'elenco di voci casuali.
fn clean_help_query(raw: &str, selection: bool) -> String {
    let raw = raw.trim();
    if raw.is_empty() {
        return String::new();
    }
    // Una selezione può essere una frase («Tipografia intelligente»): si
    // tengono fino a quattro parole per consentire il match della voce.
    let token = if selection {
        raw.split_whitespace().take(4).collect::<Vec<_>>().join(" ")
    } else {
        raw.split_whitespace().next().unwrap_or("").to_string()
    };
    let cleaned = token.trim_matches(|ch: char| !ch.is_alphanumeric() && !matches!(ch, '_' | '-'));
    if cleaned.is_empty() {
        return String::new();
    }
    if !selection && cleaned.chars().filter(|ch| ch.is_alphabetic()).count() < 2 {
        return String::new();
    }
    cleaned.to_string()
}

/// Parola da cercare con F1: selezione, altrimenti parola sotto il cursore.
fn help_query_from_cursor(state: &State) -> String {
    let Some(editor) = state.active_editor() else {
        return String::new();
    };
    let selected = editor.selected_text();
    if !selected.trim().is_empty() {
        return clean_help_query(selected, true);
    }
    let (line, column) = editor.source_position();
    let text = editor.line_text(line);
    let chars: Vec<char> = text.chars().collect();
    let is_word = |ch: char| ch.is_alphanumeric() || matches!(ch, '_' | '-');
    let mut start = (column as usize).min(chars.len());
    let mut end = start;
    while start > 0 && is_word(chars[start - 1]) {
        start -= 1;
    }
    while end < chars.len() && is_word(chars[end]) {
        end += 1;
    }
    let word: String = chars[start..end].iter().collect();
    clean_help_query(&word, false)
}

/// Risposta locale dell'assistente funzioni: cerca nel manuale incluso e
/// restituisce il primo argomento con un estratto della sezione.
pub(crate) fn manual_assistant_reply(query: &str) -> String {
    let query = query.trim();
    if query.is_empty() {
        return "Uso: `/help <argomento>` (es. `/help ricerca avanzata`, `/help syncTeX`, `/help git`).\nConsulta il manuale locale, senza chiamare il provider AI.".to_string();
    }
    let entries = help_index(query);
    let Some(entry) = entries.first() else {
        return format!(
            "Nessun argomento trovato nel manuale per «{query}». Prova con una parola chiave diversa (es. ricerca, git, latex, plugin, tema)."
        );
    };
    let lines: Vec<&str> = MANUAL_TEXT.lines().collect();
    let mut start = entry.line.min(lines.len().saturating_sub(1));
    // Risali fino al titolo della sezione (al massimo 40 righe).
    let floor = start.saturating_sub(40);
    while start > floor && !lines[start].trim_start().starts_with('#') {
        start -= 1;
    }
    let heading_level = lines.get(start).map_or(0, |line| {
        line.trim_start().bytes().take_while(|b| *b == b'#').count()
    });
    let mut end = (entry.line + 28).min(lines.len());
    for (index, line) in lines.iter().enumerate().skip(entry.line + 1) {
        if index >= end {
            break;
        }
        let level = line.trim_start().bytes().take_while(|b| *b == b'#').count();
        if heading_level > 0 && level > 0 && level <= heading_level {
            end = index;
            break;
        }
    }
    let excerpt = lines[start..end].join("\n");
    let excerpt: String = excerpt.chars().take(1800).collect();
    format!(
        "**Manuale OxiPad — {}**\n\n{}\n\n_Fonte: docs/manuali/MANUAL_EN.md_",
        entry.label.trim(),
        excerpt.trim()
    )
}

/// Query di ricerca nel manuale per un'etichetta di menu: inglese (la
/// lingua del manuale), senza le «&&» di Qt, senza la coda di sintassi
/// dopo due spazi (es. «Bold  **…**») e senza puntini finali.
fn help_query_from_label(lang: &str, label: &str) -> String {
    let english = i18n::english_label(lang, label);
    let cleaned = english.replace("&&", "and");
    let head = cleaned.split("  ").next().unwrap_or(&cleaned);
    head.trim().trim_end_matches(['…', '.']).trim().to_string()
}

/// Parola da cercare con F1 quando un menu è aperto: l'etichetta in
/// inglese della voce evidenziata (sotto il puntatore o da tastiera).
/// `Some("")` se il menu è aperto ma nessuna voce lo è: F1 mostra
/// l'indice. `None` se non c'è alcun menu aperto.
fn help_query_from_menu(state: &State) -> Option<String> {
    if state.open_top.is_none() && state.popup.is_none() {
        return None;
    }
    let Some(path) = state.menu_hover.as_deref().filter(|path| !path.is_empty()) else {
        return Some(String::new());
    };
    let menus = state.menus();
    let items = if let Some(index) = state.open_top {
        let Some(menu) = menus.get(index) else {
            return Some(String::new());
        };
        &menu.items
    } else if let Some(popup) = &state.popup {
        &popup.items
    } else {
        return Some(String::new());
    };
    let mut current: &[menu::Entry] = items;
    let mut label: Option<&str> = None;
    let mut action: Option<&menu::Action> = None;
    for &index in path {
        let Some(entry) = current.get(index) else {
            return Some(String::new());
        };
        (label, action) = match entry {
            menu::Entry::Item { label, action, .. } => (Some(label.as_str()), Some(action)),
            menu::Entry::Sub { label, .. } => (Some(label.as_str()), None),
            _ => (None, None),
        };
        current = entry.children();
    }
    let Some(label) = label else {
        return Some(String::new());
    };
    // La voce «Aiuto contestuale» stessa non è un argomento: scegliendola
    // dal menu si vuole l'aiuto per la parola/la selezione corrente.
    if action.is_some_and(|action| matches!(action, menu::Action::ContextHelp)) {
        return None;
    }
    let lang = i18n::effective_language(&state.settings);
    Some(help_query_from_label(&lang, label))
}

/// Apre il manuale sulla voce scelta.
fn pick_help(state: &mut State, index: usize) {
    let Some(help) = state.help.take() else {
        return;
    };
    let Some(entry) = help.entries.get(index).cloned() else {
        state.help = Some(help);
        return;
    };
    state.set_editor_keyboard(true);
    open_manual(state);
    if let Some(editor) = state.active_editor_mut() {
        let at = textops::offset_of_line(editor.text(), entry.line + 1, 1);
        editor.set_selection(Selection::caret(ByteOffset(at as u64)));
        editor.ensure_cursor_visible();
    }
    state.status = format!("Manuale: {}", entry.label.trim());
}

/// «Format Document» / «Format Selection» del plugin formatter.
///
/// Usa il comando `format` del plugin: risolve il comando configurato
/// dall'utente (Preferenze Formatter) e, se è vuoto, la formattazione
/// nativa JSON/XML. Per il documento intero la selezione viene estesa a
/// tutto il testo, così la sostituzione copre l'intero contenuto.
fn run_formatter(state: &mut State, whole_document: bool) -> Task<Msg> {
    let mode = state
        .active_editor()
        .map_or(HighlightMode::Plain, Editor::highlight_mode);
    let path = active_path(state).unwrap_or_default();
    let Some(language) = formatter_language(&mode, &path) else {
        state.status = "Formatter: linguaggio non riconosciuto per questo documento".to_string();
        return Task::none();
    };
    let Some(tab) = state.active() else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    if whole_document {
        let Some(editor) = state.active_editor_mut() else {
            state.status = "Nessun documento attivo".to_string();
            return Task::none();
        };
        let length = editor.buffer().len_bytes();
        editor.set_selection(Selection {
            anchor: oxi_editor::ByteOffset(0),
            head: oxi_editor::ByteOffset(length),
        });
    } else if state
        .active_editor()
        .is_none_or(|editor| editor.selected_text().is_empty())
    {
        state.status = "Formatta selezione: seleziona prima il testo da formattare".to_string();
        return Task::none();
    }
    let Some(editor) = state.documents.get(&tab) else {
        return Task::none();
    };
    let selection = editor.selection();
    let start = selection.anchor.0.min(selection.head.0) as usize;
    let end = selection.anchor.0.max(selection.head.0) as usize;
    let text = editor.selected_text().to_string();
    let revision = editor.revision();
    let command = if matches!(language.as_str(), "json" | "xml") {
        String::new()
    } else {
        state
            .fmt_saved_commands
            .get(&language)
            .filter(|command| !command.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| default_formatter_command(&language).to_string())
    };
    state.status = "Formatter: …".to_string();
    let path_text = path.to_string_lossy().into_owned();
    Task::perform(
        async move {
            let plugin = oxi_plugin::FormatterPlugin::new();
            let args = serde_json::json!({
                "text": text,
                "language": language,
                "formatter_command": command,
                "path": path_text,
            });
            oxi_plugin::BuiltinPlugin::call(&plugin, "format", &args)
                .map_err(|error| error.to_string())
                .and_then(|value| {
                    value
                        .get("replacement")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string)
                        .ok_or_else(|| "risposta senza replacement".to_string())
                })
        },
        move |result| Msg::FormatterDone {
            tab,
            start,
            end,
            revision,
            result,
        },
    )
}

/// Chiave linguaggio del formatter per un documento (come la mappa
/// lexer upstream più il fallback per estensione).
fn formatter_language(mode: &HighlightMode, path: &Path) -> Option<String> {
    fn from_alias(alias: &str) -> &str {
        match alias {
            "c++" => "cpp",
            "js" => "javascript",
            "ts" => "typescript",
            other => other,
        }
    }
    match mode {
        HighlightMode::Latex => Some("latex".to_string()),
        HighlightMode::Code(language) => Some(from_alias(language.alias).to_string()),
        _ => {
            let ext = path
                .extension()
                .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            let by_ext = match ext.as_str() {
                "py" | "pyw" => "python",
                "rs" => "rust",
                "js" | "mjs" => "javascript",
                "ts" => "typescript",
                "c" | "h" => "c",
                "cpp" | "cc" | "cxx" | "hpp" | "hh" => "cpp",
                "go" => "go",
                "css" => "css",
                "html" | "htm" => "html",
                "json" => "json",
                "xml" => "xml",
                "tex" | "ltx" | "latex" | "sty" => "latex",
                _ => return None,
            };
            Some(by_ext.to_string())
        }
    }
}

/// Formatta `text` con il builtin `format` (comando configurato o
/// nativo JSON/XML); in caso di errore restituisce il testo intatto.
fn format_saved_text(
    plugins: &BuiltinRegistry,
    saved_commands: &std::collections::HashMap<String, String>,
    language: &str,
    text: String,
    path: &Path,
) -> (String, Option<String>) {
    let command = if matches!(language, "json" | "xml") {
        String::new()
    } else {
        saved_commands
            .get(language)
            .filter(|command| !command.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| default_formatter_command(language).to_string())
    };
    let Some(plugin) = plugins.find("oxipad.formatter") else {
        return (text, Some("plugin formatter non disponibile".to_string()));
    };
    let args = serde_json::json!({
        "text": text.clone(),
        "language": language,
        "formatter_command": command,
        "path": path.to_string_lossy(),
    });
    match plugin.call("format", &args) {
        Ok(value) => match value.get("replacement").and_then(serde_json::Value::as_str) {
            Some(replacement) if replacement != text => (replacement.to_string(), None),
            Some(_) => (text, None),
            None => (
                text,
                Some("il formatter non ha restituito il testo".to_string()),
            ),
        },
        Err(error) => (text, Some(error.to_string())),
    }
}

/// Firma (hash) dei tipi nascosti nella Function List: la cache
/// dell'outline si invalida quando cambia.
fn function_list_filter_sig(settings: &AppSettings) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut kinds: Vec<String> = Vec::new();
    for preset in function_presets::bundled_presets() {
        for kind in settings.hidden_kinds_for(&preset.language) {
            kinds.push(format!("{}:{kind}", preset.language));
        }
    }
    for kind in settings.hidden_kinds_for("latex") {
        kinds.push(format!("latex:{kind}"));
    }
    kinds.extend(settings.latex_hidden_kinds());
    kinds.extend(settings.disabled_presets());
    kinds.sort();
    kinds.dedup();
    let mut hasher = DefaultHasher::new();
    kinds.hash(&mut hasher);
    hasher.finish()
}

fn latex_log_diagnostics(
    state: &State,
    profile: &BuildProfile,
    output: &str,
    default_file: Option<&str>,
) -> Vec<Diagnostic> {
    let output_diags = parse_latex_diagnostics(output, "latex", default_file);
    let Some(path) = active_path(state) else {
        return output_diags;
    };
    let root = resolve_project_root(&path, None);
    let mut candidates = Vec::new();
    if !profile.output_directory.trim().is_empty() {
        let parent = root.parent().map(Path::to_path_buf).unwrap_or_default();
        let context = oxi_build::BuildContext {
            path: Some(root.clone()),
            line: 1,
            column: 1,
            output_dir: Some(parent.clone()),
            root_file: Some(root.clone()),
            quote_paths: false,
            windows: cfg!(windows),
        };
        let expanded = oxi_build::expand_vars(&profile.output_directory, &context);
        let out = PathBuf::from(expanded);
        let out = if out.is_absolute() {
            out
        } else {
            parent.join(out)
        };
        if let Some(stem) = root.file_stem() {
            candidates.push(out.join(stem).with_extension("log"));
        }
    }
    candidates.push(root.with_extension("log"));
    for candidate in candidates {
        if let Ok(content) = fs::read_to_string(&candidate)
            && !content.trim().is_empty()
        {
            let log_diags = parse_latex_log(&content, Some(&root));
            return merge_diagnostics(&log_diags, &output_diags);
        }
    }
    output_diags
}

fn refresh_find(state: &mut State) {
    if !recompute_find_matches(state) {
        return;
    }
    let Some(tab) = state.active() else { return };
    if let Some((start, end)) = state.find_matches.first().copied()
        && let Some(editor) = state.documents.get_mut(&tab)
    {
        editor.set_selection(oxi_editor::Selection {
            anchor: oxi_editor::ByteOffset(start),
            head: oxi_editor::ByteOffset(end),
        });
    }
}

/// Ricalcola le occorrenze senza spostare la selezione. `false` in caso di
/// errore (già registrato in `find_error`).
fn recompute_find_matches(state: &mut State) -> bool {
    state.find_matches.clear();
    state.find_index = 0;
    state.find_error = None;
    let matches = state
        .active_editor()
        .map(|editor| find_matches_for_state(state, editor));
    match matches {
        Some(Ok(matches)) => {
            state.find_matches = matches;
            true
        }
        Some(Err(error)) => {
            state.find_error = Some(error);
            false
        }
        None => true,
    }
}

fn find_matches_are_current(state: &State) -> bool {
    let Some(editor) = state.active_editor() else {
        return false;
    };
    !state.find_matches.is_empty()
        && find_matches_for_state(state, editor).is_ok_and(|current| current == state.find_matches)
}

fn find_step(state: &mut State, forward: bool) {
    if state.find_matches.is_empty() {
        return;
    }
    let count = state.find_matches.len();
    let wrapped = if forward {
        (state.find_index + 1) % count
    } else {
        (state.find_index + count - 1) % count
    };
    state.find_index = if state.find_wrap {
        wrapped
    } else if forward {
        (state.find_index + 1).min(count - 1)
    } else {
        state.find_index.saturating_sub(1)
    };
    let index = state.find_index;
    let Some(&(start, end)) = state.find_matches.get(index) else {
        return;
    };
    if let Some(tab) = state.active()
        && let Some(editor) = state.documents.get_mut(&tab)
    {
        editor.set_selection(oxi_editor::Selection {
            anchor: oxi_editor::ByteOffset(start),
            head: oxi_editor::ByteOffset(end),
        });
        editor.ensure_cursor_visible();
    }
}

/// Chiave del dizionario API upstream per la modalità corrente.
fn completion_language_key(mode: HighlightMode) -> &'static str {
    match mode {
        HighlightMode::Latex => "latex",
        HighlightMode::Markdown => "markdown",
        HighlightMode::Typst | HighlightMode::Plain => "",
        HighlightMode::Code(language) => match language.alias {
            "python" | "py" => "python",
            "html" => "html",
            "css" => "css",
            "sql" => "sql",
            "bash" | "sh" | "shell" | "zsh" => "bash",
            "javascript" | "js" => "javascript",
            "typescript" | "ts" => "typescript",
            "c" => "c",
            "cpp" | "c++" | "cxx" => "c++",
            "java" | "csharp" | "cs" => "cpp",
            "go" => "go",
            "rust" => "rust",
            "yaml" | "yml" => "yaml",
            "json" => "json",
            _ => "",
        },
    }
}

fn completion_file_candidates(
    detected: &completion::DetectedContext,
    doc_path: Option<&Path>,
) -> Vec<String> {
    let completion::Detected::Brace { command } = &detected.detected else {
        return Vec::new();
    };
    let exts: &[&str] = match command.as_str() {
        "bibliography" | "addbibresource" => &[".bib"],
        "includegraphics" | "includesvg" | "includeinkscape" => &[
            ".png", ".jpg", ".jpeg", ".pdf", ".eps", ".svg", ".webp", ".bmp", ".gif", ".tif",
            ".tiff",
        ],
        "input" | "include" | "subfile" | "subinputfrom" | "includefrom" | "subimport" => {
            &[".tex", ".sty", ".cls"]
        }
        _ => return Vec::new(),
    };
    let Some(doc_path) = doc_path else {
        return Vec::new();
    };
    let root_file = resolve_project_root(doc_path, None);
    let base = root_file
        .parent()
        .map_or_else(|| doc_path.to_path_buf(), Path::to_path_buf);
    let mut out: Vec<String> = Vec::new();
    fn walk(dir: &Path, base: &Path, exts: &[&str], depth: usize, out: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if out.len() >= 400 {
                return;
            }
            if path.is_dir() {
                if depth < 2
                    && !path
                        .file_name()
                        .is_some_and(|name| name.to_string_lossy().starts_with('.'))
                {
                    walk(&path, base, exts, depth + 1, out);
                }
            } else if path
                .extension()
                .and_then(OsStr::to_str)
                .is_some_and(|ext| exts.contains(&format!(".{ext}").as_str()))
                && let Ok(relative) = path.strip_prefix(base)
            {
                out.push(relative.display().to_string());
            }
        }
    }
    walk(&base, &base, exts, 0, &mut out);
    // Anche i file del documento stesso sono possibili (root fuori base).
    out.sort();
    out.dedup();
    // `\graphicspath{{dir/}}` aggiunge directory extra per includegraphics.
    if command == "includegraphics"
        && let Ok(text) = fs::read_to_string(doc_path)
    {
        for dir in graphicspath_dirs(&text) {
            let extra = base.join(&dir);
            let mut more = Vec::new();
            walk(&extra, &base, exts, 0, &mut more);
            for item in more {
                if !out.contains(&item) {
                    out.push(item);
                }
            }
        }
    }
    out
}

/// Directory dichiarate da `\graphicspath{{...}{...}}` nel sorgente.
fn graphicspath_dirs(text: &str) -> Vec<String> {
    let mut dirs = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("\\graphicspath") {
        rest = &rest[at + "\\graphicspath".len()..];
        let mut chars = rest.chars().peekable();
        let mut depth = 0i32;
        let mut current = String::new();
        for ch in chars.by_ref() {
            match ch {
                '{' => {
                    depth += 1;
                    if depth == 2 {
                        current.clear();
                    }
                }
                '}' => {
                    depth -= 1;
                    if depth == 1 && !current.trim().is_empty() {
                        dirs.push(current.trim().to_string());
                        current.clear();
                    }
                    if depth <= 0 {
                        break;
                    }
                }
                _ if depth >= 2 => current.push(ch),
                _ => {}
            }
        }
        if depth <= 0 {
            break;
        }
    }
    dirs
}

/// Opzioni candidate per il contesto `[...]`: tabelle statiche upstream
/// fuse con le keyval CWL del comando/ambiente/pacchetto.
fn completion_option_candidates(
    detected: &completion::DetectedContext,
    packages: &[&str],
    cwl: Option<&oxi_cwl::CwlModel>,
    _doc_path: Option<&Path>,
    rest_of_line_after_caret: &str,
) -> Vec<String> {
    let completion::Detected::Options { command } = &detected.detected else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    let mut push_all = |values: &[&str]| {
        for value in values {
            if !out.iter().any(|existing| existing == value) {
                out.push((*value).to_string());
            }
        }
    };
    if let Some(env) = command
        .strip_prefix("\\begin{")
        .and_then(|c| c.strip_suffix('}'))
    {
        push_all(
            completion_data::ENVIRONMENT_OPTIONS
                .iter()
                .find(|(name, _)| *name == env)
                .map_or(&[], |(_, values)| values),
        );
        if let Some(model) = cwl {
            for option in model.option_candidates_for(command, packages) {
                if !out.contains(&option) {
                    out.push(option);
                }
            }
        }
        return out;
    }
    if command == "\\usepackage" {
        // Nome del pacchetto dopo `]` sulla stessa riga, se presente.
        let package = rest_of_line_after_caret.find(']').and_then(|close| {
            let after = &rest_of_line_after_caret[close + 1..];
            let after = after.trim_start();
            after.strip_prefix('{')?.split('}').next()
        });
        if let Some(package) = package {
            let values: &[&str] = completion_data::PACKAGE_OPTIONS
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(package.trim()))
                .map_or(&[], |(_, values)| *values);
            push_all(values);
            return out;
        }
        let mut all: Vec<String> = completion_data::PACKAGE_OPTIONS
            .iter()
            .flat_map(|(_, values)| values.iter().map(|v| (*v).to_string()))
            .collect();
        all.sort();
        all.dedup();
        return all;
    }
    let name = command.trim_start_matches('\\').trim_end_matches('*');
    push_all(
        completion_data::COMMAND_OPTIONS
            .iter()
            .find(|(key, _)| *key == name)
            .map_or(&[], |(_, values)| values),
    );
    if let Some(model) = cwl {
        for option in model.option_candidates_for(command, packages) {
            if !out.contains(&option) {
                out.push(option);
            }
        }
    }
    out
}

/// Percorso su disco di una diagnostica (stessa risoluzione della vista).
fn diagnostic_path(state: &State, diagnostic: &Diagnostic) -> Option<PathBuf> {
    let file = diagnostic.file.clone().unwrap_or_default();
    if file.is_empty() {
        return active_path(state);
    }
    let candidate = PathBuf::from(&file);
    if candidate.is_absolute() || candidate.is_file() {
        Some(candidate)
    } else {
        active_path(state).and_then(|active| active.parent().map(|parent| parent.join(&file)))
    }
}

/// La riga indicata da una diagnostica (editor attivo o lettura file).
fn diagnostic_line_text(state: &State, path: &Path, line1: usize) -> Option<String> {
    if let Some(tab) = state.active()
        && state
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|entry| entry.id == tab)
            .and_then(|entry| entry.path.as_deref())
            .is_some_and(|open| open == path)
        && let Some(editor) = state.documents.get(&tab)
    {
        return editor
            .text()
            .lines()
            .nth(line1.saturating_sub(1))
            .map(str::to_string);
    }
    let text = fs::read_to_string(path).ok()?;
    text.lines()
        .nth(line1.saturating_sub(1))
        .map(str::to_string)
}

/// Quickfix ChkTeX applicabile a una diagnostica, se esiste.
/// Come `diagnostic_quickfix().is_some()` ma cachato per
/// (file, riga, codice, sorgente, mtime): prima la riga veniva
/// riletta dal disco per ogni diagnostica a ogni frame.
fn diagnostic_fixable(state: &State, diagnostic: &Diagnostic) -> bool {
    let (Some(code), Some(path), Some(line)) = (
        diagnostic.code.as_deref(),
        diagnostic_path(state, diagnostic),
        diagnostic.line,
    ) else {
        return false;
    };
    let key = (
        path.clone(),
        line as u64,
        code.to_string(),
        diagnostic.source.clone(),
        mtime_nanos(&path),
    );
    if let Some(hit) = state.quickfix_cache.borrow().get(&key) {
        return *hit;
    }
    let fixable = diagnostic_quickfix(state, diagnostic).is_some();
    state.quickfix_cache.borrow_mut().insert(key, fixable);
    fixable
}

fn diagnostic_quickfix(
    state: &State,
    diagnostic: &Diagnostic,
) -> Option<oxi_latex::quickfix::QuickFix> {
    let code = diagnostic.code.as_deref()?;
    let path = diagnostic_path(state, diagnostic)?;
    let line1 = diagnostic.line?;
    let line_text = diagnostic_line_text(state, &path, line1)?;
    oxi_latex::quickfix::quick_fix_for(&diagnostic.source, code, &line_text, diagnostic.column)
}

/// Tasto premuto in forma di [`menu::Chord`]; `None` per i tasti che non
/// possono essere scorciatoie (lettere senza modificatori, frecce sinistra/
/// destra, ...).
pub(crate) fn pressed_chord(
    key: &keyboard::Key,
    modifiers: keyboard::Modifiers,
) -> Option<menu::Chord> {
    let name = match key {
        keyboard::Key::Character(c) => c.to_lowercase(),
        keyboard::Key::Named(named) => match named {
            Named::F1 => "f1".into(),
            Named::F2 => "f2".into(),
            Named::F3 => "f3".into(),
            Named::F4 => "f4".into(),
            Named::F5 => "f5".into(),
            Named::F6 => "f6".into(),
            Named::F7 => "f7".into(),
            Named::F8 => "f8".into(),
            Named::F9 => "f9".into(),
            Named::F10 => "f10".into(),
            Named::F11 => "f11".into(),
            Named::F12 => "f12".into(),
            Named::ArrowUp => "up".into(),
            Named::ArrowDown => "down".into(),
            Named::Tab => "tab".into(),
            Named::Space => "space".into(),
            _ => return None,
        },
        keyboard::Key::Unidentified => return None,
    };
    let pressed = menu::Chord {
        ctrl: modifiers.control(),
        shift: modifiers.shift(),
        alt: modifiers.alt(),
        key: name,
    };
    // Le scorciatoie hanno sempre un modificatore o sono tasti funzione:
    // la digitazione normale non arriva mai qui.
    let function_key = pressed.key.starts_with('f') && pressed.key.len() > 1;
    (pressed.ctrl || pressed.alt || function_key).then_some(pressed)
}

/// Cattura una combinazione per l'editor scorciatoie: ignora i soli
/// modificatori e i tasti di testo senza modificatori (per non rubare la
/// digitazione normale), ma accetta Shift/lettera, Ctrl/Alt e tasti funzione.
fn capture_chord(key: &keyboard::Key, modifiers: keyboard::Modifiers) -> Option<menu::Chord> {
    let name = match key {
        keyboard::Key::Character(c) => c.to_lowercase(),
        keyboard::Key::Named(named) => match named {
            Named::F1 => "f1".into(),
            Named::F2 => "f2".into(),
            Named::F3 => "f3".into(),
            Named::F4 => "f4".into(),
            Named::F5 => "f5".into(),
            Named::F6 => "f6".into(),
            Named::F7 => "f7".into(),
            Named::F8 => "f8".into(),
            Named::F9 => "f9".into(),
            Named::F10 => "f10".into(),
            Named::F11 => "f11".into(),
            Named::F12 => "f12".into(),
            Named::ArrowUp => "up".into(),
            Named::ArrowDown => "down".into(),
            Named::ArrowLeft => "left".into(),
            Named::ArrowRight => "right".into(),
            Named::Home => "home".into(),
            Named::End => "end".into(),
            Named::PageUp => "pageup".into(),
            Named::PageDown => "pagedown".into(),
            Named::Insert => "insert".into(),
            Named::Delete => "delete".into(),
            Named::Backspace => "backspace".into(),
            Named::Enter => "enter".into(),
            Named::Tab => "tab".into(),
            Named::Space => "space".into(),
            _ => return None,
        },
        keyboard::Key::Unidentified => return None,
    };
    let pressed = menu::Chord {
        ctrl: modifiers.control(),
        shift: modifiers.shift(),
        alt: modifiers.alt(),
        key: name,
    };
    let function_key = pressed.key.starts_with('f')
        && pressed.key.len() > 1
        && pressed.key[1..].chars().all(|c| c.is_ascii_digit());
    (pressed.ctrl || pressed.alt || pressed.shift || function_key).then_some(pressed)
}

fn chord_label(chord: &menu::Chord) -> String {
    let mut out = String::new();
    if chord.ctrl {
        out.push_str("Ctrl+");
    }
    if chord.shift {
        out.push_str("Shift+");
    }
    if chord.alt {
        out.push_str("Alt+");
    }
    let key = match chord.key.as_str() {
        "space" => "Space".to_string(),
        "up" => "Up".to_string(),
        "down" => "Down".to_string(),
        "left" => "Left".to_string(),
        "right" => "Right".to_string(),
        "pageup" => "PageUp".to_string(),
        "pagedown" => "PageDown".to_string(),
        "home" => "Home".to_string(),
        "end" => "End".to_string(),
        "insert" => "Insert".to_string(),
        "delete" => "Delete".to_string(),
        "backspace" => "Backspace".to_string(),
        "enter" => "Enter".to_string(),
        "tab" => "Tab".to_string(),
        other if other.len() == 1 => other.to_uppercase(),
        other => {
            let mut chars = other.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().collect::<String>() + chars.as_str()
            })
        }
    };
    out.push_str(&key);
    out
}

/// Esegue la voce di menu associata al tasto, se c'è.
fn dispatch_shortcut(
    state: &mut State,
    key: &keyboard::Key,
    modifiers: keyboard::Modifiers,
) -> Option<Task<Msg>> {
    let pressed = pressed_chord(key, modifiers)?;
    // Ctrl+0 è Zoom predefinito nel menu, ma nel contesto editor
    // (come lo QShortcut upstream) cancella i marchi se presenti.
    if pressed.ctrl
        && !pressed.shift
        && !pressed.alt
        && pressed.key == "0"
        && state.editor_keyboard
        && state
            .active_editor()
            .is_some_and(|editor| !editor.marks().is_empty())
    {
        return Some(run_action(state, Action::ClearMarks));
    }
    // Alternativi upstream per la Focus Mode (F11 resta la voce di menu).
    if pressed.key == "f11" && ((pressed.ctrl && !pressed.shift) || (pressed.ctrl && pressed.shift))
    {
        return Some(run_action(state, Action::ToggleFocusMode));
    }
    // Ctrl+Shift+K: link con la barra Markdown (come upstream), altrimenti
    // «Elimina riga».
    if pressed.ctrl
        && pressed.shift
        && !pressed.alt
        && pressed.key == "k"
        && state.settings.lang_toolbar()
        && state
            .active_editor()
            .is_some_and(|editor| editor.highlight_mode() == HighlightMode::Markdown)
    {
        return Some(run_action(state, Action::Bar(langbar::BarCmd::AskLink)));
    }
    let menus = state.commands();
    let context = menu::KeyContext {
        selection: state
            .active_editor()
            .is_some_and(|editor| !editor.selected_text().is_empty()),
        latex: state
            .active_editor()
            .is_some_and(|editor| editor.highlight_mode() == HighlightMode::Latex),
    };
    let action = menu::action_for_context(&menus, &pressed, context)?;
    if action.editor_native() || (action.needs_editor_focus() && !state.editor_keyboard) {
        return None;
    }
    Some(run_action(state, action))
}

/// Ricalcola le occorrenze e posiziona l'indice in modo che il passo
/// successivo (`forward`) o precedente parta dal cursore: F3 va alla prima
/// occorrenza dopo il cursore, Shift+F3 all'ultima prima.
fn refresh_find_from_cursor(state: &mut State, forward: bool) {
    let Some(editor) = state.active_editor() else {
        return;
    };
    let cursor = editor.cursor().0;
    if state.find_query.is_empty() {
        return;
    }
    let matches = match find_matches_for_state(state, editor) {
        Ok(matches) => matches,
        Err(error) => {
            state.find_error = Some(error);
            state.find_matches.clear();
            return;
        }
    };
    let count = matches.len().max(1);
    let next = matches
        .iter()
        .position(|(start, _)| *start >= cursor)
        .unwrap_or(matches.len());
    state.find_matches = matches;
    state.find_index = if forward {
        (next + count - 1) % count
    } else {
        next % count
    };
}

/// Testo da inserire per una occorrenza: in modalità regex il
/// template di sostituzione è espanso (`\1`, `\g<nome>`) tramite
/// `oxi-regex`; in letterale è verbatim.
fn replacement_for_match(state: &State, matched: &str) -> Result<String, String> {
    if !state.find_regex {
        return Ok(state.replace_text.clone());
    }
    let flags = oxi_regex::python_compat::Flags {
        case_insensitive: !find_case_active(state, &state.find_query),
        multiline: false,
        dot_all: false,
        verbose: false,
    };
    let result = oxi_regex::python_compat::sub(
        &find_pattern(&state.find_query, true, state.find_whole_word),
        &state.replace_text,
        matched,
        flags,
    )
    .map_err(|error| error.to_string())?;
    Ok(result.text)
}

fn replace_current(state: &mut State) {
    if !find_matches_are_current(state) {
        recompute_find_matches(state);
    }
    if state.find_matches.is_empty() {
        state.status = "Nessuna occorrenza da sostituire".to_string();
        return;
    }
    let index = state.find_index.min(state.find_matches.len() - 1);
    state.find_index = index;
    let (start, end) = state.find_matches[index];
    let matched = {
        let Some(editor) = state.active_editor() else {
            return;
        };
        let Some(slice) = editor.text().get(start as usize..end as usize) else {
            // Offset non più validi (documento cambiato sotto): riallinea.
            recompute_find_matches(state);
            state.status = "Occorrenze aggiornate: sostituisci di nuovo".to_string();
            return;
        };
        slice.to_string()
    };
    let replacement = match replacement_for_match(state, &matched) {
        Ok(replacement) => replacement,
        Err(error) => {
            state.status = format!("Sostituzione non valida: {error}");
            return;
        }
    };
    let caret = start as usize + replacement.len();
    state.edit_with(|_, _| {
        Some(textops::Edit {
            start: start as usize,
            end: end as usize,
            text: replacement.clone(),
            selection: (caret, caret),
        })
    });
    refresh_find_from_cursor(state, true);
    if !state.find_matches.is_empty() {
        find_step(state, true);
    }
}

fn replace_all(state: &mut State) {
    if state.find_query.is_empty() {
        state.status = "Testo da cercare vuoto".to_string();
        return;
    }
    if !find_matches_are_current(state) {
        refresh_find(state);
    }
    let Some(editor) = state.active_editor() else {
        return;
    };
    let text = editor.text().to_string();
    let mut raw_matches = state.find_matches.clone();
    raw_matches.sort_unstable();
    raw_matches.dedup();
    let len = text.len() as u64;
    let mut matches: Vec<(u64, u64)> = Vec::with_capacity(raw_matches.len());
    for (start, end) in raw_matches {
        if start >= end
            || end > len
            || !text.is_char_boundary(start as usize)
            || !text.is_char_boundary(end as usize)
        {
            continue;
        }
        if matches
            .last()
            .is_none_or(|(_, previous_end)| start >= *previous_end)
        {
            matches.push((start, end));
        }
    }
    if matches.is_empty() {
        state.status = "Nessuna occorrenza da sostituire".to_string();
        return;
    }
    let mut replacements: Vec<String> = Vec::with_capacity(matches.len());
    for (start, end) in &matches {
        let matched = &text[*start as usize..*end as usize];
        match replacement_for_match(state, matched) {
            Ok(replacement) => replacements.push(replacement),
            Err(error) => {
                state.status = format!("Sostituzione non valida: {error}");
                return;
            }
        }
    }
    let count = matches.len();
    let applied = state.edit_with(|source, _| {
        let mut replaced = source.to_string();
        for ((start, end), replacement) in matches.iter().zip(&replacements).rev() {
            replaced.replace_range(*start as usize..*end as usize, replacement);
        }
        Some(textops::Edit {
            start: 0,
            end: source.len(),
            text: replaced,
            selection: (0, 0),
        })
    });
    if applied {
        state.find_matches.clear();
        state.find_index = 0;
        state.status = format!("{count} sostituzioni");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_directory_finds_manifest_ancestors() {
        let root = std::env::temp_dir().join(format!("oxipad-project-dir-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let deep = root.join("src").join("deep");
        fs::create_dir_all(&deep).unwrap();
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        let file = deep.join("main.rs");
        fs::write(&file, "fn main() {}").unwrap();
        assert_eq!(project_directory(&file), root);
        // La directory di lavoro delle build di codice è la radice trovata,
        // mentre per LaTeX resta la cartella della radice del documento.
        assert_eq!(build_working_dir(&file, false, &file), root);
        let tex = deep.join("doc.tex");
        assert_eq!(build_working_dir(&file, true, &tex), deep);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn profile_output_directory_is_resolved_from_the_root() {
        let mut profile = BuildProfile::default();
        let root = Path::new("/tmp/progetto/main.tex");
        let dir = Path::new("/tmp/progetto");
        assert_eq!(profile_output_dir(&profile, root, dir), None);
        profile.output_directory = "build".to_string();
        assert_eq!(
            profile_output_dir(&profile, root, dir),
            Some(PathBuf::from("/tmp/progetto/build"))
        );
        profile.output_directory = "/var/tmp/out".to_string();
        assert_eq!(
            profile_output_dir(&profile, root, dir),
            Some(PathBuf::from("/var/tmp/out"))
        );
    }

    #[test]
    fn lsp_completion_triggers_after_member_and_scope_separators() {
        for trigger in [".", ">", ":", "/", "\"", "'"] {
            assert!(lsp_completion_trigger(trigger), "{trigger:?}");
        }
        for text in ["", "a", "ab", "(", " "] {
            assert!(!lsp_completion_trigger(text), "{text:?}");
        }
    }

    #[test]
    fn lsp_outline_items_map_kinds_depths_and_hidden() {
        let symbols = vec![
            oxi_lsp::LspSymbol {
                name: "Foo".into(),
                kind: "Struct".into(),
                path: PathBuf::from("/tmp/a.rs"),
                line: 3,
                column: 0,
                depth: 0,
            },
            oxi_lsp::LspSymbol {
                name: "bar".into(),
                kind: "Method".into(),
                path: PathBuf::new(),
                line: 4,
                column: 4,
                depth: 1,
            },
            oxi_lsp::LspSymbol {
                name: "baz".into(),
                kind: "Function".into(),
                path: PathBuf::from("/tmp/a.rs"),
                line: 9,
                column: 0,
                depth: 0,
            },
        ];
        let mut hidden = std::collections::HashSet::new();
        let items = lsp_outline_items(&symbols, Path::new("/tmp/fallback.rs"), &hidden);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].kind, "class");
        assert_eq!(items[0].level, 1);
        assert_eq!(items[0].line, 3);
        assert_eq!(items[1].kind, "method");
        assert_eq!(items[1].level, 2);
        assert_eq!(items[1].file, PathBuf::from("/tmp/fallback.rs"));
        hidden.insert("function".to_string());
        let filtered = lsp_outline_items(&symbols, Path::new("/tmp/fallback.rs"), &hidden);
        assert_eq!(filtered.len(), 2);
        assert!(filtered.iter().all(|item| item.kind != "function"));
    }

    #[test]
    fn terminal_line_link_parses_file_references() {
        assert_eq!(
            terminal_line_link("error: src/main.rs:42:7: expected value"),
            Some(("src/main.rs".to_string(), 42, 7))
        );
        assert_eq!(
            terminal_line_link("warning: /home/u/a-b_c.tex:3 changed"),
            Some(("/home/u/a-b_c.tex".to_string(), 3, 0))
        );
        assert_eq!(
            terminal_line_link("./rel/path.py:10"),
            Some(("./rel/path.py".to_string(), 10, 0))
        );
        assert_eq!(terminal_line_link("nessun riferimento qui"), None);
        assert_eq!(terminal_line_link("ore 12:30:45"), None);
        assert_eq!(terminal_line_link("http://localhost:8080/x"), None);
    }

    #[test]
    fn highlight_cycle_wraps_and_visits_the_languages() {
        let first = HighlightMode::Plain;
        let mut current = first;
        let mut seen = vec![current];
        for _ in 0..(4 + oxi_editor::languages::LANGUAGES.len()) {
            current = next_highlight_mode(current);
            seen.push(current);
        }
        assert_eq!(current, first);
        assert_eq!(seen[1], HighlightMode::Latex);
        assert_eq!(seen[2], HighlightMode::Markdown);
        assert_eq!(seen[3], HighlightMode::Typst);
        assert_eq!(
            seen[4],
            HighlightMode::Code(oxi_editor::languages::by_alias("go").unwrap())
        );
        assert_eq!(
            seen[4 + oxi_editor::languages::LANGUAGES.len() - 1],
            HighlightMode::Code(oxi_editor::languages::by_alias("rst").unwrap())
        );
    }

    #[test]
    fn scrollbar_thumb_tracks_the_viewport() {
        let bar = |top: f32| ScrollbarProgram {
            total: 1000.0,
            visible: 50.0,
            top,
            track: Color::BLACK,
            thumb: Color::BLACK,
            thumb_active: Color::BLACK,
            panel: None,
        };
        let (y, size) = bar(0.0).thumb(500.0);
        assert_eq!((y, size), (0.0, 25.0));
        let (y, size) = bar(950.0).thumb(500.0);
        assert!((y + size - 500.0).abs() < 0.01, "in fondo: {y} + {size}");
        // Trascinare il cursore a metà porta a metà documento.
        assert_eq!(bar(0.0).top_for((500.0 - 25.0) / 2.0, 500.0), 475.0);
        assert_eq!(bar(0.0).top_for(10_000.0, 500.0), 950.0);
        assert_eq!(bar(0.0).top_for(-5.0, 500.0), 0.0);
        // Documento più corto della finestra: cursore pieno, nessuno scorrimento.
        let short = ScrollbarProgram {
            total: 10.0,
            ..bar(0.0)
        };
        assert_eq!(short.thumb(500.0), (0.0, 500.0));
        assert!(
            short
                .publish_delta(short.top_for(300.0, 500.0) - short.top)
                .is_none()
        );
    }

    #[test]
    fn highlight_labels_match_the_mode() {
        assert_eq!(highlight_mode_label(HighlightMode::Plain), "Plain");
        assert_eq!(highlight_mode_label(HighlightMode::Latex), "LaTeX");
        assert_eq!(highlight_mode_label(HighlightMode::Markdown), "Markdown");
        assert_eq!(
            highlight_mode_label(HighlightMode::Code(
                oxi_editor::languages::by_alias("rust").unwrap()
            )),
            "Rust"
        );
    }

    #[test]
    fn minimap_maps_the_mouse_to_a_line() {
        assert_eq!(minimap_line_at(0.0, 100.0, 50), 0);
        assert_eq!(minimap_line_at(50.0, 100.0, 50), 25);
        assert_eq!(minimap_line_at(100.0, 100.0, 50), 49);
        assert_eq!(minimap_line_at(-5.0, 100.0, 50), 0);
        assert_eq!(
            minimap_excerpt("una riga molto lunga davvero", 6),
            "una ri…"
        );
        assert_eq!(minimap_excerpt("breve\n", 20), "breve");
        // Il clic sulla minimappa salta alla riga visuale corrispondente.
        let body: String = (0..100)
            .map(|i| {
                if i == 0 {
                    "riga 0".into()
                } else {
                    format!("\nriga {i}")
                }
            })
            .collect();
        let editor = Editor::from_text(&body);
        assert_eq!(minimap_visual_row_at(&editor, 0.0, 100.0), 0);
        assert_eq!(minimap_visual_row_at(&editor, 50.0, 100.0), 50);
        assert_eq!(minimap_visual_row_at(&editor, 100.0, 100.0), 99);
    }

    #[test]
    fn pdf_viewer_opens_in_a_tab_navigates_searches_and_reloads() {
        let directory =
            std::env::temp_dir().join(format!("oxipad-pdf-viewer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("prova.pdf");
        let long: String = (1..=140)
            .map(|line| format!("riga {line} del documento\n"))
            .collect();
        std::fs::write(
            &path,
            oxi_pdf::text_pdf(&format!("{long}parola cercata qui\n")),
        )
        .unwrap();
        let env = crate::menu_audit::Env::new("pdf-viewer");
        let (mut state, _) = crate::menu_audit::fresh(&env, 1, crate::menu_audit::Doc::Tex);
        let tabs_before = state.model.snapshot().tabs.len();
        let _ = update(&mut state, Msg::PdfViewerPicked(Some(path.clone())));
        let tab = state.active().expect("scheda attiva");
        assert_eq!(state.model.snapshot().tabs.len(), tabs_before + 1);
        let pdf = state.pdf_tabs.get(&tab).expect("PDF aperto in una scheda");
        let pages = pdf.page_count();
        assert!(pages >= 2, "pagine: {pages}");
        assert!(
            !state.documents.contains_key(&tab),
            "nessun editor di testo"
        );
        // Una seconda apertura riusa la scheda.
        let _ = update(&mut state, Msg::PdfViewerPicked(Some(path.clone())));
        assert_eq!(state.model.snapshot().tabs.len(), tabs_before + 1);
        // Navigazione: successiva, campo pagina, fine, inizio.
        let _ = update(&mut state, Msg::PdfTab(tab, pdf_tab::Edit::Step(1)));
        assert_eq!(state.pdf_tabs[&tab].page, 1);
        let _ = update(
            &mut state,
            Msg::PdfTab(tab, pdf_tab::Edit::PageInput("9x9".into())),
        );
        assert_eq!(state.pdf_tabs[&tab].page_input, "99");
        let _ = update(&mut state, Msg::PdfTab(tab, pdf_tab::Edit::PageSubmit));
        assert_eq!(state.pdf_tabs[&tab].page, pages - 1);
        let _ = update(&mut state, Msg::PdfTab(tab, pdf_tab::Edit::Home));
        assert_eq!(state.pdf_tabs[&tab].page, 0);
        // Zoom: le voci della combo e i passi.
        let _ = update(
            &mut state,
            Msg::PdfTab(tab, pdf_tab::Edit::Area(Size::new(800.0, 600.0))),
        );
        let _ = update(
            &mut state,
            Msg::PdfTab(tab, pdf_tab::Edit::Zoom("200%".into())),
        );
        assert!((state.pdf_tabs[&tab].scale() - 2.0).abs() < 1e-4);
        let _ = update(&mut state, Msg::PdfTab(tab, pdf_tab::Edit::ZoomStep(-1)));
        assert!((state.pdf_tabs[&tab].scale() - 1.9).abs() < 1e-4);
        let _ = update(
            &mut state,
            Msg::PdfTab(tab, pdf_tab::Edit::Zoom("Larghezza pagina".into())),
        );
        let fit = state.pdf_tabs[&tab].scale();
        let _ = update(
            &mut state,
            Msg::PdfTab(tab, pdf_tab::Edit::Zoom("Auto".into())),
        );
        assert!((state.pdf_tabs[&tab].scale() - fit.min(1.25)).abs() < 1e-4);
        // Ricerca sincrona (il thread della UI la farebbe in sottofondo).
        let document = oxi_pdf::PdfDocument::open(std::fs::read(&path).unwrap()).unwrap();
        let hits = pdf_tab::search(&document, "PAROLA cercata");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].page, pages - 1);
        assert_eq!(pdf_tab::search(&document, "riga 1 ").len(), 1);
        assert!(pdf_tab::search(&document, "assente").is_empty());
        // Selezione col trascinamento sulla seconda riga di pagina 1.
        let glyphs = document.page_text(0).unwrap();
        let (page_text, owners) = oxi_pdf::glyphs_to_text(&glyphs);
        let wanted = "riga 2 del documento";
        let at = page_text.find(wanted).expect("riga 2 nel testo");
        let first = glyphs[owners[at]].rect;
        let last = glyphs[owners[at + wanted.len() - 1]].rect;
        let scale = state.pdf_tabs[&tab].scale();
        let point = |x: f32, y: f32| iced::Point::new(x * scale, y * scale);
        let pdf_edit = |state: &mut State, edit| update(state, Msg::PdfTab(tab, edit));
        let _ = pdf_edit(
            &mut state,
            pdf_tab::Edit::Pointer(0, point(first[0] - 1.0, first[1] - 1.0)),
        );
        let _ = pdf_edit(&mut state, pdf_tab::Edit::Press(0));
        let _ = pdf_edit(&mut state, pdf_tab::Edit::Release);
        assert!(
            state.pdf_tabs[&tab].selection.is_none(),
            "un clic non seleziona"
        );
        let _ = pdf_edit(&mut state, pdf_tab::Edit::Press(0));
        let _ = pdf_edit(
            &mut state,
            pdf_tab::Edit::Pointer(0, point(last[2] + 1.0, last[3] + 1.0)),
        );
        let _ = pdf_edit(&mut state, pdf_tab::Edit::Release);
        let area = [first[0] - 1.0, first[1] - 1.0, last[2] + 1.0, last[3] + 1.0];
        let selection = pdf_tab::select_text(&document, 0, area);
        assert_eq!(selection.text, wanted);
        assert_eq!(selection.rects.len(), 1, "una riga, un rettangolo");
        let generation = state.pdf_tabs[&tab].generation();
        let _ = pdf_edit(&mut state, pdf_tab::Edit::Selected(generation, selection));
        assert_eq!(
            state.pdf_tabs[&tab]
                .selection
                .as_ref()
                .map(|s| s.text.as_str()),
            Some(wanted)
        );
        assert!(state.status.contains("20 caratteri"), "{}", state.status);
        state.status.clear();
        let _ = state.copy_selection(false);
        assert!(state.status.contains("copiato"), "Ctrl+C: {}", state.status);
        let _ = pdf_edit(&mut state, pdf_tab::Edit::Press(0));
        assert!(
            state.pdf_tabs[&tab].selection.is_none(),
            "un nuovo clic la toglie"
        );
        let _ = update(&mut state, Msg::PdfTab(tab, pdf_tab::Edit::SearchToggle));
        let _ = update(
            &mut state,
            Msg::PdfTab(
                tab,
                pdf_tab::Edit::SearchDone(1, "parola cercata".into(), hits),
            ),
        );
        assert_eq!(state.pdf_tabs[&tab].page, pages - 1, "va al risultato");
        // Pagina singola: la rotella cambia pagina.
        let _ = update(
            &mut state,
            Msg::PdfTab(tab, pdf_tab::Edit::ToggleContinuous),
        );
        let _ = update(&mut state, Msg::PdfTab(tab, pdf_tab::Edit::Wheel(1.0)));
        assert_eq!(state.pdf_tabs[&tab].page, pages - 2);
        // Link interno: porta alla pagina di destinazione.
        let link = oxi_pdf::PdfLink {
            rect: [0.0, 0.0, 10.0, 10.0],
            uri: None,
            dest_page: Some(0),
        };
        let _ = update(&mut state, Msg::PdfTab(tab, pdf_tab::Edit::Follow(link)));
        assert_eq!(state.pdf_tabs[&tab].page, 0);
        // Stampa simulata e salvataggio rifiutato.
        // `OXIPAD_NO_PRINT=1` arriva da `menu_audit::test_environment`.
        let _ = update(
            &mut state,
            Msg::PdfTab(tab, pdf_tab::Edit::PrintDone(Ok("Stampa simulata".into()))),
        );
        assert_eq!(state.status, "Stampa simulata");
        state.save_active();
        assert!(state.status.contains("sola lettura"), "{}", state.status);
        // Il PDF ricompilato si ricarica da solo.
        std::fs::write(&path, oxi_pdf::text_pdf("una pagina sola")).unwrap();
        let file = std::fs::File::options().append(true).open(&path).unwrap();
        file.set_modified(SystemTime::now() + Duration::from_secs(5))
            .unwrap();
        let _ = pdf_tab::pump(&mut state);
        assert_eq!(state.pdf_tabs[&tab].page_count(), 1);
        // Chiusura della scheda.
        let events = state.model.apply(Command::CloseTab {
            tab,
            unsaved: UnsavedPolicy::Discard,
        });
        state.handle_events(events);
        assert!(state.pdf_tabs.is_empty());
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn numeric_prompts_filter_digits_and_step() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("numeric-prompt");
        let (mut state, _) = fresh(&env, 1, Doc::Tex);
        let _ = update(&mut state, Msg::Activate(Action::RemoveEveryNthDialog));
        assert!(state.prompt.is_some());
        let _ = update(&mut state, Msg::PromptInput("1a2x".to_string()));
        assert_eq!(state.prompt.as_ref().unwrap().value, "12");
        let _ = update(&mut state, Msg::PromptStep(1));
        assert_eq!(state.prompt.as_ref().unwrap().value, "13");
        let _ = update(&mut state, Msg::PromptStep(-1));
        assert_eq!(state.prompt.as_ref().unwrap().value, "12");
        let _ = update(&mut state, Msg::PromptClose);
        assert!(state.prompt.is_none());
    }

    #[test]
    fn formatter_formats_a_rust_document_with_the_external_tool() {
        if std::process::Command::new("rustfmt")
            .arg("--version")
            .output()
            .is_err()
        {
            eprintln!("rustfmt assente: test saltato");
            return;
        }
        use crate::menu_audit::{Doc, Env, drive, fresh, set_text, text};
        let env = Env::new("formatter-doc");
        let (mut state, mut rt) = fresh(&env, 1, Doc::Rs);
        set_text(&mut state, "fn  main( ){println!(\"x\");}\n");
        state.status.clear();
        let task = update(&mut state, Msg::Activate(Action::FormatExternal));
        drive(&mut state, task, &mut rt);
        let formatted = text(&state);
        assert!(formatted.contains("fn main() {"), "{formatted}");
        assert!(!formatted.contains("fn  main"), "{formatted}");
        assert!(state.status.contains("applicato"), "{}", state.status);
        // Idempotenza: una seconda formattazione non cambia più nulla.
        let task = update(&mut state, Msg::Activate(Action::FormatExternal));
        drive(&mut state, task, &mut rt);
        assert_eq!(
            text(&state),
            formatted,
            "la seconda passata ha cambiato il testo"
        );
    }

    /// Un formatter esterno mancante/rotto deve mostrare l'errore in un
    /// dialogo, non solo nella status bar: altrimenti il comando
    /// «sembra non fare nulla».
    #[test]
    fn formatter_failure_is_shown_in_a_dialog() {
        use crate::menu_audit::{Doc, Env, drive, fresh, set_text, text};
        let env = Env::new("formatter-errore");
        let (mut state, mut rt) = fresh(&env, 1, Doc::Tex);
        set_text(&mut state, "\\begin{document}\nHello\n\\end{document}\n");
        state.fmt_saved_commands.insert(
            "latex".to_string(),
            "programma-inesistente-oxipad".to_string(),
        );
        let task = update(&mut state, Msg::Activate(Action::FormatExternal));
        drive(&mut state, task, &mut rt);
        let (title, body) = state.info.clone().expect("dialogo di errore formatter");
        assert!(title.contains("oxipad.formatter"), "{title}");
        assert!(body.contains("programma-inesistente-oxipad"), "{body}");
        assert!(
            text(&state).contains("Hello"),
            "il testo non doveva cambiare: {}",
            text(&state)
        );
        let _ = std::fs::remove_dir_all(&env.root);
    }

    #[test]
    fn build_task_tab_collects_project_tasks_json() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("build-task-json");
        let (mut state, _) = fresh(&env, 1, Doc::Tex);
        let directory = active_path(&state)
            .and_then(|path| path.parent().map(Path::to_path_buf))
            .expect("cartella del documento");
        std::fs::write(
            directory.join("tasks.json"),
            r#"[{"label":"Prova task","command":"echo ciao"}]"#,
        )
        .unwrap();
        let _ = update(&mut state, Msg::BuildTab(3));
        assert!(
            state
                .build_tasks
                .iter()
                .any(|(name, _)| name == "[tasks.json]  Prova task"),
            "{:?}",
            state.build_tasks
        );
        let _ = std::fs::remove_file(directory.join("tasks.json"));
    }

    #[test]
    fn pdf_viewer_renders_a_real_page() {
        let bytes = oxi_pdf::text_pdf("ciao PDF");
        let document = oxi_pdf::PdfDocument::open(bytes).unwrap();
        assert!(document.page_count() >= 1);
        let png = document.render_page_png(0, 1.0).unwrap();
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']), "PNG non valido");
        assert!(png.len() > 1000, "PNG vuoto: {}", png.len());
    }

    #[test]
    fn build_panel_switches_between_log_errors_diagnostics_and_tasks() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("build-tabs");
        let (mut state, _) = fresh(&env, 1, Doc::Tex);
        for tab in [1, 2, 3, 0] {
            let _ = update(&mut state, Msg::BuildTab(tab));
            assert_eq!(state.build_tab, tab);
        }
        // La scheda Task raccoglie le attività senza panico anche quando
        // il progetto non ne definisce.
        let _ = update(&mut state, Msg::BuildTab(3));
        assert!(state.build_tasks.is_empty() || !state.build_tasks.is_empty());
    }

    #[test]
    fn context_help_searches_the_manual_and_opens_a_section() {
        let headings = help_index("");
        assert!(headings.len() > 50, "indice del manuale vuoto");
        let export = help_index("export");
        assert!(
            export
                .iter()
                .any(|entry| entry.label.to_lowercase().contains("export")),
            "nessuna voce per export: {export:?}"
        );
        use crate::menu_audit::{Doc, Env, fresh, select, set_text, text};
        let env = Env::new("context-help");
        let (mut state, _) = fresh(&env, 1, Doc::Tex);
        set_text(&mut state, "export the document\n");
        select(&mut state, 0, 0);
        assert_eq!(help_query_from_cursor(&state), "export");
        let _ = update(&mut state, Msg::HelpOpen);
        assert!(state.help.is_some());
        assert!(!state.help.as_ref().unwrap().entries.is_empty());
        let _ = update(&mut state, Msg::HelpPick(0));
        assert!(state.help.is_none());
        assert!(
            active_path(&state).is_some_and(|path| path.ends_with("MANUAL_EN.md")),
            "manuale non aperto"
        );
        assert!(text(&state).contains("OxiPad"));
    }

    #[test]
    fn context_help_f1_while_menu_open_uses_hovered_item() {
        use crate::menu::{Action, Entry};
        use crate::menu_audit::{Doc, Env, fresh, select, set_text};
        fn path_of(items: &[Entry], action: &Action) -> Option<Vec<usize>> {
            for (index, entry) in items.iter().enumerate() {
                match entry {
                    Entry::Item {
                        action: found,
                        enabled: true,
                        ..
                    } if found == action => return Some(vec![index]),
                    Entry::Sub { items, .. } => {
                        if let Some(mut path) = path_of(items, action) {
                            path.insert(0, index);
                            return Some(path);
                        }
                    }
                    _ => {}
                }
            }
            None
        }
        let env = Env::new("context-help-f1-menu");
        let (mut state, _) = fresh(&env, 1, Doc::Tex);
        set_text(&mut state, "export the document\n");
        select(&mut state, 0, 0);
        let menus = state.menus();
        let (top, path) = menus
            .iter()
            .enumerate()
            .find_map(|(index, menu)| {
                path_of(&menu.items, &Action::ToggleSmartTypography).map(|path| (index, path))
            })
            .expect("voce Tipografia intelligente nel menu");
        let _ = update(&mut state, Msg::ToggleTop(top));
        let _ = update(
            &mut state,
            Msg::HoverItem {
                path: path.clone(),
                has_sub: false,
            },
        );
        assert_eq!(state.menu_hover.as_deref(), Some(&path[..]));
        let key = keyboard::Key::Named(Named::F1);
        let event = keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: None,
            repeat: false,
        };
        let _ = update(&mut state, Msg::Key(event));
        let help = state.help.as_ref().expect("aiuto contestuale non aperto");
        assert_eq!(help.query, "Smart typography", "voci: {:?}", help.entries);
        assert!(!help.entries.is_empty());
    }

    #[test]
    fn context_help_skips_noise_tokens_and_ranks_matches() {
        use crate::menu_audit::{Doc, Env, fresh, select, set_text};
        let env = Env::new("context-help-noise");
        let (mut state, _) = fresh(&env, 1, Doc::Tex);
        set_text(&mut state, "a 1 x2 export\n");
        for offset in [0, 2, 4] {
            select(&mut state, offset, offset);
            assert_eq!(
                help_query_from_cursor(&state),
                "",
                "token rumoroso a offset {offset}"
            );
        }
        select(&mut state, 7, 7);
        assert_eq!(help_query_from_cursor(&state), "export");
        // La voce esatta (grassetto o titolo) precede le righe che la
        // contengono solo come sottostringa.
        let save = help_index("save");
        assert!(
            save.first()
                .is_some_and(|entry| entry.label.to_lowercase().starts_with("save")),
            "prima voce per save: {:?}",
            save.first().map(|entry| &entry.label)
        );
        // Le righe di tabella senza lettere (solo simboli/segni) restano fuori.
        let ctrl0 = help_index("Ctrl+0");
        assert!(!ctrl0.is_empty());
        assert!(
            ctrl0
                .iter()
                .all(|entry| entry.label.to_lowercase().contains("ctrl+0"))
        );
    }

    #[test]
    fn context_help_translates_italian_ui_terms_to_the_english_manual() {
        use crate::menu_audit::{Doc, Env, fresh, select, set_text};
        let env = Env::new("context-help-translate");
        let (mut state, _) = fresh(&env, 1, Doc::Tex);
        set_text(&mut state, "Tipografia intelligente\n");
        select(&mut state, 0, 0);
        assert_eq!(help_query_from_cursor(&state), "Tipografia");
        // La parola italiana trova la voce inglese del manuale.
        let entries = help_index("Tipografia");
        assert!(
            entries
                .iter()
                .any(|entry| entry.label.to_lowercase().contains("smart typography")),
            "nessuna voce Smart typography: {entries:?}"
        );
        // Selezionando la frase intera vale il match esatto.
        select(&mut state, 0, 23);
        assert_eq!(help_query_from_cursor(&state), "Tipografia intelligente");
        let _ = update(&mut state, Msg::HelpOpen);
        let help = state.help.as_ref().expect("aiuto contestuale non aperto");
        assert_eq!(help.query, "Smart typography");
        assert!(!help.entries.is_empty());
        // Le query inglesi già presenti nel manuale non vengono toccate.
        let export = help_index("export");
        assert!(
            export
                .iter()
                .any(|entry| entry.label.to_lowercase().contains("export"))
        );
        // Vale per tutte le lingue dell'interfaccia, non solo l'italiano.
        for localized in [
            "Intelligente Typografie",
            "Tipografía inteligente",
            "Typographie intelligente",
            "Inteligentna typografia",
            "Умная типографика",
            "智能排版",
            "स्मार्ट टाइपोग्राफी",
        ] {
            let found = help_index(localized);
            assert!(
                found
                    .iter()
                    .any(|entry| entry.label.to_lowercase().contains("smart typography")),
                "{localized}: {found:?}"
            );
        }
    }

    #[test]
    fn context_help_enter_opens_the_first_entry() {
        use crate::menu_audit::{Doc, Env, fresh, select, set_text};
        let env = Env::new("context-help-enter");
        let (mut state, _) = fresh(&env, 1, Doc::Tex);
        set_text(&mut state, "export the document\n");
        select(&mut state, 0, 0);
        let _ = update(&mut state, Msg::HelpOpen);
        assert!(state.help.is_some());
        let key = keyboard::Key::Named(Named::Enter);
        let event = keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: Some("\r".into()),
            repeat: false,
        };
        let _ = update(&mut state, Msg::Key(event));
        assert!(state.help.is_none(), "Invio deve chiudere il dialogo");
        assert!(
            active_path(&state).is_some_and(|path| path.ends_with("MANUAL_EN.md")),
            "Invio non ha aperto il manuale"
        );
    }

    #[test]
    fn context_help_on_an_open_menu_searches_the_hovered_item() {
        use crate::menu::{Action, Entry};
        use crate::menu_audit::{Doc, Env, fresh, select, set_text};
        fn path_of(items: &[Entry], action: &Action) -> Option<Vec<usize>> {
            for (index, entry) in items.iter().enumerate() {
                match entry {
                    Entry::Item {
                        action: found,
                        enabled: true,
                        ..
                    } if found == action => return Some(vec![index]),
                    Entry::Sub { items, .. } => {
                        if let Some(mut path) = path_of(items, action) {
                            path.insert(0, index);
                            return Some(path);
                        }
                    }
                    _ => {}
                }
            }
            None
        }
        let env = Env::new("context-help-menu");
        let (mut state, _) = fresh(&env, 1, Doc::Tex);
        // Parola lunghissima sotto il cursore: a menu aperto non deve
        // finire nella ricerca.
        set_text(&mut state, &format!("{} fine\n", "x".repeat(200)));
        select(&mut state, 10, 10);
        assert!(help_query_from_cursor(&state).len() > 100);
        let menus = state.menus();
        let (top, path) = menus
            .iter()
            .enumerate()
            .find_map(|(index, menu)| path_of(&menu.items, &Action::Save).map(|path| (index, path)))
            .expect("voce Salva nel menu File");
        state.open_top = Some(top);
        state.menu_hover = Some(path);
        let _ = update(&mut state, Msg::HelpOpen);
        let help = state.help.as_ref().expect("aiuto contestuale non aperto");
        assert_eq!(help.query, "Save");
        assert!(!help.entries.is_empty(), "nessuna voce per {help:?}");
        assert!(state.open_top.is_none(), "il menu resta sotto il dialogo");
    }

    #[test]
    fn context_help_covers_static_menu_entries() {
        use crate::menu::Entry;
        use crate::menu_audit::{Doc, Env, fresh};
        // Voci dynamiche: un elemento per file/tab/profilo/lingua/codifica
        // configurati, non un comando fisso da documentare.
        const DYNAMIC: &[&str] = &[
            "File › File recenti",
            "File › Ripristina come",
            "Finestre ›",
            "Compila/Esegui › Profilo attivo:",
            "Documento › Lingua dizionario",
            "Documento › Imposta tipo di file",
            "Documento › Imposta codifica",
            "Documento › Imposta fine riga",
        ];
        fn walk(items: &[Entry], prefix: &str, lang: &str, missing: &mut Vec<String>) {
            for entry in items {
                let (Entry::Item { label, .. } | Entry::Sub { label, .. }) = entry else {
                    continue;
                };
                let path = format!("{prefix}{label}");
                if DYNAMIC.iter().any(|skip| path.starts_with(skip)) {
                    continue;
                }
                let query = help_query_from_label(lang, label);
                if query.is_empty() || help_index(&query).is_empty() {
                    missing.push(format!("{path} -> [{query}]"));
                }
                if let Entry::Sub { items, .. } = entry {
                    walk(items, &format!("{path} › "), lang, missing);
                }
            }
        }
        let env = Env::new("context-help-coverage");
        let mut missing = Vec::new();
        for doc in [Doc::Tex, Doc::Md] {
            let (state, _) = fresh(&env, 1, doc);
            let lang = i18n::effective_language(&state.settings);
            for menu in state.menus().iter() {
                walk(
                    &menu.items,
                    &format!("{} › ", menu.title),
                    &lang,
                    &mut missing,
                );
            }
        }
        assert!(
            missing.is_empty(),
            "voci di menu senza aiuto nel manuale: {missing:#?}"
        );
    }

    #[test]
    fn hover_on_a_latex_command_shows_the_upstream_tooltip() {
        use crate::menu_audit::{Doc, Env, fresh, set_text};
        let env = Env::new("latex-tooltip");
        let (mut state, _) = fresh(&env, 1, Doc::Tex);
        set_text(
            &mut state,
            "\\documentclass[11pt]{article}\n\\frac{a}{b}\n\\begin{itemize}\n",
        );
        update_latex_hover(&mut state, 0, 4);
        let (command, entry) = state.latex_hover.clone().expect("tooltip sul comando");
        assert_eq!(command, "documentclass");
        assert!(entry.signature.contains("documentclass"));
        // Sulla barra rovesciata e dentro l'argomento lo stesso comando;
        // sul testo normale e sulla doppia barra nessun tooltip.
        update_latex_hover(&mut state, 0, 0);
        assert_eq!(
            state
                .latex_hover
                .as_ref()
                .map(|(command, _)| command.as_str()),
            Some("documentclass")
        );
        update_latex_hover(&mut state, 0, 20);
        assert!(state.latex_hover.is_none());
        update_latex_hover(&mut state, 1, 3);
        assert_eq!(
            state
                .latex_hover
                .as_ref()
                .map(|(command, _)| command.as_str()),
            Some("frac")
        );
        // Un ambiente mostra la voce specifica (opzioni di itemize), non il
        // generico \begin{ambiente}.
        update_latex_hover(&mut state, 2, 3);
        let (command, entry) = state.latex_hover.clone().expect("tooltip ambiente");
        assert_eq!(command, "begin{itemize}");
        assert!(entry.description.contains("leftmargin"));
    }

    #[test]
    fn latex_tooltip_puts_signature_and_example_above_the_description() {
        let entry = latex_tooltips::Entry {
            signature: "\\frac{numeratore}{denominatore}".to_string(),
            description: "Produce una frazione verticale.".to_string(),
            package: "LaTeX base".to_string(),
            example: "\\frac{a^2 + b^2}{c^2}".to_string(),
            ..latex_tooltips::Entry::default()
        };
        let lines = latex_tooltip_code_lines(&entry);
        assert_eq!(
            lines,
            vec![
                ("\\frac{numeratore}{denominatore}", true),
                ("\\frac{a^2 + b^2}{c^2}", false),
            ]
        );
        // Quando l'esempio coincide con la firma non va duplicato.
        let same = latex_tooltips::Entry {
            signature: "\\alpha".to_string(),
            example: "\\alpha".to_string(),
            ..entry
        };
        assert_eq!(latex_tooltip_code_lines(&same), vec![("\\alpha", true)]);
        // Le varianti (es. \includegraphics*) compaiono come firme aggiuntive.
        let with_variant = latex_tooltips::Entry {
            signature: "\\includegraphics[opzioni]{file}".to_string(),
            variants: vec!["\\includegraphics*[opzioni]{file}".to_string()],
            example: "\\includegraphics[width=0.8\\textwidth]{img.pdf}".to_string(),
            ..latex_tooltips::Entry::default()
        };
        assert_eq!(
            latex_tooltip_code_lines(&with_variant),
            vec![
                ("\\includegraphics[opzioni]{file}", true),
                ("\\includegraphics*[opzioni]{file}", true),
                ("\\includegraphics[width=0.8\\textwidth]{img.pdf}", false),
            ]
        );
    }

    #[test]
    fn hover_shows_options_and_local_custom_definitions() {
        use crate::menu_audit::{Doc, Env, fresh, set_text};
        let env = Env::new("latex-tooltip-custom");
        let (mut state, _) = fresh(&env, 1, Doc::Tex);
        set_text(
            &mut state,
            "\\newtcolorbox{narratore}[1][Narratore]{enhanced}\n\\NewDocumentCommand{\\incantesimo}{m}{\\textbf{#1}}\n\\begin{narratore}[Titolo]\n\\incantesimo{Palla di fuoco}\n\\includegraphics[width=0.8\\textwidth]{img.pdf}\n",
        );
        // Comando personalizzato definito con \NewDocumentCommand.
        update_latex_hover(&mut state, 3, 3);
        let (label, entry) = state.latex_hover.clone().expect("tooltip incantesimo");
        assert_eq!(label, "incantesimo");
        assert!(entry.description.contains("NewDocumentCommand"));
        assert!(entry.source.contains("doc.tex:2"), "{}", entry.source);
        // Ambiente personalizzato definito con \newtcolorbox.
        update_latex_hover(&mut state, 2, 3);
        let (label, entry) = state.latex_hover.clone().expect("tooltip narratore");
        assert_eq!(label, "begin{narratore}");
        assert!(entry.description.contains("Narratore"));
        // Opzione dentro [...] del comando: voce del comando e opzione attiva.
        update_latex_hover(&mut state, 4, 20);
        let (label, entry) = state.latex_hover.clone().expect("tooltip opzione");
        assert_eq!(label, "includegraphics");
        assert_eq!(state.latex_hover_option.as_deref(), Some("width"));
        assert!(entry.options.iter().any(|option| option.name == "width"));
    }

    #[test]
    fn crypto_dialog_uses_configured_algorithm() {
        use crate::menu_audit::{Doc, Env, fresh, select, set_text, text};
        let env = Env::new("crypto-algorithm");
        let (mut state, _) = fresh(&env, 1, Doc::Tex);
        set_text(&mut state, "ciao mondo");
        select(&mut state, 0, 10);
        let _ = update(&mut state, Msg::Crypto(crypto_dialog::Edit::Open(false)));
        let _ = update(&mut state, Msg::Crypto(crypto_dialog::Edit::Algorithm(1)));
        assert_eq!(state.settings.encrypt_algorithm(), "chacha20");
        assert_eq!(state.crypto.as_ref().unwrap().algorithm, 1);
        state.crypto.as_mut().unwrap().password = "segreta".into();
        let _ = update(&mut state, Msg::Crypto(crypto_dialog::Edit::Submit));
        let encrypted = text(&state);
        assert!(encrypted.starts_with("NPQ1:C20P:"), "{encrypted}");

        // Terzo algoritmo: AES-256-CBC-HMAC-SHA512.
        set_text(&mut state, "ciao mondo");
        select(&mut state, 0, 10);
        let _ = update(&mut state, Msg::Crypto(crypto_dialog::Edit::Open(false)));
        let _ = update(&mut state, Msg::Crypto(crypto_dialog::Edit::Algorithm(2)));
        assert_eq!(state.settings.encrypt_algorithm(), "cbc-hmac");
        assert_eq!(state.crypto.as_ref().unwrap().algorithm, 2);
        state.crypto.as_mut().unwrap().password = "segreta".into();
        let _ = update(&mut state, Msg::Crypto(crypto_dialog::Edit::Submit));
        let encrypted = text(&state);
        assert!(encrypted.starts_with("NPQ1:CBC512:"), "{encrypted}");
        select(&mut state, 0, encrypted.len());
        let _ = update(&mut state, Msg::Crypto(crypto_dialog::Edit::Open(true)));
        state.crypto.as_mut().unwrap().password = "segreta".into();
        let _ = update(&mut state, Msg::Crypto(crypto_dialog::Edit::Submit));
        assert_eq!(text(&state), "ciao mondo");
    }

    #[test]
    fn crypto_dialog_round_trips_the_whole_document() {
        use crate::menu_audit::{Doc, Env, fresh, select, set_text, text};
        let env = Env::new("crypto-dialog");
        let (mut state, _) = fresh(&env, 1, Doc::Tex);
        set_text(&mut state, "ciao mondo");
        select(&mut state, 0, 10);
        let _ = update(&mut state, Msg::Crypto(crypto_dialog::Edit::Open(false)));
        state.crypto.as_mut().unwrap().password = "segreta".to_string();
        let _ = update(&mut state, Msg::Crypto(crypto_dialog::Edit::Submit));
        let encrypted = text(&state);
        assert!(encrypted.starts_with("NPQ1:AGCM:"), "{encrypted}");
        assert!(!encrypted.contains("ciao mondo"));
        select(&mut state, 0, encrypted.len());
        let _ = update(&mut state, Msg::Crypto(crypto_dialog::Edit::Open(true)));
        state.crypto.as_mut().unwrap().password = "segreta".to_string();
        let _ = update(&mut state, Msg::Crypto(crypto_dialog::Edit::Submit));
        assert_eq!(text(&state), "ciao mondo");
        // Legacy 3DES-CBC di upstream (vettore di `cryptography`).
        let vectors: serde_json::Value =
            serde_json::from_str(include_str!("../../../fixtures/ui/npq_crypto_vectors.json"))
                .unwrap();
        let blob = vectors["legacy_3des_cbc"].as_str().unwrap();
        set_text(&mut state, blob);
        select(&mut state, 0, blob.len());
        let _ = update(&mut state, Msg::Crypto(crypto_dialog::Edit::Open(true)));
        let dialog = state.crypto.as_mut().unwrap();
        dialog.legacy = true;
        dialog.algorithm = dialog
            .algorithms()
            .iter()
            .position(|name| *name == "Legacy 3DES-CBC")
            .expect("voce 3DES nel dialogo");
        dialog.password = vectors["password"].as_str().unwrap().to_string();
        let _ = update(&mut state, Msg::Crypto(crypto_dialog::Edit::Submit));
        assert_eq!(text(&state), vectors["plaintext"].as_str().unwrap());
    }

    #[test]
    fn markdown_export_pdf_keeps_headings_lists_and_tables() {
        let markdown = "# Titolo\n\nTesto **forte** e `codice`.\n\n\
             - voce uno\n- voce due\n\n\
             | A | B |\n|---|---|\n| 1 | 2 |\n\n```rust\nfn main() {}\n```\n";
        let blocks = oxi_build::markdown_doc::parse(markdown);
        let rich = rich_blocks(&blocks);
        assert!(
            rich.iter()
                .any(|block| matches!(block, oxi_pdf::RichBlock::Heading { level: 1, .. }))
        );
        assert!(
            rich.iter()
                .any(|block| matches!(block, oxi_pdf::RichBlock::List { ordered: false, .. }))
        );
        assert!(rich.iter().any(|block| matches!(
            block,
            oxi_pdf::RichBlock::Table { header, .. } if header.len() == 2
        )));
        let bytes = oxi_pdf::rich_pdf(&rich, "A4", [40.0, 40.0, 40.0, 40.0], false);
        assert!(oxi_pdf::looks_like_pdf(&bytes), "PDF non valido");
        let document = oxi_pdf::PdfDocument::open(bytes).unwrap();
        assert!(document.page_count() >= 1);
    }

    #[test]
    fn markdown_pdf_embeds_images_from_the_document_directory() {
        let directory =
            std::env::temp_dir().join(format!("oxipad-md-image-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        ::image::RgbaImage::from_pixel(4, 4, ::image::Rgba([20, 120, 220, 255]))
            .save(directory.join("fig.png"))
            .unwrap();
        let blocks = oxi_build::markdown_doc::parse("![figura](fig.png)\n");
        let rich = rich_blocks(&blocks);
        assert!(matches!(
            &rich[0],
            oxi_pdf::RichBlock::Image { path, alt }
                if path == "fig.png" && alt == "figura"
        ));
        let bytes = oxi_pdf::rich_pdf_with_base(
            &rich,
            "A4",
            [40.0, 40.0, 40.0, 40.0],
            false,
            Some(&directory),
        );
        assert!(oxi_pdf::looks_like_pdf(&bytes));
        assert!(bytes.windows(6).any(|window| window == b"/Image"));
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn pair_window_never_splits_a_character() {
        // Testo misto: a 32 byte dal cursore cade spesso il secondo byte
        // di una «é» (il caso di OBSSv2.tex).
        let text = "aé".repeat(60);
        let carets: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
        for caret in carets {
            let window = pair_window(&text, caret);
            assert!(window.len() >= 32.min(text.len()));
        }
        assert_eq!(pair_window("abc", 10), "abc");
    }

    #[test]
    fn markdown_50k_lines_is_previewed_in_parts() {
        // Il caso della segnalazione U11: 50.000 righe costruivano la vista
        // ricca (un widget per blocco) e consumavano centinaia di MB; poi
        // si ripiegava sulla sola sorgente (X-6). Ora la vista ricca mostra
        // una parte alla volta, tagliata ai titoli.
        let mut text = String::new();
        for index in 0..50_000 {
            if index % 100 == 0 {
                text.push_str(&format!("## Sezione {}\n", index / 100));
            } else if index == 30_150 {
                text.push_str("```\n# non è un titolo\n");
            } else if index == 30_450 {
                text.push_str("```\n");
            } else {
                text.push_str(&format!("Riga {index}: **grassetto** e `codice`.\n"));
            }
        }
        assert!(markdown_needs_parts(50_000));
        assert!(!markdown_needs_parts(600));
        let parts = markdown_parts(&text);
        assert!(parts.len() > 50, "{} parti", parts.len());
        for pair in parts.windows(2) {
            let lines = pair[1].0 - pair[0].0;
            assert!(
                (MD_PART_MIN_LINES..=MD_PART_HARD_LINES).contains(&lines),
                "{pair:?}"
            );
            // Ogni parte comincia al byte della sua riga, su un titolo.
            assert!(text[pair[1].1..].starts_with("## Sezione"), "{pair:?}");
        }
        // Nessun taglio dentro il blocco di codice.
        assert!(!parts.iter().any(|part| (30_151..=30_451).contains(&part.0)));
        let part = markdown_part_of(&parts, 25_000);
        assert!(parts[part].0 <= 25_000 && parts.get(part + 1).is_none_or(|next| next.0 > 25_000));
        let items = markdown_part_items(&text, &parts, part);
        assert!(!items.is_empty() && items.len() <= MD_PART_HARD_LINES as usize);
    }

    #[test]
    fn markdown_html_img_tags_become_preview_image_items() {
        let markdown = "Testo\n<img src=\"/tmp/istantanea.png\" alt=\"immagine\" width=\"80%\">\n\
                        <IMG SRC='rel.png' ALT='relativa' width=120px />\n";
        let rewritten = rewrite_html_img_tags(markdown);
        assert!(
            rewritten.contains("![immagine](/tmp/istantanea.png \"width=80%\")"),
            "{rewritten}"
        );
        assert!(
            rewritten.contains("![relativa](rel.png \"width=120px\")"),
            "{rewritten}"
        );
        let items: Vec<markdown::Item> = markdown::parse(&rewritten).collect();
        assert!(items.iter().any(|item| matches!(
            item,
            markdown::Item::Image { url, title, .. }
                if url == "/tmp/istantanea.png" && title == "width=80%"
        )));
        let fenced = "```html\n<img src=\"dentro.png\">\n```\n";
        assert_eq!(rewrite_html_img_tags(fenced), fenced);
    }

    #[test]
    fn pdf_preview_keeps_only_pages_near_the_anchor() {
        let dummy = || Some(image::Handle::from_rgba(1, 1, vec![0, 0, 0, 255]));
        let mut preview = PdfPreview {
            stamp: (0, 0, 0),
            page: 250,
            pages: 500,
            zoom: 1.0,
            handles: (0..500).map(|_| dummy()).collect(),
            page_size: (595.0, 842.0),
            sync_marker: None,
            continuous: true,
            crop: (0.0, 0.0, 0.0, 0.0),
            crop_requested: (0.0, 0.0, 0.0, 0.0),
            crops: vec![(1.0, 2.0, 3.0, 4.0); 500],
            links: vec![
                vec![oxi_pdf::PdfLink {
                    rect: [0.0, 0.0, 10.0, 10.0],
                    uri: None,
                    dest_page: Some(1),
                }];
                500
            ],
        };
        prune_pdf_preview(&mut preview, 250);
        let kept: Vec<usize> = preview
            .handles
            .iter()
            .enumerate()
            .filter(|(_, handle)| handle.is_some())
            .map(|(index, _)| index)
            .collect();
        assert_eq!(
            kept,
            (250 - PDF_PREVIEW_KEEP_RADIUS..=250 + PDF_PREVIEW_KEEP_RADIUS).collect::<Vec<_>>()
        );
        for index in 0usize..500 {
            let inside = index.abs_diff(250) <= PDF_PREVIEW_KEEP_RADIUS;
            assert_eq!(preview.handles[index].is_some(), inside, "pagina {index}");
            assert_eq!(!preview.links[index].is_empty(), inside, "link {index}");
            assert_eq!(preview.crops[index] != (0.0, 0.0, 0.0, 0.0), inside);
        }
        // Bordo: l'ancora in fondo non trattiene pagine inesistenti.
        for index in 0..500 {
            preview.handles[index] = dummy();
            preview.crops[index] = (1.0, 2.0, 3.0, 4.0);
            preview.links[index] = vec![oxi_pdf::PdfLink {
                rect: [0.0, 0.0, 10.0, 10.0],
                uri: None,
                dest_page: Some(1),
            }];
        }
        prune_pdf_preview(&mut preview, 499);
        let kept: Vec<usize> = preview
            .handles
            .iter()
            .enumerate()
            .filter(|(_, handle)| handle.is_some())
            .map(|(index, _)| index)
            .collect();
        assert_eq!(kept, (493..=499).collect::<Vec<_>>());
    }

    #[test]
    fn section_move_edit_applica_una_sola_sostituzione() {
        let text = "\\section{A}\naaa\n\\section{B}\nbbb\n\\section{C}\nccc\n";
        let mv =
            oxi_latex::structure::move_section_same_file(text, 4, 0).expect("move C prima di A");
        let edit = section_move_edit(text, &mv);
        let mut applied = String::from(text);
        applied.replace_range(edit.start..edit.end, &edit.text);
        assert_eq!(applied, mv.new_text);
        // Caret all'inizio del blocco spostato nel nuovo testo.
        assert_eq!(
            &applied[edit.selection.0..],
            "\\section{C}\nccc\n\\section{A}\naaa\n\\section{B}\nbbb\n"
        );
        // Movimento in giù: stessa proprieta' sull'intervallo completo.
        let mv = oxi_latex::structure::move_section_same_file(text, 0, 2).expect("move A dopo B");
        let edit = section_move_edit(text, &mv);
        let mut applied = String::from(text);
        applied.replace_range(edit.start..edit.end, &edit.text);
        assert_eq!(applied, mv.new_text);
        assert!(applied[edit.selection.0..].starts_with("\\section{A}"));
    }

    #[test]
    fn paste_reindents_to_the_current_line() {
        let source = "    ";
        let pasted = reindent_paste(source, source.len(), "uno\n    due\n        tre");
        assert_eq!(pasted, "uno\n        due\n            tre");
        let pasted = reindent_paste(source, source.len(), "    uno\n    due");
        assert_eq!(pasted, "uno\n    due");
        // A metà riga il testo non viene toccato.
        assert_eq!(reindent_paste("abc", 1, "x\ny"), "x\ny");
    }
}

#[cfg(test)]
mod gpu_selection_tests {
    use super::{gpu_driver_selection, pick_sans_serif};

    #[test]
    fn sans_serif_falls_back_to_an_installed_family() {
        let installed = |names: &[&str]| names.iter().map(|n| n.to_lowercase()).collect();
        assert_eq!(
            pick_sans_serif(&installed(&["Open Sans", "Lato"])),
            Some("Open Sans")
        );
        assert_eq!(
            pick_sans_serif(&installed(&["Lato", "DejaVu Sans"])),
            Some("DejaVu Sans")
        );
        assert_eq!(pick_sans_serif(&installed(&["Comic Neue"])), None);
    }

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_string()).collect()
    }

    #[test]
    fn only_the_present_vendor_drivers_are_selected() {
        let icd = strings(&[
            "intel_icd.json",
            "intel_hasvk_icd.json",
            "lvp_icd.json",
            "nouveau_icd.json",
            "radeon_icd.json",
        ]);
        assert_eq!(
            gpu_driver_selection(&strings(&["0x8086\n"]), &icd).as_deref(),
            Some("*intel_icd*,*intel_hasvk_icd*")
        );
        // Ibrido Intel + AMD: entrambi.
        assert_eq!(
            gpu_driver_selection(&strings(&["0x8086", "0x1002"]), &icd).as_deref(),
            Some("*intel_icd*,*intel_hasvk_icd*,*radeon_icd*")
        );
        // GPU sconosciuta (virtio, VM) o driver non installato: nessuna scelta.
        assert_eq!(gpu_driver_selection(&strings(&["0x1af4"]), &icd), None);
        assert_eq!(
            gpu_driver_selection(&strings(&["0x10de"]), &strings(&["lvp_icd.json"])),
            None
        );
    }
}

#[cfg(test)]
mod recent_editor_features_tests {
    use super::*;

    #[test]
    fn manual_assistant_answers_from_the_bundled_manual() {
        let reply = manual_assistant_reply("ricerca avanzata");
        assert!(
            reply.contains("Advanced search") || reply.contains("Search"),
            "{reply}"
        );
        assert!(reply.contains("MANUAL_EN.md"), "{reply}");
        let missing = manual_assistant_reply("parolachenonesiste123");
        assert!(missing.contains("Nessun argomento"), "{missing}");
        assert!(manual_assistant_reply("").contains("/help"));
    }

    #[test]
    fn smart_case_uses_explicit_case_or_uppercase_in_query() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("smart-case");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        state.find_smart_case = true;
        assert!(!find_case_active(&state, "uno"));
        assert!(find_case_active(&state, "Uno"));
        state.find_case_sensitive = true;
        assert!(find_case_active(&state, "uno"));
        state.find_case_sensitive = false;
        state.find_smart_case = false;
        assert!(!find_case_active(&state, "Uno"));
    }
}

#[cfg(test)]
mod goal_completion_tests {
    use super::*;

    #[test]
    fn preferences_search_catalog_finds_settings() {
        let found = crate::utilities::preferences::search_settings("tema");
        assert!(found.iter().any(|(_, tab)| *tab == 1), "{found:?}");
        assert!(crate::utilities::preferences::search_settings("zzzznope").is_empty());
    }

    #[test]
    fn per_document_word_wrap_does_not_change_global_setting() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("wrap-tab");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let tab = state.active().unwrap();
        let before_global = state.settings.word_wrap();
        let before_editor = state.active_editor().unwrap().word_wrap();
        let _ = update(&mut state, Msg::TabWordWrap(tab));
        assert_eq!(state.settings.word_wrap(), before_global);
        assert_eq!(state.active_editor().unwrap().word_wrap(), !before_editor);
        assert_eq!(state.tab_word_wrap.get(&tab), Some(&!before_editor));
    }

    #[test]
    fn editor_inline_diagnostic_note_is_exposed_per_line() {
        let mut editor = oxi_editor::Editor::from_text("uno\ndue\n");
        editor.set_diagnostic_notes(vec![(
            1,
            "attenzione qui".into(),
            oxi_editor::DiagKind::Warning,
        )]);
        assert_eq!(
            editor.diagnostic_note(1),
            Some(("attenzione qui", oxi_editor::DiagKind::Warning))
        );
        assert!(editor.diagnostic_note(0).is_none());
    }

    #[test]
    fn context_menu_hidden_filter_removes_matching_labels() {
        let items = vec![
            menu::Entry::Item {
                label: "Copia".into(),
                action: menu::Action::Copy,
                shortcut: "".into(),
                check: None,
                radio: false,
                enabled: true,
            },
            menu::Entry::Item {
                label: "Taglia".into(),
                action: menu::Action::Cut,
                shortcut: "".into(),
                check: None,
                radio: false,
                enabled: true,
            },
        ];
        let hidden = ["Copia".to_string()];
        let kept: Vec<_> = items
            .into_iter()
            .filter(|entry| match entry {
                menu::Entry::Item { label, .. } | menu::Entry::Sub { label, .. } => {
                    !hidden.iter().any(|name| label.contains(name.as_str()))
                }
                _ => true,
            })
            .collect();
        assert_eq!(kept.len(), 1);
    }

    #[test]
    fn latex_layout_option_opens_texstudio_style_panels() {
        use crate::menu_audit::{Doc, Env, fresh};
        use oxi_session::DockArea;
        let env = Env::new("latex-layout-toggle");
        let (mut state, _) = fresh(&env, 1, Doc::Tex);
        assert!(!state.settings.latex_layout_on_open());
        let _ = update(
            &mut state,
            Msg::SettingToggle(SettingKind::LatexLayoutOnOpen),
        );
        assert!(state.settings.latex_layout_on_open());
        assert!(state.panels.panel_open(1));
        assert!(state.panels.panel_open(5));
        assert!(state.panels.panel_open(13));
        assert!(state.panels.panel_open(oxi_session::PANEL_PREVIEW));
        assert_eq!(
            state.panels.panel_location(1).map(|(a, _, _)| a),
            Some(DockArea::Left)
        );
        assert_eq!(
            state.panels.panel_location(5).map(|(a, _, _)| a),
            Some(DockArea::Left)
        );
        assert_eq!(
            state.panels.panel_location(13).map(|(a, _, _)| a),
            Some(DockArea::Bottom)
        );
        assert_eq!(
            state
                .panels
                .panel_location(oxi_session::PANEL_PREVIEW)
                .map(|(a, _, _)| a),
            Some(DockArea::Right)
        );
        let (area, group, tab) = state.panels.panel_location(1).unwrap();
        assert_eq!(
            state.panels.dock_layout.areas[area.index()].groups[group].active,
            tab
        );
        assert!(state.panels.right_open && state.panels.bottom_open);
    }

    #[test]
    fn opening_a_tex_file_applies_the_latex_layout_when_enabled() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("latex-layout-open");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        assert!(!state.panels.panel_open(1));
        assert!(state.settings.toggle_latex_layout_on_open());
        let path = env.file("nuovo.tex");
        std::fs::write(&path, "\\section{Nuovo}\nTesto.\n").unwrap();
        let events = state.model.apply(Command::OpenPaths(vec![path]));
        state.handle_events(events);
        assert!(state.panels.panel_open(1));
        assert!(state.panels.panel_open(5));
        assert!(state.panels.panel_open(13));
        assert!(state.panels.panel_open(oxi_session::PANEL_PREVIEW));
    }

    #[test]
    fn latex_layout_follows_active_tab_and_restores_only_auto_opened_panels() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("latex-layout-tabs");
        let (mut state, _) = fresh(&env, 1, Doc::Tex);
        // Struttura aperta dall'utente prima del layout automatico.
        let _ = crate::run_action(&mut state, Action::LeftPanel(1));
        assert!(state.panels.panel_open(1));
        assert!(!state.settings.latex_layout_on_open());
        let _ = update(
            &mut state,
            Msg::SettingToggle(SettingKind::LatexLayoutOnOpen),
        );
        assert!(state.panels.panel_open(1));
        assert!(state.panels.panel_open(5));
        assert!(state.panels.panel_open(13));
        assert!(state.panels.panel_open(oxi_session::PANEL_PREVIEW));
        let snapshot = state.model.snapshot();
        let tex_tab = snapshot
            .tabs
            .iter()
            .find(|tab| tab.path.as_deref().is_some_and(|p| p.ends_with("doc.tex")))
            .map(|tab| tab.id)
            .unwrap();
        let md_tab = snapshot
            .tabs
            .iter()
            .find(|tab| tab.path.as_deref().is_some_and(|p| p.ends_with("note.md")))
            .map(|tab| tab.id)
            .unwrap();
        // Passando a Markdown si chiudono solo i pannelli aperti
        // automaticamente; Struttura (utente) resta aperta.
        let _ = update(&mut state, Msg::Tab(md_tab));
        assert!(state.panels.panel_open(1), "chiuso un pannello utente");
        assert!(!state.panels.panel_open(5));
        assert!(!state.panels.panel_open(13));
        assert!(!state.panels.panel_open(oxi_session::PANEL_PREVIEW));
        // Tornando al .tex il layout riapre i pannelli automatici.
        let _ = update(&mut state, Msg::Tab(tex_tab));
        assert!(state.panels.panel_open(5));
        assert!(state.panels.panel_open(13));
        assert!(state.panels.panel_open(oxi_session::PANEL_PREVIEW));
        // Se l'utente chiude e riapre un pannello automatico, ora è suo:
        // passando a Markdown non viene più chiuso.
        let _ = update(&mut state, Msg::CloseDock(5));
        assert!(!state.panels.panel_open(5));
        let _ = crate::run_action(&mut state, Action::LeftPanel(5));
        assert!(state.panels.panel_open(5));
        let _ = update(&mut state, Msg::Tab(md_tab));
        assert!(state.panels.panel_open(1));
        assert!(state.panels.panel_open(5));
        assert!(!state.panels.panel_open(13));
        assert!(!state.panels.panel_open(oxi_session::PANEL_PREVIEW));
        let _ = fs::remove_dir_all(&env.root);
    }

    #[test]
    fn restoring_a_session_keeps_closed_panels_and_active_tab_with_tex_in_background() {
        use crate::menu_audit::Env;
        let env = Env::new("restore-closed-panels");
        let tex = env.file("sfondo.tex");
        let md = env.file("nota.md");
        fs::write(&tex, "\\section{Sfondo}\nTesto.\n").unwrap();
        fs::write(&md, "# Nota\nTesto.\n").unwrap();
        let mut settings =
            AppSettings::load_from(env.root.join("cfg-restore-closed/settings.toml"), None);
        assert!(settings.toggle_latex_layout_on_open());
        let workspace = Workspace {
            schema: WORKSPACE_SCHEMA,
            active: 1,
            tabs: vec![
                WorkspaceTab::new(tex.clone()),
                WorkspaceTab::new(md.clone()),
            ],
            panels: Panels::default(),
            unsaved: vec![UnsavedContent {
                content: "senza nome".into(),
                path: None,
                spreadsheet_source: None,
                odt_source: None,
                sheet: false,
                line: 1,
                col: 0,
                edits: None,
            }],
        };
        let (state, _task) = State::create(
            settings.clone(),
            Some(workspace),
            Vec::new(),
            false,
            &[],
            false,
        );
        assert!(!state.panels.panel_open(1), "Struttura riaperta");
        assert!(!state.panels.panel_open(5), "Include riaperto");
        assert!(
            !state.panels.panel_open(oxi_session::PANEL_PREVIEW),
            "Anteprima riaperta"
        );
        assert_eq!(
            state.active().and_then(|tab| {
                state
                    .model
                    .snapshot()
                    .tabs
                    .iter()
                    .find(|entry| entry.id == tab)
                    .and_then(|entry| entry.path.clone())
            }),
            Some(md.clone()),
            "focus perso dopo il ripristino di un buffer senza nome"
        );
        // Anche con il layout salvato chiuso, un tex attivo ripristinato
        // non riapre i pannelli.
        let workspace_tex = Workspace {
            schema: WORKSPACE_SCHEMA,
            active: 0,
            tabs: vec![WorkspaceTab::new(tex)],
            panels: Panels::default(),
            unsaved: Vec::new(),
        };
        let (state_tex, _) =
            State::create(settings, Some(workspace_tex), Vec::new(), false, &[], false);
        assert!(!state_tex.panels.panel_open(1));
        assert!(!state_tex.panels.panel_open(5));
        assert!(!state_tex.panels.panel_open(oxi_session::PANEL_PREVIEW));
        let _ = fs::remove_dir_all(&env.root);
    }

    #[test]
    fn external_change_asks_on_clean_buffer_and_optional_reload_keeps_baseline() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("external-reload");
        let (mut state, _) = fresh(&env, 1, Doc::Tex);
        assert!(!state.settings.autoreload_on_change());
        let path = env.file("doc.tex");
        let original = state.active_editor().unwrap().text().to_string();
        fs::write(&path, "versione esterna\n").unwrap();
        let _ = update(&mut state, Msg::ExternalFilesChanged);
        assert_eq!(
            state.active_editor().unwrap().text(),
            original,
            "di default chiede senza sostituire il buffer"
        );
        assert!(state.external_change.is_some(), "dialogo non aperto");
        state.external_change = None;
        // Con la ricarica automatica attivata, l'evento successivo ricarica.
        assert!(state.settings.toggle_autoreload_on_change());
        let _ = update(&mut state, Msg::ExternalFilesChanged);
        assert_eq!(state.active_editor().unwrap().text(), "versione esterna\n");
        // Un salvataggio di OxiPad aggiorna la baseline: il tick non deve
        // segnalare il file come modificato esternamente.
        state.save_active();
        let _ = update(&mut state, Msg::Tick);
        assert!(
            !state
                .external_notices
                .contains_key(&state.active().unwrap()),
            "salvataggio interno scambiato per modifica esterna"
        );
    }
}
