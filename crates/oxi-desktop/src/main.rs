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
    Space, column, container, image, markdown, mouse_area, operation, row, scrollable, stack, text,
    text_input,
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
use oxi_editor::{ByteOffset, Editor, HighlightMode, Message as EditorMsg, Palette, Selection};
use oxi_latex::index::{IndexedSource, LatexIndex};
use oxi_latex_project::{collect_included_files, resolve_project_root};
use oxi_lsp::{CompletionItem, LspDiagnostic, LspServer};
use oxi_plugin::{BuiltinRegistry, PluginBundle, PluginRuntime, Verifier};
use oxi_regex::python_compat::{Flags as RegexFlags, sub as regex_sub};
use oxi_search::{WalkOptions, Walker, search_text};
use oxi_session::{Panels, UnsavedContent, WORKSPACE_SCHEMA, Workspace, WorkspaceTab};
use oxi_spreadsheet::Table;
use oxi_synctex::{PdfToTex, SyncTex, TexToPdf};
use oxi_ui_model::{CloseReply, Command, Event, Model, Options, TabId, TabTitle, UnsavedPolicy};
use settings::AppSettings;

mod completion;
mod completion_data;
mod css_colors;
mod function_presets;
mod gitview;
mod i18n;
mod icons;
mod latex_tools;
mod menu;
#[cfg(test)]
mod menu_audit;
mod menu_view;
mod paths;
mod profiles_panel;
mod settings;
mod textops;
mod themes;
mod tools;
use textops::LineOp;
mod toolbars;
mod usage;
use ::image as image_crate;
use menu::{Action, Entry};
use menu_view::{menu_overlay, menubar_view};
use profiles_panel::{ProfileDraft, ProfileField};
use toolbars::{lang_toolbar_view, toolbar_view};

const TITLE: &str = "OxiPad";
// Misure della menubar in stile Qt Fusion (NotePadPQ).
const MENU_TOP: f32 = 26.0;
const ITEM_H: f32 = 25.0;
const SEP_H: f32 = 7.0;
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
const PASSWORD_INPUT: &str = "oxi-plugin-password";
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
/// Attesa dopo l'ultimo tasto prima di ricalcolare outline/anteprima.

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
}

/// Palette dell'editor per il tema attivo (17 temi NotePadPQ più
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
    match def {
        Some(def) => themes::apply_to_palette(&def, &base),
        None => base,
    }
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
        }
    } else {
        Chrome {
            bar: Color::from_rgb(0.93, 0.94, 0.96),
            panel: Color::from_rgb(0.96, 0.97, 0.98),
            panel_alt: Color::from_rgb(0.89, 0.91, 0.94),
            tab_active: Color::from_rgb(0.80, 0.85, 0.95),
            tab_idle: Color::from_rgb(0.90, 0.92, 0.95),
            border: Color::from_rgb(0.75, 0.78, 0.82),
            text: Color::from_rgb(0.10, 0.12, 0.14),
            text_dim: Color::from_rgb(0.55, 0.57, 0.60),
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
    chrome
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
}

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
}

struct MarkdownCache {
    revision: u64,
    items: Vec<markdown::Item>,
    /// `Some` = documento troppo grande per la vista ricca: `items`
    /// resta vuoto e l'anteprima mostra questo editor read-only con
    /// la sorgente Markdown (disegna solo le righe visibili).
    source_editor: Option<Editor>,
}

/// Vero se la vista ricca costerebbe troppi widget: il conteggio righe
/// (controllo pre-parse, blocchi ≤ righe a meno di espansioni) o quello
/// dei blocchi parsati supera la soglia.
fn markdown_use_source_fallback(line_count: u64, item_count: usize) -> bool {
    line_count as usize > MD_RICH_PREVIEW_MAX_ITEMS || item_count > MD_RICH_PREVIEW_MAX_ITEMS
}

/// Editor read-only con evidenziazione Markdown per il fallback.
fn markdown_source_editor(text: &str) -> Editor {
    let mut editor = Editor::from_text(text);
    editor.set_read_only(true);
    editor.set_highlight_mode(HighlightMode::Markdown);
    editor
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

struct PendingPlugin {
    plugin: String,
    command: String,
    text: String,
    params: Option<serde_json::Value>,
}

/// Eventi di un processo eseguito in streaming (build/terminale).
#[derive(Debug, Clone)]
enum BuildEvent {
    Partial(String),
    Done(Result<ProcessOutput, String>),
}

/// Esito del controllo aggiornamenti: `(tag, url release, asset)`.
type UpdateCheckResult = Result<(String, String, Option<(String, usize, Option<String>)>), String>;

/// Eventi del download di aggiornamento (thread dedicato, progresso incluso).
#[derive(Debug, Clone)]
enum UpdateEvent {
    Progress(usize, usize),
    Done(Result<PathBuf, String>),
}

/// Formato scelto per «File › Esporta come…».
///
/// L'elenco rispecchia upstream (NotePadPQ 2.3.0: DOCX, ODT, HTML,
/// LaTeX via pandoc, vedi `oxi_build::export`) più PDF (lo stesso
/// impaginato di «Genera PDF») e TXT (il vecchio comportamento).
/// Solo formati con un writer reale nel workspace sono offerti.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExportFormat {
    Pdf,
    Docx,
    Odt,
    Html,
    Tex,
    Txt,
}

impl ExportFormat {
    fn extension(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Docx => "docx",
            Self::Odt => "odt",
            Self::Html => "html",
            Self::Tex => "tex",
            Self::Txt => "txt",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Pdf => "PDF",
            Self::Docx => "Word DOCX",
            Self::Odt => "OpenDocument Text",
            Self::Html => "HTML",
            Self::Tex => "LaTeX",
            Self::Txt => "Testo semplice",
        }
    }
}

/// Formati offerti dal selettore di «Esporta come…», in ordine di elenco.
const EXPORT_FORMATS: &[ExportFormat] = &[
    ExportFormat::Pdf,
    ExportFormat::Docx,
    ExportFormat::Odt,
    ExportFormat::Html,
    ExportFormat::Tex,
    ExportFormat::Txt,
];

#[derive(Debug, Clone)]
enum Msg {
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
    ImagePicked(Option<(PathBuf, Option<PathBuf>)>),
    BibImportPicked(Option<PathBuf>),
    GotoInput(String),
    GotoSubmit,
    GotoClose,
    GotoAnythingInput(String),
    GotoAnythingSubmit,
    GotoAnythingRun(usize),
    GotoAnythingClose,
    SortPick(SortChoice),
    SortSubmit,
    SortClose,
    PromptInput(String),
    PromptSubmit,
    PromptClose,
    ChooserPick(usize),
    ChooserClose,
    ReplaceInput(String),
    ReplaceOne,
    ReplaceAll,
    InfoClose,
    CloseMenus,
    Tab(TabId),
    PanelEditor(usize, EditorMsg),
    CloseTab(TabId),
    Editor(EditorMsg),
    /// Eventi dell'editor sorgente dell'anteprima Markdown grande
    /// (fallback): instradati alla cache, mai al documento vero.
    MarkdownPreviewEditor(EditorMsg),
    Key(keyboard::Event),
    PaletteInput(String),
    PaletteSubmit,
    PaletteRun(Action),
    PaletteClose,
    FindInput(String),
    FindStep(bool),
    FindClose,
    FindToggleRegex,
    FindToggleCase,
    FindToggleWhole,
    FindToggleWrap,
    FindToggleInSelection,
    OpenPicked(Vec<PathBuf>),
    ComparePicked(Option<PathBuf>),
    WikilinkPicked(Option<PathBuf>),
    /// Esito del dialogo di salvataggio dopo la scelta del formato.
    ExportFormatPicked(ExportFormat, Option<PathBuf>),
    ExportFinished(String),
    GeneratePdfPicked(Option<PathBuf>),
    ContextMenuRun(Action),
    ContextMenuClose,
    TabContextMenu(TabId),
    TabContextRun(Action, TabId),
    ColorInput(String),
    ColorInsert(String),
    ColorCopy(String),
    ColorClose,
    RegexTesterInput(String),
    RegexTesterClose,
    LtOpen,
    LtClose,
    AiOpen,
    AiClose,
    AiSave,
    AiInput(u8, String),
    LtSave,
    LtInput(u8, String),
    FmtOpen,
    FmtClose,
    FmtSave,
    FmtInput(u8, String),
    FmtToggleOnSave,
    FunctionListToggleKind(String),
    FlPresetToggle(String),
    TaskDone(String),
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
    SaveAsPicked(Option<PathBuf>),
    ResolveClose(CloseReply),
    ReloadConfirm,
    ReloadCancel,
    SettingsClose,
    SettingsTab(usize),
    SettingsFont(i64),
    SettingsTabWidth(i64),
    SettingsPreviewDelay(i64),
    SettingsResetDefaults,
    SettingsFontFamilyPrompt,
    SettingsEncodingPick(String),
    SettingsLineEndingPick(String),
    SettingsTerminalPrompt,
    SettingsExternalViewerPrompt,
    SettingsAutobackupDirPrompt,
    SettingsCwlPrompt,
    SettingsRecentMax(i64),
    SettingsTimeout(i64),
    SettingsOutputMax(i64),
    SettingsEdgeColumn(i64),
    SettingsTypewriterDeadzone(i64),
    SettingsDeferThreshold(i64),
    SettingsAutobackupInterval(i64),
    SettingsAutocompleteThreshold(i64),
    WindowUnfocused,
    ExternalTerminalDone(Result<(), String>),
    RefCheckClose,
    RefCheckGoto(usize),
    DiagnosticFix(usize),
    SettingToggle(SettingKind),
    SettingsAutocompleteToggle(&'static str),
    /// Overlay «Personalizza barra degli strumenti…».
    ToolbarToggleItem(String),
    ToolbarMoveItem(usize, i32),
    ToolbarAddSeparator,
    ToolbarCustomizeSearch(String),
    ToolbarReset,
    ToolbarClose,
    QuickSearchInput(String),
    QuickSearchSubmit,
    QuickSearchStep(bool),
    /// Clic nel campo di ricerca rapida: il fuoco passa lì e l'editor non
    /// deve più ricevere i tasti.
    QuickSearchFocus,
    ToggleLeftPanel,
    ToggleBottomPanel,
    ToggleRightPanel,
    LeftTab(usize),
    BottomTab(usize),
    FileBrowserUp,
    FileBrowserOpen(PathBuf),
    FileBrowserToggle(PathBuf),
    FileBrowserRefresh,
    ProjectOpen(PathBuf),
    OutlineGoto(PathBuf, u64),
    /// Press su una riga outline: inizio potenziale drag (la goto
    /// parte al rilascio se non c'è stata destinazione diversa).
    TabDragStart(TabId),
    TabDragHoverPanel(usize),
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
    LspStart,
    LspDone(Result<Vec<LspDiagnostic>, String>),
    LspCompletionDone(Result<Vec<CompletionItem>, String>),
    LspHoverDone(Result<Option<String>, String>),
    LspDefinitionDone(Result<Vec<oxi_lsp::LspLocation>, String>),
    /// Apre una location LSP scelta dal popup (definizione/riferimenti).
    OpenLocation(PathBuf, u64, u64),
    LspCodeActionsDone(Result<Vec<oxi_lsp::LspCodeAction>, String>),
    LspApplyCodeAction(usize),
    WorkspaceSymbolsDone(Vec<oxi_lsp::LspSymbol>),
    GotoLspDebounce(u64),
    LspReferencesDone(Result<Vec<oxi_lsp::LspLocation>, String>),
    LspRenameDone(Result<Vec<(PathBuf, Vec<oxi_lsp::TextEdit>)>, String>),
    LspFormatDone(Result<Vec<oxi_lsp::TextEdit>, String>),
    SpellDone(Result<String, String>),
    UpdateCheckDone(UpdateCheckResult),
    UpdateDownloadStream(UpdateEvent),
    CompletionPick(usize),
    CompletionClose,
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
    /// Salto semantico LaTeX alla definizione di label/citazione al cursore.
    SemanticJump,
    /// Apre il wikilink Markdown indicato (relativo al documento).
    OpenWikilink(String),
    OpenExternalUrl(String),
    /// Esito della lettura immagine dagli appunti (smart-paste LaTeX).
    PasteImage(Option<(u32, u32, Vec<u8>)>),
    /// Apre un menu popup contestuale alla posizione corrente del mouse.
    PopupOpen(Vec<PopupItem>),
    PopupClose,
    /// Copia testo negli appunti (menu contestuali).
    CopyText(String),
    ClipboardRemove(usize),
    ClipboardClearHistory,
    OutlineRefresh,
    FileBrowserNewFile(PathBuf),
    FileBrowserNewFolder(PathBuf),
    FileBrowserRename(PathBuf),
    FileBrowserDelete(PathBuf),
    FileBrowserSetRoot(PathBuf),
    ProjectRemoveFile(PathBuf),
    ProjectAddFilePick,
    ProjectAddPicked(Option<PathBuf>),
    IncludeInsert(String, PathBuf),
    IncludeRefresh,
    GitRefresh,
    GitSnapshotDone(Option<(PathBuf, Vec<gitview::RepoEntry>, Option<String>)>),
    GitStage(PathBuf, bool),
    GitOpDone(Result<(), String>),
    GitBranchMenu,
    GitBranchesDone(Vec<String>),
    GitCheckout(String),
    GitNewBranchPrompt,
    PageSetupPaper(String),
    PageSetupOrientation(bool),
    PageSetupMargin(u8, String),
    PageSetupSave,
    PageSetupClose,
    PrintNow,
    PrintClose,
    #[allow(dead_code)]
    TerminalRun,
    TerminalRestart,
    TerminalStop,
    TerminalClear,
    TerminalCtrl(char),
    PdfRendered(TabId, PdfRender),
    PdfPage(i32),
    PdfPageInput(String),
    PdfPageSubmit,
    /// Prima pagina visibile nello scroll continuo (richiede le
    /// pagine della finestra attorno ad essa).
    PdfVisiblePage(usize),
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
    SyncTexForward,
    SyncTexForwardDone(TabId, Result<TexToPdf, String>),
    SyncTexBackward,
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
    CycleHighlight,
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
    ClipboardUse(usize),
    ClipboardSeed(Option<String>),
    RunPlugin(String, String),
    /// Widget pannello plugin: (plugin, pannello, widget, valore).
    PluginPanelInput(String, String, String, String),
    PluginPanelFocus,
    PluginPanelCheck(String, String, String, bool),
    /// Bottone pannello: (plugin, pannello, comando).
    PluginPanelButton(String, String, String),
    PluginPassword(String),
    PluginPasswordSubmit,
    PluginPasswordCancel,
    CompareClipboard(Option<String>),
    RequestClose(iced::window::Id),
    ConfirmWindowClose,
    CancelWindowClose,
    Pointer(iced::Point),
    PointerRelease,
    StartResizeLeft,
    StartResizeBottom,
    StartResizeRight,
    StartResizeSplit,
    StartResizePreviewLeft,
    StartResizePreviewBottom,
    SettingsLeftWidth(i64),
    WindowResized(iced::Size),
    BenchTick,
    /// Timer del ricalcolo differito di outline/anteprima.
    PanelsRefresh(u64),
    Nothing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResizeKind {
    Left,
    Bottom,
    Right,
    Split,
    PreviewLeft,
    PreviewBottom,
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

/// Criterio del dialogo «Ordina righe…» (NotePadPQ `action_sort_lines_dialog`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum SortChoice {
    #[default]
    Asc,
    Desc,
    LengthAsc,
    LengthDesc,
    Random,
}

impl SortChoice {
    fn label(self) -> &'static str {
        match self {
            Self::Asc => "Alfabetico crescente (A→Z)",
            Self::Desc => "Alfabetico decrescente (Z→A)",
            Self::LengthAsc => "Per lunghezza crescente",
            Self::LengthDesc => "Per lunghezza decrescente",
            Self::Random => "Casuale",
        }
    }

    fn op(self) -> LineOp {
        match self {
            Self::Asc => LineOp::SortAsc,
            Self::Desc => LineOp::SortDesc,
            Self::LengthAsc => LineOp::SortLengthAsc,
            Self::LengthDesc => LineOp::SortLengthDesc,
            Self::Random => LineOp::SortRandom,
        }
    }
}

const SORT_CHOICES: [SortChoice; 5] = [
    SortChoice::Asc,
    SortChoice::Desc,
    SortChoice::LengthAsc,
    SortChoice::LengthDesc,
    SortChoice::Random,
];

/// Richiesta di un valore prima di eseguire un comando.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Prompt {
    title: String,
    hint: String,
    value: String,
    kind: PromptKind,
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
    x: f32,
    y: f32,
    items: Vec<PopupItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PromptKind {
    /// «Rimuovi ogni N-esima riga…» (N 2–100 come NotePadPQ).
    RemoveEveryNth,
    /// «Convertitore numerico…»: report in un riquadro.
    NumberConverter,
    /// «Genera testo segnaposto…»: numero di paragrafi.
    LoremIpsum,
    /// «Esegui macro N volte…».
    PlayMacroN,
    /// «Salva sessione corrente…».
    SessionSave,
    /// «Famiglia carattere»: nome famiglia font (vuoto = automatica).
    FontFamily,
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
    /// «Editor a colonne…»: `colonna,testo`.
    ColumnEditor,
    /// «A capo righe/blocco…».
    WrapLines,
    /// «Cerca nei documenti aperti…».
    FindOpenDocuments,
    /// «BibTeX Wizard…»: valore del campo corrente di [`State::bib_wizard`].
    BibWizardField,
    /// «Imposta pagina…»: formato;margini in mm.

    /// «Editor scorciatoie…»: chord per la voce scelta.
    ShortcutChord,
    /// «Comando terminale esterno»: es. `gnome-terminal --working-directory={DIR}`.
    TerminalCmd,
    /// «Visualizzatore PDF esterno»: es. `zathura {PDF}`.
    ExternalViewer,
    /// «Directory autobackup»: cartella dei backup periodici (vuoto = accanto al file).
    AutobackupDir,
    /// «Directory CWL»: separate da `;` o `:`.
    CwlDirs,
    /// Conferma aggiornamento online: scrivere INSTALLA per applicarlo.
    UpdateInstall,
    /// File browser: nome del nuovo file nella cartella target.
    FileNewFile,
    /// File browser: nome della nuova cartella nella cartella target.
    FileNewFolder,
    /// File browser: nuovo nome per il file/cartella target.
    FileRename,
    /// Smart-paste LaTeX: nome del file immagine da incollare.
    PasteImageName,
    /// Nuova branca Git dal menu della scheda Git.
    GitNewBranch,
}

/// Elenco di scelte di uno strumento (es. conversioni di testo).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Chooser {
    title: String,
    items: Vec<String>,
    kind: ChooserKind,
    /// Dati associati alle voci (percorsi, azioni) quando servono.
    data: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChooserKind {
    TextConvert,
    Sessions,
    SessionsDelete,
    Citation,
    BibWizard,
    LatexWizard,
    Symbols,
    ExternalTools,
    Recents,
    Shortcuts,
    Recipe,
    ProjectTask,
    Theme,
    Language,
    ExportFormat,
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

/// Menu contestuale dell'editor: pannello sorgente (`None` =
/// editor principale) e posizione rispetto al canvas.
struct EditorContextMenu {
    panel: Option<usize>,
    x: f32,
    y: f32,
}

/// Stato del selettore colore (traduttore upstream).
struct ColorPickerState {
    input: String,
}

/// Stato del tester regex con anteprima live.
struct RegexTesterState {
    pattern: String,
    report: String,
}

/// Build preparata da un profilo: comandi già espansi ed environment.
struct PreparedBuild {
    profile: BuildProfile,
    profile_name: String,
    dir: PathBuf,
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
}

/// Tasto registrato in una macro (seriale, per salvataggio su disco).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct MacroStep {
    key: String,
    #[serde(default)]
    shift: bool,
    #[serde(default)]
    ctrl: bool,
}

fn macro_step_of(input: &oxi_editor::KeyInput) -> MacroStep {
    use oxi_editor::Key;
    let key = match &input.key {
        Key::Text(value) => format!("text:{value}"),
        Key::Enter => "enter".to_string(),
        Key::Tab => "tab".to_string(),
        Key::Backspace => "backspace".to_string(),
        Key::Delete => "delete".to_string(),
        Key::Left => "left".to_string(),
        Key::Right => "right".to_string(),
        Key::Up => "up".to_string(),
        Key::Down => "down".to_string(),
        Key::Home => "home".to_string(),
        Key::End => "end".to_string(),
        Key::PageUp => "pageup".to_string(),
        Key::PageDown => "pagedown".to_string(),
        Key::Insert => "insert".to_string(),
        Key::Escape => "escape".to_string(),
    };
    MacroStep {
        key,
        shift: input.shift,
        ctrl: input.ctrl,
    }
}

fn macro_step_input(step: &MacroStep) -> Option<oxi_editor::KeyInput> {
    use oxi_editor::Key;
    let key = if let Some(text) = step.key.strip_prefix("text:") {
        Key::Text(text.to_string())
    } else {
        match step.key.as_str() {
            "enter" => Key::Enter,
            "tab" => Key::Tab,
            "backspace" => Key::Backspace,
            "delete" => Key::Delete,
            "left" => Key::Left,
            "right" => Key::Right,
            "up" => Key::Up,
            "down" => Key::Down,
            "home" => Key::Home,
            "end" => Key::End,
            "pageup" => Key::PageUp,
            "pagedown" => Key::PageDown,
            "insert" => Key::Insert,
            "escape" => Key::Escape,
            _ => return None,
        }
    };
    let input = oxi_editor::KeyInput {
        key,
        shift: step.shift,
        ctrl: step.ctrl,
    };
    Some(input)
}

/// Menu a tendina ancorato a un pulsante della barra LaTeX/Markdown.
struct Popup {
    items: Vec<Entry>,
    x: f32,
    y: f32,
}

/// Risultato di un comando plugin: testo che sostituisce la selezione o
/// resoconto da mostrare (stato git, risposta HTTP, query, ...).
enum PluginResult {
    Replacement(String),
    Output(String),
}

#[derive(Debug, Clone, Copy)]
enum SettingKind {
    Theme,
    FollowSystemTheme,
    LineNumbers,
    Toolbar,
    Statusbar,
    RestoreSession,
    RestoreUnsaved,
    SaveBeforeBuild,
    RespectMagicProgram,
    LanguageToolEnabled,
    LanguageToolAutoStart,
    WordWrap,
    Minimap,
    UseTabs,
    BackupOnSave,
    TrimTrailing,
    AddNewlineEof,
    AutosaveOnFocusLoss,
    AutoreloadOnChange,
    DeferSessionTabs,
    AutobackupEnabled,
    AutosaveToBackup,
    PanelAlways,
    TriggerOnSave,
    UnifiedErrors,
    PreviewSyncCursor,
    PreviewMermaid,
    VimMode,
    LatexProjectParser,
    AutoIndent,
    AutocompleteEnabled,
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

/// Cache dei conteggi parole per il completamento: (tab, revisione, conteggi).
type WordCountsCache = Option<(TabId, u64, Arc<HashMap<String, u32>>)>;

/// Cache profilo build: (tab, revisione, mtime, nome, ha_run, ha_compile, ha_build).
type BuildProfileCache = Option<(TabId, u64, u128, String, bool, bool, bool)>;

/// Cache quickfix diagnostiche: (file, riga, codice, sorgente, mtime) → applicabile.
type QuickfixCache = RefCell<std::collections::HashMap<(PathBuf, u64, String, String, u128), bool>>;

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
    usage: Option<String>,
    cpu_sample: Option<usage::CpuSample>,
    goto_open: bool,
    goto_query: String,
    /// Overlay «Vai a…»: file, righe e simboli del progetto.
    goto_anything_open: bool,
    goto_anything_query: String,
    goto_anything_selection: usize,
    goto_anything_all: Vec<GotoTarget>,
    /// Dialogo «Ordina righe…» e criterio scelto.
    sort_dialog: bool,
    sort_choice: SortChoice,
    /// Richiesta numerica/testuale («Rimuovi ogni N-esima», ecc.).
    prompt: Option<Prompt>,
    /// Elenco di scelte (conversioni di testo, sessioni, ...).
    chooser: Option<Chooser>,
    /// Chiavi del progetto per «Scegli citazione».
    citation_keys: Vec<latex_tools::CitationEntry>,
    /// Voce BibTeX in costruzione (campi richiesti uno alla volta).
    bib_wizard: Option<latex_tools::BibWizardDraft>,
    /// Macro: registrazione in corso e passi (ultima registrazione caricata).
    macro_recording: bool,
    macro_steps: Vec<MacroStep>,
    /// Ultimo mtime/len visto per il follow file (per tab).
    follow_mtimes: HashMap<TabId, (SystemTime, u64)>,
    /// Tab di sessione differiti (`file/defer_session_tabs`): il documento
    /// viene letto dal disco solo alla prima attivazione.
    deferred_tabs: HashMap<TabId, PathBuf>,
    /// Ultimo autobackup periodico (`file/autobackup_enabled`).
    last_autobackup: Option<Instant>,
    /// Voci modificabili dall'editor scorciatoie e bersaglio in corso.
    shortcut_targets: Vec<(String, String)>,
    shortcut_edit_target: Option<String>,
    /// Obiettivo di scrittura in parole (0 = nessuno).
    writing_goal: usize,
    replace_open: bool,
    replace_text: String,
    info: Option<(String, String)>,
    status: String,
    model: Model,
    documents: HashMap<TabId, Editor>,
    doc_stats: HashMap<TabId, (u64, u64)>,
    icon_handles: HashMap<String, image::Handle>,
    icon_handles_plain: HashMap<String, image::Handle>,
    palette_open: bool,
    palette_query: String,
    palette_selection: usize,
    confirm_close: Option<TabId>,
    /// «Ricarica dal disco» con modifiche non salvate: chiede conferma.
    confirm_reload: bool,
    find_open: bool,
    find_query: String,
    find_matches: Vec<(u64, u64)>,
    find_index: usize,
    /// Opzioni Trova (default NotePadPQ: wrap attivo, resto spento).
    find_regex: bool,
    find_case_sensitive: bool,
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
    settings: AppSettings,
    settings_open: bool,
    settings_tab: usize,
    /// Overlay «Personalizza barra degli strumenti…».
    customize_toolbar_open: bool,
    toolbar_customize_query: String,
    /// Testo della barra di ricerca rapida (non persistito).
    quick_search_query: String,
    /// Modalità senza distrazioni: nasconde barre e pannelli senza toccare
    /// le impostazioni di visibilità (così l'uscita li ripristina).
    focus_mode: bool,
    git_cache: HashMap<TabId, GitCache>,
    git_last_run: Option<Instant>,
    panels: Panels,
    /// Vista divisa (secondo editor) e pannello di ogni tab (0 = principale).
    split: Option<SplitView>,
    panel_of: HashMap<TabId, usize>,
    file_browser_root: PathBuf,
    file_browser_entries: Vec<FileEntry>,
    expanded_dirs: HashSet<PathBuf>,
    outline_cache: HashMap<TabId, OutlineCache>,
    outline_drag: Option<OutlineDrag>,
    tab_drag: Option<TabDrag>,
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
    /// Tab con un rendering PDF in volo (anti-spawn multipli).
    pdf_pending: HashSet<TabId>,
    pdf_views: HashMap<TabId, (usize, f32)>,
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
    /// Righe correnti in `build_output` (tetto `build/output_max_lines`).
    build_output_lines: usize,
    /// Il log di compilazione insegue la coda durante lo streaming,
    /// finché l'utente non scorre su a leggere le righe vecchie.
    build_log_follow: bool,
    /// Cache dei menu per ciclo di update (vedi `menus()`).
    menus_generation: u64,
    menus_cache: RefCell<Option<(u64, Arc<Vec<menu::Menu>>)>>,
    /// Cache radice→PDF per tab: evita resolve_project_root (letture FS)
    /// a ogni frame; chiave (documento, mtime su disco).
    pdf_root_cache: RefCell<Option<(PathBuf, u128, Option<PathBuf>)>>,
    /// Cache risoluzione profilo build per la vista Build:
    /// (tab, revisione, mtime documento, nome, ha_run, ha_compile, ha_build).
    build_profile_cache: RefCell<BuildProfileCache>,
    /// Cache quickfix diagnostiche: (file, riga, codice, sorgente, mtime file).
    quickfix_cache: QuickfixCache,
    build_diagnostics: Vec<Diagnostic>,
    build_running: bool,
    /// Profilo usato dall'ultima build (per il parser degli errori).
    build_profile_used: Option<BuildProfile>,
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
    lsp_completions: Vec<CompletionItem>,
    completion_open: bool,
    /// Voci del popup locale (motore `completion.rs`); vuote se il popup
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
    /// Parole hunspell non riconosciute (squiggle ortografici).
    spell_words: Vec<String>,
    /// Parole ignorate in sessione («Ignora tutto» dal menu contestuale).
    spell_ignored: std::collections::HashSet<String>,
    /// Ultima posizione nota del mouse (per ancorare i menu popup).
    pointer_pos: (f32, f32),
    /// Menu popup contestuale generico aperto.
    popup_menu: Option<PopupMenu>,
    /// Target delle operazioni da prompt del file browser (crea/rinomina).
    file_op_target: Option<PathBuf>,
    /// Immagine dagli appunti in attesa del nome file (smart-paste LaTeX).
    pending_clipboard_image: Option<(u32, u32, Vec<u8>)>,
    /// PDF generato per l'«Anteprima di stampa» della scheda indicata.
    print_preview: Option<(TabId, PathBuf)>,
    /// Azioni rapide LSP dell'ultimo controllo (popup di scelta).
    lsp_code_actions: Vec<oxi_lsp::LspCodeAction>,
    /// Simboli workspace LSP fusi nel «Vai a…» per la query corrente.
    goto_lsp_symbols: Vec<GotoTarget>,
    goto_lsp_generation: u64,
    /// mtime di `settings.toml` all'ultimo caricamento (reload a mano).
    settings_mtime: Option<std::time::SystemTime>,
    /// Istantanea della scheda Git: `(root, voci, branca corrente)`.
    git_tab_snapshot: Option<(PathBuf, Vec<gitview::RepoEntry>, Option<String>)>,
    /// Dialogo Imposta pagina aperto con bozze correnti.
    page_setup_open: bool,
    page_paper_draft: String,
    page_margins_draft: [String; 4],
    page_landscape_draft: bool,
    /// Dialogo Stampa aperto.
    print_open: bool,
    /// Etichetta stampante predefinita rilevata all'apertura dei dialoghi.
    page_printer: String,
    /// Zoom del pannello laterale/inferiore a tutto campo.
    panel_zoom: bool,
    /// Toast corrente: `(testo, mostrato il, azione)`.
    toast: Option<(String, Instant, Option<Box<Msg>>)>,
    /// Pagina di benvenuto al primissimo avvio (prima di ogni scheda).
    welcome: bool,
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
    /// Cache indice LaTeX per il completamento (tab, revisione, build).
    completion_latex_cache: Option<(TabId, u64, Instant, Arc<LatexIndex>)>,
    /// Cache parole documento (tab, revisione).
    completion_words_cache: Option<(TabId, u64, Vec<String>)>,
    completion_word_counts_cache: WordCountsCache,
    terminal_input: String,
    /// Cartella fissata da «Apri terminale qui»: i comandi girano lì
    /// anche cambiando tab (come il widget terminale di NotePadPQ).
    terminal_dir: Option<PathBuf>,
    context_menu: Option<EditorContextMenu>,
    tab_context: Option<TabId>,
    color_picker: Option<ColorPickerState>,
    regex_tester: Option<RegexTesterState>,
    /// Editor temi: campi UI del tema in modifica (vedi
    /// `THEME_UI_KEYS` in `themes.rs` via `theme_editor_overlay`).
    th_editor_open: bool,
    th_name: String,
    th_fields: Vec<String>,
    /// Dialogo impostazioni LanguageTool (campi bozza).
    lt_open: bool,
    ai_open: bool,
    ai_endpoint: String,
    ai_model: String,
    ai_key_draft: String,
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
    terminal_running: bool,
    terminal_focused: bool,
    terminal_session: Option<TerminalSession>,
    terminal_pty_active: bool,
    plugins: BuiltinRegistry,
    external_plugins: Vec<ExternalPlugin>,
    plugin_note: String,
    plugin_output: String,
    /// Valori correnti dei widget dei pannelli plugin dichiarativi:
    /// chiave (plugin, pannello, widget).
    plugin_panel_inputs: HashMap<(String, String, String), String>,
    plugin_panel_checks: HashMap<(String, String, String), bool>,
    pending_plugin: Option<PendingPlugin>,
    pending_compare: Option<(String, String)>,
    plugin_password: String,
    editor_keyboard: bool,
    resizing: Option<ResizeKind>,
    window_size: (f32, f32),
    pending_window_close: Option<iced::window::Id>,
    pending_quit: bool,
    /// Generazione del ricalcolo differito di outline/anteprima: un tasto
    /// nuovo invalida il timer precedente.
    panel_refresh_generation: u64,
    /// Release trovata da «Controlla aggiornamenti» in attesa di conferma:
    /// `(tag, url asset, dimensione attesa, url .sha256 opzionale)`.
    pending_update: Option<(String, String, usize, Option<String>)>,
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

fn document_text(state: &State, path: &Path) -> String {
    active_path(state)
        .filter(|active| active == path)
        .and_then(|_| {
            state
                .active_editor()
                .map(|editor| editor.text().to_string())
        })
        .or_else(|| fs::read_to_string(path).ok())
        .unwrap_or_default()
}

/// Profilo che compilerebbe `path`, considerando override, progetto e
/// `% !TeX program` sul root LaTeX.
fn resolve_document_profile(
    store: &ProfileStore,
    settings: &AppSettings,
    path: &Path,
    text: &str,
) -> Option<(String, BuildProfile)> {
    let project = project_profiles(path);
    let mut name = store.profile_for_file(path, &project)?;
    let extension = profile_extension(path);
    if matches!(extension.as_str(), ".tex" | ".ltx" | ".latex") && settings.respect_magic_program()
    {
        let root = resolve_project_root(path, Some(text));
        let mut program = oxi_latex_project::detect_latex_program(Some(text));
        if program.is_none() && root != path {
            program = fs::read_to_string(&root)
                .ok()
                .and_then(|source| oxi_latex_project::detect_latex_program(Some(&source)));
        }
        // Senza magic comment: un preambolo con fontspec compilerebbe
        // solo con XeLaTeX/LuaLaTeX (pdfLaTeX: errore fatale). Vale
        // anche per il file radice quando il documento attivo è incluso.
        if program.is_none()
            && (oxi_latex_project::document_needs_unicode_engine(text)
                || (root != path
                    && fs::read_to_string(&root).is_ok_and(|source| {
                        oxi_latex_project::document_needs_unicode_engine(&source)
                    })))
        {
            program = Some("xelatex".to_string());
        }
        if let Some(program) = program
            && let Some(magic) = store.profile_for_program(&program, &project)
        {
            name = magic;
        }
    }
    let profile = store.resolve_profile(&name, &project)?.clone();
    Some((name, profile))
}

/// Nome del profilo attivo per il documento corrente (usato da menu e
/// pannello Build).
fn active_profile_name(state: &State) -> Option<String> {
    let path = active_path(state)?;
    let text = document_text(state, &path);
    resolve_document_profile(&state.profile_store, &state.settings, &path, &text)
        .map(|(name, _)| name)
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
    let (profile_name, mut profile) =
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
    let output_dir = if profile.output_directory.trim().is_empty() {
        None
    } else {
        let expanded = oxi_build::expand_vars(&profile.output_directory, &base_context);
        let path = PathBuf::from(expanded);
        Some(if path.is_absolute() {
            path
        } else {
            dir.join(path)
        })
    };
    // Ramdisk (come NotePadPQ): i comandi scrivono su tmpfs via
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
            // Come NotePadPQ: il segnale bibliografico si cerca nel
            // buffer corrente, nel root e nei file inclusi (un
            // `\usepackage{biblatex}` in un capitolo incluso conta).
            let mut texts = vec![text.clone()];
            if let Ok(root_text) = fs::read_to_string(&root) {
                texts.push(root_text);
            }
            for included in collect_included_files(&root, 8).into_iter().take(16) {
                if included == root {
                    continue;
                }
                if let Ok(content) = fs::read_to_string(&included) {
                    texts.push(content.chars().take(1_000_000).collect());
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
    // Pipeline (come NotePadPQ): sostituisce il comando singolo e viene
    // eseguita passo per passo nel runner; `stop_on_error` interrompe.
    let pipeline: Vec<(LaunchCommand, bool)> = profile
        .pipeline
        .iter()
        .filter(|step| !step.cmd.trim().is_empty())
        .map(|step| {
            (
                launch_command(step.cmd.trim(), &context, latex, cfg!(windows)),
                step.stop_on_error,
            )
        })
        .collect();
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
    if let Some(backend) = bib_backend {
        env.push(("OXIPAD_BIB_BACKEND".to_string(), backend.clone()));
        env.push(("NOTEPADPQ_BIB_BACKEND".to_string(), backend));
    }
    let aux_base = match &effective_output_dir {
        Some(out_dir) => match root.file_stem() {
            Some(stem) => out_dir.join(stem),
            None => out_dir.clone(),
        },
        None => aux::auxiliary_base(&root),
    };
    let aux_tools =
        if latex && action == BuildAction::Build && state.settings.latex_auxiliary_auto() {
            oxi_build::diagnostics::detect_latex_auxiliary_tools(&text)
        } else {
            Vec::new()
        };
    Ok(PreparedBuild {
        pre_hook: hook(&profile.pre_hook),
        post_hook: hook(&profile.post_hook),
        profile,
        profile_name,
        dir,
        base: aux_base,
        plan,
        pipeline,
        ramdisk_copy,
        env,
        aux_tools,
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

fn plain_icon(bytes: &[u8]) -> Option<image::Handle> {
    let image = image_crate::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = image.dimensions();
    Some(image::Handle::from_rgba(width, height, image.into_raw()))
}

fn light_icon(bytes: &[u8]) -> Option<image::Handle> {
    let image = image_crate::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = image.dimensions();
    let mut pixels = image.into_raw();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        if pixel[3] > 0 {
            pixel[0] = 0xd0;
            pixel[1] = 0xd4;
            pixel[2] = 0xdc;
        }
    }
    Some(image::Handle::from_rgba(width, height, pixels))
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
    out: &mut Vec<FileEntry>,
) {
    if depth > 6 {
        return;
    }
    let Ok(read) = fs::read_dir(directory) else {
        return;
    };
    let mut entries: Vec<FileEntry> = read
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_dir = path.is_dir();
            if is_dir && BROWSER_SKIP.contains(&name.as_str()) {
                return None;
            }
            let canonical = if is_dir {
                None
            } else {
                path.canonicalize().ok()
            };
            Some(FileEntry {
                path,
                name,
                is_dir,
                depth,
                canonical,
            })
        })
        .collect();
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    for entry in entries {
        let expand = entry.is_dir && expanded.contains(&entry.path);
        out.push(entry.clone());
        if expand {
            collect_browser_entries(&entry.path, depth + 1, expanded, out);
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

impl State {
    fn new() -> (Self, Task<Msg>) {
        // Primo avvio vero: nessun file impostazioni, nessun legacy 2.x
        // importabile, nessuna sessione salvata → pagina di benvenuto.
        let first_run = !paths::settings_path().is_file()
            && paths::legacy_settings_path().is_none_or(|p| !p.is_file())
            && !paths::session_path().is_file();
        let settings = AppSettings::load();
        let workspace = if settings.restore_session() {
            Workspace::load_or_default(paths::session_path()).ok()
        } else {
            None
        };
        let paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
        let (mut state, task) = Self::create(settings, workspace, paths, true);
        if first_run && std::env::args_os().len() <= 1 {
            state.welcome = true;
        }
        (state, task)
    }

    /// Stato iniziale da impostazioni, sessione e file passati; separato da
    /// [`State::new`] perché i test non leggano argomenti e sessione reali.
    fn create(
        settings: AppSettings,
        workspace: Option<Workspace>,
        paths: Vec<PathBuf>,
        external_plugins: bool,
    ) -> (Self, Task<Msg>) {
        let initial_note = settings.note.clone();
        let focus_mode = settings.focus_mode();
        // Migrazione una tantum del vecchio `build/engine` verso un override
        // del profilo LaTeX: chi aveva scelto un motore continua a usarlo.
        let mut profile_store = ProfileStore::load(paths::config_dir().join("build_profiles.json"));
        migrate_build_engine(&mut profile_store, &settings);
        let mut panels = workspace
            .as_ref()
            .map_or_else(Panels::default, |w| w.panels);
        // La scheda 2 era «Anteprima» nel pannello inferiore: ora il pannello
        // è a destra, quindi una sessione vecchia torna alla scheda Build.
        if panels.bottom_tab == 2 {
            panels.bottom_tab = 0;
        }
        let formatter_settings = load_formatter_settings();
        let mut state = Self {
            open_top: None,
            open_path: Vec::new(),
            menu_hover: None,
            bar_hover: None,
            menu_scroll: HashMap::new(),
            menu_generation: 0,
            menu_hover_switch: false,
            tool_hover: None,
            popup: None,
            clock: usage::clock_text(chrono::Local::now()),
            usage: None,
            cpu_sample: None,
            goto_open: false,
            goto_query: String::new(),
            goto_anything_open: false,
            goto_anything_query: String::new(),
            goto_anything_selection: 0,
            goto_anything_all: Vec::new(),
            sort_dialog: false,
            sort_choice: SortChoice::default(),
            prompt: None,
            chooser: None,
            citation_keys: Vec::new(),
            bib_wizard: None,
            macro_recording: false,
            macro_steps: Vec::new(),
            follow_mtimes: HashMap::new(),
            deferred_tabs: HashMap::new(),
            last_autobackup: Some(Instant::now()),
            shortcut_targets: Vec::new(),
            shortcut_edit_target: None,
            writing_goal: 0,
            replace_open: false,
            replace_text: String::new(),
            info: None,
            status: "Ready".to_string(),
            model: Model::new(Options::default()),
            documents: HashMap::new(),
            doc_stats: HashMap::new(),
            palette_open: false,
            palette_query: String::new(),
            palette_selection: 0,
            confirm_close: None,
            confirm_reload: false,
            find_open: false,
            find_query: String::new(),
            find_matches: Vec::new(),
            find_index: 0,
            find_regex: false,
            find_case_sensitive: false,
            find_whole_word: false,
            find_wrap: true,
            find_in_selection: false,
            find_error: None,
            readonly: HashSet::new(),
            detections: HashMap::new(),
            encodings: HashMap::new(),
            bookmarks: HashMap::new(),
            settings,
            settings_open: false,
            settings_tab: 0,
            customize_toolbar_open: false,
            toolbar_customize_query: String::new(),
            quick_search_query: String::new(),
            focus_mode,
            git_cache: HashMap::new(),
            git_last_run: None,
            panels,
            split: None,
            panel_of: HashMap::new(),
            file_browser_root: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            file_browser_entries: Vec::new(),
            expanded_dirs: HashSet::new(),
            outline_cache: HashMap::new(),
            outline_drag: None,
            tab_drag: None,
            table_dialog: None,
            math_preview: None,
            math_cache: HashMap::new(),
            project_includes: HashSet::new(),
            markdown_cache: HashMap::new(),
            mermaid_cache: HashMap::new(),
            spreadsheet_cache: HashMap::new(),
            spreadsheet_imported: HashSet::new(),
            spreadsheet_sources: HashMap::new(),
            odt_sources: HashMap::new(),
            pending_odt_save: None,
            pending_spreadsheet_save: None,
            spreadsheet_selection: None,
            spreadsheet_cell: String::new(),
            pdf_previews: HashMap::new(),
            pdf_pending: HashSet::new(),
            pdf_window_generation: 0,
            pdf_page_text: "1".to_string(),
            pdf_views: HashMap::new(),
            search_query: String::new(),
            search_generation: 0,
            search_regex: false,
            search_whole_word: false,
            search_history: Vec::new(),
            search_filter: "*.py;*.txt;*.md;*.tex".to_string(),
            search_exclude: String::new(),
            search_case: false,
            search_results: Vec::new(),
            search_running: false,
            search_note: String::new(),
            clipboard_history: Vec::new(),
            search_replace: String::new(),
            search_replace_open: false,
            confirm_replace: false,
            p2_bench: None,
            build_output: String::new(),
            build_output_lines: 0,
            build_log_follow: true,
            menus_generation: 0,
            menus_cache: RefCell::new(None),
            pdf_root_cache: RefCell::new(None),
            build_profile_cache: RefCell::new(None),
            quickfix_cache: RefCell::new(std::collections::HashMap::new()),
            build_diagnostics: Vec::new(),
            build_running: false,
            build_profile_used: None,
            profile_store,
            profiles_ui: None,
            build_cancel: process::CancelHandle::new(),
            build_edit_generation: 0,
            preview_sync_generation: 0,
            project_watch: HashMap::new(),
            lsp_running: false,
            lsp_completions: Vec::new(),
            completion_open: false,
            completion_items: Vec::new(),
            completion_selected: 0,
            completion_replace_start: 0,
            completion_detected: None,
            snippet_stops: Vec::new(),
            snippet_stop_index: 0,
            calltip_text: String::new(),
            spell_words: Vec::new(),
            spell_ignored: std::collections::HashSet::new(),
            pointer_pos: (0.0, 0.0),
            popup_menu: None,
            file_op_target: None,
            pending_clipboard_image: None,
            print_preview: None,
            lsp_code_actions: Vec::new(),
            goto_lsp_symbols: Vec::new(),
            goto_lsp_generation: 0,
            settings_mtime: None,
            git_tab_snapshot: None,
            page_setup_open: false,
            page_paper_draft: "A4".to_string(),
            page_margins_draft: [
                "20".to_string(),
                "20".to_string(),
                "25".to_string(),
                "25".to_string(),
            ],
            page_landscape_draft: false,
            print_open: false,
            page_printer: String::new(),
            panel_zoom: false,
            toast: None,
            welcome: false,
            spell_diags: Vec::new(),
            spell_last_run: None,
            pending_update: None,
            editorconfig_cache: std::collections::HashMap::new(),
            refcheck_open: false,
            refcheck_items: Vec::new(),
            completion_suppressed_prefix: String::new(),
            cwl_model: None,
            cwl_model_root: None,
            completion_latex_cache: None,
            completion_words_cache: None,
            completion_word_counts_cache: None,
            terminal_input: String::new(),
            terminal_dir: None,
            context_menu: None,
            tab_context: None,
            color_picker: None,
            regex_tester: None,
            lt_open: false,
            ai_open: false,
            ai_endpoint: String::new(),
            ai_model: String::new(),
            ai_key_draft: String::new(),
            th_editor_open: false,
            th_name: String::new(),
            th_fields: vec![String::new(); 6],
            lt_endpoint: String::new(),
            lt_command: String::new(),
            lt_language: String::new(),
            lt_max_chars: String::new(),
            fmt_open: false,
            fmt_commands: formatter_commands_aligned(&formatter_settings),
            fmt_draft_on_save: formatter_settings.format_on_save,
            fmt_saved_on_save: formatter_settings.format_on_save,
            fmt_saved_commands: formatter_settings.commands.clone(),
            terminal_output: String::new(),
            terminal_running: false,
            terminal_focused: false,
            terminal_session: None,
            terminal_pty_active: false,
            plugins: BuiltinRegistry::new(),
            external_plugins: Vec::new(),
            plugin_note: String::new(),
            plugin_output: String::new(),
            plugin_panel_inputs: HashMap::new(),
            plugin_panel_checks: HashMap::new(),
            pending_plugin: None,
            pending_compare: None,
            plugin_password: String::new(),
            editor_keyboard: true,
            resizing: None,
            window_size: (1200.0, 800.0),
            pending_window_close: None,
            pending_quit: false,
            panel_refresh_generation: 0,
            icon_handles: icons::ENTRIES
                .iter()
                .filter_map(|(key, index)| {
                    light_icon(icons::FILES[*index]).map(|handle| ((*key).to_string(), handle))
                })
                .collect(),
            icon_handles_plain: icons::ENTRIES
                .iter()
                .filter_map(|(key, index)| {
                    plain_icon(icons::FILES[*index]).map(|handle| ((*key).to_string(), handle))
                })
                .collect(),
        };
        let from_cli_paths = !paths.is_empty();
        if paths.is_empty() {
            let mut restored = false;
            if let Some(workspace) = &workspace
                && !workspace.tabs.is_empty()
            {
                let files: Vec<PathBuf> = workspace
                    .tabs
                    .iter()
                    .map(|tab| tab.path.clone())
                    .filter(|path| path.is_file())
                    .collect();
                if !files.is_empty() {
                    let events = state.model.apply(Command::OpenPaths(files));
                    state.handle_events(events);
                    let snapshot = state.model.snapshot();
                    if let Some(tab) = snapshot.tabs.get(workspace.active) {
                        state.model.apply(Command::ActivateTab(tab.id));
                    }
                    state.status = "Sessione OxiPad ripristinata".to_string();
                    restored = true;
                }
            }
            if !restored {
                let session = load_default_session();
                if let Some(session) = &session {
                    let files: Vec<PathBuf> = session
                        .tabs
                        .iter()
                        .map(|tab| tab.path.clone())
                        .filter(|path| path.is_file())
                        .collect();
                    if !files.is_empty() {
                        let events = state.model.apply(Command::OpenPaths(files));
                        state.handle_events(events);
                        let snapshot = state.model.snapshot();
                        if let Some(tab) = snapshot.tabs.get(session.current_index as usize) {
                            state.model.apply(Command::ActivateTab(tab.id));
                        }
                        state.status = "Sessione 2.3.0 importata".to_string();
                    }
                }
            }
            if state.documents.is_empty() {
                state.model.apply(Command::NewUntitled);
                state.insert_empty_tab();
            }
        } else {
            let events = state.model.apply(Command::OpenPaths(paths));
            state.handle_events(events);
        }
        // Il differimento vale solo per i tab ripristinati dalla sessione
        // (non per quelli passati da CLI/test, che devono caricarsi subito).
        if !from_cli_paths && workspace.as_ref().is_some_and(|w| !w.tabs.is_empty()) {
            state.defer_restored_tabs();
        }
        state.restore_cursors(workspace.as_ref());
        state.restore_unsaved(workspace.as_ref());
        if state.panels.split_open && state.split.is_none() {
            let orientation = if state.panels.split_top_bottom {
                SplitOrientation::TopBottom
            } else {
                SplitOrientation::SideBySide
            };
            if !state.open_split(orientation) {
                state.panels.split_open = false;
            }
        }
        state.sync_file_browser_root();
        state.refresh_file_browser();
        state.refresh_outline();
        state.refresh_markdown();
        state.refresh_spreadsheet();
        if external_plugins {
            state.load_external_plugins();
        }
        if let Some(note) = initial_note {
            state.status = note;
        }
        if std::env::var_os("OXIPAD_P2_BENCH").is_some() {
            state.p2_bench = Some(P2Bench::new(300));
            let mut editor = p2_bench_editor();
            state.settings.apply(&mut editor);
            editor.set_keyboard_enabled(true);
            state.model.apply(Command::NewUntitled);
            let Some(tab) = state.model.snapshot().tabs.last().map(|tab| tab.id) else {
                state.status = "P2 benchmark: impossibile creare il tab".to_string();
                return (state, Task::none());
            };
            state
                .doc_stats
                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
            state.documents.insert(tab, editor);
            state.model.apply(Command::ActivateTab(tab));
            state.panels.left_open = false;
            state.panels.bottom_open = false;
            state.status = "P2 benchmark: attendere...".to_string();
            return (
                state,
                Task::perform(
                    async {
                        tokio::time::sleep(Duration::from_millis(16)).await;
                    },
                    |_| Msg::BenchTick,
                ),
            );
        }
        (state, Task::none())
    }

    fn icon_set(&self) -> &HashMap<String, image::Handle> {
        if self.settings.is_dark() {
            &self.icon_handles
        } else {
            &self.icon_handles_plain
        }
    }

    /// Differisce i tab ripristinati dalla sessione: rimuove i documenti
    /// già letti (eccetto quello attivo) così la memoria si libera finché
    /// il tab non viene attivato (`file/defer_session_tabs`, soglia
    /// `file/defer_tabs_threshold_mb`; 0 = differimento disattivo).
    fn defer_restored_tabs(&mut self) {
        if !self.settings.defer_session_tabs() {
            return;
        }
        let threshold = self.settings.defer_tabs_threshold_mb();
        if threshold <= 0 {
            return;
        }
        let limit = (threshold as u64).saturating_mul(1024 * 1024);
        let active = self.active();
        let snapshot = self.model.snapshot();
        for tab in snapshot.tabs.iter() {
            if Some(tab.id) == active {
                continue;
            }
            let Some(path) = &tab.path else { continue };
            let size = fs::metadata(path).map_or(0, |meta| meta.len());
            // Solo i file sopra la soglia si differiscono: quelli piccoli
            // restano caricati (ricaricarli costerebbe più del risparmio).
            if size >= limit {
                self.deferred_tabs.insert(tab.id, path.clone());
                self.documents.remove(&tab.id);
                self.doc_stats.remove(&tab.id);
            }
        }
    }

    /// Carica il documento di un tab differito, se presente.
    fn load_deferred_tab(&mut self, tab: TabId) {
        let Some(path) = self.deferred_tabs.remove(&tab) else {
            return;
        };
        if let Ok(mut editor) = Editor::open(&path) {
            self.settings.apply(&mut editor);
            self.doc_stats
                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
            self.documents.insert(tab, editor);
            self.follow_mtimes.remove(&tab);
        }
    }

    fn restore_unsaved(&mut self, workspace: Option<&Workspace>) {
        if !self.settings.restore_unsaved_buffers() {
            return;
        }
        let Some(workspace) = workspace else { return };
        for buffer in &workspace.unsaved {
            let target = buffer.path.as_ref().and_then(|path| {
                self.model
                    .snapshot()
                    .tabs
                    .iter()
                    .find(|tab| tab.path.as_ref() == Some(path))
                    .map(|tab| tab.id)
            });
            let tab = if let Some(tab) = target {
                tab
            } else {
                self.model.apply(Command::NewUntitled);
                let Some(tab) = self.model.snapshot().tabs.last().map(|tab| tab.id) else {
                    continue;
                };
                tab
            };
            let mut editor = Editor::from_text(&buffer.content);
            if let Some(path) = &buffer.path {
                editor.set_highlight_mode(HighlightMode::for_path(path));
            }
            self.settings.apply(&mut editor);
            editor.set_keyboard_enabled(self.editor_keyboard);
            let line = u64::from(buffer.line.saturating_sub(1));
            let column = u64::from(buffer.col.saturating_sub(1));
            editor.set_selection(Selection::caret(editor.offset_for(line, column)));
            self.doc_stats
                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
            self.documents.insert(tab, editor);
            if let Some(source) = &buffer.spreadsheet_source {
                self.spreadsheet_sources.insert(tab, source.clone());
                self.spreadsheet_imported.insert(tab);
            }
            if let Some(source) = &buffer.odt_source {
                self.odt_sources.insert(tab, source.clone());
            }
            self.model.apply(Command::SetModified {
                tab,
                modified: true,
            });
        }
    }

    fn sync_file_browser_root(&mut self) {
        if !self.settings.follow_active_file() {
            return;
        }
        if let Some(path) = active_path(self) {
            self.file_browser_root = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .map(Path::to_path_buf)
                .or_else(|| std::env::current_dir().ok())
                .unwrap_or_else(|| PathBuf::from("."));
        }
    }

    fn refresh_file_browser(&mut self) {
        let mut entries = Vec::new();
        collect_browser_entries(
            &self.file_browser_root,
            0,
            &self.expanded_dirs,
            &mut entries,
        );
        self.file_browser_entries = entries;
    }

    fn load_external_plugins(&mut self) {
        let dir = paths::plugins_dir();
        let Ok(verifier) = Verifier::official() else {
            self.plugin_note = "Plugin esterni: chiave pubblica non configurata".to_string();
            return;
        };
        let Ok(entries) = fs::read_dir(&dir) else {
            self.plugin_note = format!("Plugin esterni: {} non accessibile", dir.display());
            return;
        };
        let mut loaded = 0usize;
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            match PluginBundle::load(&path, &verifier).and_then(|bundle| {
                // ABI 2: sandbox = directory corrente all'avvio;
                // rete spenta di default (http_get richiede opt-in host).
                let limits = oxi_plugin::HostLimits {
                    sandbox_root: std::env::current_dir().ok(),
                    allow_network: false,
                    ..Default::default()
                };
                Ok((
                    bundle.manifest.clone(),
                    PluginRuntime::with_limits(bundle.manifest.clone(), &bundle.wasm, limits)?,
                ))
            }) {
                Ok((manifest, runtime)) => {
                    loaded += 1;
                    self.external_plugins
                        .push(ExternalPlugin { manifest, runtime });
                }
                Err(error) => {
                    self.plugin_output = format!("{}: {error}", path.display());
                }
            }
        }
        self.plugin_note = format!("Plugin esterni firmati: {loaded} in {}", dir.display());
    }

    /// Titolo e `takes_selection` del comando di un plugin.
    fn plugin_command_info(&self, plugin: &str, command: &str) -> Option<(String, bool)> {
        let manifest = self
            .plugins
            .find(plugin)
            .map(|builtin| builtin.manifest())
            .or_else(|| {
                self.external_plugins
                    .iter()
                    .find(|entry| entry.manifest.id == plugin)
                    .map(|entry| &entry.manifest)
            })?;
        manifest
            .commands
            .iter()
            .find(|entry| entry.id == command)
            .map(|entry| (entry.title.clone(), entry.takes_selection))
    }

    /// Argomenti comuni ai plugin: testo selezionato, cartella di lavoro e
    /// percorso del documento (serve ai formattatori per scegliere il parser).
    fn plugin_args(&self, text: &str) -> serde_json::Value {
        let document = active_path(self);
        let directory = document
            .as_ref()
            .and_then(|path| path.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| self.file_browser_root.clone());
        serde_json::json!({
            "text": text,
            "directory": directory.to_string_lossy(),
            "path": document.map(|path| path.to_string_lossy().into_owned()),
        })
    }

    fn run_plugin(
        &mut self,
        plugin: &str,
        command: &str,
        text: &str,
        params: Option<serde_json::Value>,
    ) -> Result<PluginResult, String> {
        let mut args = self.plugin_args(text);
        if let Some(params) = params
            && let Some(object) = args.as_object_mut()
        {
            object.insert("params".to_string(), params);
        }
        if plugin == "oxipad.ai"
            && let Some(object) = args.as_object_mut()
        {
            object.insert(
                "ai_endpoint".to_string(),
                serde_json::Value::String(self.settings.ai_endpoint()),
            );
            object.insert(
                "ai_model".to_string(),
                serde_json::Value::String(self.settings.ai_model()),
            );
            object.insert(
                "ai_api_key".to_string(),
                serde_json::Value::String(self.settings.ai_api_key()),
            );
        }
        if plugin == "oxipad.languagetool"
            && let Some(object) = args.as_object_mut()
        {
            object.insert(
                "languagetool_endpoint".to_string(),
                serde_json::Value::String(self.settings.languagetool_endpoint()),
            );
            object.insert(
                "languagetool_language".to_string(),
                serde_json::Value::String(self.settings.languagetool_language()),
            );
            object.insert(
                "languagetool_max_chars".to_string(),
                serde_json::json!(self.settings.languagetool_max_chars()),
            );
            object.insert(
                "languagetool_command".to_string(),
                serde_json::Value::String(self.settings.languagetool_command()),
            );
            object.insert(
                "languagetool_enabled".to_string(),
                serde_json::json!(self.settings.languagetool_enabled()),
            );
            object.insert(
                "languagetool_auto_start".to_string(),
                serde_json::json!(self.settings.languagetool_auto_start()),
            );
        }
        if plugin == "oxipad.formatter"
            && let Some(object) = args.as_object_mut()
        {
            // Senza language/command il builtin rispondeva sempre
            // "comando non configurato": stessa logica del
            // format-on-save (format_saved_text).
            let mode = self
                .active_editor()
                .map_or(HighlightMode::Plain, |editor| editor.highlight_mode());
            let path = active_path(self).unwrap_or_default();
            let language = formatter_language(&mode, &path).unwrap_or_default();
            let command = if matches!(language.as_str(), "json" | "xml") {
                String::new()
            } else {
                self.fmt_saved_commands
                    .get(&language)
                    .filter(|command| !command.trim().is_empty())
                    .cloned()
                    .unwrap_or_else(|| default_formatter_command(&language).to_string())
            };
            object.insert("language".to_string(), serde_json::Value::String(language));
            object.insert(
                "formatter_command".to_string(),
                serde_json::Value::String(command),
            );
        }
        let value = if let Some(builtin) = self.plugins.find(plugin) {
            builtin.call(command, &args)
        } else if let Some(external) = self
            .external_plugins
            .iter()
            .find(|entry| entry.manifest.id == plugin)
        {
            external.runtime.call(command, args).map(|call| call.result)
        } else {
            return Err(format!("plugin sconosciuto: {plugin}"));
        };
        let value = value.map_err(|error| error.to_string())?;
        if let Some(replacement) = value.get("replacement").and_then(serde_json::Value::as_str) {
            return Ok(PluginResult::Replacement(replacement.to_string()));
        }
        value
            .get("output")
            .and_then(serde_json::Value::as_str)
            .map(|output| PluginResult::Output(output.to_string()))
            .ok_or_else(|| "il plugin non ha restituito né `replacement` né `output`".to_string())
    }

    fn remember_clipboard(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.clipboard_history.retain(|entry| entry != text);
        self.clipboard_history.insert(0, text.to_string());
        self.clipboard_history.truncate(30);
    }

    fn copy_selection(&mut self, cut: bool) -> Task<Msg> {
        let Some(tab) = self.active() else {
            return Task::none();
        };
        let text = self
            .documents
            .get(&tab)
            .map(|editor| editor.selected_text().to_string())
            .unwrap_or_default();
        if text.is_empty() {
            self.status = "Nessuna selezione".to_string();
            return Task::none();
        }
        self.remember_clipboard(&text);
        if cut
            && let Some(editor) = self.documents.get_mut(&tab)
            && editor.insert("")
        {
            self.doc_stats
                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
            self.model.apply(Command::SetModified {
                tab,
                modified: true,
            });
        }
        iced::clipboard::write(text)
    }

    fn paste_clipboard(&mut self, text: &str) {
        self.remember_clipboard(text);
        let Some(tab) = self.active() else { return };
        let Some(editor) = self.documents.get_mut(&tab) else {
            return;
        };
        // Smart-paste Markdown come upstream: URL incollato su selezione
        // diventa un link; URL immagine senza selezione diventa `![](url)`.
        let smart: Option<String> = if editor.highlight_mode() == HighlightMode::Markdown {
            let value = text.trim();
            let selected = editor.selected_text();
            if !selected.is_empty() && is_simple_url(value) {
                Some(if value.contains(')') {
                    format!("[{selected}](<{value}>)")
                } else {
                    format!("[{selected}]({value})")
                })
            } else if selected.is_empty() && is_image_url_simple(value) {
                Some(format!("![]({value})"))
            } else {
                None
            }
        } else {
            None
        };
        let inserted = if let Some(smart) = smart {
            smart
        } else if self.settings.auto_indent_paste() && text.contains('\n') {
            let caret = editor.cursor().0 as usize;
            reindent_paste(editor.text(), caret, text)
        } else {
            text.to_string()
        };
        if editor.insert(&inserted) {
            self.doc_stats
                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
            self.model.apply(Command::SetModified {
                tab,
                modified: true,
            });
        }
    }

    fn replace_active_selection(&mut self, replacement: &str) -> Result<(), String> {
        let Some(tab) = self.active() else {
            return Err("nessun documento attivo".to_string());
        };
        let Some(editor) = self.documents.get_mut(&tab) else {
            return Err("nessun documento attivo".to_string());
        };
        if !editor.insert(replacement) {
            return Err("sostituzione non applicata".to_string());
        }
        self.doc_stats
            .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
        self.model.apply(Command::SetModified {
            tab,
            modified: true,
        });
        if self.panels.left_open && self.panels.left_tab == 1 {
            self.refresh_outline();
        }
        Ok(())
    }

    fn apply_plugin_command(
        &mut self,
        plugin: &str,
        command: &str,
        text: String,
        params: Option<serde_json::Value>,
    ) -> Result<(String, Option<String>), String> {
        let title = self
            .plugin_command_info(plugin, command)
            .map_or_else(|| format!("{plugin}: {command}"), |(title, _)| title);
        match self.run_plugin(plugin, command, &text, params)? {
            PluginResult::Replacement(replacement) => {
                self.replace_active_selection(&replacement)?;
                Ok((format!("{title}: applicato"), None))
            }
            PluginResult::Output(output) => {
                let summary = format!("{title}: completato");
                self.info = Some((title, output.clone()));
                Ok((summary, Some(output)))
            }
        }
    }

    fn refresh_markdown(&mut self) {
        let Some(tab) = self.active() else { return };
        let Some(editor) = self.documents.get(&tab) else {
            return;
        };
        if self
            .markdown_cache
            .get(&tab)
            .is_some_and(|cache| cache.revision == editor.revision())
        {
            return;
        }
        oxi_editor::bench::preview_refreshed();
        let extension = self
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|entry| entry.id == tab)
            .and_then(|entry| entry.path.as_ref())
            .and_then(|path| path.extension())
            .and_then(OsStr::to_str)
            .unwrap_or_default()
            .to_ascii_lowercase();
        let items = if matches!(extension.as_str(), "md" | "markdown") {
            markdown::parse(editor.text()).collect()
        } else {
            Vec::new()
        };
        if self.settings.preview_mermaid() {
            for item in &items {
                if let markdown::Item::CodeBlock {
                    language: Some(language),
                    code,
                    ..
                } = item
                    && language == "mermaid"
                    && !self.mermaid_cache.contains_key(code)
                    && let Ok(svg) = oxmaid::render(&if code.trim_start().starts_with("---") {
                        code.clone()
                    } else {
                        // Look classic: etichette come veri <text> SVG
                        // (il neo usa foreignObject HTML, invisibile a resvg).
                        format!("---\nconfig:\n  look: classic\n  theme: default\n---\n{code}")
                    })
                {
                    self.mermaid_cache.insert(
                        code.clone(),
                        iced::widget::svg::Handle::from_memory(svg.into_bytes()),
                    );
                }
            }
        }
        // Documento enorme: la vista ricca costruirebbe migliaia di
        // widget (RAM e frame alle stelle). Si mostra la sorgente con
        // l'editor virtualizzato (solo righe visibili).
        let source_editor = if markdown_use_source_fallback(editor.line_count(), items.len()) {
            Some(markdown_source_editor(editor.text()))
        } else {
            None
        };
        self.markdown_cache.insert(
            tab,
            MarkdownCache {
                revision: editor.revision(),
                items: if source_editor.is_some() {
                    Vec::new()
                } else {
                    items
                },
                source_editor,
            },
        );
    }

    fn commit_spreadsheet(&mut self) -> Result<(), String> {
        let Some(tab) = self.active() else {
            return Err("nessun documento attivo".to_string());
        };
        let Some((_, table)) = self.spreadsheet_cache.get(&tab).cloned() else {
            return Err("nessuna tabella attiva".to_string());
        };
        let text = table.to_delimited();
        let Some(editor) = self.documents.get_mut(&tab) else {
            return Err("nessun documento attivo".to_string());
        };
        let len = editor.text().len() as u64;
        editor.set_selection(Selection {
            anchor: oxi_editor::ByteOffset(0),
            head: oxi_editor::ByteOffset(len),
        });
        if !editor.insert(&text) {
            return Err("tabella non applicata".to_string());
        }
        let revision = editor.revision();
        self.doc_stats
            .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
        self.spreadsheet_cache.insert(tab, (revision, table));
        self.model.apply(Command::SetModified {
            tab,
            modified: true,
        });
        Ok(())
    }

    fn update_spreadsheet_table(&mut self, change: impl FnOnce(&mut Table)) {
        let Some(tab) = self.active() else { return };
        let Some((_, table)) = self.spreadsheet_cache.get_mut(&tab) else {
            return;
        };
        change(table);
        let _ = self.commit_spreadsheet();
    }

    fn refresh_spreadsheet(&mut self) {
        let Some(tab) = self.active() else { return };
        let Some(editor) = self.documents.get(&tab) else {
            return;
        };
        if self
            .spreadsheet_cache
            .get(&tab)
            .is_some_and(|(revision, _)| *revision == editor.revision())
        {
            return;
        }
        let extension = self
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|entry| entry.id == tab)
            .and_then(|entry| entry.path.as_ref())
            .and_then(|path| path.extension())
            .and_then(OsStr::to_str)
            .unwrap_or_default()
            .to_ascii_lowercase();
        let imported = self.spreadsheet_imported.contains(&tab);
        let table = if imported || matches!(extension.as_str(), "csv" | "tsv") {
            oxi_spreadsheet::parse(editor.text()).unwrap_or(Table {
                delimiter: ',',
                rows: Vec::new(),
            })
        } else {
            Table {
                delimiter: ',',
                rows: Vec::new(),
            }
        };
        self.spreadsheet_cache
            .insert(tab, (editor.revision(), table));
    }

    fn active_latex_sources(&self) -> Option<(Option<PathBuf>, String, Vec<PathBuf>)> {
        let tab = self.active()?;
        let editor = self.documents.get(&tab)?;
        if !matches!(editor.highlight_mode(), HighlightMode::Latex) {
            return None;
        }
        let path = self
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|entry| entry.id == tab)
            .and_then(|entry| entry.path.clone());
        let text = editor.text().to_string();
        let files = if let Some(path) = &path {
            let root = resolve_project_root(path, Some(&text));
            let mut files = collect_included_files(&root, 8);
            if files.is_empty() {
                files.push(path.clone());
            }
            files
        } else {
            Vec::new()
        };
        Some((path, text, files))
    }

    fn refresh_project_includes(&mut self) {
        self.project_includes.clear();
        let Some((_, _, files)) = self.active_latex_sources() else {
            return;
        };
        for file in files {
            if let Ok(canonical) = file.canonicalize() {
                self.project_includes.insert(canonical);
            }
        }
    }

    /// Programma il ricalcolo di outline e anteprima dopo una pausa di
    /// digitazione. Ogni chiamata invalida il timer precedente tramite la
    /// generazione; i percorsi non di digitazione continuano a usare i
    /// `refresh_*` immediati.
    fn schedule_panel_refresh(&mut self) -> Task<Msg> {
        let outline = self.panels.left_open && self.panels.left_tab == 1;
        if !outline && !self.panels.right_open {
            return Task::none();
        }
        self.panel_refresh_generation = self.panel_refresh_generation.wrapping_add(1);
        let generation = self.panel_refresh_generation;
        let delay = Duration::from_millis(self.settings.preview_delay_ms());
        Task::perform(
            async move {
                tokio::time::sleep(delay).await;
                generation
            },
            Msg::PanelsRefresh,
        )
    }

    /// Simboli dell'outline per un file non-LaTeX, dai preset
    /// Function List (utente in `config/function_list/`, inclusi
    /// come fallback). Lista vuota se nessun preset copre il file.
    fn preset_outline_items(&self, tab: TabId) -> Vec<OutlineItem> {
        let Some(path) = self
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|entry| entry.id == tab)
            .and_then(|entry| entry.path.clone())
        else {
            return Vec::new();
        };
        let Some(editor) = self.documents.get(&tab) else {
            return Vec::new();
        };
        let extension = path
            .extension()
            .and_then(std::ffi::OsStr::to_str)
            .unwrap_or_default();
        let presets = function_presets::all_presets(&paths::config_dir().join("function_list"));
        let Some(preset) = function_presets::preset_for_extension(
            &presets,
            extension,
            &self.settings.disabled_presets(),
        ) else {
            return Vec::new();
        };
        let hidden = self.settings.hidden_kinds();
        function_presets::preset_symbols(editor.text(), preset)
            .into_iter()
            .filter(|symbol| !hidden.get(&symbol.kind).copied().unwrap_or(false))
            .map(|symbol| OutlineItem {
                level: symbol.level,
                kind: symbol.kind,
                name: symbol.name,
                line: symbol.line as u64,
                file: path.clone(),
            })
            .collect()
    }

    fn refresh_outline(&mut self) {
        let Some(tab) = self.active() else { return };
        let revision = {
            let Some(editor) = self.documents.get(&tab) else {
                return;
            };
            editor.revision()
        };
        let filter_sig = function_list_filter_sig(&self.settings);
        if self
            .outline_cache
            .get(&tab)
            .is_some_and(|cache| cache.revision == revision && cache.filter_sig == filter_sig)
        {
            return;
        }
        oxi_editor::bench::outline_refreshed();
        if let Some(index) = self.completion_latex_index_fresh(tab) {
            // Stesso indice cachato di completion/diagnostica: niente
            // rebuild + riletture da disco a ogni tasto (gate 400 ms).
            self.project_includes.clear();
            for source in &index.sources {
                if let Some(path) = &source.path
                    && let Ok(canonical) = path.canonicalize()
                {
                    self.project_includes.insert(canonical);
                }
            }
            let hidden = self.settings.hidden_kinds();
            let latex_hidden = self.settings.latex_hidden_kinds();
            let fallback = active_path(self);
            let items = index
                .sections
                .iter()
                .filter(|section| {
                    !hidden.get(&section.kind).copied().unwrap_or(false)
                        && !latex_hidden.contains(&section.kind)
                })
                .map(|section| OutlineItem {
                    level: section.level,
                    kind: section.kind.clone(),
                    name: format!("{} {}", section.icon, section.name),
                    line: section.line as u64,
                    file: section
                        .file
                        .clone()
                        .or_else(|| fallback.clone())
                        .unwrap_or_default(),
                })
                .collect();
            self.outline_cache.insert(
                tab,
                OutlineCache {
                    revision,
                    filter_sig,
                    items,
                },
            );
            return;
        }
        self.project_includes.clear();
        // File non-LaTeX: simboli via preset Function List
        // per-linguaggio (inclusi + utente in config/function_list).
        let items = self.preset_outline_items(tab);
        self.outline_cache.insert(
            tab,
            OutlineCache {
                revision,
                filter_sig,
                items,
            },
        );
    }

    fn restore_cursors(&mut self, workspace: Option<&Workspace>) {
        let Some(workspace) = workspace else { return };
        let snapshot = self.model.snapshot();
        for tab in snapshot.tabs.iter() {
            let Some(path) = tab.path.as_ref() else {
                continue;
            };
            let Some(entry) = workspace.tabs.iter().find(|entry| entry.path == *path) else {
                continue;
            };
            if let Some(editor) = self.documents.get_mut(&tab.id) {
                let line = u64::from(entry.line.saturating_sub(1));
                let column = u64::from(entry.col.saturating_sub(1));
                editor.set_selection(Selection::caret(editor.offset_for(line, column)));
            }
        }
    }

    fn has_modified_documents(&self) -> bool {
        self.model
            .snapshot()
            .tabs
            .iter()
            .any(|tab| tab.modified && self.documents.contains_key(&tab.id))
    }

    fn open_path_at(&mut self, path: PathBuf, line: u64, column: u64) -> bool {
        let existing = self
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|tab| {
                tab.path
                    .as_deref()
                    .is_some_and(|open| same_file_path(open, &path))
            })
            .map(|tab| tab.id);
        let tab = if let Some(tab) = existing {
            self.model.apply(Command::ActivateTab(tab));
            Some(tab)
        } else if path.is_file() {
            let events = self.model.apply(Command::OpenPaths(vec![path.clone()]));
            self.handle_events(events);
            self.model
                .snapshot()
                .tabs
                .iter()
                .find(|tab| {
                    tab.path
                        .as_deref()
                        .is_some_and(|open| same_file_path(open, &path))
                })
                .map(|tab| tab.id)
        } else {
            None
        };
        if let Some(tab) = tab {
            self.load_deferred_tab(tab);
        }
        if let Some(tab) = tab
            && let Some(editor) = self.documents.get_mut(&tab)
        {
            let at = editor.offset_for(line.saturating_sub(1), column.saturating_sub(1));
            editor.set_selection(Selection::caret(at));
            return true;
        }
        false
    }

    fn refresh_open_documents(&mut self) {
        let snapshot = self.model.snapshot();
        let dirty: HashSet<PathBuf> = snapshot
            .tabs
            .iter()
            .filter(|tab| tab.modified)
            .filter_map(|tab| tab.path.clone())
            .collect();
        for tab in snapshot.tabs.iter() {
            let Some(path) = tab.path.clone() else {
                continue;
            };
            if dirty.contains(&path) {
                continue;
            }
            if let Ok(mut editor) = Editor::open(&path) {
                self.settings.apply(&mut editor);
                self.doc_stats
                    .insert(tab.id, (editor.line_count(), editor.buffer().len_bytes()));
                self.documents.insert(tab.id, editor);
            }
        }
        self.refresh_file_browser();
        self.refresh_outline();
        self.refresh_markdown();
    }

    fn save_workspace(&self) {
        if !self.settings.restore_session() {
            // Niente sessione stantia: un file vecchio non deve risorgere
            // quando il ripristino viene riabilitato.
            let path = paths::session_path();
            let _ = fs::remove_file(&path);
            return;
        }
        let _ = self.workspace_snapshot().save(paths::session_path());
    }

    /// Sessione corrente come dato serializzabile.
    fn workspace_snapshot(&self) -> Workspace {
        let snapshot = self.model.snapshot();
        let mut tabs = Vec::new();
        let mut active = 0usize;
        for tab in snapshot.tabs.iter() {
            let Some(path) = tab.path.clone() else {
                continue;
            };
            if Some(tab.id) == snapshot.active {
                active = tabs.len();
            }
            let (line, column) = self
                .documents
                .get(&tab.id)
                .map_or((0, 0), Editor::cursor_position);
            tabs.push(WorkspaceTab {
                path,
                line: (line + 1) as u32,
                col: (column + 1) as u32,
            });
        }
        let mut unsaved = Vec::new();
        for tab in snapshot
            .tabs
            .iter()
            .filter(|_| self.settings.restore_unsaved_buffers())
        {
            if !tab.modified && tab.path.is_some() {
                continue;
            }
            let Some(editor) = self.documents.get(&tab.id) else {
                continue;
            };
            let (line, column) = editor.cursor_position();
            unsaved.push(UnsavedContent {
                content: editor.text().to_string(),
                path: tab.path.clone(),
                spreadsheet_source: self.spreadsheet_sources.get(&tab.id).cloned(),
                odt_source: self.odt_sources.get(&tab.id).cloned(),
                line: (line + 1) as u32,
                col: (column + 1) as u32,
            });
        }
        Workspace {
            schema: WORKSPACE_SCHEMA,
            active,
            tabs,
            panels: self.panels,
            unsaved,
        }
    }

    /// Sostituisce lo stato corrente con una sessione salvata.
    fn load_workspace(&mut self, workspace: &Workspace) {
        let tabs: Vec<TabId> = self
            .model
            .snapshot()
            .tabs
            .iter()
            .map(|tab| tab.id)
            .collect();
        for tab in tabs {
            self.model.apply(Command::CloseTab {
                tab,
                unsaved: UnsavedPolicy::Discard,
            });
        }
        self.documents.clear();
        self.doc_stats.clear();
        self.pdf_previews.clear();
        self.pdf_views.clear();
        self.outline_cache.clear();
        self.markdown_cache.clear();
        self.spreadsheet_cache.clear();
        self.spreadsheet_sources.clear();
        self.spreadsheet_imported.clear();
        self.odt_sources.clear();
        self.encodings.clear();
        self.bookmarks.clear();
        self.panels = workspace.panels;
        let paths: Vec<PathBuf> = workspace.tabs.iter().map(|tab| tab.path.clone()).collect();
        if paths.is_empty() {
            self.model.apply(Command::NewUntitled);
            self.insert_empty_tab();
        } else {
            let events = self.model.apply(Command::OpenPaths(paths));
            self.handle_events(events);
        }
        if let Some(tab) = self
            .model
            .snapshot()
            .tabs
            .get(workspace.active)
            .map(|tab| tab.id)
        {
            self.model.apply(Command::ActivateTab(tab));
        }
        self.restore_cursors(Some(workspace));
        self.restore_unsaved(Some(workspace));
        self.refresh_outline();
        self.refresh_markdown();
        self.refresh_spreadsheet();
        self.sync_file_browser_root();
        self.refresh_file_browser();
        self.refresh_project_includes();
    }

    /// Calltip TeXstudio-like: firma del comando LaTeX sotto il cursore
    /// (da CWL o dizionario API) nella status bar, solo quando cambia.
    fn update_calltip(&mut self) {
        let Some(tab) = self.active() else { return };
        let doc_path = active_path(self);
        let Some(model) = self.ensure_cwl_model(doc_path.as_deref()) else {
            return;
        };
        // Niente clone dell'intero documento a ogni movimento: solo
        // la riga corrente, con borrow scoped dell'editor.
        let command = {
            let Some(editor) = self.documents.get(&tab) else {
                return;
            };
            if editor.highlight_mode() != HighlightMode::Latex {
                return;
            }
            let text = editor.text();
            let caret = (editor.selection().head.0 as usize).min(text.len());
            let line_start = text[..caret].rfind('\n').map_or(0, |nl| nl + 1);
            let line = &text[line_start..caret];
            match completion::detect_context(line) {
                Some(detected) => match &detected.detected {
                    completion::Detected::Brace { command }
                    | completion::Detected::Options { command } => Some(format!("\\{command}")),
                    completion::Detected::Word => {
                        let prefix = &detected.prefix;
                        (prefix.starts_with('\\') && prefix.len() > 1).then(|| prefix.clone())
                    }
                    _ => None,
                },
                None => None,
            }
        };
        let Some(command) = command else {
            return;
        };
        let tip = model
            .command(&command)
            .map(|entry| {
                if entry.description.is_empty() {
                    entry.signature.clone()
                } else {
                    format!("{} — {}", entry.signature, entry.description)
                }
            })
            .or_else(|| {
                completion_data::API_TERMS
                    .iter()
                    .find(|(name, _)| *name == "latex")
                    .and_then(|(_, terms)| terms.iter().find(|term| term.starts_with(&command)))
                    .map(|term| {
                        let (_, doc) = term.split_once('\n').unwrap_or((term, ""));
                        let name = term
                            .split('\n')
                            .next()
                            .unwrap_or(term)
                            .rsplit_once('?')
                            .map_or(term.split('\n').next().unwrap_or(term), |(n, _)| n);
                        if doc.trim().is_empty() {
                            name.to_string()
                        } else {
                            format!("{name} — {}", doc.trim())
                        }
                    })
            });
        if let Some(tip) = tip
            && tip != self.calltip_text
        {
            self.calltip_text = tip.clone();
            self.status = tip;
        }
    }

    /// Diagnostiche inline per il documento attivo: riferimenti/citazioni
    /// non definiti, label duplicate (dall'indice) ed errori ortografici
    /// hunspell, come il checker di TeXstudio.
    fn update_editor_diagnostics(&mut self) {
        let Some(tab) = self.active() else { return };
        let Some(active_path) = active_path(self) else {
            return;
        };
        let same_file = |file: &Option<PathBuf>| match file {
            Some(path) => path
                .canonicalize()
                .ok()
                .zip(active_path.canonicalize().ok())
                .is_some_and(|(a, b)| a == b),
            None => false,
        };
        let mut diags: Vec<oxi_editor::Diagnostic> = Vec::new();
        let spell_enabled = self.settings.spell_check();
        if self
            .documents
            .get(&tab)
            .is_some_and(|editor| editor.highlight_mode() == HighlightMode::Latex)
            && let Some(index) = self.completion_latex_index(tab)
        {
            for item in &index.undefined {
                if same_file(&item.file) {
                    diags.push(oxi_editor::Diagnostic {
                        start: item.start as u64,
                        end: item.end as u64,
                        kind: oxi_editor::DiagKind::Error,
                    });
                }
            }
            for item in &index.duplicates {
                if same_file(&item.file) {
                    diags.push(oxi_editor::Diagnostic {
                        start: item.start as u64,
                        end: item.end as u64,
                        kind: oxi_editor::DiagKind::Warning,
                    });
                }
            }
            for item in &index.references {
                if item.kind == "citation"
                    && !index.bibtex_keys.contains(&item.key)
                    && same_file(&item.file)
                {
                    diags.push(oxi_editor::Diagnostic {
                        start: item.start as u64,
                        end: item.end as u64,
                        kind: oxi_editor::DiagKind::Warning,
                    });
                }
            }
        }
        if spell_enabled {
            // Scansione throttled (700 ms) e a passaggio singolo:
            // prima era un `find` sull'intero testo per ogni parola
            // hunspell a ogni refresh (O(parole x documento)).
            let due = self
                .spell_last_run
                .is_none_or(|last| last.elapsed() >= Duration::from_millis(700));
            if due {
                self.spell_last_run = Some(Instant::now());
                let wanted: std::collections::HashSet<&str> =
                    self.spell_words.iter().map(String::as_str).collect();
                let mut scanned: Vec<oxi_editor::Diagnostic> = Vec::new();
                if !wanted.is_empty()
                    && let Some(editor) = self.documents.get(&tab)
                {
                    let text = editor.text();
                    let mut token_start: Option<usize> = None;
                    let push_token =
                        |from: usize, to: usize, scanned: &mut Vec<oxi_editor::Diagnostic>| {
                            let (mut a, mut b) = (from, to);
                            while a < b && text.as_bytes()[a] == b'\'' {
                                a += 1;
                            }
                            while b > a && text.as_bytes()[b - 1] == b'\'' {
                                b -= 1;
                            }
                            if a < b && wanted.contains(&text[a..b]) && scanned.len() < 300 {
                                scanned.push(oxi_editor::Diagnostic {
                                    start: a as u64,
                                    end: b as u64,
                                    kind: oxi_editor::DiagKind::Warning,
                                });
                            }
                        };
                    for (index, ch) in text.char_indices() {
                        let word_char = ch.is_alphanumeric() || ch == '_' || ch == '\'';
                        match (word_char, token_start) {
                            (true, None) => token_start = Some(index),
                            (false, Some(from)) => {
                                push_token(from, index, &mut scanned);
                                token_start = None;
                                if scanned.len() >= 300 {
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    if let Some(from) = token_start
                        && scanned.len() < 300
                    {
                        push_token(from, text.len(), &mut scanned);
                    }
                }
                self.spell_diags = scanned;
            }
            diags.extend(self.spell_diags.iter().copied());
        } else {
            self.spell_diags.clear();
        }
        // Diagnostiche build/LSP del file attivo come squiggle: ancorate
        // per (riga, colonna) e ricalcolate sul testo corrente a ogni
        // update, quindi non derivano dopo le modifiche.
        if let Some(editor) = self.documents.get(&tab) {
            let text = editor.text().to_string();
            for diag in &self.build_diagnostics {
                let (Some(line), Some(file)) = (diag.line, &diag.file) else {
                    continue;
                };
                if !same_file(&Some(PathBuf::from(file))) {
                    continue;
                }
                let column = diag.column.unwrap_or(1);
                let start = editor
                    .offset_for(
                        (line.saturating_sub(1)) as u64,
                        column.saturating_sub(1) as u64,
                    )
                    .0 as usize;
                if start > text.len() {
                    continue;
                }
                let mut end = start;
                for ch in text[start..].chars() {
                    if ch.is_alphanumeric() || ch == '_' {
                        end += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if end == start {
                    end = (start + 1).min(text.len());
                }
                let kind = if diag.severity.eq_ignore_ascii_case("error") {
                    oxi_editor::DiagKind::Error
                } else if diag.severity.eq_ignore_ascii_case("warning") {
                    oxi_editor::DiagKind::Warning
                } else {
                    oxi_editor::DiagKind::Info
                };
                let candidate = oxi_editor::Diagnostic {
                    start: start as u64,
                    end: end as u64,
                    kind,
                };
                if !diags.contains(&candidate) {
                    diags.push(candidate);
                }
            }
        }
        if let Some(editor) = self.documents.get_mut(&tab) {
            editor.set_diagnostics(diags);
        }
    }

    /// Evidenzia la coppia (parentesi/ambiente) sotto il cursore.
    fn update_bracket_match(&mut self) {
        let Some(tab) = self.active() else { return };
        let ranges = {
            let Some(editor) = self.documents.get(&tab) else {
                return;
            };
            let text = editor.text();
            let caret = (editor.selection().head.0 as usize).min(text.len());
            let window_start = caret.saturating_sub(32);
            let window_end = (caret + 32).min(text.len());
            let window = &text[window_start..window_end];
            let near_pair = window
                .bytes()
                .any(|b| matches!(b, b'{' | b'}' | b'[' | b']' | b'(' | b')'))
                || window.contains("\\begin{")
                || window.contains("\\end{");
            if near_pair {
                oxi_editor::find_matching_pair(text, caret)
                    .map(|pair| {
                        pair.iter()
                            .map(|(start, stop)| (*start as u64, *stop as u64))
                            .collect()
                    })
                    .unwrap_or_default()
            } else {
                Vec::new()
            }
        };
        if let Some(editor) = self.documents.get_mut(&tab) {
            editor.set_match_highlights(ranges);
        }
    }

    /// Popola il checker riferimenti LaTeX (non definiti, duplicati,
    /// inutilizzati) dall'indice di progetto corrente.
    fn open_refcheck(&mut self) {
        let mut items: Vec<(String, String, Option<PathBuf>, u64)> = Vec::new();
        if let Some(tab) = self.active()
            && let Some(index) = self.completion_latex_index(tab)
        {
            for item in &index.undefined {
                items.push((
                    "Non definito".to_string(),
                    item.key.clone(),
                    item.file.clone(),
                    item.line as u64,
                ));
            }
            for item in &index.references {
                if item.kind == "citation" && !index.bibtex_keys.contains(&item.key) {
                    items.push((
                        "Citazione non definita".to_string(),
                        item.key.clone(),
                        item.file.clone(),
                        item.line as u64,
                    ));
                }
            }
            for item in &index.duplicates {
                items.push((
                    "Label duplicata".to_string(),
                    item.key.clone(),
                    item.file.clone(),
                    item.line as u64,
                ));
            }
            for item in &index.unused {
                items.push((
                    "Label inutilizzata".to_string(),
                    item.key.clone(),
                    item.file.clone(),
                    item.line as u64,
                ));
            }
        }
        self.refcheck_items = items;
        self.refcheck_open = true;
    }

    /// Registra l'uso di un candidato accettato (ranking upstream).
    fn track_candidate_usage(&mut self, candidate: &completion::Candidate) {
        match &self.completion_detected {
            Some(completion::Detected::Environment { .. }) => {
                self.settings.track_env_usage(&candidate.label);
            }
            Some(detected) => {
                if let Some(category) = completion::usage_category(detected) {
                    let value = if category == "cmd" {
                        completion::usage_command(&candidate.label).to_string()
                    } else {
                        candidate
                            .label
                            .split("  [")
                            .next()
                            .unwrap_or(&candidate.label)
                            .trim()
                            .to_string()
                    };
                    self.settings.track_completion_usage(category, &value);
                }
            }
            None => {}
        }
    }

    /// Attiva i tabstop di uno snippet appena inserito.
    fn activate_snippet_stops(&mut self, candidate: &completion::Candidate, insert_start: usize) {
        if candidate.tabstops.is_empty() {
            self.snippet_stops.clear();
            self.snippet_stop_index = 0;
            return;
        }
        self.snippet_stops = candidate
            .tabstops
            .iter()
            .map(|(at, len)| (insert_start + at, *len))
            .collect();
        self.snippet_stop_index = 0;
    }

    /// Seleziona il tabstop corrente (dopo Tab o all'inserimento).
    fn select_snippet_stop(&mut self) {
        let Some(tab) = self.active() else { return };
        let Some(&(start, len)) = self.snippet_stops.get(self.snippet_stop_index) else {
            return;
        };
        if let Some(editor) = self.documents.get_mut(&tab) {
            let total = editor.text().len();
            let start = start.min(total);
            let end = (start + len).min(total);
            editor.set_selection(Selection {
                anchor: ByteOffset(start as u64),
                head: ByteOffset(end as u64),
            });
        }
    }

    /// Chiude il popup di completamento locale; con `suppress` ricorda il
    /// prefisso corrente così il popup resta chiuso finché si digita lo
    /// stesso token (dismissal upstream).
    fn close_local_completion(&mut self, suppress: bool) {
        if suppress
            && self.completion_open
            && let Some(tab) = self.active()
            && let Some(editor) = self.documents.get(&tab)
        {
            let text = editor.text().to_string();
            let caret = (editor.selection().head.0 as usize).min(text.len());
            let line_start = text[..caret].rfind('\n').map_or(0, |nl| nl + 1);
            if let Some(detected) = completion::detect_context(&text[line_start..caret]) {
                self.completion_suppressed_prefix = detected.prefix;
            }
        }
        self.completion_open = false;
        self.completion_items.clear();
        self.completion_selected = 0;
    }

    /// Carica pigramente il modello CWL (builtin + utente + configurate +
    /// progetto) al primo contesto LaTeX, come upstream.
    fn ensure_cwl_model(&mut self, doc_path: Option<&Path>) -> Option<Arc<oxi_cwl::CwlModel>> {
        let root = doc_path.map(|path| {
            resolve_project_root(path, None)
                .parent()
                .map_or_else(|| path.to_path_buf(), Path::to_path_buf)
        });
        if self.cwl_model.is_some() && self.cwl_model_root == root {
            return self.cwl_model.clone();
        }
        let mut dirs: Vec<PathBuf> = vec![paths::config_dir().join("cwl")];
        dirs.extend(
            self.settings
                .cwl_directories()
                .into_iter()
                .map(PathBuf::from),
        );
        if let Some(root) = &root {
            dirs.push(root.clone());
            dirs.push(root.join(".cwl"));
            dirs.push(root.join("cwl"));
        }
        let model = Arc::new(oxi_cwl::load_model(&dirs));
        self.cwl_model = Some(model.clone());
        self.cwl_model_root = root;
        Some(model)
    }

    /// Indice LaTeX per il completamento, con cache per tab/revisione e
    /// throttle di 400 ms tra una ricostruzione e l'altra.
    fn completion_latex_index(&mut self, tab: TabId) -> Option<Arc<LatexIndex>> {
        self.completion_latex_index_inner(tab, false)
    }

    /// Come sopra, ma `force` ignora il gate temporale di 400 ms
    /// (l'outline è già debounced a monte dai PanelsRefresh).
    fn completion_latex_index_fresh(&mut self, tab: TabId) -> Option<Arc<LatexIndex>> {
        self.completion_latex_index_inner(tab, true)
    }

    fn completion_latex_index_inner(&mut self, tab: TabId, force: bool) -> Option<Arc<LatexIndex>> {
        let revision = self.documents.get(&tab)?.revision();
        if let Some((cached_tab, cached_revision, built_at, index)) = &self.completion_latex_cache
            && *cached_tab == tab
            && (*cached_revision == revision
                || (!force && built_at.elapsed() < Duration::from_millis(400)))
        {
            return Some(index.clone());
        }
        let (path, text, files) = self.active_latex_sources()?;
        let mut sources = Vec::new();
        let mut seen = HashSet::new();
        for file in files {
            let Ok(canonical) = file.canonicalize() else {
                continue;
            };
            if !seen.insert(canonical) {
                continue;
            }
            let is_current = path
                .as_ref()
                .and_then(|p| p.canonicalize().ok())
                .zip(file.canonicalize().ok())
                .is_some_and(|(a, b)| a == b);
            let content = if is_current {
                text.clone()
            } else {
                fs::read_to_string(&file).unwrap_or_default()
            };
            sources.push(IndexedSource::new(Some(file), content));
        }
        let index = Arc::new(LatexIndex::build(sources, path));
        self.completion_latex_cache = Some((tab, revision, Instant::now(), index.clone()));
        Some(index)
    }

    fn completion_document_word_counts(&mut self, tab: TabId) -> Arc<HashMap<String, u32>> {
        let Some(editor) = self.documents.get(&tab) else {
            return Arc::new(HashMap::new());
        };
        let revision = editor.revision();
        if let Some((cached_tab, cached_revision, counts)) = &self.completion_word_counts_cache
            && *cached_tab == tab
            && *cached_revision == revision
        {
            return Arc::clone(counts);
        }
        let counts = Arc::new(completion::extract_word_counts(editor.text()));
        self.completion_word_counts_cache = Some((tab, revision, Arc::clone(&counts)));
        counts
    }

    fn completion_document_words(&mut self, tab: TabId) -> Vec<String> {
        let Some(editor) = self.documents.get(&tab) else {
            return Vec::new();
        };
        let revision = editor.revision();
        if let Some((cached_tab, cached_revision, words)) = &self.completion_words_cache
            && *cached_tab == tab
            && *cached_revision == revision
        {
            return words.clone();
        }
        let words = completion::extract_words(editor.text());
        self.completion_words_cache = Some((tab, revision, words.clone()));
        words
    }

    fn completion_all_words(&mut self) -> Vec<String> {
        if !self.settings.autocomplete_flag("cross_tab") {
            return Vec::new();
        }
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let tabs: Vec<TabId> = self.model.snapshot().tabs.iter().map(|t| t.id).collect();
        for tab in tabs {
            for word in self.completion_document_words(tab) {
                if seen.insert(word.clone()) {
                    out.push(word);
                }
            }
        }
        out
    }

    /// Ricalcola il popup locale dal contesto corrente. `force` è il
    /// Ctrl+Spazio esplicito (soglia azzerata, suppression ignorata).
    fn refresh_local_completion(&mut self, force: bool) {
        if !self.settings.autocomplete_enabled() {
            self.close_local_completion(false);
            return;
        }
        let Some(tab) = self.active() else {
            self.close_local_completion(false);
            return;
        };
        let (caret, mode, read_only) = {
            let Some(editor) = self.documents.get(&tab) else {
                self.close_local_completion(false);
                return;
            };
            (
                (editor.selection().head.0 as usize).min(editor.text().len()),
                editor.highlight_mode(),
                editor.is_read_only(),
            )
        };
        if read_only {
            self.close_local_completion(false);
            return;
        }
        let is_latex = mode == HighlightMode::Latex;
        // Input indipendenti dal testo: prima (chiamate &mut self),
        // poi il borrow scoped dell'editor per i dati testuali —
        // niente clone dell'intero documento a ogni tasto.
        let doc_words = self.completion_document_words(tab);
        let all_words = self.completion_all_words();
        let latex_index = if is_latex {
            self.completion_latex_index(tab)
        } else {
            None
        };
        let packages: Vec<&str> = latex_index
            .as_ref()
            .map(|index| index.packages.iter().map(String::as_str).collect())
            .unwrap_or_default();
        let doc_path = active_path(self);
        let cwl = if is_latex {
            self.ensure_cwl_model(doc_path.as_deref())
        } else {
            None
        };
        let (blocked, detected, file_candidates, option_candidates, open_environments, line_start) = {
            let Some(editor) = self.documents.get(&tab) else {
                self.close_local_completion(false);
                return;
            };
            let text = editor.text();
            let blocked = is_latex && latex_completion_blocked(&text[..caret]);
            let line_start = text[..caret].rfind('\n').map_or(0, |nl| nl + 1);
            let detected = completion::detect_context(&text[line_start..caret]);
            let file_candidates = detected
                .as_ref()
                .map(|detected| completion_file_candidates(detected, doc_path.as_deref()))
                .unwrap_or_default();
            let option_candidates = detected
                .as_ref()
                .map(|detected| {
                    completion_option_candidates(
                        detected,
                        &packages,
                        cwl.as_deref(),
                        doc_path.as_deref(),
                        &text[caret..],
                    )
                })
                .unwrap_or_default();
            let open_environments = if is_latex {
                open_environments_before(&text[..caret])
            } else {
                Vec::new()
            };
            (
                blocked,
                detected,
                file_candidates,
                option_candidates,
                open_environments,
                line_start,
            )
        };
        if blocked {
            self.close_local_completion(false);
            return;
        }
        let Some(detected) = detected else {
            self.close_local_completion(false);
            return;
        };
        // Suppression da Esc: resta chiusa finché il prefisso continua
        // il token soppresso; un token nuovo la azzera.
        if !force && !self.completion_suppressed_prefix.is_empty() {
            if detected
                .prefix
                .starts_with(&self.completion_suppressed_prefix)
                && detected.prefix.len() >= self.completion_suppressed_prefix.len()
            {
                self.close_local_completion(false);
                return;
            }
            self.completion_suppressed_prefix.clear();
        }
        let threshold = if matches!(detected.detected, completion::Detected::Word) {
            self.settings.autocomplete_threshold().max(0) as usize
        } else {
            0
        };
        let language = completion_language_key(mode);
        let api_terms: &[&str] = completion_data::API_TERMS
            .iter()
            .find(|(name, _)| *name == language)
            .map_or(&[], |(_, terms)| terms);
        let usage_map = self.settings.completion_usage_map();
        let env_usage_map = self.settings.env_usage_map();
        // Variabili snippet dal documento attivo (nomi classici + stile TM).
        let mut snippet_vars: std::collections::HashMap<&'static str, String> =
            std::collections::HashMap::new();
        if let Some(path) = active_path(self) {
            let filename = path
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            let stem = path
                .file_stem()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            let full = path.to_string_lossy().into_owned();
            let dir = path
                .parent()
                .map_or_else(String::new, |dir| dir.to_string_lossy().into_owned());
            let ext = path
                .extension()
                .map_or_else(String::new, |ext| ext.to_string_lossy().into_owned());
            for (key, value) in [
                ("FILENAME", &filename),
                ("TM_FILENAME", &filename),
                ("TM_FILENAME_BASE", &stem),
                ("FILEPATH", &full),
                ("TM_FILEPATH", &full),
                ("DIRNAME", &dir),
                ("TM_DIRNAME", &dir),
                ("EXT", &ext),
                ("TM_FILE_EXTENSION", &ext),
            ] {
                snippet_vars.insert(key, value.clone());
            }
        }
        let now = chrono::Local::now();
        snippet_vars.insert("DATE", now.format("%Y-%m-%d").to_string());
        snippet_vars.insert("TIME", now.format("%H:%M:%S").to_string());
        snippet_vars.insert("YEAR", now.format("%Y").to_string());
        snippet_vars.insert("MONTH", now.format("%m").to_string());
        snippet_vars.insert("DAY", now.format("%d").to_string());
        if let Some(editor) = self.active_editor() {
            let (line, column) = editor.cursor_position();
            snippet_vars.insert("LINE_NUMBER", (line + 1).to_string());
            snippet_vars.insert("COLUMN_NUMBER", (column + 1).to_string());
        }
        if let Some(clip) = self.clipboard_history.first() {
            snippet_vars.insert("CLIPBOARD", clip.clone());
        }
        let inputs = completion::Inputs {
            words: &doc_words,
            all_words: &all_words,
            api_terms,
            snippets_enabled: self.settings.autocomplete_flag("snippets"),
            language,
            latex_index: latex_index.as_deref(),
            cwl: cwl.as_deref(),
            packages: &packages,
            file_candidates: &file_candidates,
            option_candidates: &option_candidates,
            open_environments: &open_environments,
            usage: &usage_map,
            env_usage: &env_usage_map,
            snippet_vars: &snippet_vars,
        };
        let scoring = completion::Scoring {
            docfreq: self.completion_document_word_counts(tab),
            api_dict_enabled: self.settings.autocomplete_flag("api_dict"),
        };
        let items =
            completion::candidates_with_scoring(&detected, &inputs, &scoring, threshold, force);
        if items.is_empty() {
            self.close_local_completion(false);
            return;
        }
        // Valore della chiave per i candidati `language=<term>`: lo
        // start di sostituzione punta già alla parola `language`.
        self.completion_items = items;
        self.completion_selected = 0;
        self.completion_replace_start = line_start + detected.replace_start_in_line;
        self.completion_detected = Some(detected.detected.clone());
        self.completion_open = true;
    }

    /// Accetta la voce `index` del popup locale (o LSP se locale vuoto).
    fn accept_completion(&mut self, index: usize) {
        let Some(tab) = self.active() else { return };
        let candidate = self.completion_items.get(index).cloned();
        if let Some(mut candidate) = candidate {
            let start = self.completion_replace_start;
            // Auto-close ambiente: accettare \begin{env<caret>} inserisce
            // anche \end{env} (TeXstudio), consumando l'eventuale `}` già
            // auto-chiusa alla digitazione di `{`.
            let env_begin = matches!(
                self.completion_detected,
                Some(completion::Detected::Environment { is_end: false })
            ) && candidate.kind == "environment";
            let mut replace_end_extra = 0usize;
            if env_begin {
                let name = candidate.label.clone();
                candidate.insert = format!("{name}}}\n\n\\end{{{name}}}");
                candidate.caret_at = Some(name.len() + 1);
                candidate.select_len = 0;
                let caret_now = self.documents.get(&tab).map_or(0, |editor| {
                    (editor.selection().head.0 as usize).min(editor.text().len())
                });
                if self
                    .documents
                    .get(&tab)
                    .is_some_and(|editor| editor.text()[caret_now..].starts_with('}'))
                {
                    replace_end_extra = 1;
                }
            }
            if let Some(editor) = self.documents.get_mut(&tab) {
                let caret = (editor.selection().head.0 as usize).min(editor.text().len());
                let from = start.min(caret);
                let to = (caret + replace_end_extra).min(editor.text().len());
                editor.set_selection(Selection {
                    anchor: ByteOffset(from as u64),
                    head: ByteOffset(to as u64),
                });
                if editor.insert(&candidate.insert) {
                    let at = from
                        + candidate
                            .caret_at
                            .unwrap_or(candidate.insert.len())
                            .min(candidate.insert.len());
                    let len = editor.text().len();
                    let at = at.min(len);
                    if candidate.select_len > 0 {
                        editor.set_selection(Selection {
                            anchor: ByteOffset(at as u64),
                            head: ByteOffset((at + candidate.select_len).min(len) as u64),
                        });
                    } else {
                        editor.set_selection(Selection::caret(ByteOffset(at as u64)));
                    }
                    self.doc_stats
                        .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
                }
                self.activate_snippet_stops(&candidate, from);
            }
            self.model.apply(Command::SetModified {
                tab,
                modified: true,
            });
            self.track_candidate_usage(&candidate);
            self.close_local_completion(false);
            return;
        }
        // Fallback LSP grezzo.
        if let Some(item) = self.lsp_completions.get(index).cloned()
            && let Some(editor) = self.documents.get_mut(&tab)
            && editor.insert(&item.insert_text)
        {
            self.doc_stats
                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
            self.model.apply(Command::SetModified {
                tab,
                modified: true,
            });
            self.status = format!("Inserito {}", item.label);
        }
        self.completion_open = false;
    }

    fn apply_settings(&mut self) {
        let settings = self.settings.clone();
        for editor in self.documents.values_mut() {
            settings.apply(editor);
        }
    }

    /// Aggiorna marcatori git e blame del documento attivo, riusando
    /// l'ultimo esito finché la revisione dell'editor non cambia.
    /// (mtime documento, mtime indice Git) per invalidare la cache
    /// dei marcatori quando disco o indice cambiano.
    fn git_stamp(path: &Path) -> (u128, u128) {
        fn mtime_nanos(path: &Path) -> u128 {
            path.metadata()
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |dur| dur.as_nanos())
        }
        let mut dir = path.parent();
        let mut index_mtime = 0;
        while let Some(parent) = dir {
            let dot_git = parent.join(".git");
            if dot_git.is_dir() {
                index_mtime = mtime_nanos(&dot_git.join("index"));
                break;
            }
            if dot_git.is_file()
                && let Ok(text) = std::fs::read_to_string(&dot_git)
                && let Some(gitdir) = text.trim().strip_prefix("gitdir:")
            {
                index_mtime = mtime_nanos(&Path::new(gitdir.trim()).join("index"));
                break;
            }
            dir = parent.parent();
        }
        (mtime_nanos(path), index_mtime)
    }

    fn ensure_git(&mut self) {
        let gutter = self.settings.git_gutter();
        let blame = self.settings.git_blame_inline();
        let Some(tab) = self.active() else { return };
        if !gutter && !blame {
            if let Some(editor) = self.documents.get_mut(&tab) {
                editor.set_git_marks(oxi_editor::GitMarks::default());
                editor.set_git_blame(std::collections::BTreeMap::new());
            }
            return;
        }
        let Some(path) = active_path(self) else {
            if let Some(editor) = self.documents.get_mut(&tab) {
                editor.set_git_marks(oxi_editor::GitMarks::default());
                editor.set_git_blame(std::collections::BTreeMap::new());
            }
            return;
        };
        let revision = self
            .documents
            .get(&tab)
            .map_or(0, oxi_editor::Editor::revision);
        let stamp = Self::git_stamp(&path);
        let cached = self.git_cache.get(&tab).is_some_and(|cache| {
            cache.revision == revision && cache.with_blame == blame && cache.stamp == stamp
        });
        if !cached {
            // Git non deve partire a ogni tasto: al massimo ogni 700 ms,
            // ma sempre quando manca del tutto un risultato per il tab
            // o quando disco/indice sono cambiati (commit esterno,
            // salvataggio): in quei casi i marcatori stantii mentono.
            let stamp_changed = self
                .git_cache
                .get(&tab)
                .is_some_and(|cache| cache.stamp != stamp);
            let throttled = !stamp_changed
                && self.git_cache.contains_key(&tab)
                && self
                    .git_last_run
                    .is_some_and(|last| last.elapsed() < Duration::from_millis(700));
            if !throttled {
                let snapshot = gitview::inspect(&path, blame);
                self.git_last_run = Some(Instant::now());
                self.git_cache.insert(
                    tab,
                    GitCache {
                        revision,
                        with_blame: blame,
                        stamp,
                        snapshot,
                    },
                );
            }
        }
        let Some(cache) = self.git_cache.get(&tab).cloned() else {
            return;
        };
        if let Some(editor) = self.documents.get_mut(&tab) {
            editor.set_git_marks(cache.snapshot.marks);
            editor.set_git_blame(if blame {
                cache.snapshot.blame
            } else {
                std::collections::BTreeMap::new()
            });
        }
    }

    /// File del progetto: sorgenti LaTeX inclusi (dalla cache
    /// `project_includes`) o, per gli altri documenti, i file del browser.
    fn project_files(&self) -> Vec<PathBuf> {
        let persisted = self.settings.project_files_persisted();
        if !persisted.is_empty() {
            return persisted;
        }
        if self
            .active_editor()
            .is_some_and(|editor| editor.highlight_mode() == HighlightMode::Latex)
            && !self.project_includes.is_empty()
        {
            let mut files: Vec<PathBuf> = self.project_includes.iter().cloned().collect();
            files.sort();
            return files;
        }
        self.file_browser_entries
            .iter()
            .filter(|entry| !entry.is_dir)
            .map(|entry| entry.path.clone())
            .collect()
    }

    /// Apre il file scelto nel Project Manager.
    fn open_project_file(&mut self, path: PathBuf) {
        if !path.is_file() {
            self.status = format!("{}: file non trovato", path.display());
            return;
        }
        let events = self.model.apply(Command::OpenPaths(vec![path]));
        self.handle_events(events);
    }

    fn set_editor_keyboard(&mut self, enabled: bool) {
        self.editor_keyboard = enabled;
        for editor in self.documents.values_mut() {
            editor.set_keyboard_enabled(enabled);
        }
    }

    fn handle_events(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::LoadRequested { tab, path } => {
                    if path.is_file() {
                        self.settings.push_recent(&path);
                    }
                    let extension = path
                        .extension()
                        .and_then(OsStr::to_str)
                        .unwrap_or_default()
                        .to_ascii_lowercase();
                    if extension == "odt" {
                        match oxi_odf::read_odt(&path) {
                            Ok(text) => {
                                let mut editor = Editor::from_text(&text);
                                editor.set_highlight_mode(HighlightMode::Markdown);
                                self.settings.apply(&mut editor);
                                editor.set_keyboard_enabled(self.editor_keyboard);
                                self.doc_stats.insert(
                                    tab,
                                    (editor.line_count(), editor.buffer().len_bytes()),
                                );
                                self.documents.insert(tab, editor);
                                self.odt_sources.insert(tab, path.clone());
                                self.model.apply(Command::SetModified {
                                    tab,
                                    modified: true,
                                });
                                self.status = format!(
                                    "{}: ODT importato come Markdown; salvataggio solo .md",
                                    path.display()
                                );
                            }
                            Err(error) => {
                                self.doc_stats.insert(tab, (0, 0));
                                self.documents.insert(tab, Editor::from_text(""));
                                self.status = format!("{}: {error}", path.display());
                            }
                        }
                        continue;
                    }
                    if matches!(extension.as_str(), "xlsx" | "xls" | "ods" | "xlsb") {
                        match oxi_spreadsheet::parse_workbook(&path) {
                            Ok(table) => {
                                let text = table.to_delimited();
                                let mut editor = Editor::from_text(&text);
                                self.settings.apply(&mut editor);
                                editor.set_keyboard_enabled(self.editor_keyboard);
                                self.doc_stats.insert(
                                    tab,
                                    (editor.line_count(), editor.buffer().len_bytes()),
                                );
                                self.documents.insert(tab, editor);
                                self.spreadsheet_imported.insert(tab);
                                self.spreadsheet_sources.insert(tab, path.clone());
                                self.spreadsheet_cache.insert(tab, (0, table));
                                self.model.apply(Command::SetModified {
                                    tab,
                                    modified: true,
                                });
                                self.status = format!(
                                    "{}: valori importati; salvataggio solo CSV",
                                    path.display()
                                );
                            }
                            Err(error) => {
                                self.doc_stats.insert(tab, (0, 0));
                                self.documents.insert(tab, Editor::from_text(""));
                                self.status = format!("{}: {error}", path.display());
                            }
                        }
                        continue;
                    }
                    match Editor::open(&path) {
                        Ok(mut editor) => {
                            self.settings.apply(&mut editor);
                            editor.set_keyboard_enabled(self.editor_keyboard);
                            self.doc_stats
                                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
                            self.documents.insert(tab, editor);
                            self.refresh_file_browser();
                        }
                        Err(error) => match std::fs::read(&path) {
                            Ok(bytes) => {
                                // UTF-8 mmap failed: detect/decode in Rust and keep
                                // read-only until encoding-preserving save exists.
                                let decoded = oxi_encoding::decode_bytes(&bytes);
                                let mut editor = Editor::from_text(&decoded.text);
                                editor.set_highlight_mode(HighlightMode::for_path(&path));
                                self.settings.apply(&mut editor);
                                editor.set_keyboard_enabled(self.editor_keyboard);
                                let read_only = decoded.detection.read_only();
                                editor.set_read_only(read_only);
                                if read_only {
                                    self.readonly.insert(tab);
                                }
                                self.detections.insert(tab, decoded.detection.clone());
                                self.encodings.insert(
                                    tab,
                                    menu::EncodingChoice::from_detection(
                                        decoded.detection.label,
                                        decoded.detection.bom.is_some(),
                                    ),
                                );
                                self.doc_stats.insert(
                                    tab,
                                    (editor.line_count(), editor.buffer().len_bytes()),
                                );
                                self.documents.insert(tab, editor);
                                self.status = format!(
                                    "{}: {} (encoding non UTF-8)",
                                    path.display(),
                                    decoded.detection.label
                                );
                            }
                            Err(_) => {
                                self.readonly.insert(tab);
                                self.doc_stats.insert(tab, (0, 0));
                                self.documents.insert(tab, Editor::from_text(""));
                                self.status = format!("{}: {error}", path.display());
                            }
                        },
                    }
                }
                Event::TabClosed { tab } => {
                    self.documents.remove(&tab);
                    self.doc_stats.remove(&tab);
                    self.readonly.remove(&tab);
                    self.detections.remove(&tab);
                    self.encodings.remove(&tab);
                    self.bookmarks.remove(&tab);
                    self.outline_cache.remove(&tab);
                    self.markdown_cache.remove(&tab);
                    self.spreadsheet_cache.remove(&tab);
                    self.spreadsheet_imported.remove(&tab);
                    self.spreadsheet_sources.remove(&tab);
                    self.odt_sources.remove(&tab);
                    self.pdf_previews.remove(&tab);
                    self.pdf_views.remove(&tab);
                }
                Event::ConfirmClose { tab } => {
                    self.confirm_close = Some(tab);
                }
                Event::CloseFinished { .. } => {
                    self.confirm_close = None;
                }
            }
        }
        self.refresh_outline();
        self.refresh_markdown();
        // Anche apertura da riga di comando, file browser e recenti passano
        // da qui: senza questo, gutter e blame restavano vuoti fino al primo
        // cambio di tab.
        self.ensure_git();
    }

    /// Default dei documenti nuovi (NotePadPQ `file/default_encoding`
    /// e `file/default_line_ending`): impostazioni applicate
    /// all'editor e codifica di salvataggio registrata per il tab.
    fn apply_new_document_defaults(&mut self, tab: TabId, editor: &mut Editor) {
        self.settings.apply(editor);
        if let Some(choice) =
            menu::EncodingChoice::from_default_name(&self.settings.default_encoding())
        {
            self.encodings.insert(tab, choice);
        }
    }

    fn insert_empty_tab(&mut self) {
        if let Some(tab) = self.model.snapshot().tabs.last() {
            let mut editor = Editor::from_text("");
            self.apply_new_document_defaults(tab.id, &mut editor);
            editor.set_keyboard_enabled(self.editor_keyboard);
            self.documents.insert(tab.id, editor);
        }
    }

    fn active(&self) -> Option<TabId> {
        self.model.snapshot().active
    }

    fn close(&mut self, command: Command) {
        let events = self.model.apply(command);
        self.handle_events(events);
        // `keep_empty_tab` crea un tab nuovo quando l'ultimo viene chiuso.
        if let Some(tab) = self.model.snapshot().tabs.last()
            && !self.documents.contains_key(&tab.id)
        {
            let mut editor = Editor::from_text("");
            self.apply_new_document_defaults(tab.id, &mut editor);
            editor.set_keyboard_enabled(self.editor_keyboard);
            self.documents.insert(tab.id, editor);
        }
    }

    /// Proprietà `.editorconfig` della scheda (cache per percorso): vuote
    /// se il file non ha percorso o non esiste alcuna regola applicabile.
    fn editorconfig_props(&mut self, tab: TabId) -> oxi_config::editorconfig::Properties {
        let path = self
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|entry| entry.id == tab)
            .and_then(|entry| entry.path.clone());
        let Some(path) = path else {
            return oxi_config::editorconfig::Properties::default();
        };
        if let Some((cached_path, props)) = self.editorconfig_cache.get(&tab)
            && *cached_path == path
        {
            return props.clone();
        }
        let props = oxi_config::editorconfig::EditorConfig::for_file(&path).properties;
        self.editorconfig_cache.insert(tab, (path, props.clone()));
        props
    }

    /// Larghezza indentazione effettiva: `.editorconfig` della scheda,
    /// altrimenti l'impostazione globale.
    fn tab_width_for(&mut self, tab: TabId) -> usize {
        let props = self.editorconfig_props(tab);
        props
            .effective_indent_size()
            .map_or_else(|| self.settings.tab_width(), |n| n as usize)
    }

    /// Come [`Self::tab_width_for`] per lo stile (tab/spazi).
    fn use_tabs_for(&mut self, tab: TabId) -> bool {
        let props = self.editorconfig_props(tab);
        match props.indent_style {
            Some(oxi_config::editorconfig::IndentStyle::Tab) => true,
            Some(oxi_config::editorconfig::IndentStyle::Space) => false,
            None => self.settings.use_tabs(),
        }
    }

    /// Larghezza indentazione della scheda attiva (fallback: globale).
    fn active_tab_width(&mut self) -> usize {
        match self.active() {
            Some(tab) => self.tab_width_for(tab),
            None => self.settings.tab_width(),
        }
    }

    /// Stile indentazione della scheda attiva (fallback: globale).
    fn active_use_tabs(&mut self) -> bool {
        match self.active() {
            Some(tab) => self.use_tabs_for(tab),
            None => self.settings.use_tabs(),
        }
    }

    /// Ricarica `settings.toml` se è cambiato su disco dall'ultimo
    /// caricamento (es. modificato dall'editor): prima chiamata = baseline.
    fn maybe_reload_settings(&mut self) {
        let path = self.settings.path().to_path_buf();
        let mtime = fs::metadata(&path).and_then(|meta| meta.modified()).ok();
        match self.settings_mtime {
            None => {
                self.settings_mtime = mtime;
            }
            Some(previous) if Some(previous) != mtime => {
                self.settings_mtime = mtime;
                let mut fresh = AppSettings::load_from(path, paths::legacy_settings_path());
                std::mem::swap(&mut fresh, &mut self.settings);
                self.apply_settings();
                self.status = "Impostazioni ricaricate dal file".to_string();
            }
            _ => {}
        }
    }

    fn save_active(&mut self) {
        if let Some(tab) = self.active() {
            self.save_tab(tab);
        }
    }

    /// Stato corrente come visto dal menu.
    fn menu_context(&self) -> menu::Context {
        let snapshot = self.model.snapshot();
        let editor = self.active_editor();
        let tabs = snapshot
            .tabs
            .iter()
            .map(|tab| {
                let title = match &tab.title {
                    TabTitle::Untitled => "Senza nome".to_string(),
                    TabTitle::Name(name) => name.clone(),
                };
                (tab.id, title, snapshot.active == Some(tab.id), tab.modified)
            })
            .collect();
        let mut recent = self.settings.pinned_paths();
        for path in self.settings.recent_files() {
            if !recent.contains(&path) {
                recent.push(path);
            }
        }
        let mut plugins: Vec<menu::PluginMenu> = self
            .plugins
            .plugins()
            .map(|plugin| {
                let manifest = plugin.manifest();
                menu::PluginMenu {
                    name: manifest.name.clone(),
                    commands: manifest
                        .commands
                        .iter()
                        .map(|c| (manifest.id.clone(), c.id.clone(), c.title.clone()))
                        .collect(),
                }
            })
            .collect();
        plugins.extend(self.external_plugins.iter().map(|plugin| {
            menu::PluginMenu {
                name: format!("{} (WASM)", plugin.manifest.name),
                commands: plugin
                    .manifest
                    .commands
                    .iter()
                    .map(|c| (plugin.manifest.id.clone(), c.id.clone(), c.title.clone()))
                    .collect(),
            }
        }));
        let (eol, bom) = editor.map_or(("LF", false), |editor| {
            let text = editor.text();
            let eol = if text.contains("\r\n") {
                "CRLF"
            } else if text.contains('\r') {
                "CR"
            } else {
                "LF"
            };
            let bom = self
                .active()
                .and_then(|tab| self.detections.get(&tab))
                .is_some_and(|detection| detection.bom.is_some());
            (eol, bom)
        });
        let encoding = self
            .active()
            .and_then(|tab| {
                self.encodings.get(&tab).copied().or_else(|| {
                    self.detections.get(&tab).map(|detection| {
                        menu::EncodingChoice::from_detection(
                            detection.label,
                            detection.bom.is_some(),
                        )
                    })
                })
            })
            .map_or("UTF-8", menu::EncodingChoice::label);
        menu::Context {
            has_doc: editor.is_some(),
            has_path: active_path(self).is_some(),
            has_selection: editor.is_some_and(|e| !e.selection().is_empty()),
            read_only: editor.is_some_and(Editor::is_read_only),
            mode: editor.map_or(HighlightMode::Plain, Editor::highlight_mode),
            toolbar: self.settings.toolbar(),
            quick_search: self.settings.quick_search(),
            lang_toolbar: self.settings.lang_toolbar(),
            statusbar: self.settings.statusbar(),
            line_numbers: self.settings.show_line_numbers(),
            breadcrumbs: self.settings.breadcrumbs_enabled(),
            panel_zoom: self.panel_zoom,
            fold_margin: self.settings.show_fold_margin(),
            word_wrap: self.settings.word_wrap(),
            minimap: self.settings.show_minimap(),
            minimap_hover: self.settings.minimap_hover_preview(),
            show_whitespace: self.settings.show_whitespace(),
            show_eol: self.settings.show_eol(),
            focus_mode: self.focus_mode,
            typewriter_mode: self.settings.typewriter_mode(),
            git_gutter: self.settings.git_gutter(),
            git_blame: self.settings.git_blame_inline(),
            character_panel: self
                .info
                .as_ref()
                .is_some_and(|(title, _)| title == "Pannello caratteri"),
            global_refs: self
                .info
                .as_ref()
                .is_some_and(|(title, _)| title == "Riferimenti LaTeX globali"),
            dark: self.settings.is_dark(),
            left_open: self.panels.left_open && !self.focus_mode,
            left_tab: self.panels.left_tab,
            bottom_open: self.panels.bottom_open && !self.focus_mode,
            bottom_tab: self.panels.bottom_tab,
            right_open: self.panels.right_open && !self.focus_mode,
            split_open: self.split.is_some(),
            split_sync_cursor: self.split.as_ref().is_some_and(|split| split.sync_cursor),
            split_sync_zoom: self.split.as_ref().is_some_and(|split| split.sync_zoom),
            auto_indent: self.settings.auto_indent(),
            auto_indent_paste: self.settings.auto_indent_paste(),
            auto_close: self.settings.auto_close(),
            smart_typography: self.settings.smart_typography(),
            paragraph_focus: self.settings.paragraph_focus(),
            follow_file: self.settings.follow_file(),
            eol,
            bom,
            encoding,
            use_tabs: self.settings.use_tabs(),
            spell_check: self.settings.spell_check(),
            chktex_on_save: self.settings.chktex_on_save(),
            dictionary: self.settings.dictionary_language(),
            build_profiles: self
                .profile_store
                .entries(
                    &active_path(self).map_or_else(std::collections::BTreeMap::new, |path| {
                        project_profiles(&path)
                    }),
                )
                .into_iter()
                .map(|entry| entry.profile.name)
                .collect(),
            active_profile: active_profile_name(self).unwrap_or_default(),
            build_running: self.build_running,
            build_diagnostics: self.build_diagnostics.len(),
            clean_aux_before: self.settings.clean_aux_before(),
            clean_aux_after: self.settings.clean_aux_after(),
            keep_synctex: self.settings.keep_synctex(),
            draft_mode: self.settings.draft_mode(),
            auxiliary_auto: self.settings.latex_auxiliary_auto(),
            auto_clean_retry: self.settings.latex_auto_clean_retry(),
            build_on_save: self.settings.trigger_on_save(),
            build_on_edit: self.settings.trigger_on_edit(),
            build_on_file_change: self.settings.trigger_on_file_change(),
            unified_errors: self.settings.unified_errors(),
            recent,
            shortcut_overrides: self.settings.shortcut_overrides(),
            tabs,
            plugins,
            left_visible: self.settings.visible_left_indices(),
            left_on_right: self.settings.left_panel_on_right(),
            preview_position: menu::PreviewPosition::from_key(&self.settings.preview_position()),
        }
    }

    fn menus(&self) -> Arc<Vec<menu::Menu>> {
        // Una ricostruzione per ciclo di update (`menus_generation`
        // cresce a ogni `update`): le chiamate successive nello
        // stesso frame (menubar + tendina + dispatcher) clonano la
        // cache invece di ricostruire e ritradurre ~600 voci.
        let generation = self.menus_generation;
        if let Some((cached_generation, menus)) = self.menus_cache.borrow().as_ref()
            && *cached_generation == generation
        {
            return menus.clone();
        }
        let started = oxi_editor::bench::menus_begin();
        let mut menus = menu::build(&self.menu_context());
        let lang = i18n::effective_language(&self.settings);
        if lang != "it" {
            i18n::translate_menus(&mut menus, &lang);
        }
        oxi_editor::bench::menus_built(started);
        let menus = Arc::new(menus);
        *self.menus_cache.borrow_mut() = Some((generation, Arc::clone(&menus)));
        menus
    }

    fn active_editor(&self) -> Option<&Editor> {
        self.active().and_then(|tab| self.documents.get(&tab))
    }

    fn active_editor_mut(&mut self) -> Option<&mut Editor> {
        let tab = self.active()?;
        self.documents.get_mut(&tab)
    }

    /// Tab attivo del pannello della vista divisa.
    fn split_panel_tab(&self, panel: usize) -> Option<TabId> {
        self.split
            .as_ref()
            .and_then(|split| split.panel_tabs.get(panel).copied().flatten())
    }

    /// Tab che appartengono a un pannello, nell'ordine dei tab.
    fn split_panel_tabs(&self, panel: usize) -> Vec<TabId> {
        let snapshot = self.model.snapshot();
        snapshot
            .tabs
            .iter()
            .filter(|tab| self.panel_of.get(&tab.id).copied().unwrap_or(0) == panel)
            .map(|tab| tab.id)
            .collect()
    }

    /// Apre la vista divisa clonando il documento attivo nel secondo pannello.
    fn open_split(&mut self, orientation: SplitOrientation) -> bool {
        let font = self.settings.font_size();
        if let Some(split) = &mut self.split {
            split.orientation = orientation;
            self.panels.split_top_bottom = orientation.top_bottom();
            self.status = "Vista divisa già aperta: orientamento aggiornato".to_string();
            return true;
        }
        let Some(source_tab) = self.active() else {
            self.status = "Nessun documento da dividere".to_string();
            return false;
        };
        self.load_deferred_tab(source_tab);
        let Some(source) = self.documents.get(&source_tab) else {
            self.status = "Nessun documento da dividere".to_string();
            return false;
        };
        let body = source.text().to_string();
        let selection = source.selection();
        let mode = source.highlight_mode();
        let read_only = source.is_read_only();
        let stats = (source.line_count(), source.buffer().len_bytes());
        let source_path = self
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|tab| tab.id == source_tab)
            .and_then(|tab| tab.path.clone());
        let detection = self.detections.get(&source_tab).cloned();
        let encoding = self.encodings.get(&source_tab).copied();
        // I tab già aperti restano nel pannello principale; il clone va a destra.
        for tab in self.model.snapshot().tabs.iter() {
            self.panel_of.entry(tab.id).or_insert(0);
        }

        let events = self.model.apply(Command::NewUntitled);
        self.handle_events(events);
        let Some(new_tab) = self.active() else {
            return false;
        };
        let mut editor = Editor::from_text(&body);
        self.settings.apply(&mut editor);
        editor.set_highlight_mode(mode);
        editor.set_read_only(read_only);
        editor.set_selection(selection);
        editor.ensure_cursor_visible();
        self.doc_stats.insert(new_tab, stats);
        self.documents.insert(new_tab, editor);
        if read_only {
            self.readonly.insert(new_tab);
        }
        if let Some(detection) = detection {
            self.detections.insert(new_tab, detection);
        }
        if let Some(encoding) = encoding {
            self.encodings.insert(new_tab, encoding);
        }
        if let Some(path) = source_path {
            self.model.apply(Command::SetPath { tab: new_tab, path });
        }
        self.panel_of.insert(source_tab, 0);
        self.panel_of.insert(new_tab, 1);
        let mut split = SplitView::new(orientation, source_tab, new_tab, font);
        split.ratio = self.panels.split_ratio.clamp(20, 80);
        split.sync_zoom = self.settings.split_sync_zoom();
        self.split = Some(split);
        self.panels.split_open = true;
        self.panels.split_top_bottom = orientation.top_bottom();
        self.apply_split_zoom(0);
        self.apply_split_zoom(1);
        self.status = "Vista divisa aperta".to_string();
        true
    }

    /// Chiude la vista divisa e torna a un solo pannello.
    fn close_split_view(&mut self) -> bool {
        let Some(split) = self.split.take() else {
            self.status = "Nessuna vista divisa".to_string();
            return false;
        };
        let survivor = split.other_panel();
        let tab = split.panel_tabs[survivor];
        self.panel_of.clear();
        if let Some(tab) = tab.or_else(|| self.active()) {
            self.panel_of.insert(tab, 0);
            self.model.apply(Command::ActivateTab(tab));
        }
        self.panels.split_open = false;
        self.status = "Vista divisa chiusa".to_string();
        true
    }

    /// Chiude il pannello attivo: i suoi tab restano aperti nell'altro.
    fn close_active_panel(&mut self) -> bool {
        if self.split.is_none() {
            self.status = "Nessun pannello da chiudere".to_string();
            return false;
        }
        self.close_split_view()
    }

    /// Ruota la vista divisa o la apre nell'orientamento dominante.
    fn rotate_split(&mut self) -> bool {
        if let Some(split) = &mut self.split {
            split.orientation = if split.orientation.top_bottom() {
                SplitOrientation::SideBySide
            } else {
                SplitOrientation::TopBottom
            };
            self.panels.split_top_bottom = split.orientation.top_bottom();
            self.status = "Vista divisa ruotata".to_string();
            return true;
        }
        let orientation = if self.window_size.0 >= self.window_size.1 {
            SplitOrientation::SideBySide
        } else {
            SplitOrientation::TopBottom
        };
        self.open_split(orientation)
    }

    /// Sposta il tab attivo nel pannello opposto, creando un tab vuoto se il
    /// pannello di partenza resterebbe senza documenti.
    fn move_tab_to_other_panel(&mut self) -> bool {
        if self.split.is_none() {
            if !self.open_split(SplitOrientation::SideBySide) {
                return false;
            }
            // Appena aperta, la vista divisa ha il clone attivo: sposta il
            // documento originale dal primo pannello al secondo.
            if let Some(split) = &mut self.split {
                split.active_panel = 0;
            }
        }
        let Some(split) = self.split.clone() else {
            return false;
        };
        let source_panel = split.active_panel;
        let other_panel = 1 - source_panel;
        let Some(tab) = split.panel_tabs[source_panel] else {
            self.status = "Nessun tab da spostare".to_string();
            return false;
        };
        let replacement = self
            .split_panel_tabs(source_panel)
            .into_iter()
            .find(|candidate| *candidate != tab);
        let replacement = if let Some(replacement) = replacement {
            replacement
        } else {
            let events = self.model.apply(Command::NewUntitled);
            self.handle_events(events);
            let Some(new_tab) = self.active() else {
                return false;
            };
            let mut editor = Editor::from_text("");
            self.settings.apply(&mut editor);
            self.doc_stats.insert(new_tab, (1, 0));
            self.documents.insert(new_tab, editor);
            self.panel_of.insert(new_tab, source_panel);
            new_tab
        };
        let mut split = self.split.take().expect("vista divisa");
        split.panel_tabs[source_panel] = Some(replacement);
        split.panel_tabs[other_panel] = Some(tab);
        split.active_panel = other_panel;
        self.panel_of.insert(replacement, source_panel);
        self.panel_of.insert(tab, other_panel);
        self.split = Some(split);
        self.model.apply(Command::ActivateTab(tab));
        self.status = "Tab spostato nell'altro pannello".to_string();
        true
    }

    /// Attiva un pannello e il suo tab nel modello globale.
    fn focus_panel_tab(&mut self, panel: usize) {
        if let Some(split) = &mut self.split {
            split.active_panel = panel;
        }
        if let Some(tab) = self.split_panel_tab(panel) {
            self.model.apply(Command::ActivateTab(tab));
        }
    }

    fn toggle_split_cursor_sync(&mut self) {
        let Some(split) = self.split.as_mut() else {
            self.status = "La sincronizzazione richiede la vista divisa".to_string();
            return;
        };
        split.sync_cursor = !split.sync_cursor;
        let enabled = split.sync_cursor;
        if enabled {
            let panel = split.active_panel;
            self.sync_cursor_from(panel);
        }
        self.status = format!(
            "Sincronizzazione cursore: {}",
            if enabled { "attiva" } else { "disattiva" }
        );
    }

    fn toggle_split_zoom_sync(&mut self) {
        let Some(split) = self.split.as_mut() else {
            self.status = "La sincronizzazione richiede la vista divisa".to_string();
            return;
        };
        split.sync_zoom = !split.sync_zoom;
        let enabled = split.sync_zoom;
        self.settings.set_split_sync_zoom(enabled);
        if enabled {
            let panel = split.active_panel;
            let zoom = split.zoom[panel];
            split.zoom[1 - panel] = zoom;
        }
        self.apply_split_zoom(0);
        self.apply_split_zoom(1);
        self.status = format!(
            "Sincronizzazione zoom: {}",
            if enabled { "attiva" } else { "disattiva" }
        );
    }

    /// Copia il cursore del pannello `panel` nell'altro pannello.
    fn sync_cursor_from(&mut self, panel: usize) {
        let Some(split) = self.split.as_ref() else {
            return;
        };
        if !split.sync_cursor {
            return;
        }
        let other = 1 - panel;
        let Some(source_tab) = split.panel_tabs[panel] else {
            return;
        };
        let Some(target_tab) = split.panel_tabs[other] else {
            return;
        };
        let Some((line, column)) = self.documents.get(&source_tab).map(Editor::cursor_position)
        else {
            return;
        };
        if let Some(editor) = self.documents.get_mut(&target_tab) {
            let line = line.min(editor.line_count().saturating_sub(1));
            let offset = editor.offset_for(line, column);
            editor.set_selection(Selection::caret(offset));
            editor.ensure_cursor_visible();
        }
    }

    /// Applica lo zoom del pannello al suo editor.
    fn apply_split_zoom(&mut self, panel: usize) {
        let Some(size) = self
            .split
            .as_ref()
            .and_then(|split| split.zoom.get(panel))
            .copied()
        else {
            return;
        };
        let Some(tab) = self.split_panel_tab(panel) else {
            return;
        };
        if let Some(editor) = self.documents.get_mut(&tab) {
            let mut metrics = editor.metrics().clone();
            metrics.font_size = size as f32;
            metrics.row_height = (size as f32 * 1.3).max(12.0);
            metrics.char_width = size as f32 * 0.6;
            editor.set_metrics(metrics);
        }
    }

    /// Riallinea lo stato della vista divisa con il tab attivo del modello.
    fn reconcile_split(&mut self) {
        let Some(mut split) = self.split.clone() else {
            if let Some(tab) = self.active() {
                self.panel_of.insert(tab, 0);
            }
            return;
        };
        let snapshot = self.model.snapshot();
        if let Some(active) = snapshot.active {
            if let Some(panel) = self.panel_of.get(&active).copied()
                && panel < 2
            {
                split.active_panel = panel;
            } else {
                self.panel_of.insert(active, split.active_panel);
            }
            split.panel_tabs[split.active_panel] = Some(active);
        }
        let ids: HashSet<TabId> = snapshot.tabs.iter().map(|tab| tab.id).collect();
        for (panel, panel_tab) in split.panel_tabs.iter_mut().enumerate() {
            *panel_tab = panel_tab.filter(|tab| ids.contains(tab)).or_else(|| {
                snapshot
                    .tabs
                    .iter()
                    .find(|tab| self.panel_of.get(&tab.id).copied() == Some(panel))
                    .map(|tab| tab.id)
            });
        }
        self.panel_of.retain(|tab, _| ids.contains(tab));
        if split.panel_tabs[0].is_none() || split.panel_tabs[1].is_none() {
            let survivor = if split.panel_tabs[0].is_some() { 0 } else { 1 };
            let tab = split.panel_tabs[survivor];
            self.panel_of.clear();
            self.split = None;
            self.panels.split_open = false;
            if let Some(tab) = tab {
                self.model.apply(Command::ActivateTab(tab));
            }
            return;
        }
        self.split = Some(split);
    }

    /// Applica un [`textops::Edit`] calcolato sul documento attivo.
    fn edit_with(&mut self, op: impl FnOnce(&str, (usize, usize)) -> Option<textops::Edit>) {
        let Some(tab) = self.active() else { return };
        let Some(editor) = self.documents.get_mut(&tab) else {
            return;
        };
        if editor.is_read_only() {
            self.status = "Documento in sola lettura".to_string();
            return;
        }
        let selection = editor.selection();
        let sel = (selection.anchor.0 as usize, selection.head.0 as usize);
        let Some(edit) = op(editor.text(), sel) else {
            self.status = "Nessuna modifica".to_string();
            return;
        };
        editor.set_selection(Selection {
            anchor: ByteOffset(edit.start as u64),
            head: ByteOffset(edit.end as u64),
        });
        if !editor.insert(&edit.text) {
            self.status = "Modifica non applicata".to_string();
            return;
        }
        editor.set_selection(Selection {
            anchor: ByteOffset(edit.selection.0 as u64),
            head: ByteOffset(edit.selection.1 as u64),
        });
        editor.ensure_cursor_visible();
        self.doc_stats
            .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
        self.model.apply(Command::SetModified {
            tab,
            modified: true,
        });
        if self.panels.left_open && self.panels.left_tab == 1 {
            self.refresh_outline();
        }
        if self.panels.right_open {
            self.refresh_markdown();
        }
    }

    fn save_tab(&mut self, tab: TabId) {
        if self.readonly.contains(&tab) {
            self.status = "File in sola lettura: salvataggio rifiutato".to_string();
            return;
        }
        if let Some(source) = self.odt_sources.get(&tab) {
            self.pending_odt_save = Some(tab);
            self.status = format!(
                "{}: salvataggio consentito solo in Markdown",
                source.display()
            );
            return;
        }
        if let Some(source) = self.spreadsheet_sources.get(&tab) {
            self.pending_spreadsheet_save = Some(tab);
            self.status = format!("{}: salvataggio consentito solo in CSV", source.display());
            return;
        }
        let snapshot = self.model.snapshot();
        let Some(path) = snapshot
            .tabs
            .iter()
            .find(|entry| entry.id == tab)
            .and_then(|entry| entry.path.clone())
        else {
            self.close_menus();
            self.status = "Save As non ancora collegato in U3".to_string();
            return;
        };
        let ec_props = self.editorconfig_props(tab);
        let Some(editor) = self.documents.get(&tab) else {
            return;
        };
        // Formattazione al salvataggio (come `apply_save_formatting`
        // upstream): trim degli spazi finali e newline a fine file,
        // applicate al buffer così disco e documento restano coerenti.
        let formatted = {
            let mut formatted = editor.text().to_string();
            if self.settings.trim_trailing_on_save()
                || ec_props.trim_trailing_whitespace == Some(true)
            {
                let trimmed: Vec<&str> = formatted
                    .split('\n')
                    .map(|line| line.trim_end_matches([' ', '\t']))
                    .collect();
                formatted = trimmed.join("\n");
            }
            if (self.settings.add_newline_eof() || ec_props.insert_final_newline == Some(true))
                && !formatted.is_empty()
                && !formatted.ends_with('\n')
            {
                formatted.push('\n');
            }
            formatted
        };
        let formatted = if self.fmt_saved_on_save {
            match formatter_language(&editor.highlight_mode(), &path) {
                Some(language) => format_saved_text(
                    &self.plugins,
                    &self.fmt_saved_commands,
                    &language,
                    formatted,
                    &path,
                ),
                None => formatted,
            }
        } else {
            formatted
        };
        if formatted != editor.text() {
            let (line, column) = editor.cursor_position();
            let mode = editor.highlight_mode();
            let mut replacement = Editor::from_text(&formatted);
            replacement.set_highlight_mode(mode);
            self.settings.apply(&mut replacement);
            replacement.set_keyboard_enabled(self.editor_keyboard);
            replacement.set_selection(Selection::caret(replacement.offset_for(line, column)));
            self.documents.insert(tab, replacement);
        }
        let Some(editor) = self.documents.get(&tab) else {
            return;
        };
        let text = editor.text();
        let bytes = if let Some(choice) = self.encodings.get(&tab) {
            match choice.encode(text) {
                Ok(bytes) => bytes,
                Err(error) => {
                    self.status = format!("Errore salvando {}: {error}", path.display());
                    return;
                }
            }
        } else if let Some(detection) = self.detections.get(&tab) {
            match oxi_encoding::encode_text(text, detection) {
                Ok(bytes) => bytes,
                Err(error) => {
                    self.status = format!("Errore salvando {}: {error}", path.display());
                    return;
                }
            }
        } else {
            text.as_bytes().to_vec()
        };
        if self.settings.backup_on_save() && path.exists() {
            let mut backup_os = path.clone().into_os_string();
            backup_os.push(".bak");
            let backup_path = PathBuf::from(backup_os);
            if let Err(error) = fs::copy(&path, &backup_path) {
                self.status = format!("Backup non riuscito {}: {error}", backup_path.display());
                return;
            }
        }
        let permissions = std::fs::metadata(&path)
            .ok()
            .map(|metadata| metadata.permissions());
        let temp = path.with_extension(format!("oxi-save-{}", std::process::id()));
        let result = std::fs::write(&temp, &bytes)
            .and_then(|()| match &permissions {
                // Il rename atomico creerebbe un file con i permessi di
                // default: conserva quelli del file che sta sostituendo.
                Some(permissions) => std::fs::set_permissions(&temp, permissions.clone()),
                None => Ok(()),
            })
            .and_then(|()| std::fs::rename(&temp, &path));
        if let Err(error) = result {
            let _ = std::fs::remove_file(&temp);
            self.status = format!("Errore salvando {}: {error}", path.display());
            return;
        }
        self.model.apply(Command::SetModified {
            tab,
            modified: false,
        });
        // Il diff Git legge il file su disco: dopo il salvataggio la cache
        // della revisione non è più valida.
        self.git_cache.remove(&tab);
        if self.active() == Some(tab) {
            self.ensure_git();
        }
        self.status = format!("Salvato {}", path.display());
        self.settings.push_recent(&path);
        chktex_after_save(self, &path);
    }

    fn undo_active(&mut self, redo: bool) {
        let Some(tab) = self.active() else { return };
        let Some(editor) = self.documents.get_mut(&tab) else {
            return;
        };
        let changed = if redo { editor.redo() } else { editor.undo() };
        if changed {
            self.doc_stats
                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
            self.model.apply(Command::SetModified {
                tab,
                modified: true,
            });
        } else {
            self.status = if redo {
                "Niente da ripristinare".to_string()
            } else {
                "Niente da annullare".to_string()
            };
        }
        self.close_menus();
    }

    fn close_menus(&mut self) {
        if self.open_top.is_some() || self.popup.is_some() {
            self.set_editor_keyboard(true);
        }
        self.popup = None;
        self.bar_hover = None;
        self.open_top = None;
        self.open_path.clear();
        self.menu_hover = None;
        self.menu_scroll.clear();
        self.menu_hover_switch = false;
    }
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

fn main() -> iced::Result {
    let cli_args: Vec<String> = std::env::args().skip(1).collect();
    if cli_args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("OxiPad {} ({GIT_HASH})", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if cli_args.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!("Uso: oxipad [FILE...]");
        println!("Opzioni:");
        println!("  --version, -V    stampa la versione ed esce");
        println!("  --help, -h       mostra questo aiuto");
        return Ok(());
    }
    if std::env::var_os("OXIPAD_P2_BENCH").is_some() {
        return run_p2_benchmark();
    }
    iced::application(State::new, update, view)
        .title(window_title)
        .theme(theme)
        // Sotto ~870 px la barra dei menu sborda e le ultime voci (Finestre,
        // Aiuto) diventano irraggiungibili: la finestra non può scendere
        // sotto la larghezza che le contiene tutte.
        // `exit_on_close_request(false)`: la X deve arrivare alla subscription
        // come CloseRequested, altrimenti la sessione non viene salvata.
        .window(iced::window::Settings {
            size: Size::new(1200.0, 800.0),
            min_size: Some(Size::new(900.0, 480.0)),
            exit_on_close_request: false,
            ..Default::default()
        })
        .subscription(|_| {
            iced::Subscription::batch([
                keyboard::listen().map(Msg::Key),
                iced::window::close_requests().map(Msg::RequestClose),
                iced::event::listen_raw(|event, _status, _window| match event {
                    iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                        oxi_editor::bench::mouse_event();
                        Some(Msg::Pointer(position))
                    }
                    iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
                        iced::mouse::Button::Left,
                    )) => Some(Msg::PointerRelease),
                    // Trascinamento di file (o cartelle) sulla finestra.
                    iced::Event::Window(iced::window::Event::FileDropped(path)) => {
                        Some(Msg::FileDropped(path))
                    }
                    iced::Event::Window(iced::window::Event::Unfocused) => {
                        Some(Msg::WindowUnfocused)
                    }
                    _ => None,
                }),
                iced::window::resize_events().map(|(_id, size)| Msg::WindowResized(size)),
                iced::time::every(Duration::from_secs(2)).map(|_| Msg::Tick),
            ])
        })
        .run()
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
            let name = match &tab.title {
                TabTitle::Untitled => "Untitled".to_string(),
                TabTitle::Name(name) => name.clone(),
            };
            let star = if tab.modified { " *" } else { "" };
            format!("{name}{star} — OxiPad")
        }
        None => TITLE.to_string(),
    }
}

fn update(state: &mut State, msg: Msg) -> Task<Msg> {
    // La cache dei menu si invalida solo per messaggi che possono
    // cambiare il `menu::Context` (selezione, impostazioni, pannelli,
    // profilo attivo...). I flood di eventi mouse (Pointer a ogni
    // movimento, hover, tick orologio, scroll/resize) non li toccano:
    // senza questo gate, passare il mouse sulla menubar ricostruiva
    // le ~600 voci (con letture FS dei profili) a ogni evento -> CPU 100%.
    let editor_msg = matches!(msg, Msg::Editor(_) | Msg::MarkdownPreviewEditor(_));
    let flood_msg = matches!(
        msg,
        Msg::Pointer(_)
            | Msg::PointerRelease
            | Msg::Tick
            | Msg::HoverTop(_)
            | Msg::BarLeave(_)
            | Msg::HoverItem { .. }
            | Msg::ToolHover(_)
            | Msg::ToolLeave(_)
            | Msg::MenuScroll { .. }
            | Msg::WindowResized(_)
            | Msg::Editor(_)
            | Msg::MarkdownPreviewEditor(_)
    );
    if !flood_msg {
        state.menus_generation = state.menus_generation.wrapping_add(1);
    }
    let task = update_inner(state, msg);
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
    if plugin == "oxipad.compare" && command == "diff" && !panel_other {
        state.pending_compare = Some((command, text));
        return iced::clipboard::read().map(Msg::CompareClipboard);
    }
    if plugin == "oxipad.encrypt" && matches!(command.as_str(), "encrypt" | "decrypt") {
        state.plugin_password.clear();
        state.pending_plugin = Some(PendingPlugin {
            plugin,
            command,
            text,
            params,
        });
        state.set_editor_keyboard(false);
        return operation::focus(PASSWORD_INPUT);
    }
    match state.apply_plugin_command(&plugin, &command, text, params) {
        Ok((message, body)) => {
            state.plugin_output = body.unwrap_or_else(|| message.clone());
            state.status = message;
        }
        Err(error) => {
            state.plugin_output = error.clone();
            state.status = error;
        }
    }
    Task::none()
}

fn update_inner(state: &mut State, msg: Msg) -> Task<Msg> {
    match msg {
        Msg::ToggleTop(index) => {
            if state.open_top == Some(index) {
                if state.menu_hover_switch {
                    // Il menu era già passato a questa voce col solo hover:
                    // il clic deve confermarlo, non richiuderlo.
                    state.menu_hover_switch = false;
                } else {
                    state.close_menus();
                }
            } else {
                state.open_top = Some(index);
                state.open_path.clear();
                state.menu_hover = None;
                state.menu_scroll.clear();
                state.menu_generation = state.menu_generation.wrapping_add(1);
                state.menu_hover_switch = false;
                state.set_editor_keyboard(false);
            }
        }
        Msg::HoverTop(index) => {
            state.bar_hover = Some(index);
            if state.open_top.is_some() && state.open_top != Some(index) {
                state.open_top = Some(index);
                state.open_path.clear();
                state.menu_hover = None;
                state.menu_scroll.clear();
                state.menu_generation = state.menu_generation.wrapping_add(1);
                state.menu_hover_switch = true;
            }
        }
        // L'uscita dalla voce precedente può arrivare dopo l'entrata nella
        // successiva: si cancella solo se riguarda ancora la voce evidenziata.
        Msg::BarLeave(index) => {
            if state.bar_hover == Some(index) {
                state.bar_hover = None;
            }
        }
        Msg::ToolHover(id) => state.tool_hover = Some(id),
        Msg::ToolLeave(id) => {
            if state.tool_hover == Some(id) {
                state.tool_hover = None;
            }
        }
        Msg::OpenPopup { tool, x, y } => {
            state.close_menus();
            if let Some(items) = toolbars::popup_items(state, tool) {
                state.popup = Some(Popup { items, x, y });
                state.menu_hover = None;
                state.open_path.clear();
                state.menu_scroll.clear();
                state.menu_generation = state.menu_generation.wrapping_add(1);
                state.set_editor_keyboard(false);
            }
        }
        Msg::ImagePicked(picked) => {
            // Percorso relativo alla cartella del documento, come NotePadPQ.
            if let Some((image, base)) = picked {
                let shown = base
                    .as_deref()
                    .and_then(|base| image.strip_prefix(base).ok())
                    .unwrap_or(&image)
                    .to_string_lossy()
                    .into_owned();
                let figure = format!(
                    "\\begin{{figure}}[htbp]\n    \\centering\n    \\includegraphics[width=0.8\\linewidth]{{{shown}}}\n    \\caption{{}}\n    \\label{{fig:}}\n\\end{{figure}}"
                );
                state.edit_with(|_, sel| {
                    let (a, b) = (sel.0.min(sel.1), sel.0.max(sel.1));
                    let end = a + figure.len();
                    Some(textops::Edit {
                        start: a,
                        end: b,
                        text: figure.clone(),
                        selection: (end, end),
                    })
                });
            }
        }
        Msg::BibImportPicked(picked) => {
            if let Some(path) = picked {
                import_bibtex(state, &path);
            }
        }
        Msg::ToastAction => {
            let action = state.toast.take().and_then(|(_, _, action)| action);
            if let Some(action) = action {
                return update(state, *action);
            }
        }
        Msg::ToastDismiss => {
            state.toast = None;
        }
        Msg::PageSetupPaper(paper) => {
            state.page_paper_draft = paper;
        }
        Msg::PageSetupOrientation(landscape) => {
            state.page_landscape_draft = landscape;
        }
        Msg::PageSetupMargin(index, value) => {
            if let Some(slot) = state.page_margins_draft.get_mut(usize::from(index)) {
                *slot = value;
            }
        }
        Msg::PageSetupSave => {
            let margins: Option<[i64; 4]> = state
                .page_margins_draft
                .iter()
                .map(|v| v.trim().parse::<i64>().ok())
                .collect::<Option<Vec<_>>>()
                .map(|v| [v[0], v[1], v[2], v[3]]);
            match margins {
                Some(margins) => {
                    state
                        .settings
                        .set_page_setup(&state.page_paper_draft.clone(), margins);
                    state
                        .settings
                        .set_page_orientation(state.page_landscape_draft);
                    state.page_setup_open = false;
                    state.set_editor_keyboard(true);
                    let orient = if state.page_landscape_draft {
                        "orizzontale"
                    } else {
                        "verticale"
                    };
                    state.status = format!(
                        "Imposta pagina: {} {orient} · margini {} {} {} {} mm",
                        state.page_paper_draft, margins[0], margins[1], margins[2], margins[3]
                    );
                    show_toast(
                        state,
                        format!("Imposta pagina: {} {orient}", state.page_paper_draft),
                        None,
                    );
                }
                None => {
                    state.status = "Margini non validi: usa numeri in mm".to_string();
                }
            }
        }
        Msg::PageSetupClose => {
            state.page_setup_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::PrintNow => {
            state.print_open = false;
            state.set_editor_keyboard(true);
            let name = active_name(state);
            let body = state
                .active_editor()
                .map(|editor| editor.text().to_string());
            match body {
                Some(text) => match print_document(&name, &text, &state.settings) {
                    Ok(note) => {
                        state.status = note.clone();
                        show_toast(state, note, None);
                    }
                    Err(error) => {
                        state.status = error.clone();
                        show_toast(state, error, None);
                    }
                },
                None => state.status = "Nessun documento da stampare".to_string(),
            }
        }
        Msg::PrintClose => {
            state.print_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::WelcomeAct(action) => {
            state.welcome = false;
            return update(state, Msg::Activate(action));
        }
        Msg::WelcomeRecent(path) => {
            state.welcome = false;
            return update(state, Msg::Activate(Action::OpenRecent(path)));
        }
        Msg::WelcomeClose => {
            state.welcome = false;
            state.set_editor_keyboard(true);
        }
        Msg::Tick => {
            if state
                .toast
                .as_ref()
                .is_some_and(|(_, shown, _)| shown.elapsed() > Duration::from_secs(6))
            {
                state.toast = None;
            }
            state.clock = usage::clock_text(chrono::Local::now());
            let (text, sample) = usage::sample(state.cpu_sample);
            state.usage = text;
            state.cpu_sample = sample;
            if let Some(task) = project_files_changed(state) {
                return task;
            }
            follow_file_tick(state);
            autobackup_tick(state);
        }
        Msg::FileDropped(path) => {
            if path.is_dir() {
                state.file_browser_root = path;
                state.panels.left_open = true;
                state.panels.left_tab = 0;
                state.refresh_file_browser();
            } else {
                let events = state.model.apply(Command::OpenPaths(vec![path]));
                state.handle_events(events);
            }
        }
        Msg::OpenSub(path) => {
            // Il sottomenu appena aperto parte dall'alto: scarta gli offset
            // della colonna stessa e di quelle più profonde.
            state.menu_scroll.retain(|depth, _| *depth < path.len());
            state.menu_hover = Some(path.clone());
            state.open_path = path;
        }
        Msg::HoverItem { path, has_sub } => {
            if state.open_top.is_some() {
                let column_depth = path.len().saturating_sub(1);
                state.open_path = if has_sub {
                    path.clone()
                } else {
                    path[..path.len().saturating_sub(1)].to_vec()
                };
                state.menu_scroll.retain(|depth, _| *depth <= column_depth);
            }
            state.menu_hover = Some(path);
        }
        Msg::MenuScroll { depth, y } => {
            if state.open_top.is_some() || state.popup.is_some() {
                state.menu_scroll.insert(depth, y.max(0.0));
            }
        }
        Msg::Activate(action) => return run_action(state, action),
        Msg::GotoInput(value) => state.goto_query = value,
        Msg::GotoSubmit => {
            let mut parts = state.goto_query.trim().split([':', ',', ' ']);
            let line = parts.next().and_then(|p| p.parse::<usize>().ok());
            let column = parts
                .next()
                .and_then(|p| p.parse::<usize>().ok())
                .unwrap_or(1);
            if let Some(line) = line
                && let Some(editor) = state.active_editor_mut()
            {
                let at = textops::offset_of_line(editor.text(), line, column);
                editor.set_selection(Selection::caret(ByteOffset(at as u64)));
                editor.ensure_cursor_visible();
                state.goto_open = false;
                state.set_editor_keyboard(true);
            } else {
                state.status = "Numero di riga non valido (es. 120 oppure 120:5)".to_string();
            }
        }
        Msg::GotoClose => {
            state.goto_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::GotoAnythingInput(value) => {
            state.goto_anything_query = value;
            state.goto_anything_selection = 0;
            state.goto_lsp_symbols.clear();
            // Simboli workspace LSP (one-shot, debounce) fusi nei risultati.
            if state.goto_anything_query.trim().len() >= 3
                && tokio::runtime::Handle::try_current().is_ok()
            {
                state.goto_lsp_generation += 1;
                let generation = state.goto_lsp_generation;
                return Task::perform(tokio::time::sleep(Duration::from_millis(400)), move |()| {
                    Msg::GotoLspDebounce(generation)
                });
            }
        }
        Msg::GotoAnythingSubmit => {
            if !state.goto_anything_open {
                return Task::none();
            }
            let target = goto_anything_matches(state)
                .get(state.goto_anything_selection)
                .cloned();
            if let Some(target) = target {
                run_goto_target(state, target);
            }
        }
        Msg::GotoAnythingRun(index) => {
            if state.goto_anything_open {
                let target = goto_anything_matches(state).get(index).cloned();
                if let Some(target) = target {
                    run_goto_target(state, target);
                }
            }
        }
        Msg::GotoAnythingClose => {
            state.goto_anything_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::SortPick(choice) => state.sort_choice = choice,
        Msg::SortSubmit => {
            state.sort_dialog = false;
            let tab_width = state.active_tab_width();
            let op = state.sort_choice.op();
            state.edit_with(|text, sel| textops::line_op(text, sel, op, tab_width));
            state.set_editor_keyboard(true);
        }
        Msg::SortClose => {
            state.sort_dialog = false;
            state.set_editor_keyboard(true);
        }
        Msg::PromptInput(value) => {
            if let Some(prompt) = &mut state.prompt {
                prompt.value = value;
            }
        }
        Msg::PromptSubmit => {
            let Some(prompt) = state.prompt.take() else {
                return Task::none();
            };
            let tab_width = state.active_tab_width();
            match prompt.kind {
                PromptKind::RemoveEveryNth => match prompt.value.trim().parse::<usize>() {
                    Ok(n) if (2..=100).contains(&n) => {
                        state.edit_with(|text, sel| {
                            textops::line_op(
                                text,
                                sel,
                                textops::LineOp::RemoveEveryNth(n),
                                tab_width,
                            )
                        });
                        state.status = format!("Rimossa ogni {n}ª riga");
                    }
                    _ => state.status = "N deve essere un intero tra 2 e 100".to_string(),
                },

                PromptKind::NumberConverter => match tools::number_report(&prompt.value) {
                    Some(report) => {
                        state.info = Some(("Convertitore numerico".to_string(), report));
                    }
                    None => state.status = "Numero non valido".to_string(),
                },

                PromptKind::LoremIpsum => {
                    let paragraphs = prompt
                        .value
                        .trim()
                        .parse::<usize>()
                        .unwrap_or(1)
                        .clamp(1, 20);
                    let text = tools::lorem(paragraphs);
                    state.edit_with(|source, sel| Some(textops::insert(source, sel, &text, None)));
                    state.status = format!("Inseriti {paragraphs} paragrafi di testo segnaposto");
                }
                PromptKind::PlayMacroN => {
                    let times = prompt
                        .value
                        .trim()
                        .parse::<usize>()
                        .unwrap_or(1)
                        .clamp(1, 100);
                    replay_macro(state, times);
                }
                PromptKind::SessionSave => {
                    save_named_session(state, &prompt.value);
                }
                PromptKind::FontFamily => {
                    let family = prompt.value.trim();
                    state
                        .settings
                        .set_font_family((!family.is_empty()).then_some(family));
                    state.apply_settings();
                    state.status = match state.settings.font_family() {
                        Some(family) => format!("Famiglia carattere: {family}"),
                        None => "Famiglia carattere: automatica".to_string(),
                    };
                }
                PromptKind::TerminalCmd => {
                    state.settings.set_terminal_cmd(prompt.value.trim());
                    state.status = if state.settings.terminal_cmd().is_empty() {
                        "Terminale esterno: automatico".to_string()
                    } else {
                        format!("Terminale esterno: {}", state.settings.terminal_cmd())
                    };
                }
                PromptKind::ExternalViewer => {
                    state
                        .settings
                        .set_preview_external_viewer_command(prompt.value.trim());
                    state.status = match state.settings.preview_external_viewer() {
                        Some(cmd) => format!("Visualizzatore PDF esterno: {cmd}"),
                        None => "Visualizzatore PDF esterno: predefinito".to_string(),
                    };
                }
                PromptKind::AutobackupDir => {
                    state.settings.set_autobackup_dir(prompt.value.trim());
                    state.last_autobackup = Some(Instant::now());
                    state.status = if state.settings.autobackup_dir().is_empty() {
                        "Autobackup: accanto al file".to_string()
                    } else {
                        format!("Autobackup in {}", state.settings.autobackup_dir())
                    };
                }
                PromptKind::CwlDirs => {
                    let dirs: Vec<String> = prompt
                        .value
                        .split([';', ':'])
                        .map(|part| part.trim().to_string())
                        .filter(|part| !part.is_empty())
                        .collect();
                    state.settings.set_cwl_directories(&dirs);
                    state.cwl_model = None;
                    state.cwl_model_root = None;
                    let mut parsed = Vec::new();
                    for dir in &dirs {
                        if let Ok(entries) = fs::read_dir(dir) {
                            for entry in entries.flatten() {
                                let path = entry.path();
                                if path.extension().is_some_and(|ext| ext == "cwl")
                                    && let Ok(text) = fs::read_to_string(&path)
                                {
                                    let name = path
                                        .file_stem()
                                        .map(|stem| stem.to_string_lossy().into_owned())
                                        .unwrap_or_default();
                                    parsed.push(oxi_cwl::parse_cwl(&text, &name, path.to_str()));
                                }
                            }
                        }
                    }
                    let packages = oxi_cwl::CwlModel::from_packages(parsed, &[])
                        .package_names()
                        .len();
                    state.status = format!(
                        "CWL: {packages} pacchetti caricati da {} directory",
                        dirs.len()
                    );
                }
                PromptKind::UpdateInstall => {
                    if !prompt.value.trim().eq_ignore_ascii_case("installa") {
                        state.pending_update = None;
                        state.status = "Aggiornamento annullato".to_string();
                    } else if std::env::var_os("OXIPAD_NO_UPDATE_CHECK").is_some() {
                        state.pending_update = None;
                        state.status =
                            "Aggiornamento simulato nei test (rete disabilitata)".to_string();
                    } else if let Some((tag, url, size, sha_url)) = state.pending_update.take() {
                        state.status = format!("Scaricamento aggiornamento {tag}…");
                        return start_update_download(url, size, sha_url);
                    } else {
                        state.status = "Nessun aggiornamento in attesa".to_string();
                    }
                }
                PromptKind::PasteImageName => {
                    let Some((width, height, bytes)) = state.pending_clipboard_image.take() else {
                        state.status = "Nessuna immagine in attesa".to_string();
                        return Task::none();
                    };
                    let mut name = prompt.value.trim().to_string();
                    if name.is_empty() || name.contains(['/', '\\']) {
                        state.status = "Nome immagine non valido".to_string();
                        return Task::none();
                    }
                    if !name.to_ascii_lowercase().ends_with(".png") {
                        name.push_str(".png");
                    }
                    let dir = active_path(state)
                        .and_then(|path| path.parent().map(std::path::Path::to_path_buf))
                        .unwrap_or_else(|| state.file_browser_root.clone());
                    let target = dir.join(&name);
                    let encoded = (|| -> Result<(), String> {
                        let buffer = ::image::RgbaImage::from_raw(width, height, bytes)
                            .ok_or("dati immagine non validi")?;
                        let mut png = Vec::new();
                        ::image::DynamicImage::ImageRgba8(buffer)
                            .write_to(
                                &mut std::io::Cursor::new(&mut png),
                                ::image::ImageFormat::Png,
                            )
                            .map_err(|error| error.to_string())?;
                        fs::write(&target, png).map_err(|error| error.to_string())
                    })();
                    match encoded {
                        Ok(()) => {
                            let snippet = format!("\\includegraphics{{{name}}}");
                            state.edit_with(|text, sel| {
                                Some(textops::insert(text, sel, &snippet, None))
                            });
                            state.status = format!("Immagine salvata: {}", target.display());
                        }
                        Err(error) => {
                            state.status = format!("Immagine non salvata: {error}");
                        }
                    }
                }
                PromptKind::GitNewBranch => {
                    let name = prompt.value.trim().to_string();
                    let Some((root, _, _)) = state.git_tab_snapshot.clone() else {
                        state.status = "Nessun repository Git".to_string();
                        return Task::none();
                    };
                    return Task::perform(
                        async move { gitview::create_branch(&root, &name) },
                        Msg::GitOpDone,
                    );
                }
                PromptKind::FileNewFile | PromptKind::FileNewFolder | PromptKind::FileRename => {
                    let name = prompt.value.trim().to_string();
                    let target = state.file_op_target.take();
                    let valid_name = !name.is_empty()
                        && name != "."
                        && name != ".."
                        && !name.contains(['/', '\\']);
                    if !valid_name {
                        state.status = "Nome non valido".to_string();
                    } else if let Some(target) = target {
                        let result = match prompt.kind {
                            PromptKind::FileNewFile => {
                                let path = target.join(&name);
                                fs::OpenOptions::new()
                                    .write(true)
                                    .create_new(true)
                                    .open(&path)
                                    .map(|_| ())
                                    .map_err(|e| e.to_string())
                            }
                            PromptKind::FileNewFolder => {
                                fs::create_dir(target.join(&name)).map_err(|e| e.to_string())
                            }
                            _ => {
                                let new_path = target
                                    .parent()
                                    .map_or_else(|| PathBuf::from(&name), |p| p.join(&name));
                                if new_path.exists() {
                                    Err("Un elemento con questo nome esiste già".to_string())
                                } else {
                                    fs::rename(&target, &new_path).map_err(|e| e.to_string())
                                }
                            }
                        };
                        state.status = match result {
                            Ok(()) => format!("Fatto: {name}"),
                            Err(error) => format!("Operazione non riuscita: {error}"),
                        };
                        state.refresh_file_browser();
                        state.refresh_project_includes();
                    }
                }
                PromptKind::PreviewZoom => {
                    let parsed = prompt
                        .value
                        .trim()
                        .trim_end_matches('%')
                        .trim()
                        .parse::<f32>();
                    match parsed {
                        Ok(percent) if percent > 0.0 => {
                            if let Some(tab) = state.active() {
                                let page = state.pdf_views.get(&tab).map_or(0, |(page, _)| *page);
                                state
                                    .pdf_views
                                    .insert(tab, (page, (percent / 100.0).clamp(0.1, 4.0)));
                                return request_pdf_preview(state);
                            }
                        }
                        _ => state.status = "Zoom non valido: usa una percentuale".to_string(),
                    }
                }
                PromptKind::WritingGoal => match prompt.value.trim().parse::<usize>() {
                    Ok(goal) => {
                        state.writing_goal = goal;
                        let words = state
                            .active_editor()
                            .map_or(0, |editor| textops::word_count(editor.text()).0);
                        state.status = if goal == 0 {
                            "Obiettivo di scrittura rimosso".to_string()
                        } else {
                            format!("Obiettivo: {words}/{goal} parole")
                        };
                    }
                    Err(_) => state.status = "Obiettivo: inserisci un numero di parole".to_string(),
                },
                PromptKind::WrapEnvironment => {
                    let env = prompt.value.trim().to_string();
                    if env.is_empty() {
                        state.status = "Nome ambiente vuoto".to_string();
                    } else {
                        let mode = state
                            .active_editor()
                            .map_or(HighlightMode::Latex, Editor::highlight_mode);
                        let html = matches!(mode, HighlightMode::Markdown);
                        let (before, after) = if html {
                            (format!("<{env}>"), format!("</{env}>"))
                        } else {
                            (format!("\\begin{{{env}}}"), format!("\\end{{{env}}}"))
                        };
                        state
                            .edit_with(|text, sel| Some(textops::wrap(text, sel, &before, &after)));
                    }
                }
                PromptKind::LspRename => {
                    return start_lsp_rename(state, prompt.value.trim().to_string());
                }
                PromptKind::IndentWidth => match prompt.value.trim().parse::<i64>() {
                    Ok(width) if (1..=16).contains(&width) => {
                        state.settings.set_tab_width(width);
                        state.apply_settings();
                        state.status = format!("Larghezza rientro: {width}");
                    }
                    _ => state.status = "Larghezza rientro: intero tra 1 e 16".to_string(),
                },
                PromptKind::ColumnEditor => {
                    let (column, text) = prompt.value.split_once(',').unwrap_or(("1", ""));
                    match column.trim().parse::<usize>() {
                        Ok(column) if column >= 1 => {
                            let inserted = text.trim_start().to_string();
                            state.edit_with(|source, sel| {
                                textops::column_insert(source, sel, column, &inserted)
                            });
                            state.status = format!("Testo inserito alla colonna {column}");
                        }
                        _ => state.status = "Colonna non valida: usa «colonna,testo»".to_string(),
                    }
                }
                PromptKind::WrapLines => match prompt.value.trim().parse::<usize>() {
                    Ok(width) if (20..=500).contains(&width) => {
                        apply_text_transform(state, &format!("Riga spezzata a {width}"), |text| {
                            Some(tools::wrap_text(text, width))
                        });
                    }
                    _ => state.status = "Larghezza: intero tra 20 e 500".to_string(),
                },
                PromptKind::FindOpenDocuments => {
                    let query = prompt.value.trim().to_string();
                    if query.is_empty() {
                        state.status = "Cerca nei documenti aperti: query vuota".to_string();
                    } else {
                        let snapshot = state.model.snapshot();
                        let mut total = 0usize;
                        let mut body = String::new();
                        for tab in snapshot.tabs.iter() {
                            let Some(editor) = state.documents.get(&tab.id) else {
                                continue;
                            };
                            let name = match &tab.title {
                                oxi_ui_model::TabTitle::Name(name) => name.clone(),
                                oxi_ui_model::TabTitle::Untitled => "Senza nome".to_string(),
                            };
                            for (index, line) in editor.text().lines().enumerate() {
                                if line.contains(&query) {
                                    total += 1;
                                    if total <= 100 {
                                        body.push_str(&format!(
                                            "{name}:{}: {}\n",
                                            index + 1,
                                            line.trim()
                                        ));
                                    }
                                }
                            }
                        }
                        let header = format!(
                            "{total} occorrenze in {} documenti\n\n",
                            snapshot.tabs.len()
                        );
                        state.info = Some((
                            "Cerca nei documenti aperti".to_string(),
                            if total == 0 {
                                format!("Nessuna occorrenza di {query:?}.\n")
                            } else {
                                format!("{header}{body}")
                            },
                        ));
                        state.status = format!("Cerca nei documenti aperti: {total} occorrenze");
                    }
                }
                PromptKind::BibWizardField => {
                    if let Some(mut draft) = state.bib_wizard.take() {
                        draft.take_value(prompt.value.clone());
                        if draft.done() {
                            let entry = draft.render();
                            state.edit_with(|_, sel| {
                                let (start, end) = (sel.0.min(sel.1), sel.0.max(sel.1));
                                Some(textops::Edit {
                                    start,
                                    end,
                                    text: entry.clone(),
                                    selection: (start + entry.len(), start + entry.len()),
                                })
                            });
                            state.status = "Voce BibTeX inserita".to_string();
                        } else {
                            let hint = draft.current().map_or_else(
                                || "Chiave BibTeX".to_string(),
                                |field| {
                                    format!(
                                        "Campo {}/{}: {field}",
                                        draft.index + 1,
                                        draft.fields.len()
                                    )
                                },
                            );
                            state.bib_wizard = Some(draft);
                            state.prompt = Some(Prompt {
                                title: "BibTeX Wizard".to_string(),
                                hint,
                                value: String::new(),
                                kind: PromptKind::BibWizardField,
                            });
                        }
                    }
                }

                PromptKind::ShortcutChord => {
                    let Some(target) = state.shortcut_edit_target.take() else {
                        return Task::none();
                    };
                    let chord = prompt.value.trim().to_string();
                    if chord.is_empty() {
                        state.settings.clear_shortcut_override(&target);
                        state.status = format!("Scorciatoia predefinita ripristinata: {target}");
                    } else if menu::Chord::parse(&chord).is_none() {
                        state.status = format!("Scorciatoia non valida: {chord}");
                    } else {
                        state.settings.set_shortcut_override(&target, &chord);
                        state.status = format!("Scorciatoia {chord} assegnata a {target}");
                    }
                }
            }
            state.set_editor_keyboard(state.prompt.is_none());
            if state.prompt.is_some() {
                return operation::focus(PROMPT_INPUT);
            }
        }
        Msg::PromptClose => {
            state.prompt = None;
            state.bib_wizard = None;
            state.set_editor_keyboard(true);
        }
        Msg::ChooserPick(index) => {
            let Some(chooser) = state.chooser.take() else {
                return Task::none();
            };
            match chooser.kind {
                ChooserKind::TextConvert => {
                    let Some((label, op)) = tools::CONVERSIONS.get(index) else {
                        return Task::none();
                    };
                    let (input, _) = current_text_or_selection(state);
                    match op(&input) {
                        Ok(output) => {
                            state.edit_with(|source, sel| {
                                Some(textops::insert(source, sel, &output, None))
                            });
                            state.status = format!("Convertito: {label}");
                        }
                        Err(error) => state.status = format!("{label}: {error}"),
                    }
                }
                ChooserKind::Sessions => {
                    if index == 0 {
                        state.prompt = Some(Prompt {
                            title: "Salva sessione corrente".to_string(),
                            hint: "Nome della sessione".to_string(),
                            value: "sessione".to_string(),
                            kind: PromptKind::SessionSave,
                        });
                    } else if index == 1 {
                        let files = session_files();
                        if files.is_empty() {
                            state.status = "Nessuna sessione da eliminare".to_string();
                        } else {
                            state.chooser = Some(Chooser {
                                title: "Elimina sessione".to_string(),
                                items: files.iter().map(|path| session_name(path)).collect(),
                                kind: ChooserKind::SessionsDelete,
                                data: Vec::new(),
                            });
                        }
                    } else if let Some(path) = session_files().get(index - 2) {
                        load_named_session(state, path);
                    } else {
                        state.status = "Sessione non trovata".to_string();
                    }
                }
                ChooserKind::SessionsDelete => {
                    if let Some(path) = session_files().get(index) {
                        let name = session_name(path);
                        match fs::remove_file(path) {
                            Ok(()) => state.status = format!("Sessione eliminata: {name}"),
                            Err(error) => state.status = format!("Sessione non eliminata: {error}"),
                        }
                    } else {
                        state.status = "Sessione non trovata".to_string();
                    }
                }
                ChooserKind::Recipe => {
                    let Some(name) = chooser.items.get(index).cloned() else {
                        return Task::none();
                    };
                    return update(state, Msg::Activate(Action::BuildProfile(name)));
                }
                ChooserKind::ProjectTask => {
                    let Some(command) = chooser.data.get(index).cloned() else {
                        return Task::none();
                    };
                    let Some(name) = chooser.items.get(index).cloned() else {
                        return Task::none();
                    };
                    // `save:` delle attività tasks.json: salva prima di eseguire.
                    {
                        let dir = active_path(state)
                            .and_then(|path| path.parent().map(Path::to_path_buf))
                            .unwrap_or_else(|| state.file_browser_root.clone());
                        let ctx = task_context_for(state, &dir);
                        let templates =
                            oxi_build::zed_tasks::load_tasks(&[dir.clone(), paths::config_dir()]);
                        let save = oxi_build::zed_tasks::resolve_tasks(&templates, &ctx)
                            .iter()
                            .find(|task| task.label == name)
                            .map(|task| task.save);
                        match save {
                            Some(oxi_build::zed_tasks::SaveAction::Current) => {
                                state.save_active();
                            }
                            Some(oxi_build::zed_tasks::SaveAction::All) => {
                                let tabs: Vec<TabId> = state
                                    .model
                                    .snapshot()
                                    .tabs
                                    .iter()
                                    .filter(|tab| tab.modified && tab.path.is_some())
                                    .map(|tab| tab.id)
                                    .collect();
                                for tab in tabs {
                                    state.save_tab(tab);
                                }
                            }
                            _ => {}
                        }
                    }
                    let dir = active_path(state)
                        .and_then(|path| path.parent().map(Path::to_path_buf))
                        .unwrap_or_else(|| state.file_browser_root.clone());
                    let timeout = match state.settings.build_timeout() {
                        0 => Duration::MAX,
                        seconds => Duration::from_secs(seconds),
                    };
                    state.panels.bottom_open = true;
                    state.panels.bottom_tab = 0;
                    state.build_output.push_str(&format!("$ {command}\n"));
                    return Task::perform(
                        async move {
                            let context = oxi_build::BuildContext {
                                path: None,
                                line: 1,
                                column: 1,
                                output_dir: None,
                                root_file: None,
                                quote_paths: false,
                                windows: cfg!(windows),
                            };
                            let launch = oxi_build::profiles::launch_command(
                                &command,
                                &context,
                                false,
                                cfg!(windows),
                            );
                            let result = std::thread::spawn(move || {
                                process::run(&launch.program, &launch.args, Some(&dir), timeout)
                            })
                            .join()
                            .unwrap_or_else(|_| {
                                Err(std::io::Error::other("thread attività interrotta"))
                            });
                            match result {
                                Ok(output) => format!(
                                    "{}{}",
                                    output.combined(),
                                    if output.success() {
                                        format!("✓ {name}\n")
                                    } else {
                                        format!("✗ {name} uscita {:?}\n", output.status)
                                    }
                                ),
                                Err(error) => format!("{name}: {error}\n"),
                            }
                        },
                        Msg::TaskDone,
                    );
                }
                ChooserKind::Theme => {
                    let Some(name) = chooser.items.get(index).cloned() else {
                        return Task::none();
                    };
                    state.settings.set_theme(&name);
                    state.apply_settings();
                    state.status = format!("Tema: {name}");
                }
                ChooserKind::Language => {
                    let chosen = match index {
                        0 => None,
                        1 => Some("it"),
                        2 => Some("en"),
                        3 => Some("de"),
                        4 => Some("es"),
                        5 => Some("fr"),
                        6 => Some("pl"),
                        7 => Some("ru"),
                        8 => Some("zh"),
                        9 => Some("hi"),
                        _ => None,
                    };
                    state.settings.set_language(chosen);
                    state.status = format!(
                        "Lingua interfaccia: {}",
                        i18n::language_display(&i18n::effective_language(&state.settings))
                    );
                }
                ChooserKind::ExportFormat => {
                    let Some(format) = EXPORT_FORMATS.get(index).copied() else {
                        return Task::none();
                    };
                    let name = export_name_for(state, format);
                    state.status =
                        format!("Esporta come {}: scegli dove salvare...", format.label());
                    return Task::perform(save_as_dialog(name), move |path| {
                        Msg::ExportFormatPicked(format, path)
                    });
                }
                ChooserKind::Citation => {
                    let Some(entry) = state.citation_keys.get(index).cloned() else {
                        return Task::none();
                    };
                    let mut applied = false;
                    state.edit_with(|text, sel| {
                        let edit = latex_tools::citation_edit(text, sel, &entry.key);
                        applied = true;
                        Some(textops::Edit {
                            start: edit.start,
                            end: edit.end,
                            text: edit.text,
                            selection: edit.selection,
                        })
                    });
                    if applied {
                        state.status = format!("Citazione inserita: {}", entry.key);
                    }
                }
                ChooserKind::BibWizard => {
                    let Some(entry) = latex_tools::BIB_TYPES.get(index) else {
                        return Task::none();
                    };
                    begin_bib_wizard(state, entry.kind, entry.required);
                }
                ChooserKind::LatexWizard => {
                    let Some((_, snippet, caret)) = latex_tools::WIZARD_TEMPLATES.get(index) else {
                        return Task::none();
                    };
                    let snippet = (*snippet).to_string();
                    let caret = *caret;
                    state.edit_with(|_, sel| {
                        let (start, end) = (sel.0.min(sel.1), sel.0.max(sel.1));
                        Some(textops::Edit {
                            start,
                            end,
                            text: snippet.clone(),
                            selection: (start + caret, start + caret),
                        })
                    });
                    state.status = "Snippet LaTeX inserito".to_string();
                }
                ChooserKind::Symbols => {
                    let Some((_, command)) = latex_tools::SYMBOLS.get(index) else {
                        return Task::none();
                    };
                    let command = (*command).to_string();
                    state.edit_with(|text, sel| {
                        let edit = latex_tools::insert_command_edit(text, sel, &command);
                        Some(textops::Edit {
                            start: edit.start,
                            end: edit.end,
                            text: edit.text,
                            selection: edit.selection,
                        })
                    });
                    state.status = format!("Simbolo inserito: {command}");
                }
                ChooserKind::ExternalTools => {
                    let Some((tool, _)) = latex_tools::EXTERNAL_TOOLS.get(index) else {
                        return Task::none();
                    };
                    let tool = (*tool).to_string();
                    let available = std::process::Command::new(&tool)
                        .arg("--version")
                        .output()
                        .is_ok();
                    if available {
                        run_external_tool_action(state, &tool);
                    } else {
                        state.status = format!("{tool} non installato");
                        state.info = Some((
                            tool.to_string(),
                            format!(
                                "{tool} non è installato.\n\nInstalla TeX Live (o il pacchetto che lo contiene) e riprova."
                            ),
                        ));
                    }
                }
                ChooserKind::Recents => {
                    let Some(path) = chooser.data.get(index) else {
                        return Task::none();
                    };
                    let path = PathBuf::from(path);
                    if path.is_file() {
                        let events = state.model.apply(Command::OpenPaths(vec![path.clone()]));
                        state.handle_events(events);
                        state.status = format!("Ripristinato {}", path.display());
                    } else {
                        state.status = format!("{}: file non trovato", path.display());
                    }
                }
                ChooserKind::Shortcuts => {
                    let Some((path, shortcut)) = state.shortcut_targets.get(index).cloned() else {
                        return Task::none();
                    };
                    state.shortcut_edit_target = Some(path.clone());
                    state.prompt = Some(Prompt {
                        title: "Editor scorciatoie".to_string(),
                        hint: "Nuova scorciatoia (es. Ctrl+Alt+K; vuoto = predefinita)".to_string(),
                        value: shortcut,
                        kind: PromptKind::ShortcutChord,
                    });
                }
            }
            state.set_editor_keyboard(state.prompt.is_none());
            if state.prompt.is_some() {
                return operation::focus(PROMPT_INPUT);
            }
        }
        Msg::ChooserClose => {
            state.chooser = None;
            state.set_editor_keyboard(true);
        }
        Msg::ReplaceInput(value) => state.replace_text = value,
        Msg::ReplaceOne => replace_current(state),
        Msg::ReplaceAll => replace_all(state),
        Msg::InfoClose => state.info = None,
        Msg::CloseMenus => state.close_menus(),
        Msg::Tab(id) => {
            state.maybe_reload_settings();
            state.load_deferred_tab(id);
            state.model.apply(Command::ActivateTab(id));
            state.close_menus();
            state.set_editor_keyboard(true);
            state.sync_file_browser_root();
            state.refresh_file_browser();
            state.refresh_project_includes();
            if state.panels.left_tab == 1 {
                state.refresh_outline();
            }
            if state.panels.right_open {
                state.refresh_markdown();
            }
            if state.panels.bottom_open && state.panels.bottom_tab == 4 {
                state.refresh_spreadsheet();
            }
            state.ensure_git();
            state.update_bracket_match();
            state.update_editor_diagnostics();
        }
        Msg::PanelEditor(panel, action) => {
            state.focus_panel_tab(panel);
            if let EditorMsg::ContextMenu { x, y } = action {
                open_editor_context_menu(state, Some(panel), x, y);
                return Task::none();
            }
            let task = update(state, Msg::Editor(action));
            state.sync_cursor_from(panel);
            return task;
        }
        Msg::ContextMenuRun(action) => {
            state.context_menu = None;
            state.set_editor_keyboard(true);
            return run_action(state, action);
        }
        Msg::SpellReplace(start, end, replacement) => {
            state.context_menu = None;
            state.set_editor_keyboard(true);
            state.edit_with(|text, _| {
                Some(textops::Edit {
                    start,
                    end: end.min(text.len()),
                    text: replacement.clone(),
                    selection: (start + replacement.len(), start + replacement.len()),
                })
            });
            state.status = "Correzione applicata".to_string();
        }
        Msg::SpellSelect(start, end) => {
            state.context_menu = None;
            state.set_editor_keyboard(true);
            if let Some(editor) = state.active_editor_mut() {
                let len = editor.buffer().len_bytes() as usize;
                editor.set_selection(Selection {
                    anchor: ByteOffset(start.min(len) as u64),
                    head: ByteOffset(end.min(len) as u64),
                });
                editor.ensure_cursor_visible();
            }
        }
        Msg::SpellAddWord(word) => {
            state.context_menu = None;
            state.set_editor_keyboard(true);
            if state.settings.add_spell_user_word(&word) {
                state.status = format!("«{word}» aggiunto al dizionario");
            } else {
                state.status = format!("«{word}» già nel dizionario");
            }
            let lower = word.to_lowercase();
            state.spell_words.retain(|w| w.to_lowercase() != lower);
            state.update_editor_diagnostics();
        }
        Msg::SpellIgnoreWord(word) => {
            state.context_menu = None;
            state.set_editor_keyboard(true);
            let lower = word.to_lowercase();
            state.spell_ignored.insert(lower.clone());
            state.spell_words.retain(|w| w.to_lowercase() != lower);
            state.update_editor_diagnostics();
            state.status = format!("«{word}» ignorata nella sessione");
        }
        Msg::SemanticJump => {
            state.context_menu = None;
            state.set_editor_keyboard(true);
            semantic_jump(state);
        }
        Msg::OpenWikilink(target) => {
            state.context_menu = None;
            state.set_editor_keyboard(true);
            open_wikilink_target(state, &target);
        }
        Msg::OpenExternalUrl(url) => {
            state.context_menu = None;
            state.set_editor_keyboard(true);
            state.status = open_url(&url);
        }
        Msg::ContextMenuClose => {
            state.context_menu = None;
            state.tab_context = None;
            state.set_editor_keyboard(true);
        }
        Msg::TabContextMenu(tab) => {
            state.tab_context = Some(tab);
            state.set_editor_keyboard(false);
        }
        Msg::TabContextRun(action, tab) => {
            state.tab_context = None;
            state.set_editor_keyboard(true);
            match action {
                Action::OpenContainingFolder | Action::PinRecentToggle => {
                    let path = state
                        .model
                        .snapshot()
                        .tabs
                        .iter()
                        .find(|entry| entry.id == tab)
                        .and_then(|entry| entry.path.clone());
                    match path {
                        Some(path) if matches!(action, Action::OpenContainingFolder) => {
                            state.status = open_containing_folder(&path);
                        }
                        Some(path) => {
                            let pinned = state.settings.toggle_pinned(&path);
                            state.status = format!(
                                "{}: {}",
                                if pinned {
                                    "Fissato nei recenti"
                                } else {
                                    "Rimosso dai fissati"
                                },
                                path.display()
                            );
                        }
                        None => state.status = "Documento senza percorso".to_string(),
                    }
                }
                _ => {
                    let _ = update(state, Msg::Tab(tab));
                    return run_action(state, action);
                }
            }
        }
        Msg::CloseTab(id) => {
            state.close(Command::CloseTab {
                tab: id,
                unsaved: UnsavedPolicy::Ask,
            });
            state.close_menus();
        }
        Msg::MarkdownPreviewEditor(action) => {
            // Sorgente dell'anteprima Markdown grande (read-only).
            if let Some(tab) = state.active()
                && let Some(cache) = state.markdown_cache.get_mut(&tab)
                && let Some(editor) = cache.source_editor.as_mut()
            {
                let _ = editor.handle(action);
            }
        }
        Msg::Editor(action) => {
            let is_key = matches!(action, EditorMsg::Key(_));
            let completion_key = matches!(
                &action,
                EditorMsg::Key(input)
                    if matches!(
                        input.key,
                        oxi_editor::Key::Text(_)
                            | oxi_editor::Key::Enter
                            | oxi_editor::Key::Tab
                            | oxi_editor::Key::Backspace
                    )
            );
            if is_key {
                oxi_editor::bench::key_begin();
            }
            if state.macro_recording
                && let EditorMsg::Key(input) = &action
            {
                state.macro_steps.push(macro_step_of(input));
            }
            if let EditorMsg::ContextMenu { x, y } = action {
                open_editor_context_menu(state, None, x, y);
                return Task::none();
            }
            // Ctrl+rotella: stessa logica di ZoomIn/ZoomOut (globale o
            // per pannello in split), non le metriche standalone.
            if let EditorMsg::Zoom(delta) = action {
                for _ in 0..delta.unsigned_abs() {
                    let _ = run_action(
                        state,
                        if delta > 0 {
                            Action::ZoomIn
                        } else {
                            Action::ZoomOut
                        },
                    );
                }
                return Task::none();
            }
            if matches!(action, EditorMsg::Click { .. } | EditorMsg::Drag { .. }) {
                state.set_editor_keyboard(true);
                state.terminal_focused = false;
                state.completion_open = false;
                state.completion_items.clear();
            }
            // Ctrl+C/X/V/S dall'editor: la subscription globale non
            // li riceve (eventi catturati dal widget focussato), li
            // gestiamo qui prima dell'editor (che li ignora).
            if let EditorMsg::Key(input) = &action
                && input.ctrl
                && let oxi_editor::Key::Text(text) = &input.key
            {
                let has_selection = state
                    .active_editor()
                    .is_some_and(|editor| !editor.selected_text().is_empty());
                match text.to_lowercase().as_str() {
                    "c" if has_selection => return state.copy_selection(false),
                    "x" if has_selection => return state.copy_selection(true),
                    "v" => return iced::clipboard::read().map(Msg::Paste),
                    "s" => return run_action(state, Action::Save),
                    _ => {}
                }
            }
            // Popup di completamento aperto: Invio/Tab accettano la
            // scelta, Su/Giù cambiano selezione. Intercettato QUI,
            // prima dell'editor: il widget pubblica comunque
            // l'evento e l'Invio inseriva un newline concorrente.
            if state.completion_open
                && let EditorMsg::Key(input) = &action
            {
                let total = if state.completion_items.is_empty() {
                    state.lsp_completions.len()
                } else {
                    state.completion_items.len()
                };
                if total > 0 {
                    match input.key {
                        oxi_editor::Key::Enter | oxi_editor::Key::Tab => {
                            let index = state.completion_selected.min(total - 1);
                            state.accept_completion(index);
                            state.set_editor_keyboard(true);
                            return Task::none();
                        }
                        oxi_editor::Key::Down => {
                            state.completion_selected = (state.completion_selected + 1) % total;
                            return Task::none();
                        }
                        oxi_editor::Key::Up => {
                            state.completion_selected =
                                (state.completion_selected + total - 1) % total;
                            return Task::none();
                        }
                        _ => {}
                    }
                }
            }
            let mut refresh_task = Task::none();
            let mut follow_sync = false;
            if let Some(tab) = state.active()
                && let Some(editor) = state.documents.get_mut(&tab)
            {
                let before = editor.revision();
                let before_len = editor.text().len();
                let selection_before = editor.selection();
                if editor.handle(action) {
                    let after = editor.revision();
                    state
                        .doc_stats
                        .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
                    follow_sync = after != before || editor.selection() != selection_before;
                    if after != before && !state.snippet_stops.is_empty() {
                        // I tabstop snippet seguono l'edit corrente.
                        let delta = editor.text().len() as i64 - before_len as i64;
                        let caret_before = selection_before.head.0 as usize;
                        for stop in &mut state.snippet_stops {
                            if stop.0 > caret_before {
                                stop.0 = (stop.0 as i64 + delta).max(0) as usize;
                            } else if caret_before >= stop.0 && caret_before <= stop.0 + stop.1 {
                                stop.1 = (stop.1 as i64 + delta).max(0) as usize;
                            }
                        }
                    }
                    if after != before {
                        state.model.apply(Command::SetModified {
                            tab,
                            modified: true,
                        });
                        if oxi_editor::bench::panel_debounce_disabled() {
                            if state.panels.left_open && state.panels.left_tab == 1 {
                                state.refresh_outline();
                            }
                            if state.panels.right_open {
                                state.refresh_markdown();
                            }
                        } else {
                            refresh_task = state.schedule_panel_refresh();
                        }
                    }
                    if after != before && state.settings.trigger_on_edit() {
                        let latex = state
                            .model
                            .snapshot()
                            .tabs
                            .iter()
                            .find(|entry| entry.id == tab)
                            .and_then(|entry| entry.path.as_deref())
                            .is_some_and(|path| {
                                path.extension().and_then(OsStr::to_str) == Some("tex")
                            });
                        if latex {
                            state.build_edit_generation += 1;
                            let generation = state.build_edit_generation;
                            let delay =
                                Duration::from_millis(state.settings.trigger_on_edit_delay_ms());
                            if tokio::runtime::Handle::try_current().is_ok() {
                                return Task::perform(tokio::time::sleep(delay), move |()| {
                                    Msg::BuildEditDebounce(generation)
                                });
                            }
                        }
                    }
                }
            }
            if completion_key && follow_sync {
                state.refresh_local_completion(false);
            }
            if follow_sync {
                state.update_calltip();
                state.update_bracket_match();
            }
            if follow_sync && let Some(task) = markdown_scroll_sync_task(state) {
                refresh_task = Task::batch([refresh_task, task]);
            }
            if follow_sync && let Some(task) = maybe_schedule_sync_follow(state) {
                refresh_task = Task::batch([refresh_task, task]);
            }
            if is_key {
                oxi_editor::bench::key_update_done();
            }
            return refresh_task;
        }
        Msg::RefCheckClose => {
            state.refcheck_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::RefCheckGoto(index) => {
            if let Some((_, _, file, line)) = state.refcheck_items.get(index).cloned() {
                let line1 = line + 1;
                state.refcheck_open = false;
                state.set_editor_keyboard(true);
                if let Some(path) = file {
                    state.open_path_at(path, line1, 1);
                } else if let Some(tab) = state.active()
                    && let Some(editor) = state.documents.get_mut(&tab)
                {
                    let at = editor.offset_for(line, 0);
                    editor.set_selection(Selection::caret(at));
                }
            }
        }
        Msg::PanelsRefresh(generation) => {
            if generation == state.panel_refresh_generation {
                if state.panels.left_open && state.panels.left_tab == 1 {
                    state.refresh_outline();
                }
                if state.panels.right_open {
                    state.refresh_markdown();
                }
            }
            state.ensure_git();
            state.update_editor_diagnostics();
        }
        Msg::Key(event) => {
            if let keyboard::Event::KeyPressed { key, modifiers, .. } = event {
                if state.open_top.is_some()
                    && let Some(task) = menu_view::menu_key(state, &key)
                {
                    return task;
                }
                if matches!(&key, keyboard::Key::Named(Named::F10)) && state.open_top.is_none() {
                    let first = state.menus()[0].items.iter().position(Entry::is_selectable);
                    state.open_top = Some(0);
                    state.open_path.clear();
                    state.menu_hover = first.map(|i| vec![i]);
                    state.menu_scroll.clear();
                    state.menu_generation = state.menu_generation.wrapping_add(1);
                    state.menu_hover_switch = false;
                    state.set_editor_keyboard(false);
                    return Task::none();
                }
                // Terminale integrato con focus: i tasti vanno grezzi
                // alla PTY (niente più riga/form di comando).
                if state.terminal_focused {
                    if matches!(key, keyboard::Key::Named(Named::Escape)) {
                        state.terminal_focused = false;
                        state.set_editor_keyboard(true);
                        return Task::none();
                    }
                    return match terminal_key_bytes(&key, modifiers) {
                        Some(bytes) => terminal_write_bytes(state, &bytes),
                        None => Task::none(),
                    };
                }
                if let Some(task) = dispatch_shortcut(state, &key, modifiers) {
                    return task;
                }
                if state.tab_drag.is_some() && matches!(key, keyboard::Key::Named(Named::Escape)) {
                    state.tab_drag = None;
                    return Task::none();
                }
                if state.math_preview.is_some()
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    state.math_preview = None;
                    state.set_editor_keyboard(true);
                    return Task::none();
                }
                if state.table_dialog.is_some()
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    state.table_dialog = None;
                    state.set_editor_keyboard(true);
                    return Task::none();
                }
                if state.outline_drag.is_some()
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    state.outline_drag = None;
                    return Task::none();
                }
                if state.popup_menu.is_some() && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    state.popup_menu = None;
                    state.set_editor_keyboard(true);
                    return Task::none();
                }
                if (state.context_menu.is_some() || state.tab_context.is_some())
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    state.context_menu = None;
                    state.tab_context = None;
                    state.set_editor_keyboard(true);
                    return Task::none();
                }
                if state.popup.is_some() && matches!(key, keyboard::Key::Named(Named::Escape)) {
                    state.close_menus();
                    return Task::none();
                }
                if state.info.is_some() && matches!(key, keyboard::Key::Named(Named::Escape)) {
                    state.info = None;
                    return Task::none();
                }
                if state.goto_anything_open {
                    match &key {
                        keyboard::Key::Named(Named::Escape) => {
                            state.goto_anything_open = false;
                            state.set_editor_keyboard(true);
                            return Task::none();
                        }
                        keyboard::Key::Named(Named::Enter) => {
                            let target = goto_anything_matches(state)
                                .get(state.goto_anything_selection)
                                .cloned();
                            if let Some(target) = target {
                                run_goto_target(state, target);
                            }
                            return Task::none();
                        }
                        keyboard::Key::Named(Named::ArrowDown) => {
                            let count = goto_anything_matches(state).len();
                            if count > 0 {
                                state.goto_anything_selection =
                                    (state.goto_anything_selection + 1) % count;
                            }
                        }
                        keyboard::Key::Named(Named::ArrowUp) => {
                            let count = goto_anything_matches(state).len();
                            if count > 0 {
                                state.goto_anything_selection =
                                    (state.goto_anything_selection + count - 1) % count;
                            }
                        }
                        _ => {}
                    }
                }
                if state.goto_open && matches!(key, keyboard::Key::Named(Named::Escape)) {
                    state.goto_open = false;
                    state.set_editor_keyboard(true);
                    return Task::none();
                }
                if state.settings_open && matches!(key, keyboard::Key::Named(Named::Escape)) {
                    state.settings_open = false;
                    return Task::none();
                }
                if state.customize_toolbar_open
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    state.customize_toolbar_open = false;
                    state.set_editor_keyboard(true);
                    return Task::none();
                }
                if matches!(key, keyboard::Key::Named(Named::Escape)) {
                    // Chiudi qualsiasi dialogo modale aperto e restituisci
                    // la tastiera all'editor (pattern esistente per gli
                    // altri overlay; senza, l'editor restava muto).
                    let mut closed = false;
                    macro_rules! close_flag {
                        ($field:ident) => {
                            if state.$field {
                                state.$field = false;
                                closed = true;
                            }
                        };
                    }
                    macro_rules! close_opt {
                        ($field:ident) => {
                            if state.$field.is_some() {
                                state.$field = None;
                                closed = true;
                            }
                        };
                    }
                    close_flag!(sort_dialog);
                    close_flag!(th_editor_open);
                    close_flag!(lt_open);
                    close_flag!(ai_open);
                    close_flag!(fmt_open);
                    close_flag!(refcheck_open);
                    close_flag!(search_replace_open);
                    close_flag!(settings_open);
                    close_flag!(palette_open);
                    close_flag!(goto_open);
                    close_flag!(goto_anything_open);
                    close_opt!(prompt);
                    close_opt!(chooser);
                    close_opt!(bib_wizard);
                    close_opt!(color_picker);
                    close_opt!(regex_tester);
                    close_opt!(profiles_ui);
                    close_opt!(pending_compare);
                    close_opt!(info);
                    if closed {
                        state.set_editor_keyboard(true);
                        return Task::none();
                    }
                }
                if state.pending_plugin.is_some()
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    state.pending_plugin = None;
                    state.set_editor_keyboard(true);
                    return Task::none();
                }
                if state.pending_odt_save.is_some()
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    state.pending_odt_save = None;
                    state.set_editor_keyboard(true);
                    return Task::none();
                }
                if state.pending_spreadsheet_save.is_some()
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    state.pending_spreadsheet_save = None;
                    state.set_editor_keyboard(true);
                    return Task::none();
                }
                if matches!(key, keyboard::Key::Named(Named::Tab))
                    && !state.completion_open
                    && !state.snippet_stops.is_empty()
                {
                    state.snippet_stop_index += 1;
                    if state.snippet_stop_index >= state.snippet_stops.len() {
                        state.snippet_stops.clear();
                        state.snippet_stop_index = 0;
                        // Ultimo Tab: cade nel comportamento editor normale.
                    } else {
                        state.select_snippet_stop();
                        return Task::none();
                    }
                }
                if state.completion_open && matches!(key, keyboard::Key::Named(Named::Escape)) {
                    state.close_local_completion(true);
                    state.set_editor_keyboard(true);
                    return Task::none();
                }
                if state.confirm_replace && matches!(key, keyboard::Key::Named(Named::Escape)) {
                    state.confirm_replace = false;
                    return Task::none();
                }
                if state.confirm_reload && matches!(key, keyboard::Key::Named(Named::Escape)) {
                    state.confirm_reload = false;
                    state.set_editor_keyboard(true);
                    return Task::none();
                }
                if (state.pending_quit || state.pending_window_close.is_some())
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    state.pending_window_close = None;
                    state.pending_quit = false;
                    return Task::none();
                }
                // Esc collassa il multi-cursore, ma solo se nessun overlay
                // (trova, palette, menu) sta intercettando il tasto.
                if state.editor_keyboard
                    && state.open_top.is_none()
                    && !state.find_open
                    && !state.palette_open
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    let changed = state
                        .active_editor_mut()
                        .is_some_and(|editor| editor.clear_extra_selections());
                    if changed {
                        state.status = "Cursori extra rimossi".to_string();
                        return Task::none();
                    }
                }
                if state.find_open {
                    match key {
                        keyboard::Key::Named(Named::Escape) => {
                            state.find_open = false;
                            state.set_editor_keyboard(true);
                        }
                        keyboard::Key::Named(Named::Enter) => {
                            find_step(state, !modifiers.shift());
                        }
                        _ => {}
                    }
                }
                if state.palette_open {
                    match key {
                        keyboard::Key::Named(Named::Escape) => {
                            state.palette_open = false;
                            state.set_editor_keyboard(true);
                        }
                        keyboard::Key::Named(Named::Enter) => {
                            if let Some((_, action, _)) = filtered_actions(state)
                                .get(state.palette_selection)
                                .cloned()
                            {
                                state.palette_open = false;
                                state.set_editor_keyboard(true);
                                return run_action(state, action);
                            }
                        }
                        keyboard::Key::Named(Named::ArrowDown) => {
                            let count = filtered_actions(state).len();
                            if count > 0 {
                                state.palette_selection = (state.palette_selection + 1) % count;
                            }
                            return palette_scroll_task(state);
                        }
                        keyboard::Key::Named(Named::ArrowUp) => {
                            let count = filtered_actions(state).len();
                            if count > 0 {
                                state.palette_selection =
                                    (state.palette_selection + count - 1) % count;
                            }
                            return palette_scroll_task(state);
                        }
                        _ => {}
                    }
                }
                if state.focus_mode
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                    && !state.find_open
                    && !state.palette_open
                {
                    return run_action(state, Action::ToggleFocusMode);
                }
            }
        }
        Msg::PaletteInput(query) => {
            state.palette_query = query;
            state.palette_selection = 0;
            return palette_scroll_task(state);
        }
        Msg::PaletteSubmit => {
            if !state.palette_open {
                return Task::none();
            }
            if let Some((_, action, _)) = filtered_actions(state)
                .get(state.palette_selection)
                .cloned()
            {
                state.palette_open = false;
                state.set_editor_keyboard(true);
                return run_action(state, action);
            }
        }
        Msg::PaletteRun(action) => {
            state.palette_open = false;
            state.set_editor_keyboard(true);
            return run_action(state, action);
        }
        Msg::PaletteClose => {
            state.palette_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::SaveAsPicked(path) => {
            if let Some(path) = path
                && let Some(tab) = state.active()
            {
                if let Some(editor) = state.documents.get_mut(&tab) {
                    editor.set_highlight_mode(HighlightMode::for_path(&path));
                }
                state.model.apply(Command::SetPath { tab, path });
                state.save_active();
                if state.settings.trigger_on_save() {
                    return start_build(state);
                }
            }
        }
        Msg::ResolveClose(reply) => {
            if let Some(tab) = state.confirm_close.take() {
                let events = state.model.apply(Command::ResolveClose { tab, reply });
                state.handle_events(events);
            }
        }
        Msg::ReloadConfirm => {
            state.confirm_reload = false;
            state.set_editor_keyboard(true);
            return reload_active(state);
        }
        Msg::ReloadCancel => {
            state.confirm_reload = false;
            state.set_editor_keyboard(true);
            state.status = "Ricarica annullata".to_string();
        }
        Msg::FindInput(query) => {
            state.find_query = query;
            refresh_find(state);
        }
        Msg::FindStep(next) => find_step(state, next),
        Msg::FindClose => {
            state.find_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::FindToggleRegex => {
            state.find_regex = !state.find_regex;
            refresh_find(state);
        }
        Msg::FindToggleCase => {
            state.find_case_sensitive = !state.find_case_sensitive;
            refresh_find(state);
        }
        Msg::FindToggleWhole => {
            state.find_whole_word = !state.find_whole_word;
            refresh_find(state);
        }
        Msg::FindToggleWrap => {
            state.find_wrap = !state.find_wrap;
        }
        Msg::FindToggleInSelection => {
            state.find_in_selection = !state.find_in_selection;
            refresh_find(state);
        }
        Msg::OpenPicked(paths) => {
            if !paths.is_empty() {
                let events = state.model.apply(Command::OpenPaths(paths));
                state.handle_events(events);
            }
        }
        Msg::ComparePicked(path) => {
            let Some(path) = path else {
                state.status = "Confronto annullato".to_string();
                return Task::none();
            };
            compare_with_file(state, &path);
        }
        Msg::WikilinkPicked(path) => {
            let Some(path) = path else {
                state.status = "Wikilink annullato".to_string();
                return Task::none();
            };
            insert_wikilink(state, &path);
        }
        Msg::ExportFormatPicked(format, path) => {
            let Some(path) = path else {
                state.status = "Esportazione annullata".to_string();
                return Task::none();
            };
            return start_export(state, format, path);
        }
        Msg::ExportFinished(message) => {
            state.status = message;
        }
        Msg::GeneratePdfPicked(picked) => {
            let Some(mut path) = picked else {
                state.status = "Generazione PDF annullata".to_string();
                return Task::none();
            };
            let is_pdf = path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"));
            if !is_pdf {
                path.set_extension("pdf");
            }
            let Some(editor) = state.active_editor() else {
                state.status = "Nessun documento attivo".to_string();
                return Task::none();
            };
            let bytes = page_pdf_for(&state.settings, editor.text());
            match fs::write(&path, bytes) {
                Ok(()) => state.status = format!("PDF generato in {}", path.display()),
                Err(error) => state.status = format!("Generazione PDF non riuscita: {error}"),
            }
        }
        Msg::RunPlugin(plugin, command) => {
            return run_plugin_message(state, plugin, command, None);
        }
        Msg::PluginPanelFocus => {
            state.set_editor_keyboard(false);
        }
        Msg::PluginPanelInput(plugin, panel, widget, value) => {
            state
                .plugin_panel_inputs
                .insert((plugin, panel, widget), value);
        }
        Msg::PluginPanelCheck(plugin, panel, widget, value) => {
            state
                .plugin_panel_checks
                .insert((plugin, panel, widget), value);
        }
        Msg::PluginPanelButton(plugin, panel, command) => {
            // Il percorso digitato nel pannello Database diventa l'impostazione
            // persistente (la prossima volta parte già compilato).
            if plugin == "oxipad.db"
                && let Some(path) = state.plugin_panel_inputs.get(&(
                    plugin.clone(),
                    panel.clone(),
                    "database".to_string(),
                ))
                && !path.trim().is_empty()
            {
                state.settings.set_database_path(path);
            }
            let params = plugin_panel_params(state, &plugin, &panel);
            let task = run_plugin_message(state, plugin, command, Some(params));
            if state.pending_plugin.is_none() {
                state.set_editor_keyboard(true);
            }
            return task;
        }
        Msg::CompareClipboard(other) => {
            let Some((command, text)) = state.pending_compare.take() else {
                return Task::none();
            };
            let Some(other) = other else {
                state.status = "Appunti vuoti: copia il testo da confrontare".to_string();
                return Task::none();
            };
            let result = state.plugins.run(
                "oxipad.compare",
                &command,
                &serde_json::json!({"text": text, "other": other}),
            );
            match result {
                Ok(value) => {
                    let output = value
                        .get("output")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    state.plugin_output = output.clone();
                    state.info = Some(("Confronto con gli appunti".to_string(), output));
                    state.status = "Diff calcolato".to_string();
                }
                Err(error) => {
                    state.plugin_output = error.to_string();
                    state.status = error.to_string();
                }
            }
        }
        Msg::PluginPassword(value) => state.plugin_password = value,
        Msg::PluginPasswordCancel => {
            state.pending_plugin = None;
            state.plugin_password.clear();
            state.set_editor_keyboard(true);
        }
        Msg::PluginPasswordSubmit => {
            let Some(pending) = state.pending_plugin.take() else {
                return Task::none();
            };
            let password = std::mem::take(&mut state.plugin_password);
            let args_text = pending.text;
            let mut password_args = serde_json::json!({
                "text": args_text,
                "password": password,
            });
            if let Some(params) = pending.params.clone()
                && let Some(object) = password_args.as_object_mut()
            {
                object.insert("params".to_string(), params);
            }
            let result = state
                .plugins
                .run(&pending.plugin, &pending.command, &password_args);
            match result {
                Ok(value) => {
                    let replacement = value
                        .get("replacement")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    match state.replace_active_selection(&replacement) {
                        Ok(()) => {
                            let message =
                                format!("{}: {} applicato", pending.plugin, pending.command);
                            state.plugin_output = message.clone();
                            state.status = message;
                        }
                        Err(error) => {
                            state.plugin_output = error.clone();
                            state.status = error;
                        }
                    }
                }
                Err(error) => {
                    state.plugin_output = error.to_string();
                    state.status = error.to_string();
                }
            }
        }
        Msg::SettingsTab(tab) => state.settings_tab = tab.min(8),
        Msg::SettingsClose => {
            state.settings_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::SettingsFont(delta) => {
            let size = state.settings.font_size() + delta;
            state.settings.set_font_size(size);
            state.apply_settings();
        }
        Msg::SettingsTabWidth(delta) => {
            let width = state.settings.tab_width() as i64 + delta;
            state.settings.set_tab_width(width);
            state.apply_settings();
        }
        Msg::SettingsPreviewDelay(delta) => {
            let value = state.settings.preview_delay_ms() as i64 + delta;
            state.settings.set_preview_delay_ms(value);
        }
        Msg::SettingsResetDefaults => {
            state.settings.reset_to_defaults();
            // Anche le impostazioni del formatter (file separato) tornano
            // ai default; profili di compilazione e sessione restano.
            let defaults = FormatterSettings::default();
            let _ = save_formatter_settings(&defaults);
            state.fmt_commands = formatter_commands_aligned(&defaults);
            state.fmt_saved_commands = defaults.commands.clone();
            state.fmt_draft_on_save = defaults.format_on_save;
            state.fmt_saved_on_save = defaults.format_on_save;
            state.apply_settings();
            state.status = "Impostazioni ripristinate ai valori predefiniti".to_string();
        }
        Msg::SettingsRecentMax(delta) => {
            let value = state.settings.recent_max() as i64 + delta;
            state.settings.set_recent_max(value);
            state.status = format!("File recenti max: {}", state.settings.recent_max());
        }
        Msg::SettingsTimeout(delta) => {
            let value = state.settings.build_timeout() as i64 + delta;
            state.settings.set_build_timeout(value);
            state.status = match state.settings.build_timeout() {
                0 => "Timeout compilazione: disattivato".to_string(),
                secs => format!("Timeout compilazione: {secs} s"),
            };
        }
        Msg::SettingsOutputMax(delta) => {
            let value = state.settings.build_output_max_lines() as i64 + delta;
            state.settings.set_build_output_max_lines(value);
            state.status = format!(
                "Max righe output build: {}",
                state.settings.build_output_max_lines()
            );
        }
        Msg::SettingsEdgeColumn(delta) => {
            let value = state.settings.edge_column() as i64 + delta;
            state.settings.set_edge_column(value);
            state.apply_settings();
            let column = state.settings.edge_column();
            state.status = if column == 0 {
                "Colonna guida: disattivata".to_string()
            } else {
                format!("Colonna guida: {column}")
            };
        }
        Msg::SettingsTypewriterDeadzone(delta) => {
            let value = state.settings.typewriter_deadzone() as i64 + delta;
            state.settings.set_typewriter_deadzone(value);
            state.apply_settings();
            state.status = format!(
                "Zona morta dattilografo: {} righe",
                state.settings.typewriter_deadzone()
            );
        }
        Msg::SettingsDeferThreshold(delta) => {
            let value = state.settings.defer_tabs_threshold_mb() + delta;
            state.settings.set_defer_tabs_threshold_mb(value);
            state.status = format!(
                "Differisci tab sotto: {} MB",
                state.settings.defer_tabs_threshold_mb()
            );
        }
        Msg::SettingsAutobackupInterval(delta) => {
            let value = state.settings.autobackup_interval_min() + delta;
            state.settings.set_autobackup_interval_min(value);
            state.last_autobackup = Some(Instant::now());
            state.status = format!(
                "Intervallo autobackup: {} min",
                state.settings.autobackup_interval_min()
            );
        }
        Msg::SettingsAutocompleteThreshold(delta) => {
            let value = state.settings.autocomplete_threshold() + delta;
            state.settings.set_autocomplete_threshold(value);
            state.status = format!(
                "Autocompletamento dopo: {} caratteri",
                state.settings.autocomplete_threshold()
            );
        }
        Msg::SettingsEncodingPick(name) => {
            state.settings.set_default_encoding(&name);
            state.status = format!("Encoding predefinito: {name}");
        }
        Msg::SettingsLineEndingPick(name) => {
            state.settings.set_default_line_ending_pref(&name);
            state.apply_settings();
            state.status = format!("Line ending predefinito: {name}");
        }
        Msg::SettingsTerminalPrompt => {
            state.prompt = Some(Prompt {
                title: "Comando terminale esterno".to_string(),
                hint: "Es. gnome-terminal --working-directory={DIR} (vuoto = automatico)"
                    .to_string(),
                value: state.settings.terminal_cmd().clone(),
                kind: PromptKind::TerminalCmd,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::SettingsExternalViewerPrompt => {
            state.prompt = Some(Prompt {
                title: "Visualizzatore PDF esterno".to_string(),
                hint: "Es. zathura {PDF} (vuoto = predefinito)".to_string(),
                value: state.settings.preview_external_viewer().unwrap_or_default(),
                kind: PromptKind::ExternalViewer,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::SettingsAutobackupDirPrompt => {
            state.prompt = Some(Prompt {
                title: "Directory autobackup".to_string(),
                hint: "Cartella dei backup periodici (vuoto = accanto al file)".to_string(),
                value: state.settings.autobackup_dir().clone(),
                kind: PromptKind::AutobackupDir,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::SettingsCwlPrompt => {
            state.prompt = Some(Prompt {
                title: "Directory CWL".to_string(),
                hint: "Directory separate da ; o :".to_string(),
                value: state.settings.cwl_directories().join(";"),
                kind: PromptKind::CwlDirs,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::ExternalTerminalDone(result) => {
            if let Err(error) = result {
                state.status = format!("Terminale esterno: {error}");
            }
        }
        Msg::WindowUnfocused => {
            if state.settings.autosave_on_focus_loss() {
                save_all_documents(state);
                state.status = "Autosave alla perdita di focus".to_string();
            }
        }
        Msg::SettingsFontFamilyPrompt => {
            state.prompt = Some(Prompt {
                title: "Famiglia carattere".to_string(),
                hint: "Nome famiglia font (vuoto = automatica)".to_string(),
                value: state.settings.font_family().unwrap_or_default(),
                kind: PromptKind::FontFamily,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::ColorInput(value) => {
            if let Some(picker) = state.color_picker.as_mut() {
                picker.input = value;
            }
        }
        Msg::ColorInsert(text) => {
            state.edit_with(|source, sel| Some(textops::insert(source, sel, &text, None)));
            state.status = format!("Inserito: {text}");
        }
        Msg::ColorCopy(text) => {
            return iced::clipboard::write(text);
        }
        Msg::ColorClose => {
            state.color_picker = None;
            state.set_editor_keyboard(true);
        }
        Msg::RegexTesterInput(pattern) => {
            let report = regex_tester_report(state, &pattern);
            if let Some(tester) = state.regex_tester.as_mut() {
                tester.pattern = pattern;
                tester.report = report;
            }
        }
        Msg::RegexTesterClose => {
            state.regex_tester = None;
            state.set_editor_keyboard(true);
        }
        Msg::LtOpen => {
            state.lt_endpoint = state.settings.languagetool_endpoint();
            state.lt_command = state.settings.languagetool_command();
            state.lt_language = state.settings.languagetool_language();
            state.lt_max_chars = state.settings.languagetool_max_chars().to_string();
            state.lt_open = true;
            state.set_editor_keyboard(false);
            return operation::focus(LT_ENDPOINT_INPUT);
        }
        Msg::LtClose => {
            state.lt_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::LtInput(field, value) => match field {
            0 => state.lt_endpoint = value,
            1 => state.lt_command = value,
            2 => state.lt_language = value,
            _ => state.lt_max_chars = value,
        },
        Msg::LtSave => {
            let max_chars: i64 = state
                .lt_max_chars
                .trim()
                .parse()
                .unwrap_or_else(|_| state.settings.languagetool_max_chars());
            state.settings.set_languagetool(
                state.lt_endpoint.trim(),
                state.lt_command.trim(),
                state.lt_language.trim(),
                max_chars,
            );
            state.lt_open = false;
            state.set_editor_keyboard(true);
            state.status = "Impostazioni LanguageTool salvate".to_string();
        }
        Msg::AiOpen => {
            state.ai_endpoint = state.settings.ai_endpoint();
            state.ai_model = state.settings.ai_model();
            state.ai_key_draft.clear();
            state.ai_open = true;
            state.set_editor_keyboard(false);
            return operation::focus(AI_ENDPOINT_INPUT);
        }
        Msg::AiClose => {
            state.ai_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::AiInput(field, value) => match field {
            0 => state.ai_endpoint = value,
            1 => state.ai_model = value,
            _ => state.ai_key_draft = value,
        },
        Msg::AiSave => {
            state.settings.set_ai(&state.ai_endpoint, &state.ai_model);
            if !state.ai_key_draft.trim().is_empty() {
                state.settings.set_ai_api_key(&state.ai_key_draft);
            }
            state.ai_key_draft.clear();
            state.ai_open = false;
            state.set_editor_keyboard(true);
            state.status = "Impostazioni AI salvate".to_string();
        }
        Msg::ThemeEditorOpen => {
            let def = themes::theme_named(&state.settings.theme_name())
                .unwrap_or_else(|| themes::theme_named("Dark").expect("tema Dark built-in"));
            state.th_name = format!("{} (copia)", def.name);
            state.th_fields = themes::THEME_UI_KEYS
                .iter()
                .map(|key| def.ui.get(*key).cloned().unwrap_or_default())
                .collect();
            state.th_editor_open = true;
            state.set_editor_keyboard(false);
        }
        Msg::ThemeEditorClose => {
            state.th_editor_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::ThemeEditorInput(field, value) => {
            if field as usize == themes::THEME_UI_KEYS.len() {
                state.th_name = value;
            } else if let Some(slot) = state.th_fields.get_mut(field as usize) {
                *slot = value;
            }
        }
        Msg::ThemeEditorSave => {
            let name = state.th_name.trim().to_string();
            let base = themes::theme_named(&state.settings.theme_name())
                .unwrap_or_else(|| themes::theme_named("Dark").expect("tema Dark built-in"));
            let mut raw = base.raw.clone();
            let mut valid = !name.is_empty();
            if valid && let Some(object) = raw.as_object_mut() {
                object
                    .entry("meta")
                    .or_insert_with(|| serde_json::json!({}))
                    .as_object_mut()
                    .map(|meta| meta.insert("name".to_string(), serde_json::json!(name)));
                let ui = object.entry("ui").or_insert_with(|| serde_json::json!({}));
                valid = false;
                if let Some(ui_object) = ui.as_object_mut() {
                    valid = true;
                    for (index, key) in themes::THEME_UI_KEYS.iter().enumerate() {
                        let value = state
                            .th_fields
                            .get(index)
                            .map(|s| s.trim().to_string())
                            .unwrap_or_default();
                        if value.is_empty() {
                            continue;
                        }
                        if themes::parse_hex_color(&value).is_none() {
                            valid = false;
                            break;
                        }
                        ui_object.insert((*key).to_string(), serde_json::json!(value));
                    }
                }
            }
            if !valid {
                state.status =
                    "Tema non salvato: nome vuoto o colore non valido (#rrggbb)".to_string();
                return Task::none();
            }
            match themes::import_theme_json(&raw.to_string()) {
                Ok(saved) => {
                    state.settings.set_theme(&saved);
                    state.apply_settings();
                    state.th_editor_open = false;
                    state.set_editor_keyboard(true);
                    state.status = format!("Tema salvato e attivo: {saved}");
                }
                Err(error) => state.status = format!("Salvataggio tema non riuscito: {error}"),
            }
        }
        Msg::FmtOpen => {
            let loaded = load_formatter_settings();
            state.fmt_commands = formatter_commands_aligned(&loaded);
            state.fmt_draft_on_save = loaded.format_on_save;
            state.fmt_open = true;
            state.set_editor_keyboard(false);
        }
        Msg::FmtClose => {
            state.fmt_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::FmtInput(index, value) => {
            if let Some(slot) = state.fmt_commands.get_mut(index as usize) {
                *slot = value;
            }
        }
        Msg::FmtToggleOnSave => {
            state.fmt_draft_on_save = !state.fmt_draft_on_save;
        }
        Msg::FmtSave => {
            let mut commands = std::collections::HashMap::new();
            for ((lang, _), value) in FORMATTER_LANGS.iter().zip(state.fmt_commands.iter()) {
                if !value.trim().is_empty() {
                    commands.insert((*lang).to_string(), value.trim().to_string());
                }
            }
            let settings = FormatterSettings {
                commands: commands.clone(),
                format_on_save: state.fmt_draft_on_save,
            };
            match save_formatter_settings(&settings) {
                Ok(()) => {
                    state.fmt_saved_commands = commands;
                    state.fmt_saved_on_save = state.fmt_draft_on_save;
                    state.status = "Impostazioni formatter salvate".to_string();
                }
                Err(error) => state.status = format!("Formatter non salvato: {error}"),
            }
            state.fmt_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::FlPresetToggle(language) => {
            let disabled = state.settings.toggle_disabled_preset(&language);
            state.outline_cache.clear();
            state.status = if disabled {
                format!("Function List: preset {language} disabilitato")
            } else {
                format!("Function List: preset {language} abilitato")
            };
        }
        Msg::FunctionListToggleKind(kind) => {
            let hidden = state.settings.toggle_hidden_kind(&kind);
            state.outline_cache.clear();
            state.status = if hidden {
                format!("Function List: {kind} nascosto")
            } else {
                format!("Function List: {kind} mostrato")
            };
        }
        Msg::TaskDone(message) => {
            state.build_output.push_str(&message);
            if !message.ends_with('\n') {
                state.build_output.push('\n');
            }
            state.status = "Attività di progetto completata".to_string();
        }
        Msg::ThemeChoose => {
            state.chooser = Some(Chooser {
                title: "Tema attivo".to_string(),
                items: themes::theme_names(),
                kind: ChooserKind::Theme,
                data: Vec::new(),
            });
            state.set_editor_keyboard(false);
        }
        Msg::LanguageChoose => {
            state.chooser = Some(Chooser {
                title: "Lingua interfaccia".to_string(),
                items: vec![
                    "Automatico".to_string(),
                    "Italiano".to_string(),
                    "English".to_string(),
                    "Deutsch".to_string(),
                    "Español".to_string(),
                    "Français".to_string(),
                    "Polski".to_string(),
                    "Русский".to_string(),
                    "中文".to_string(),
                    "हिन्दी".to_string(),
                ],
                kind: ChooserKind::Language,
                data: Vec::new(),
            });
            state.set_editor_keyboard(false);
        }
        Msg::ThemeImport => {
            return Task::perform(open_dialog(), |paths| {
                Msg::ThemeImportPicked(paths.into_iter().next())
            });
        }
        Msg::ThemeExport => {
            let name = format!("{}.json", state.settings.theme_name());
            return Task::perform(save_as_dialog(name), Msg::ThemeExportPicked);
        }
        Msg::ThemeImportPicked(picked) => {
            let Some(path) = picked else {
                state.status = "Importazione tema annullata".to_string();
                return Task::none();
            };
            match fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|text| themes::import_theme_json(&text))
            {
                Ok(name) => state.status = format!("Tema importato: {name}"),
                Err(error) => state.status = format!("Importazione tema non riuscita: {error}"),
            }
        }
        Msg::ThemeExportPicked(picked) => {
            let Some(mut path) = picked else {
                state.status = "Esportazione tema annullata".to_string();
                return Task::none();
            };
            let is_json = path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"));
            if !is_json {
                path.set_extension("json");
            }
            match themes::export_theme_json(&state.settings.theme_name()) {
                Some(text) => match fs::write(&path, text) {
                    Ok(()) => state.status = format!("Tema esportato in {}", path.display()),
                    Err(error) => state.status = format!("Esportazione tema non riuscita: {error}"),
                },
                None => state.status = "Tema attivo sconosciuto".to_string(),
            }
        }
        Msg::ToolbarToggleItem(key) => {
            let mut items = state.settings.toolbar_items();
            if let Some(index) = items.iter().position(|item| *item == key) {
                items.remove(index);
            } else {
                items.push(key);
            }
            toolbar_cleanup(&mut items);
            state.settings.set_toolbar_items(&items);
            state.status = format!(
                "Barra degli strumenti: {} pulsanti",
                state
                    .settings
                    .toolbar_items()
                    .iter()
                    .filter(|item| *item != "|")
                    .count()
            );
        }
        Msg::ToolbarMoveItem(index, delta) => {
            let mut items = state.settings.toolbar_items();
            let target = index as i32 + delta;
            if index < items.len() && target >= 0 && (target as usize) < items.len() {
                items.swap(index, target as usize);
                toolbar_cleanup(&mut items);
                state.settings.set_toolbar_items(&items);
            }
        }
        Msg::ToolbarAddSeparator => {
            let mut items = state.settings.toolbar_items();
            items.push("|".to_string());
            toolbar_cleanup(&mut items);
            state.settings.set_toolbar_items(&items);
        }
        Msg::ToolbarCustomizeSearch(value) => {
            state.toolbar_customize_query = value;
        }
        Msg::ToolbarReset => {
            state
                .settings
                .set_toolbar_items(&toolbars::default_toolbar_items());
            state.status = "Barra degli strumenti ripristinata".to_string();
        }
        Msg::ToolbarClose => {
            state.customize_toolbar_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::QuickSearchInput(value) => {
            // Il campo ha il fuoco: evita che gli stessi tasti arrivino
            // anche all'editor (venivano inseriti nel documento).
            state.set_editor_keyboard(false);
            state.quick_search_query = value;
        }
        Msg::QuickSearchSubmit => quick_search_run(state, true),
        Msg::QuickSearchStep(forward) => quick_search_run(state, forward),
        Msg::QuickSearchFocus => {
            state.set_editor_keyboard(false);
            return operation::focus(QUICK_SEARCH_INPUT);
        }
        Msg::SettingsAutocompleteToggle(key) => {
            let current = state.settings.autocomplete_flag(key);
            state.settings.set_autocomplete(key, !current);
            state.status = format!("Autocompletamento ({key}): {}", !current);
        }
        Msg::SettingToggle(kind) => {
            match kind {
                SettingKind::Theme => {
                    state.settings.toggle_theme();
                }
                SettingKind::LineNumbers => {
                    state.settings.toggle_line_numbers();
                    state.apply_settings();
                }
                SettingKind::Toolbar => {
                    state.settings.toggle_toolbar();
                }
                SettingKind::Statusbar => {
                    state.settings.toggle_statusbar();
                }
                SettingKind::RestoreSession => {
                    state.settings.toggle_restore_session();
                }
                SettingKind::RestoreUnsaved => {
                    state.settings.toggle_restore_unsaved();
                }
                SettingKind::SaveBeforeBuild => {
                    state.settings.toggle_save_before_build();
                }
                SettingKind::RespectMagicProgram => {
                    state.settings.toggle_respect_magic_program();
                }
                SettingKind::LanguageToolEnabled => {
                    state.settings.toggle_languagetool_enabled();
                }
                SettingKind::FollowSystemTheme => {
                    state.settings.toggle_follow_system_theme();
                }
                SettingKind::LanguageToolAutoStart => {
                    state.settings.toggle_languagetool_auto_start();
                }
                SettingKind::WordWrap => {
                    state.settings.toggle_word_wrap();
                }
                SettingKind::Minimap => {
                    state.settings.toggle_minimap();
                }
                SettingKind::UseTabs => {
                    state.settings.toggle_use_tabs();
                }
                SettingKind::BackupOnSave => {
                    state.settings.toggle_backup_on_save();
                }
                SettingKind::TrimTrailing => {
                    state.settings.toggle_trim_trailing();
                }
                SettingKind::AddNewlineEof => {
                    state.settings.toggle_add_newline_eof();
                }
                SettingKind::AutosaveOnFocusLoss => {
                    state.settings.toggle_autosave_on_focus_loss();
                }
                SettingKind::AutoreloadOnChange => {
                    state.settings.toggle_autoreload_on_change();
                }
                SettingKind::DeferSessionTabs => {
                    state.settings.toggle_defer_session_tabs();
                }
                SettingKind::AutobackupEnabled => {
                    state.settings.toggle_autobackup_enabled();
                    state.last_autobackup = Some(Instant::now());
                }
                SettingKind::AutosaveToBackup => {
                    state.settings.toggle_autosave_to_backup();
                }
                SettingKind::PanelAlways => {
                    state.settings.toggle_panel_always();
                }
                SettingKind::TriggerOnSave => {
                    state.settings.toggle_trigger_on_save();
                }
                SettingKind::UnifiedErrors => {
                    state.settings.toggle_unified_errors();
                }
                SettingKind::PreviewSyncCursor => {
                    let value = !state.settings.preview_sync_cursor();
                    state.settings.set_preview_sync_cursor(value);
                }
                SettingKind::PreviewMermaid => {
                    state.settings.toggle_preview_mermaid();
                }
                SettingKind::VimMode => {
                    state.settings.toggle_vim_mode_enabled();
                }
                SettingKind::LatexProjectParser => {
                    state.settings.toggle_latex_prefer_project_parser();
                    state.refresh_outline();
                }
                SettingKind::AutoIndent => {
                    state.settings.toggle_auto_indent();
                }
                SettingKind::AutocompleteEnabled => {
                    let value = !state.settings.autocomplete_enabled();
                    state.settings.set_autocomplete("enabled", value);
                }
            }
            state.apply_settings();
            state.status = match kind {
                SettingKind::Theme => format!("Tema: {}", state.settings.theme_name()),
                SettingKind::LineNumbers => {
                    on_off("Numeri di riga", state.settings.show_line_numbers())
                }
                SettingKind::Toolbar => on_off("Barra degli strumenti", state.settings.toolbar()),
                SettingKind::Statusbar => on_off("Barra di stato", state.settings.statusbar()),
                SettingKind::RestoreSession => {
                    on_off("Ripristino sessione", state.settings.restore_session())
                }
                SettingKind::RestoreUnsaved => on_off(
                    "Buffer non salvati in sessione",
                    state.settings.restore_unsaved_buffers(),
                ),
                SettingKind::SaveBeforeBuild => on_off(
                    "Salva prima di compilare",
                    state.settings.save_before_build(),
                ),
                SettingKind::RespectMagicProgram => on_off(
                    "Rispetta % !TEX program",
                    state.settings.respect_magic_program(),
                ),
                SettingKind::LanguageToolEnabled => on_off(
                    "Controllo grammaticale (LanguageTool)",
                    state.settings.languagetool_enabled(),
                ),
                SettingKind::FollowSystemTheme => on_off(
                    "Segui tema di sistema",
                    state.settings.follow_system_theme(),
                ),
                SettingKind::LanguageToolAutoStart => on_off(
                    "Avvio automatico LanguageTool",
                    state.settings.languagetool_auto_start(),
                ),
                SettingKind::WordWrap => on_off("A capo automatico", state.settings.word_wrap()),
                SettingKind::Minimap => on_off("Minimappa", state.settings.show_minimap()),
                SettingKind::UseTabs => on_off("Usa tabulazioni", state.settings.use_tabs()),
                SettingKind::BackupOnSave => {
                    on_off("Backup al salvataggio", state.settings.backup_on_save())
                }
                SettingKind::TrimTrailing => on_off(
                    "Rimuovi spazi in coda al salvataggio",
                    state.settings.trim_trailing_on_save(),
                ),
                SettingKind::AddNewlineEof => {
                    on_off("Nuova riga a fine file", state.settings.add_newline_eof())
                }
                SettingKind::AutosaveOnFocusLoss => on_off(
                    "Autosave alla perdita di focus",
                    state.settings.autosave_on_focus_loss(),
                ),
                SettingKind::AutoreloadOnChange => on_off(
                    "Ricarica file modificati su disco",
                    state.settings.autoreload_on_change(),
                ),
                SettingKind::DeferSessionTabs => on_off(
                    "Carica i tab di sessione all'attivazione",
                    state.settings.defer_session_tabs(),
                ),
                SettingKind::AutobackupEnabled => {
                    on_off("Autobackup periodico", state.settings.autobackup_enabled())
                }
                SettingKind::AutosaveToBackup => on_off(
                    "Autosave nella directory di backup",
                    state.settings.autosave_to_backup(),
                ),
                SettingKind::PanelAlways => on_off(
                    "Pannello build sempre visibile",
                    state.settings.panel_always(),
                ),
                SettingKind::TriggerOnSave => {
                    on_off("Compila al salvataggio", state.settings.trigger_on_save())
                }
                SettingKind::UnifiedErrors => on_off(
                    "Errori unificati LSP + Build",
                    state.settings.unified_errors(),
                ),
                SettingKind::PreviewSyncCursor => on_off(
                    "Sincronizzazione cursore ↔ anteprima",
                    state.settings.preview_sync_cursor(),
                ),
                SettingKind::PreviewMermaid => on_off(
                    "Rendering diagrammi Mermaid",
                    state.settings.preview_mermaid(),
                ),
                SettingKind::VimMode => on_off("Modalità Vim", state.settings.vim_mode_enabled()),
                SettingKind::LatexProjectParser => on_off(
                    "Parser di progetto LaTeX (Function List)",
                    state.settings.latex_prefer_project_parser(),
                ),
                SettingKind::AutoIndent => {
                    on_off("Indentazione automatica", state.settings.auto_indent())
                }
                SettingKind::AutocompleteEnabled => {
                    on_off("Autocompletamento", state.settings.autocomplete_enabled())
                }
            };
        }
        Msg::ToggleLeftPanel => {
            state.panels.left_open = !state.panels.left_open;
            if state.panels.left_open && state.panels.left_tab == 1 {
                state.refresh_outline();
            }
        }
        Msg::ToggleBottomPanel => {
            state.panels.bottom_open = !state.panels.bottom_open;
        }
        Msg::ToggleRightPanel => {
            state.panels.right_open = !state.panels.right_open;
            if state.panels.right_open {
                state.refresh_markdown();
                return request_pdf_preview(state);
            }
        }
        Msg::LeftTab(index) => {
            state.panels.left_tab = index.min(6);
            state.panels.left_open = true;
            state.set_editor_keyboard(true);
            if state.panels.left_tab == 1 {
                state.refresh_outline();
            } else if state.panels.left_tab == 0 {
                state.refresh_file_browser();
                state.refresh_project_includes();
            } else if state.panels.left_tab == 6 {
                return update(state, Msg::GitRefresh);
            }
        }
        Msg::BottomTab(index) => {
            state.panels.bottom_tab = if index == 2 { 0 } else { index.min(4) };
            state.panels.bottom_open = true;
            resize_terminal_pty(state);
            state.terminal_focused = false;
            state.set_editor_keyboard(true);
            if state.panels.bottom_tab == 4 {
                state.refresh_spreadsheet();
            }
        }
        Msg::FileBrowserUp => {
            if let Some(parent) = state.file_browser_root.parent() {
                state.file_browser_root = parent.to_path_buf();
                state.refresh_file_browser();
            }
        }
        Msg::FileBrowserOpen(path) => {
            if path.is_dir() {
                state.file_browser_root = path;
                state.expanded_dirs.clear();
                state.refresh_file_browser();
            } else {
                let events = state.model.apply(Command::OpenPaths(vec![path]));
                state.handle_events(events);
            }
        }
        Msg::FileBrowserToggle(path) => {
            if !state.expanded_dirs.remove(&path) {
                state.expanded_dirs.insert(path);
            }
            state.refresh_file_browser();
        }
        Msg::FileBrowserRefresh => {
            state.refresh_file_browser();
            state.refresh_project_includes();
        }
        Msg::PopupOpen(items) => {
            state.popup_menu = Some(PopupMenu {
                x: state.pointer_pos.0,
                y: state.pointer_pos.1,
                items,
            });
            state.set_editor_keyboard(false);
        }
        Msg::PopupClose => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
        }
        Msg::CopyText(text) => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            state.status = "Copiato negli appunti".to_string();
            return iced::clipboard::write(text);
        }
        Msg::ClipboardRemove(index) => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            if index < state.clipboard_history.len() {
                let _ = state.clipboard_history.remove(index);
                state.status = "Voce rimossa dalla cronologia appunti".to_string();
            }
        }
        Msg::ClipboardClearHistory => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            state.clipboard_history.clear();
            state.status = "Cronologia appunti svuotata".to_string();
        }
        Msg::OutlineRefresh => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            state.refresh_outline();
            state.status = "Struttura aggiornata".to_string();
        }
        Msg::OutlineJumpTo(index) => {
            state.popup_menu = None;
            if let Some(item) = state
                .active()
                .and_then(|tab| state.outline_cache.get(&tab))
                .and_then(|cache| cache.items.get(index))
                .cloned()
            {
                let same_file = active_path(state).is_some_and(|path| path == item.file);
                if same_file || item.file.as_os_str().is_empty() {
                    if let Some(editor) = state.active_editor_mut() {
                        let at = editor.offset_for(item.line, 0);
                        editor.set_selection(Selection::caret(at));
                        editor.ensure_cursor_visible();
                    }
                } else {
                    state.open_path_at(item.file.clone(), item.line + 1, 1);
                }
                state.set_editor_keyboard(true);
            }
        }
        Msg::ResetPanelSize(kind) => match kind {
            ResizeKind::Left => state.panels.left_width = 240,
            ResizeKind::Bottom => state.panels.bottom_height = 180,
            ResizeKind::Right | ResizeKind::PreviewLeft => state.panels.right_width = 480,
            ResizeKind::PreviewBottom => {
                state.settings.set_preview_height_in_memory(280);
            }
            ResizeKind::Split => state.panels.split_ratio = 50,
        },
        Msg::FileBrowserNewFile(dir) => {
            state.popup_menu = None;
            state.file_op_target = Some(dir);
            state.prompt = Some(Prompt {
                title: "Nuovo file".to_string(),
                hint: "Nome del file (es. note.txt)".to_string(),
                value: String::new(),
                kind: PromptKind::FileNewFile,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::FileBrowserNewFolder(dir) => {
            state.popup_menu = None;
            state.file_op_target = Some(dir);
            state.prompt = Some(Prompt {
                title: "Nuova cartella".to_string(),
                hint: "Nome della cartella".to_string(),
                value: String::new(),
                kind: PromptKind::FileNewFolder,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::FileBrowserRename(path) => {
            state.popup_menu = None;
            let name = path
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            state.file_op_target = Some(path);
            state.prompt = Some(Prompt {
                title: "Rinomina".to_string(),
                hint: "Nuovo nome".to_string(),
                value: name,
                kind: PromptKind::FileRename,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::FileBrowserDelete(path) => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            let result = if path.is_dir() {
                fs::remove_dir_all(&path)
            } else {
                fs::remove_file(&path)
            };
            state.status = match result {
                Ok(()) => format!("Eliminato {}", path.display()),
                Err(error) => format!("Eliminazione non riuscita: {error}"),
            };
            state.refresh_file_browser();
            state.refresh_project_includes();
        }
        Msg::FileBrowserSetRoot(path) => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            let root = if path.is_dir() {
                path
            } else {
                path.parent()
                    .map_or_else(|| path.clone(), Path::to_path_buf)
            };
            state.file_browser_root = root;
            state.refresh_file_browser();
            state.refresh_project_includes();
            state.status = format!("Radice: {}", state.file_browser_root.display());
        }
        Msg::ProjectOpen(path) => {
            state.open_project_file(path);
        }
        Msg::ProjectRemoveFile(path) => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            let mut files = state.project_files();
            files.retain(|candidate| candidate != &path);
            state.settings.set_project_files_persisted(&files);
            state.status = format!("Rimosso dal progetto: {}", path.display());
        }
        Msg::ProjectAddFilePick => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            return Task::perform(open_file_dialog(), Msg::ProjectAddPicked);
        }
        Msg::ProjectAddPicked(Some(path)) => {
            let mut files = state.project_files();
            if files.contains(&path) {
                state.status = "File già nel progetto".to_string();
            } else {
                files.push(path.clone());
                state.settings.set_project_files_persisted(&files);
                state.status = format!("Aggiunto al progetto: {}", path.display());
            }
        }
        Msg::ProjectAddPicked(None) => {}
        Msg::IncludeRefresh => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            state.refresh_project_includes();
            state.status = "Elenco degli inclusi aggiornato".to_string();
        }
        Msg::GitRefresh => {
            let dir = state.file_browser_root.clone();
            return Task::perform(
                async move {
                    let root = gitview::repo_root(&dir)?;
                    let entries = gitview::repo_entries(&root)?;
                    let branch = gitview::current_branch(&root);
                    Some((root, entries, branch))
                },
                Msg::GitSnapshotDone,
            );
        }
        Msg::GitSnapshotDone(snapshot) => {
            state.git_tab_snapshot = snapshot;
        }
        Msg::GitStage(relative, stage) => {
            let Some((root, _, _)) = state.git_tab_snapshot.clone() else {
                return Task::none();
            };
            return Task::perform(
                async move { gitview::stage_path(&root, &relative, stage) },
                Msg::GitOpDone,
            );
        }
        Msg::GitCheckout(branch) => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            let Some((root, _, _)) = state.git_tab_snapshot.clone() else {
                return Task::none();
            };
            return Task::perform(
                async move { gitview::checkout_branch(&root, &branch) },
                Msg::GitOpDone,
            );
        }
        Msg::GitBranchMenu => {
            let Some((root, _, _)) = state.git_tab_snapshot.clone() else {
                state.status = "Nessun repository Git per questa cartella".to_string();
                return Task::none();
            };
            return Task::perform(
                async move { gitview::local_branches(&root) },
                Msg::GitBranchesDone,
            );
        }
        Msg::GitBranchesDone(branches) => {
            let current = state
                .git_tab_snapshot
                .as_ref()
                .and_then(|(_, _, branch)| branch.clone())
                .unwrap_or_default();
            let mut items: Vec<PopupItem> = branches
                .iter()
                .map(|name| {
                    let mark = if *name == current { "✓ " } else { "" };
                    PopupItem::Item(format!("{mark}{name}"), Msg::GitCheckout(name.clone()))
                })
                .collect();
            items.push(PopupItem::Sep);
            items.push(PopupItem::Item(
                "Nuova branca…".to_string(),
                Msg::GitNewBranchPrompt,
            ));
            state.popup_menu = Some(PopupMenu {
                x: state.pointer_pos.0,
                y: state.pointer_pos.1,
                items,
            });
            state.set_editor_keyboard(false);
        }
        Msg::GitNewBranchPrompt => {
            state.popup_menu = None;
            state.prompt = Some(Prompt {
                title: "Nuova branca Git".to_string(),
                hint: "Nome della branca (checkout -b)".to_string(),
                value: String::new(),
                kind: PromptKind::GitNewBranch,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::GitOpDone(result) => match result {
            Ok(()) => {
                state.status = "Operazione Git completata".to_string();
                show_toast(state, "Git: operazione completata".to_string(), None);
                return update(state, Msg::GitRefresh);
            }
            Err(error) => state.status = format!("Git: {error}"),
        },
        Msg::IncludeInsert(kind, target) => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            let Some(dir) =
                active_path(state).and_then(|path| path.parent().map(std::path::Path::to_path_buf))
            else {
                state.status = "Documento senza percorso: inserimento non riuscito".to_string();
                return Task::none();
            };
            let relative = target
                .strip_prefix(&dir)
                .unwrap_or(&target)
                .to_string_lossy()
                .replace('\\', "/");
            let relative = match kind.as_str() {
                "bibliography" => relative
                    .strip_suffix(".bib")
                    .unwrap_or(&relative)
                    .to_string(),
                _ => relative
                    .strip_suffix(".tex")
                    .unwrap_or(&relative)
                    .to_string(),
            };
            let snippet = format!("\\{kind}{{{relative}}}");
            state.edit_with(|text, sel| Some(textops::insert(text, sel, &snippet, None)));
            state.status = format!("Inserito {snippet}");
        }
        Msg::TableDialogClose => {
            state.table_dialog = None;
            state.set_editor_keyboard(true);
        }
        Msg::TableDialogApply => return apply_table_dialog(state),
        Msg::TableCellInput(row, col, value) => {
            if let Some(dlg) = &mut state.table_dialog
                && let Some(latex_tools::TableRow::Data { cells, .. }) = dlg.model.rows.get_mut(row)
            {
                if col >= cells.len() {
                    cells.resize(col + 1, String::new());
                }
                cells[col] = value;
                let data_index = dlg
                    .model
                    .data_row_indices()
                    .iter()
                    .position(|&r| r == row)
                    .unwrap_or(0);
                dlg.selected = (data_index, col);
            }
        }
        Msg::TableSpecInput(value) => {
            if let Some(dlg) = &mut state.table_dialog {
                dlg.model.spec = value;
            }
        }
        Msg::TableAlign(col, align) => {
            if let Some(dlg) = &mut state.table_dialog
                && !dlg.model.set_alignment(col, align)
            {
                state.status =
                    "Allineamento non applicabile: colonna non semplice (p{}, X, modificatori)"
                        .to_string();
            }
        }
        Msg::TableRowInsert => {
            if let Some(dlg) = &mut state.table_dialog {
                let row = dlg.selected.0;
                dlg.model.insert_row(row);
            }
        }
        Msg::TableRowDelete => {
            if let Some(dlg) = &mut state.table_dialog {
                let row = dlg.selected.0;
                if dlg.model.delete_row(row) {
                    let count = dlg.model.data_row_indices().len();
                    dlg.selected.0 = dlg.selected.0.min(count.saturating_sub(1));
                }
            }
        }
        Msg::TableColInsert => {
            if let Some(dlg) = &mut state.table_dialog {
                let col = dlg.selected.1;
                if dlg.model.insert_column(col + 1) {
                    dlg.selected.1 = col + 1;
                }
            }
        }
        Msg::TableColDelete => {
            if let Some(dlg) = &mut state.table_dialog {
                let col = dlg.selected.1;
                if dlg.model.delete_column(col) {
                    let cols = dlg.model.col_count();
                    dlg.selected.1 = dlg.selected.1.min(cols.saturating_sub(1));
                }
            }
        }
        Msg::TabDragStart(tab) => {
            if let Some(split) = &mut state.split {
                let panel = state.panel_of.get(&tab).copied().unwrap_or(0);
                split.active_panel = panel;
            }
            let task = update(state, Msg::Tab(tab));
            if state.settings.tiling_enabled() {
                state.tab_drag = Some(TabDrag { tab, target: None });
            }
            return task;
        }
        Msg::TabDragHoverPanel(panel) => {
            if let Some(drag) = &mut state.tab_drag {
                drag.target = Some(TabDragTarget::Panel(panel));
            }
        }
        Msg::TabDragEdge(edge) => {
            if let Some(drag) = &mut state.tab_drag {
                drag.target = Some(edge);
            }
        }
        Msg::OutlineDragStart(index) => {
            if let Some(tab) = state.active()
                && let Some(item) = state
                    .outline_cache
                    .get(&tab)
                    .and_then(|cache| cache.items.get(index))
            {
                state.outline_drag = Some(OutlineDrag {
                    src: index,
                    target: Some(index),
                    file: item.file.clone(),
                    from_line: item.line,
                    name: item.name.clone(),
                });
            }
        }
        Msg::OutlineDragHover(index) => {
            if let Some(drag) = &mut state.outline_drag {
                drag.target = Some(index);
            }
        }
        Msg::OutlineGoto(path, line) => {
            let target = state
                .model
                .snapshot()
                .tabs
                .iter()
                .find(|tab| tab.path.as_ref() == Some(&path))
                .map(|tab| tab.id);
            let tab = if let Some(tab) = target {
                state.model.apply(Command::ActivateTab(tab));
                Some(tab)
            } else if path.is_file() {
                let events = state.model.apply(Command::OpenPaths(vec![path.clone()]));
                state.handle_events(events);
                state
                    .model
                    .snapshot()
                    .tabs
                    .iter()
                    .find(|tab| tab.path.as_ref() == Some(&path))
                    .map(|tab| tab.id)
            } else {
                None
            };
            if let Some(tab) = tab
                && let Some(editor) = state.documents.get_mut(&tab)
            {
                let at = editor.offset_for(line, 0);
                editor.set_selection(Selection::caret(at));
            }
        }
        Msg::BuildStart => return start_build(state),
        Msg::CopyBuildLog => {
            // Stessa formattazione delle righe diagnostico del pannello.
            let mut text = String::new();
            for diagnostic in &state.build_diagnostics {
                text.push_str(&format!(
                    "{}:{}:{}  {}\n",
                    diagnostic.file.as_deref().unwrap_or("log"),
                    diagnostic.line.unwrap_or(1),
                    diagnostic.column.unwrap_or(1),
                    diagnostic.message
                ));
            }
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&state.build_output);
            if text.is_empty() {
                state.status = "Log vuoto: niente da copiare".to_string();
            } else {
                state.status = "Log di compilazione copiato negli appunti".to_string();
                return iced::clipboard::write(text);
            }
        }
        Msg::PanelPress => {}
        Msg::ProfilesClose => {
            state.profiles_ui = None;
            state.set_editor_keyboard(true);
        }
        Msg::ProfilesSelect(index) => profiles_select(state, index),
        Msg::ProfilesField(field, value) => {
            if let Some(ui) = state.profiles_ui.as_mut() {
                ui.draft.set(field, &value);
                ui.message.clear();
            }
        }
        Msg::ProfilesSave => profiles_save(state),
        Msg::ProfilesNew => profiles_new(state),
        Msg::ProfilesDuplicate => profiles_duplicate(state),
        Msg::ProfilesDelete => profiles_delete(state),
        Msg::ProfilesReset => profiles_reset(state),
        Msg::ProfilesSetActive => profiles_set_active(state, true),
        Msg::ProfilesClearActive => profiles_set_active(state, false),
        Msg::ProfilesMove(delta) => profiles_move(state, delta),
        Msg::BuildDone(result) => return finish_build(state, result, false),
        Msg::BuildStream(BuildEvent::Partial(chunk)) => {
            append_build_output(state, &chunk);
            if state.build_log_follow {
                return build_log_bottom_task();
            }
        }
        Msg::BuildLogScrolled(at_bottom) => {
            state.build_log_follow = at_bottom;
        }
        Msg::BuildStream(BuildEvent::Done(result)) => {
            return finish_build(state, result, true);
        }
        Msg::TerminalStream(BuildEvent::Partial(chunk)) => {
            state.terminal_output.push_str(&chunk);
            let lines = state.terminal_output.matches('\n').count();
            if lines > 3000 {
                let cut = state
                    .terminal_output
                    .char_indices()
                    .nth(500 * 40)
                    .map_or(0, |(at, _)| at);
                if cut > 0 {
                    state.terminal_output.drain(..cut);
                }
            }
            return operation::snap_to(
                TERMINAL_SCROLL_ID,
                iced::widget::scrollable::RelativeOffset {
                    x: None,
                    y: Some(1.0),
                },
            );
        }
        Msg::TerminalStream(BuildEvent::Done(result)) => {
            if state.terminal_pty_active {
                state.terminal_session = None;
                state.terminal_pty_active = false;
                state.terminal_running = false;
                state.status = "Sessione terminale chiusa".to_string();
                return Task::none();
            }
            state.terminal_running = false;
            match result {
                Ok(output) => {
                    state.status = if output.success() {
                        "Comando completato".to_string()
                    } else {
                        format!("Comando terminato: {:?}", output.status)
                    };
                }
                Err(error) => {
                    state.terminal_output.push_str(&format!("{error}\n"));
                    state.status = format!("Comando non avviato: {error}");
                }
            }
        }
        Msg::PdfRendered(tab, result) => {
            state.pdf_pending.remove(&tab);
            match result {
                Ok((rendered, stamp, page, pages, zoom, page_size)) => {
                    let crop_requested = if state.settings.preview_crop_enabled() {
                        state.settings.preview_crop_margins()
                    } else {
                        (0.0, 0.0, 0.0, 0.0)
                    };
                    let continuous = state.settings.preview_continuous();
                    let mut preview = match state.pdf_previews.get(&tab) {
                        Some(p)
                            if p.stamp == stamp
                                && p.zoom == zoom
                                && p.crop_requested == crop_requested
                                && p.continuous == continuous
                                && p.pages == pages =>
                        {
                            state.pdf_previews.remove(&tab).expect("preview presente")
                        }
                        _ => PdfPreview {
                            stamp,
                            page,
                            pages,
                            zoom,
                            handles: vec![None; pages],
                            page_size,
                            sync_marker: None,
                            continuous,
                            crop: (0.0, 0.0, 0.0, 0.0),
                            crop_requested,
                            crops: vec![(0.0, 0.0, 0.0, 0.0); pages],
                            links: vec![Vec::new(); pages],
                        },
                    };
                    preview.stamp = stamp;
                    // Ancora = pagina correntemente desiderata:
                    // `pdf_views` la aggiornano rotella, pulsanti e
                    // SyncTeX; un render partito per un'ancora vecchia
                    // non deve trascinarla (avanti o indietro).
                    let anchored = state
                        .pdf_views
                        .get(&tab)
                        .map_or_else(|| preview.page.max(page), |(p, _)| *p)
                        .min(pages.saturating_sub(1));
                    preview.page = anchored;
                    preview.pages = pages;
                    preview.zoom = zoom;
                    preview.page_size = page_size;
                    preview.continuous = continuous;
                    preview.crop_requested = crop_requested;
                    for (index, handle, crop, links) in rendered {
                        if index < pages {
                            preview.handles[index] = Some(handle);
                            preview.crops[index] = crop;
                            preview.links[index] = links;
                        }
                    }
                    // Come upstream (`release_pixmap` fuori viewport):
                    // oltre il raggio attorno all'ancora gli handle si buttano.
                    prune_pdf_preview(&mut preview, anchored);
                    preview.crop = preview
                        .crops
                        .get(anchored)
                        .copied()
                        .unwrap_or((0.0, 0.0, 0.0, 0.0));
                    state.pdf_previews.insert(tab, preview);
                    state.pdf_views.insert(tab, (anchored, zoom));
                    state.pdf_page_text = (anchored + 1).to_string();
                    state.status = format!("Anteprima PDF: pagina {} di {pages}", anchored + 1);
                }
                Err(error) => state.status = format!("Anteprima PDF: {error}"),
            }
        }
        Msg::PdfPage(delta) => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            let (page, zoom) = state.pdf_views.get(&tab).copied().unwrap_or((0, 1.5));
            let page = if delta < 0 {
                page.saturating_sub((-delta) as usize)
            } else {
                page + delta as usize
            };
            state.pdf_views.insert(tab, (page, zoom));
            let request = request_pdf_preview(state);
            return match pdf_page_scroll_task(state, tab, page) {
                Some(scroll) => Task::batch([request, scroll]),
                None => request,
            };
        }
        Msg::PdfPageInput(value) => {
            state.pdf_page_text = value;
        }
        Msg::PdfPageSubmit => {
            if let Some(page) = state
                .pdf_page_text
                .trim()
                .trim_end_matches('/')
                .parse::<usize>()
                .ok()
                .filter(|page| *page >= 1)
            {
                let target = page - 1;
                if let Some(tab) = state.active() {
                    let zoom = state
                        .pdf_views
                        .get(&tab)
                        .map_or(oxi_pdf::DEFAULT_SCALE, |(_, zoom)| *zoom);
                    state.pdf_views.insert(tab, (target, zoom));
                    state.pdf_page_text = page.to_string();
                    let request = request_pdf_preview(state);
                    return match pdf_page_scroll_task(state, tab, target) {
                        Some(scroll) => Task::batch([request, scroll]),
                        None => request,
                    };
                }
            }
        }
        Msg::PdfVisiblePage(first) => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            if !state.settings.preview_continuous() {
                return Task::none();
            }
            // Durante il resize del pannello la geometria cambia a
            // ogni movimento: l'offset assoluto segnalato dallo
            // scrollable è stale e ricalcolerebbe l'ancora a vuoto
            // (salti a fine documento). Lo scroll di riproiezione
            // in Msg::Pointer tiene la pagina àncora.
            if matches!(
                state.resizing,
                Some(ResizeKind::PreviewLeft) | Some(ResizeKind::Right)
            ) {
                return Task::none();
            }
            let (current, zoom) = state.pdf_views.get(&tab).copied().unwrap_or((0, 1.5));
            let first = state
                .pdf_previews
                .get(&tab)
                .map_or(first, |preview| first.min(preview.pages.saturating_sub(1)));
            if first == current {
                return Task::none();
            }
            state.pdf_views.insert(tab, (first, zoom));
            state.pdf_page_text = (first + 1).to_string();
            if let Some(preview) = state.pdf_previews.get_mut(&tab) {
                preview.page = first;
            }
            // Debounce: scroll veloce = un solo render a fine burst,
            // non uno per tacca di rotella (ogni render = pagine hayro).
            state.pdf_window_generation = state.pdf_window_generation.wrapping_add(1);
            let generation = state.pdf_window_generation;
            return Task::perform(tokio::time::sleep(Duration::from_millis(120)), move |()| {
                Msg::PdfWindowTick(generation)
            });
        }
        Msg::PdfWindowTick(generation) => {
            if generation == state.pdf_window_generation {
                return request_pdf_preview(state);
            }
        }
        Msg::PdfClick(page, x, y) => return sync_tex_click(state, page, x, y),
        Msg::PdfToggleLinks => {
            let value = state.settings.toggle_preview_links_highlight();
            state.status = on_off("Evidenzia link PDF", value);
            if let Some(tab) = state.active() {
                state.pdf_previews.remove(&tab);
            }
            return request_pdf_preview(state);
        }
        Msg::PdfLinkOpen(uri, dest_page) => {
            if let Some(uri) = uri {
                state.status = format!("Link: {uri}");
                open_url(&uri);
            } else if let Some(dest) = dest_page
                && let Some(tab) = state.active()
            {
                let zoom = state
                    .pdf_views
                    .get(&tab)
                    .map_or(oxi_pdf::DEFAULT_SCALE, |(_, zoom)| *zoom);
                state.pdf_views.insert(tab, (dest, zoom));
                return request_pdf_preview(state);
            }
        }
        Msg::PdfZoom(delta) => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            let (page, zoom) = state.pdf_views.get(&tab).copied().unwrap_or((0, 1.5));
            state
                .pdf_views
                .insert(tab, (page, (zoom + delta).clamp(0.5, 3.0)));
            return request_pdf_preview(state);
        }
        Msg::PdfFitWidth => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            let Some(preview) = state.pdf_previews.get(&tab) else {
                return Task::none();
            };
            let zoom = (preview_panel_width(state) / preview.page_size.0.max(1.0)).clamp(0.1, 4.0);
            let page = preview.page;
            state.pdf_views.insert(tab, (page, zoom));
            return request_pdf_preview(state);
        }
        Msg::PdfFitPage => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            let Some(preview) = state.pdf_previews.get(&tab) else {
                return Task::none();
            };
            let zoom = (preview_panel_width(state) / preview.page_size.0.max(1.0))
                .min(preview_panel_height(state) / preview.page_size.1.max(1.0))
                .clamp(0.1, 4.0);
            let page = preview.page;
            state.pdf_views.insert(tab, (page, zoom));
            return request_pdf_preview(state);
        }
        Msg::PdfZoomReset => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            let page = state.pdf_views.get(&tab).map_or(0, |(page, _)| *page);
            state.pdf_views.insert(tab, (page, 1.0));
            return request_pdf_preview(state);
        }
        Msg::PdfZoomCustom => {
            let current = state
                .active()
                .and_then(|tab| state.pdf_views.get(&tab))
                .map_or(150, |(_, zoom)| (zoom * 100.0) as i64);
            state.prompt = Some(Prompt {
                title: "Zoom personalizzato".to_string(),
                hint: "Percentuale (10-400)".to_string(),
                value: current.to_string(),
                kind: PromptKind::PreviewZoom,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::PdfToggleContinuous => {
            let value = !state.settings.preview_continuous();
            state.settings.set_preview_continuous(value);
            if let Some(tab) = state.active() {
                state.pdf_previews.remove(&tab);
            }
            return request_pdf_preview(state);
        }
        Msg::PdfToggleCrop => {
            let value = !state.settings.preview_crop_enabled();
            state.settings.set_preview_crop_enabled(value);
            if let Some(tab) = state.active() {
                state.pdf_previews.remove(&tab);
            }
            return request_pdf_preview(state);
        }
        Msg::PdfCropStep(edge, delta) => {
            let margins = state.settings.preview_crop_margins();
            let current = [margins.0, margins.1, margins.2, margins.3]
                .get(edge as usize)
                .copied()
                .unwrap_or(0.0);
            let next = (current + delta as f32).clamp(0.0, 500.0);
            state
                .settings
                .set_preview_crop_margin(edge as usize, next as i64);
            if let Some(tab) = state.active() {
                state.pdf_previews.remove(&tab);
            }
            return request_pdf_preview(state);
        }
        Msg::PdfToggleSync => {
            let value = !state.settings.preview_sync_cursor();
            state.settings.set_preview_sync_cursor(value);
            state.status = if value {
                "Sync cursore: attivo".to_string()
            } else {
                "Sync cursore: disattivato".to_string()
            };
        }
        Msg::PdfToggleSyncHighlight => {
            let value = !state.settings.preview_sync_highlight();
            state.settings.set_preview_sync_highlight(value);
            state.status = if value {
                "Evidenziazione SyncTeX: attiva".to_string()
            } else {
                "Evidenziazione SyncTeX: disattivata".to_string()
            };
        }
        Msg::PdfOpenExternal => {
            let Some(pdf) = project_pdf_path(state).filter(|path| path.is_file()) else {
                state.status = "Nessun PDF da aprire".to_string();
                return Task::none();
            };
            match state.settings.preview_external_viewer() {
                Some(command) => {
                    return Task::perform(
                        async move {
                            let path_text = pdf.to_string_lossy().into_owned();
                            let tokens: Vec<String> = oxi_build::profiles::split_tokens(&command)
                                .unwrap_or_default()
                                .iter()
                                .map(|token| token.replace("{PDF}", &path_text))
                                .collect();
                            if tokens.is_empty() {
                                return "Comando visualizzatore vuoto".to_string();
                            }
                            match std::process::Command::new(&tokens[0])
                                .args(&tokens[1..])
                                .spawn()
                            {
                                Ok(_) => format!("Aperto nel visualizzatore: {path_text}"),
                                Err(error) => format!("Visualizzatore non avviato: {error}"),
                            }
                        },
                        Msg::ExternalDone,
                    );
                }
                None => {
                    state.status = open_url(&format!("file://{}", pdf.display()));
                }
            }
        }
        Msg::PdfRefresh => {
            if let Some(tab) = state.active() {
                state.pdf_previews.remove(&tab);
            }
            return request_pdf_preview(state);
        }
        Msg::MathPreviewClose => {
            state.math_preview = None;
            state.set_editor_keyboard(true);
        }
        Msg::MathPreviewDone(formula, result) => match result {
            Ok(handle) => {
                state.math_cache.insert(formula.clone(), handle.clone());
                if let Some(preview) = &mut state.math_preview
                    && preview.formula == formula
                {
                    preview.image = Some(handle);
                    preview.error = None;
                }
            }
            Err(error) => {
                if let Some(preview) = &mut state.math_preview
                    && preview.formula == formula
                {
                    preview.error = Some(error);
                }
            }
        },
        Msg::PreviewCompile => {
            state.panels.right_open = true;
            return start_build(state);
        }
        Msg::PreviewSyncTick(generation) => {
            if generation == state.preview_sync_generation && state.settings.preview_sync_cursor() {
                return sync_tex_forward(state);
            }
        }
        Msg::ExternalDone(message) => {
            state.status = message;
        }
        Msg::SyncTexForward => return sync_tex_forward(state),
        Msg::SyncTexForwardDone(tab, result) => match result {
            Ok(hit) => {
                if let Some(preview) = state.pdf_previews.get_mut(&tab) {
                    preview.sync_marker = Some((hit.page.saturating_sub(1), hit.x, hit.y));
                }
                let (_, zoom) = state.pdf_views.get(&tab).copied().unwrap_or((0, 1.5));
                let page = hit.page.saturating_sub(1);
                state.pdf_views.insert(tab, (page, zoom));
                state.pdf_page_text = (page + 1).to_string();
                state.panels.right_open = true;
                state.status = format!("SyncTeX: pagina {}", hit.page);
                let request = request_pdf_preview(state);
                return match pdf_page_scroll_task(state, tab, page) {
                    Some(scroll) => Task::batch([request, scroll]),
                    None => request,
                };
            }
            Err(error) => state.status = error,
        },
        Msg::SyncTexBackward => return sync_tex_backward(state),
        Msg::SyncTexBackwardDone(_tab, result) => match result {
            Ok(hit) => {
                if state.open_path_at(hit.file.clone(), hit.line as u64, 1) {
                    state.status = format!("SyncTeX: {}:{}", hit.file.display(), hit.line);
                } else {
                    state.status = format!("SyncTeX: impossibile aprire {}", hit.file.display());
                }
            }
            Err(error) => state.status = error,
        },
        Msg::SearchInput(value) => {
            state.search_query = value;
            if state.settings.search_auto_refresh() && state.search_query.trim().len() >= 2 {
                state.search_generation += 1;
                let generation = state.search_generation;
                // Senza runtime tokio (test sincroni) niente debounce:
                // la ricerca parte dai comandi espliciti come prima.
                if tokio::runtime::Handle::try_current().is_ok() {
                    return Task::perform(
                        tokio::time::sleep(Duration::from_millis(250)),
                        move |()| Msg::SearchDebounce(generation),
                    );
                }
            }
        }
        Msg::SearchDebounce(generation) => {
            if generation == state.search_generation && state.settings.search_auto_refresh() {
                return start_search(state);
            }
        }
        Msg::SearchReplaceHit(path, line) => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            let needle = state.search_query.trim().to_string();
            let replacement = state.search_replace.clone();
            if needle.is_empty() {
                state.status = "Prima scrivi il testo da cercare".to_string();
                return Task::none();
            }
            let case_sensitive = state.search_case;
            let pattern =
                build_search_pattern(&needle, state.search_regex, state.search_whole_word);
            let compiled = oxi_regex::python_compat::CompiledRegex::new(
                &pattern,
                oxi_regex::python_compat::Flags {
                    case_insensitive: !case_sensitive,
                    multiline: false,
                    dot_all: false,
                },
            )
            .ok();
            let find = |haystack: &str| -> Option<(usize, usize)> {
                if let Some(re) = &compiled {
                    let mut found = None;
                    let _ = re.find_iter(haystack, |start, end| {
                        if found.is_none() {
                            found = Some((start, end));
                        }
                    });
                    found
                } else if case_sensitive {
                    haystack.find(&needle).map(|at| (at, at + needle.len()))
                } else {
                    let lower_h = haystack.to_lowercase();
                    let lower_n = needle.to_lowercase();
                    lower_h.find(&lower_n).map(|at| (at, at + needle.len()))
                }
            };
            let done = if let Some(tab) = tab_for_path(state, &path)
                && let Some(editor) = state.documents.get(&tab)
            {
                let text = editor.text().to_string();
                let line_start = text
                    .match_indices('\n')
                    .nth((line.saturating_sub(1)) as usize)
                    .map_or(0, |(at, _)| at + 1);
                let line_end = text[line_start..]
                    .find('\n')
                    .map_or(text.len(), |rel| line_start + rel);
                match find(&text[line_start..line_end]) {
                    Some((rel_start, rel_end)) => {
                        let start = line_start + rel_start;
                        let end = line_start + rel_end;
                        apply_edit_to_tab(
                            state,
                            tab,
                            start,
                            end,
                            &replacement,
                            start + replacement.len(),
                        )
                    }
                    None => false,
                }
            } else {
                match fs::read_to_string(&path) {
                    Ok(content) => {
                        let line_start = content
                            .match_indices('\n')
                            .nth((line.saturating_sub(1)) as usize)
                            .map_or(0, |(at, _)| at + 1);
                        let line_end = content[line_start..]
                            .find('\n')
                            .map_or(content.len(), |rel| line_start + rel);
                        match find(&content[line_start..line_end]) {
                            Some((rel_start, rel_end)) => {
                                let mut updated = content.clone();
                                updated.replace_range(
                                    line_start + rel_start..line_start + rel_end,
                                    &replacement,
                                );
                                fs::write(&path, updated).is_ok()
                            }
                            None => false,
                        }
                    }
                    Err(_) => false,
                }
            };
            state.status = if done {
                format!("Sostituito in {}:{line}", path.display())
            } else {
                format!("Nessuna occorrenza sostituita in {}:{line}", path.display())
            };
        }
        Msg::SearchFilterInput(value) => state.search_filter = value,
        Msg::SearchExcludeInput(value) => state.search_exclude = value,
        Msg::SearchToggleCase => state.search_case = !state.search_case,
        Msg::SearchToggleRegex => state.search_regex = !state.search_regex,
        Msg::SearchToggleWholeWord => state.search_whole_word = !state.search_whole_word,
        Msg::CycleHighlight => cycle_highlight(state),
        Msg::SearchRun => return start_search(state),
        Msg::SearchDone(result) => {
            state.search_running = false;
            match result {
                Ok(results) => {
                    state.search_note = format!("{} risultati", results.len());
                    state.search_results = results;
                }
                Err(error) => {
                    state.search_note = error.clone();
                    state.search_results.clear();
                    state.status = error;
                }
            }
        }
        Msg::SearchOpen(path, line) => {
            if !state.open_path_at(path.clone(), line, 1) {
                state.status = format!("Impossibile aprire {}", path.display());
            }
            state.close_menus();
        }
        Msg::DiagnosticOpen(path, line, column) => {
            if !state.open_path_at(path, line, column) {
                state.status = "File della diagnostica non disponibile".to_string();
            }
        }
        Msg::DiagnosticFix(index) => {
            let Some(diagnostic) = state.build_diagnostics.get(index).cloned() else {
                return Task::none();
            };
            let Some(path) = diagnostic_path(state, &diagnostic) else {
                return Task::none();
            };
            let line1 = diagnostic.line.unwrap_or(1);
            state.open_path_at(
                path.clone(),
                line1 as u64,
                diagnostic.column.unwrap_or(1) as u64,
            );
            let Some(line_text) = diagnostic_line_text(state, &path, line1) else {
                return Task::none();
            };
            let Some(fix) = oxi_latex::quickfix::quick_fix_for(
                &diagnostic.source,
                diagnostic.code.as_deref().unwrap_or_default(),
                &line_text,
                diagnostic.column,
            ) else {
                return Task::none();
            };
            let fixed = fix.apply(&line_text);
            let line_index = line1.saturating_sub(1);
            state.edit_with(move |source, _sel| {
                let mut start = 0usize;
                let mut end = source.len();
                for (i, part) in source.split_inclusive('\n').enumerate() {
                    let line_end = start + part.len();
                    if i == line_index {
                        end = line_end - if part.ends_with('\n') { 1 } else { 0 };
                        break;
                    }
                    start = line_end;
                }
                Some(textops::Edit {
                    start,
                    end,
                    text: fixed.clone(),
                    selection: (start, start),
                })
            });
            state.status = fix.title.to_string();
            if index < state.build_diagnostics.len() {
                state.build_diagnostics.remove(index);
            }
        }
        Msg::SearchReplaceInput(value) => state.search_replace = value,
        Msg::SearchReplaceToggle => state.search_replace_open = !state.search_replace_open,
        Msg::SearchReplaceAsk => {
            if state.search_query.trim().is_empty() {
                state.status = "Inserisci un pattern da sostituire".to_string();
            } else {
                state.confirm_replace = true;
            }
        }
        Msg::SearchReplaceCancel => state.confirm_replace = false,
        Msg::SearchReplaceConfirm => {
            state.confirm_replace = false;
            return start_replace(state);
        }
        Msg::SearchReplaceDone(result) => match result {
            Ok((files, replacements, skipped)) => {
                state.search_note =
                    format!("{replacements} sostituzioni in {files} file ({skipped} saltati)");
                state.status = state.search_note.clone();
                state.refresh_open_documents();
            }
            Err(error) => {
                state.search_note = error.clone();
                state.status = error;
            }
        },
        Msg::Paste(text) => {
            if let Some(text) = text {
                state.paste_clipboard(&text);
            }
        }
        Msg::PasteImage(image) => match image {
            Some((width, height, bytes)) => {
                state.pending_clipboard_image = Some((width, height, bytes));
                state.prompt = Some(Prompt {
                    title: "Incolla immagine".to_string(),
                    hint: "Nome del file immagine da salvare accanto al documento".to_string(),
                    value: "immagine.png".to_string(),
                    kind: PromptKind::PasteImageName,
                });
                state.set_editor_keyboard(false);
                return operation::focus(PROMPT_INPUT);
            }
            None => return iced::clipboard::read().map(Msg::Paste),
        },
        Msg::ClipboardUse(index) => {
            if let Some(text) = state.clipboard_history.get(index).cloned() {
                state.paste_clipboard(&text);
            }
        }
        Msg::ClipboardSeed(text) => {
            if let Some(text) = text.filter(|text| !text.is_empty()) {
                state.remember_clipboard(&text);
            }
        }
        Msg::LspStart => return start_lsp(state),
        Msg::LspDone(result) => {
            state.lsp_running = false;
            match result {
                Ok(diagnostics) => {
                    let count = diagnostics.len();
                    let lsp: Vec<Diagnostic> = diagnostics
                        .into_iter()
                        .map(|diagnostic| Diagnostic {
                            file: Some(diagnostic.file.to_string_lossy().into_owned()),
                            line: Some(diagnostic.line as usize),
                            column: Some(diagnostic.column as usize),
                            message: diagnostic.message,
                            severity: diagnostic.severity,
                            source: diagnostic.source,
                            code: diagnostic.code,
                        })
                        .collect();
                    state.build_diagnostics = if state.settings.unified_errors() {
                        merge_diagnostics(&state.build_diagnostics, &lsp)
                    } else {
                        lsp
                    };
                    state.status = format!("LSP: {count} diagnostiche");
                    if count > 0 {
                        show_toast(
                            state,
                            format!("LSP: {count} diagnostiche"),
                            Some(Msg::BottomTab(0)),
                        );
                    }
                }
                Err(error) => {
                    state.build_diagnostics.clear();
                    state.status = format!("LSP: {}", lsp_error_hint(&error));
                }
            }
        }
        Msg::LspCompletionDone(result) => {
            state.lsp_running = false;
            match result {
                Ok(items) if !items.is_empty() => {
                    state.status = format!("LSP: {} completamenti", items.len());
                    // Fonde gli LSP nel popup locale senza duplicare le
                    // etichette già proposte dal motore locale.
                    let local_labels: HashSet<String> = state
                        .completion_items
                        .iter()
                        .map(|c| c.label.to_lowercase())
                        .collect();
                    for item in &items {
                        if !local_labels.contains(&item.label.to_lowercase()) {
                            state.completion_items.push(completion::Candidate {
                                label: item.label.clone(),
                                insert: item.insert_text.clone(),
                                detail: item.detail.clone().unwrap_or_default(),
                                caret_at: None,
                                select_len: 0,
                                tabstops: Vec::new(),
                                kind: "lsp",
                            });
                        }
                    }
                    state.lsp_completions = items;
                    state.completion_open = true;
                }
                Ok(_) => state.status = "LSP: nessun completamento".to_string(),
                Err(error) => state.status = format!("LSP completion: {}", lsp_error_hint(&error)),
            }
        }
        Msg::LspHoverDone(result) => {
            state.lsp_running = false;
            match result {
                Ok(Some(text)) => {
                    state.plugin_output = text;
                    state.panels.left_open = true;
                    state.panels.left_tab = 2;
                    state.status = "LSP: hover nel pannello Plugins".to_string();
                }
                Ok(None) => state.status = "LSP: nessun hover".to_string(),
                Err(error) => state.status = format!("LSP hover: {}", lsp_error_hint(&error)),
            }
        }
        Msg::LspCodeActionsDone(result) => {
            state.lsp_running = false;
            match result {
                Ok(actions) if !actions.is_empty() => {
                    state.popup_menu = Some(PopupMenu {
                        x: state.pointer_pos.0,
                        y: state.pointer_pos.1,
                        items: actions
                            .iter()
                            .enumerate()
                            .map(|(i, action)| {
                                PopupItem::Item(action.title.clone(), Msg::LspApplyCodeAction(i))
                            })
                            .collect(),
                    });
                    state.lsp_code_actions = actions;
                    state.set_editor_keyboard(false);
                    state.status = "LSP: scegli un'azione rapida".to_string();
                }
                Ok(_) => state.status = "LSP: nessuna azione rapida qui".to_string(),
                Err(error) => {
                    state.status = format!("LSP azioni rapide: {}", lsp_error_hint(&error))
                }
            }
        }
        Msg::LspApplyCodeAction(index) => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            let Some(action) = state.lsp_code_actions.get(index).cloned() else {
                return Task::none();
            };
            state.lsp_code_actions.clear();
            if action.edits.is_empty() {
                let what = action
                    .command
                    .as_ref()
                    .map_or_else(|| "sconosciuto".to_string(), |(id, _)| id.clone());
                state.status = format!("Comando LSP «{what}» non eseguibile dal client one-shot");
                return Task::none();
            }
            let mut changed = 0usize;
            for (path, edits) in &action.edits {
                if apply_lsp_edits(state, path, edits) {
                    changed += 1;
                }
            }
            state.status = format!("Azione «{}» applicata a {changed} file", action.title);
        }
        Msg::WorkspaceSymbolsDone(symbols) => {
            state.lsp_running = false;
            state.goto_lsp_symbols = symbols
                .into_iter()
                .map(|symbol| {
                    GotoTarget::symbol(
                        format!("{} ({})", symbol.name, symbol.kind),
                        Some(symbol.path),
                        symbol.line,
                    )
                })
                .collect();
        }
        Msg::GotoLspDebounce(generation) => {
            if generation == state.goto_lsp_generation
                && let Some((server, path, text, _, _)) = lsp_context(state)
            {
                let query = state.goto_anything_query.trim().to_string();
                if query.len() >= 3 {
                    state.lsp_running = true;
                    return Task::perform(
                        async move {
                            oxi_lsp::workspace_symbols(
                                &server,
                                &path,
                                &text,
                                &query,
                                Duration::from_secs(6),
                            )
                            .unwrap_or_default()
                        },
                        Msg::WorkspaceSymbolsDone,
                    );
                }
            }
        }
        Msg::OpenLocation(path, line, column) => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            if state.open_path_at(path.clone(), line, column) {
                state.status = format!("Aperto {}", path.display());
            }
        }
        Msg::LspDefinitionDone(result) => {
            state.lsp_running = false;
            match result {
                Ok(locations) if locations.len() == 1 => {
                    let first = locations.into_iter().next().expect("len 1");
                    state.open_path_at(first.file, first.line, first.column);
                    state.status = "LSP: definizione trovata".to_string();
                }
                Ok(locations) if !locations.is_empty() => {
                    state.popup_menu = Some(PopupMenu {
                        x: state.pointer_pos.0,
                        y: state.pointer_pos.1,
                        items: locations
                            .iter()
                            .map(|location| {
                                PopupItem::Item(
                                    format!(
                                        "{}:{}:{}",
                                        location.file.display(),
                                        location.line,
                                        location.column
                                    ),
                                    Msg::OpenLocation(
                                        location.file.clone(),
                                        location.line,
                                        location.column,
                                    ),
                                )
                            })
                            .collect(),
                    });
                    state.set_editor_keyboard(false);
                    state.status =
                        format!("LSP: {} definizioni, scegli quella giusta", locations.len());
                }
                Ok(_) => state.status = "LSP: nessuna definizione".to_string(),
                Err(error) => state.status = format!("LSP definizione: {}", lsp_error_hint(&error)),
            }
        }
        Msg::LspReferencesDone(result) => {
            state.lsp_running = false;
            match result {
                Ok(locations) if locations.len() == 1 => {
                    let first = locations.into_iter().next().expect("len 1");
                    state.open_path_at(first.file, first.line, first.column);
                    state.status = "LSP: 1 riferimento".to_string();
                }
                Ok(locations) if !locations.is_empty() => {
                    state.popup_menu = Some(PopupMenu {
                        x: state.pointer_pos.0,
                        y: state.pointer_pos.1,
                        items: locations
                            .iter()
                            .map(|location| {
                                PopupItem::Item(
                                    format!(
                                        "{}:{}:{}",
                                        location.file.display(),
                                        location.line,
                                        location.column
                                    ),
                                    Msg::OpenLocation(
                                        location.file.clone(),
                                        location.line,
                                        location.column,
                                    ),
                                )
                            })
                            .collect(),
                    });
                    state.set_editor_keyboard(false);
                    state.status = format!("LSP: {} riferimenti", locations.len());
                }
                Ok(_) => state.status = "LSP: nessun riferimento".to_string(),
                Err(error) => state.status = format!("LSP riferimenti: {}", lsp_error_hint(&error)),
            }
        }
        Msg::LspRenameDone(result) => {
            state.lsp_running = false;
            match result {
                Ok(files) if !files.is_empty() => {
                    let mut changed = 0usize;
                    for (path, edits) in &files {
                        if apply_lsp_edits(state, path, edits) {
                            changed += 1;
                        }
                    }
                    state.status = format!("LSP: rinominato in {changed} file");
                }
                Ok(_) => state.status = "LSP: nessuna modifica da rinomina".to_string(),
                Err(error) => state.status = format!("LSP rinomina: {}", lsp_error_hint(&error)),
            }
        }
        Msg::LspFormatDone(result) => {
            state.lsp_running = false;
            let Some(path) = active_path(state) else {
                state.status = "Nessun documento attivo".to_string();
                return Task::none();
            };
            match result {
                Ok(edits) if !edits.is_empty() => {
                    if apply_lsp_edits(state, &path, &edits) {
                        state.status =
                            format!("LSP: documento formattato ({} modifiche)", edits.len());
                    } else {
                        state.status = "LSP: formattazione senza effetto".to_string();
                    }
                }
                Ok(_) => state.status = "LSP: nessuna modifica di formattazione".to_string(),
                Err(error) => {
                    state.status = format!("LSP formattazione: {}", lsp_error_hint(&error))
                }
            }
        }
        Msg::BuildEditDebounce(generation) => {
            if generation == state.build_edit_generation && state.settings.trigger_on_edit() {
                return start_build(state);
            }
        }
        Msg::UpdateCheckDone(result) => {
            let versione = env!("CARGO_PKG_VERSION");
            match result {
                Ok((tag, url, _asset)) if tag.trim_start_matches('v') == versione => {
                    let body = format!("OxiPad {versione} è l'ultima release ({tag}).\n\n{url}");
                    state.info = Some(("Controlla aggiornamenti".to_string(), body));
                }
                Ok((tag, url, Some((asset_url, size, sha_url)))) => {
                    let body = format!(
                        "OxiPad {versione}: disponibile la release {tag}.\n\n\
                         Puoi aggiornare subito: scarica il nuovo binario e sostituisci \
                         quello in esecuzione (serve riavviare dopo).\n\n{url}"
                    );
                    state.info = Some(("Controlla aggiornamenti".to_string(), body));
                    state.pending_update = Some((tag.clone(), asset_url, size, sha_url));
                    state.prompt = Some(Prompt {
                        title: format!("Aggiornamento {tag} disponibile"),
                        hint: "Scrivi INSTALLA e Invio per scaricare e applicare, \
                               oppure qualsiasi altro testo per annullare"
                            .to_string(),
                        value: String::new(),
                        kind: PromptKind::UpdateInstall,
                    });
                    state.set_editor_keyboard(false);
                    state.status = format!("Aggiornamento {tag} disponibile");
                    return operation::focus(PROMPT_INPUT);
                }
                Ok((tag, url, None)) => {
                    let body = format!(
                        "OxiPad {versione}: disponibile la release {tag}, ma nessun \
                         binario scaricabile per questa piattaforma.\n\n{url}"
                    );
                    state.info = Some(("Controlla aggiornamenti".to_string(), body));
                }
                Err(error) => {
                    let body = format!(
                        "Controllo non riuscito ({error}).\nPuoi verificare manualmente:\n{OXI_RELEASES_URL}"
                    );
                    state.info = Some(("Controlla aggiornamenti".to_string(), body));
                }
            }
            state.status = "Aggiornamenti verificati".to_string();
        }
        Msg::UpdateDownloadStream(event) => match event {
            UpdateEvent::Progress(received, total) => {
                state.status = if total > 0 {
                    format!(
                        "Scaricamento aggiornamento… {}%",
                        (received * 100).div_ceil(total.max(1)).min(100)
                    )
                } else {
                    format!("Scaricamento aggiornamento… {} KB", received / 1024)
                };
            }
            UpdateEvent::Done(Ok(path)) => match apply_update(&path) {
                Ok(note) => {
                    // Installa e riavvia (come Zed): salva la sessione,
                    // lancia il nuovo binario, esci.
                    state.save_workspace();
                    match std::env::current_exe().map(|exe| std::process::Command::new(exe).spawn())
                    {
                        Ok(Ok(_)) => return iced::exit(),
                        Ok(Err(error)) => {
                            state.status = format!(
                                "Aggiornamento installato{note}, avvio fallito ({error}): riavvia a mano"
                            );
                        }
                        Err(error) => {
                            state.status = format!(
                                "Aggiornamento installato{note}, avvio fallito ({error}): riavvia a mano"
                            );
                        }
                    }
                }
                Err(error) => state.status = format!("Aggiornamento non applicato: {error}"),
            },
            UpdateEvent::Done(Err(error)) => {
                state.status = format!("Scaricamento aggiornamento fallito: {error}");
            }
        },
        Msg::SpellDone(result) => match result {
            Ok(words) => {
                // Come upstream: niente acronimi tutti-maiuscoli né parole
                // corte, e via quelle utente/ignorate in sessione.
                let user: std::collections::HashSet<String> = state
                    .settings
                    .spell_user_words()
                    .iter()
                    .map(|w| w.to_lowercase())
                    .collect();
                let mut seen: std::collections::BTreeMap<String, usize> =
                    std::collections::BTreeMap::new();
                for word in words.lines().map(str::trim).filter(|word| !word.is_empty()) {
                    let lower = word.to_lowercase();
                    if word.chars().count() < 3
                        || word.chars().all(|c| !c.is_alphabetic() || c.is_uppercase())
                            && word.chars().any(|c| c.is_alphabetic())
                        || user.contains(&lower)
                        || state.spell_ignored.contains(&lower)
                    {
                        continue;
                    }
                    *seen.entry(word.to_string()).or_insert(0) += 1;
                }
                state.spell_words = seen.keys().cloned().collect();
                if seen.is_empty() {
                    state.info = Some((
                        "Revisione ortografica".to_string(),
                        "Nessuna parola non riconosciuta.\n".to_string(),
                    ));
                    state.status = "Ortografia: nessun errore".to_string();
                } else {
                    let body = seen
                        .iter()
                        .map(|(word, count)| format!("{count:>4}  {word}"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    let total = seen.len();
                    state.info = Some((
                        "Revisione ortografica".to_string(),
                        format!("Parole non riconosciute: {total}\n\n{body}\n"),
                    ));
                    state.status = format!("Ortografia: {total} parole da rivedere");
                }
                state.update_editor_diagnostics();
            }
            Err(error) => state.status = format!("Ortografia: {error}"),
        },
        Msg::CompletionPick(index) => {
            state.accept_completion(index);
            state.set_editor_keyboard(true);
        }
        Msg::CompletionClose => {
            state.close_local_completion(true);
            state.set_editor_keyboard(true);
        }
        Msg::SpreadsheetSelect(row, col) => {
            state.spreadsheet_selection = Some((row, col));
            if let Some(tab) = state.active()
                && let Some((_, table)) = state.spreadsheet_cache.get(&tab)
            {
                state.spreadsheet_cell = table
                    .rows
                    .get(row)
                    .and_then(|line| line.get(col))
                    .cloned()
                    .unwrap_or_default();
            }
        }
        Msg::SpreadsheetInput(value) => state.spreadsheet_cell = value,
        Msg::SpreadsheetCommit => {
            if let Some((row, col)) = state.spreadsheet_selection {
                let value = state.spreadsheet_cell.clone();
                state.update_spreadsheet_table(|table| {
                    if table.rows.len() <= row {
                        table.rows.resize(row + 1, Vec::new());
                    }
                    if table.rows[row].len() <= col {
                        table.rows[row].resize(col + 1, String::new());
                    }
                    table.rows[row][col] = value;
                });
            }
        }
        Msg::SpreadsheetAddRow => {
            state.update_spreadsheet_table(|table| {
                table.rows.push(vec![String::new(); table.column_count()]);
            });
        }
        Msg::SpreadsheetAddColumn => {
            state.update_spreadsheet_table(|table| {
                for row in &mut table.rows {
                    row.push(String::new());
                }
            });
        }
        Msg::SpreadsheetDeleteRow => {
            if let Some((row, _)) = state.spreadsheet_selection {
                state.update_spreadsheet_table(|table| {
                    if row < table.rows.len() {
                        table.rows.remove(row);
                    }
                });
                state.spreadsheet_selection = None;
                state.spreadsheet_cell.clear();
            }
        }
        Msg::SpreadsheetDeleteColumn => {
            if let Some((_, col)) = state.spreadsheet_selection {
                state.update_spreadsheet_table(|table| {
                    for row in &mut table.rows {
                        if col < row.len() {
                            row.remove(col);
                        }
                    }
                });
                state.spreadsheet_selection = None;
                state.spreadsheet_cell.clear();
            }
        }
        Msg::SpreadsheetDelimiter(delimiter) => {
            state.update_spreadsheet_table(|table| table.delimiter = delimiter);
        }
        Msg::SpreadsheetSave => {
            if state.commit_spreadsheet().is_ok() {
                state.save_active();
            }
        }
        Msg::SpreadsheetSaveAs => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            if state.commit_spreadsheet().is_err() {
                return Task::none();
            }
            let source = state.spreadsheet_sources.get(&tab).cloned();
            let current = state
                .model
                .snapshot()
                .tabs
                .iter()
                .find(|entry| entry.id == tab)
                .and_then(|entry| entry.path.clone());
            let stem = source
                .as_ref()
                .or(current.as_ref())
                .and_then(|path| path.file_stem())
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_else(|| "foglio".to_string());
            return Task::perform(save_table_dialog(stem), move |path| {
                Msg::SpreadsheetSaveAsPicked(tab, path)
            });
        }
        Msg::SpreadsheetSaveAsPicked(tab, path) => {
            let Some(mut path) = path else {
                state.status = "Salvataggio foglio annullato".to_string();
                return Task::none();
            };
            let extension = path
                .extension()
                .and_then(OsStr::to_str)
                .map(str::to_ascii_lowercase)
                .unwrap_or_else(|| "csv".to_string());
            let delimiter = if extension == "tsv" { '\t' } else { ',' };
            if extension != "csv" && extension != "tsv" {
                path.set_extension("csv");
            }
            state.model.apply(Command::ActivateTab(tab));
            state.model.apply(Command::SetPath {
                tab,
                path: path.clone(),
            });
            state.spreadsheet_sources.remove(&tab);
            if let Some((_, table)) = state.spreadsheet_cache.get_mut(&tab) {
                table.delimiter = delimiter;
            }
            if state.commit_spreadsheet().is_err() {
                state.status = "Impossibile applicare il delimitatore al foglio".to_string();
                return Task::none();
            }
            state.save_active();
            state.status = format!("Foglio salvato come {}", path.display());
        }
        Msg::SpreadsheetImport => {
            return Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .add_filter(
                            "Fogli",
                            &["csv", "tsv", "txt", "xlsx", "xls", "ods", "xlsb"],
                        )
                        .pick_file()
                        .await
                        .map(|handle| handle.path().to_path_buf())
                },
                Msg::SpreadsheetImported,
            );
        }
        Msg::SpreadsheetImported(path) => {
            if let Some(path) = path {
                let extension = path
                    .extension()
                    .and_then(OsStr::to_str)
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                if matches!(extension.as_str(), "xlsx" | "xls" | "ods" | "xlsb") {
                    match oxi_spreadsheet::parse_workbook(&path) {
                        Ok(table) => {
                            let text = table.to_delimited();
                            state.model.apply(Command::NewUntitled);
                            let Some(tab) = state.model.snapshot().tabs.last().map(|tab| tab.id)
                            else {
                                return Task::none();
                            };
                            let mut editor = Editor::from_text(&text);
                            state.settings.apply(&mut editor);
                            editor.set_keyboard_enabled(state.editor_keyboard);
                            let revision = editor.revision();
                            state
                                .doc_stats
                                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
                            state.documents.insert(tab, editor);
                            state.spreadsheet_imported.insert(tab);
                            state.spreadsheet_sources.insert(tab, path.clone());
                            state.spreadsheet_cache.insert(tab, (revision, table));
                            state.model.apply(Command::SetModified {
                                tab,
                                modified: true,
                            });
                            state.panels.bottom_open = true;
                            state.panels.bottom_tab = 4;
                            state.status = format!("Importati i valori di {}", path.display());
                        }
                        Err(error) => {
                            state.status = format!("Import {}: {error}", path.display());
                        }
                    }
                } else {
                    let events = state.model.apply(Command::OpenPaths(vec![path]));
                    state.handle_events(events);
                    state.panels.bottom_open = true;
                    state.panels.bottom_tab = 4;
                    state.refresh_spreadsheet();
                }
            }
        }
        Msg::SaveSpreadsheetConfirm => {
            let Some(tab) = state.pending_spreadsheet_save.take() else {
                return Task::none();
            };
            let source = state.spreadsheet_sources.get(&tab).cloned();
            let stem = source
                .as_ref()
                .and_then(|path| path.file_stem())
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_else(|| "foglio".to_string());
            return Task::perform(save_csv_dialog(format!("{stem}.csv")), move |path| {
                Msg::SaveSpreadsheetPicked(tab, path)
            });
        }
        Msg::SaveSpreadsheetCancel => {
            state.pending_spreadsheet_save = None;
            state.status = "Salvataggio annullato".to_string();
        }
        Msg::SaveSpreadsheetPicked(tab, path) => {
            if let Some(path) = path {
                let mut path = path;
                if path.extension().and_then(OsStr::to_str) != Some("csv") {
                    path.set_extension("csv");
                }
                state.model.apply(Command::ActivateTab(tab));
                state.model.apply(Command::SetPath {
                    tab,
                    path: path.clone(),
                });
                state.spreadsheet_sources.remove(&tab);
                state.save_active();
                state.status = format!(
                    "Salvato solo CSV: {}. Formule, formattazione e più fogli non sono conservati.",
                    path.display()
                );
            }
        }
        Msg::SaveOdtConfirm => {
            let Some(tab) = state.pending_odt_save.take() else {
                return Task::none();
            };
            let source = state.odt_sources.get(&tab).cloned();
            let stem = source
                .as_ref()
                .and_then(|path| path.file_stem())
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_else(|| "documento".to_string());
            return Task::perform(save_markdown_dialog(format!("{stem}.md")), move |path| {
                Msg::SaveOdtPicked(tab, path)
            });
        }
        Msg::SaveOdtCancel => {
            state.pending_odt_save = None;
            state.status = "Salvataggio annullato".to_string();
        }
        Msg::SaveOdtPicked(tab, path) => {
            if let Some(path) = path {
                let mut path = path;
                if path.extension().and_then(OsStr::to_str) != Some("md") {
                    path.set_extension("md");
                }
                state.model.apply(Command::ActivateTab(tab));
                state.model.apply(Command::SetPath {
                    tab,
                    path: path.clone(),
                });
                state.odt_sources.remove(&tab);
                state.save_active();
                state.status = format!(
                    "Salvato come Markdown: {}. Formattazione ODT originale non conservata.",
                    path.display()
                );
            }
        }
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
            let (start, lines) = terminal_display_lines(state);
            let line = lines.get(index.saturating_sub(start));
            match line.and_then(|line| terminal_line_link(line)) {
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
            return start_terminal(state);
        }
        Msg::TerminalStop => {
            stop_terminal_session(state);
            state.terminal_output.push_str("[processo terminato]\n");
        }
        Msg::TerminalClear => {
            state.terminal_output.clear();
        }
        Msg::TerminalCtrl(ch) => {
            use std::io::Write as _;
            if let Some(session) = state.terminal_session.as_mut() {
                let _ = session.writer.write_all(ch.to_string().as_bytes());
                let _ = session.writer.flush();
            }
        }
        Msg::RequestClose(id) => {
            if state.has_modified_documents() {
                state.pending_window_close = Some(id);
                state.pending_quit = false;
            } else {
                state.save_workspace();
                return iced::window::close(id);
            }
        }
        Msg::ConfirmWindowClose => {
            let window = state.pending_window_close.take();
            let quit = std::mem::take(&mut state.pending_quit);
            state.save_workspace();
            if let Some(id) = window {
                return iced::window::close(id);
            }
            if quit {
                state.settings.flush_usage_counts();
                return iced::exit();
            }
        }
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
        Msg::StartResizeBottom => state.resizing = Some(ResizeKind::Bottom),
        Msg::StartResizeRight => state.resizing = Some(ResizeKind::Right),
        Msg::StartResizeSplit => state.resizing = Some(ResizeKind::Split),
        Msg::PointerRelease => {
            let was_preview_resize = matches!(
                state.resizing,
                Some(ResizeKind::PreviewLeft) | Some(ResizeKind::Right)
            );
            if matches!(state.resizing, Some(ResizeKind::PreviewBottom)) {
                let _ = state.settings.save();
            }
            state.resizing = None;
            if let Some(drag) = state.outline_drag.take() {
                return finish_outline_drag(state, drag);
            }
            if let Some(drag) = state.tab_drag.take() {
                return finish_tab_drag(state, drag);
            }
            if was_preview_resize && let Some(tab) = state.active() {
                let page = state.pdf_views.get(&tab).map_or(0, |(page, _)| *page);
                if let Some(task) = pdf_page_scroll_task(state, tab, page) {
                    return task;
                }
            }
        }
        Msg::WindowResized(size) => {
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
            let resizing = state.resizing;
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
                Some(ResizeKind::PreviewLeft) | Some(ResizeKind::Right)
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
        let next = next_highlight_mode(editor.highlight_mode());
        editor.set_highlight_mode(next);
        state.status = format!("Evidenziazione: {}", highlight_mode_label(next));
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
    let pattern = state.search_query.clone();
    if pattern.trim().is_empty() {
        state.status = "Pattern vuoto".to_string();
        return Task::none();
    }
    let replacement = state.search_replace.clone();
    let case = state.search_case;
    let filters = split_search_filters(&state.search_filter);
    let excludes = split_search_filters(&state.search_exclude);
    let root = state.file_browser_root.clone();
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
                recurse: true,
                max_size: Some(4 * 1024 * 1024),
                ..Default::default()
            };
            let flags = RegexFlags {
                case_insensitive: case,
                multiline: true,
                dot_all: false,
            };
            let mut files = 0usize;
            let mut replacements = 0usize;
            let mut skipped = 0usize;
            for path in Walker::new(root, options) {
                if dirty.contains(&path) {
                    skipped += 1;
                    continue;
                }
                let Ok(bytes) = fs::read(&path) else { continue };
                let Ok(text) = String::from_utf8(bytes) else {
                    continue;
                };
                let outcome = regex_sub(&pattern, &replacement, &text, flags)
                    .map_err(|error| error.to_string())?;
                if outcome.count == 0 || outcome.text == text {
                    continue;
                }
                write_atomic(&path, outcome.text.as_bytes())
                    .map_err(|error| format!("{}: {error}", path.display()))?;
                files += 1;
                replacements += outcome.count;
            }
            Ok((files, replacements, skipped))
        },
        Msg::SearchReplaceDone,
    )
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let temporary = path.with_file_name(format!(
        ".{}.tmp-{}",
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "file".to_string()),
        std::process::id()
    ));
    let result = (|| {
        fs::write(&temporary, bytes)?;
        if let Ok(metadata) = fs::metadata(path) {
            let _ = fs::set_permissions(&temporary, metadata.permissions());
        }
        fs::rename(&temporary, path)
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
    }
    let pattern = build_search_pattern(&query, state.search_regex, state.search_whole_word);
    state.search_running = true;
    state.search_note = "Ricerca in corso...".to_string();
    state.panels.left_open = true;
    state.panels.left_tab = 3;
    let root = state.file_browser_root.clone();
    let case = state.search_case;
    let filters = split_search_filters(&state.search_filter);
    let excludes = split_search_filters(&state.search_exclude);
    Task::perform(
        async move {
            let options = WalkOptions {
                filters,
                exclude_filters: excludes,
                recurse: true,
                max_size: Some(4 * 1024 * 1024),
                ..Default::default()
            };
            let mut hits = Vec::new();
            for path in Walker::new(root, options) {
                if hits.len() >= 500 {
                    break;
                }
                let Ok(bytes) = fs::read(&path) else { continue };
                let Ok(text) = String::from_utf8(bytes) else {
                    continue;
                };
                let outcome =
                    search_text(&text, &pattern, case, 20).map_err(|error| error.to_string())?;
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

fn pdf_stamp(path: &Path) -> Option<(u64, u64, u64)> {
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
fn project_pdf_path(state: &State) -> Option<PathBuf> {
    let path = active_path(state)?;
    // Cache per (documento, mtime): la risoluzione del root rilegge
    // i file inclusi da disco e avviene a ogni frame in preview.
    let stamp = mtime_nanos(&path);
    if let Some((cached_path, cached_stamp, cached)) = state.pdf_root_cache.borrow().as_ref()
        && *cached_path == path
        && *cached_stamp == stamp
    {
        return cached.clone();
    }
    let resolved = project_pdf_path_uncached(state, &path);
    *state.pdf_root_cache.borrow_mut() = Some((path, stamp, resolved.clone()));
    resolved
}

fn project_pdf_path_uncached(state: &State, path: &Path) -> Option<PathBuf> {
    let extension = path
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "typ" => Some(path.with_extension("pdf")),
        "tex" | "ltx" | "latex" => {
            let root = resolve_project_root(path, state.active_editor().map(Editor::text));
            Some(root.with_extension("pdf"))
        }
        _ => None,
    }
}

fn preview_panel_width(state: &State) -> f32 {
    if state.settings.preview_position() == "bottom" {
        state.window_size.0
    } else {
        f32::from(state.panels.right_width.max(240))
    }
}

/// Geometria della pagina nel pannello: larghezza = punti PDF × zoom
/// (1.0 = 100%), altezza proporzionale. Con lo zoom di fit la larghezza
/// coincide col pannello; oltre, il pannello scorre in orizzontale.
fn pdf_page_metrics(preview: &PdfPreview, panel_w: f32) -> (f32, f32) {
    let _fit_w = (panel_w - 16.0).max(120.0);
    let zoom = preview.zoom.clamp(0.1, 4.0);
    let page_w = (preview.page_size.0 * zoom).max(40.0);
    let page_h = (page_w * preview.page_size.1.max(1.0) / preview.page_size.0.max(1.0)).max(40.0);
    (page_w, page_h)
}

fn preview_panel_height(state: &State) -> f32 {
    if state.settings.preview_position() == "bottom" {
        f32::from(state.settings.preview_height())
    } else {
        (state.window_size.1 - 170.0).max(200.0)
    }
}

/// Finestra di pagine da tenere renderizzate attorno all'ancora:
fn pdf_window_indices(page: usize, continuous: bool, pages: usize) -> Vec<usize> {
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
type PdfDocCacheEntry = (PathBuf, (u64, u64, u64), Arc<oxi_pdf::PdfDocument>);

static PDF_DOC_CACHE: std::sync::Mutex<Option<PdfDocCacheEntry>> = std::sync::Mutex::new(None);

fn request_pdf_preview(state: &mut State) -> Task<Msg> {
    let Some(tab) = state.active() else {
        return Task::none();
    };
    let pdf = match &state.print_preview {
        Some((preview_tab, path)) if *preview_tab == tab => Some(path.clone()),
        _ => project_pdf_path(state),
    };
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
    let show_links_flag = state.settings.preview_links_highlight();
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
            // condivisi decodificati una volta sola).
            let window = doc
                .render_window(&indices, eff_zoom, crop, crop_enabled)
                .map_err(|error| error.to_string())?;
            let mut rendered = Vec::with_capacity(window.len());
            for (index, png, eff) in window {
                let links = if show_links_flag {
                    doc.page_links(index).unwrap_or_default()
                } else {
                    Vec::new()
                };
                rendered.push((index, image::Handle::from_bytes(png), eff, links));
            }
            Ok((rendered, stamp, page, pages, zoom, page_size))
        },
        move |result| Msg::PdfRendered(tab, result),
    )
}

fn sync_tex_forward(state: &mut State) -> Task<Msg> {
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
    let (line, column) = editor.source_position();
    state.status = "SyncTeX: cerco la pagina...".to_string();
    Task::perform(
        async move {
            SyncTex::new(path, pdf)
                .tex_to_pdf((line + 1) as usize, (column + 1) as usize)
                .ok_or_else(|| "nessun risultato SyncTeX (compila con -synctex=1)".to_string())
        },
        move |result| Msg::SyncTexForwardDone(tab, result),
    )
}

fn sync_tex_backward(state: &mut State) -> Task<Msg> {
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
    let (page, _) = state.pdf_views.get(&tab).copied().unwrap_or((0, 1.5));
    state.status = "SyncTeX: cerco la riga...".to_string();
    Task::perform(
        async move {
            let bytes = fs::read(&pdf).map_err(|error| error.to_string())?;
            let (width, height) =
                oxi_pdf::page_dimensions(bytes, page).map_err(|error| error.to_string())?;
            SyncTex::new(path, pdf)
                .pdf_to_tex(page + 1, width / 2.0, height / 2.0)
                .ok_or_else(|| "nessun risultato SyncTeX per questa pagina".to_string())
        },
        move |result| Msg::SyncTexBackwardDone(tab, result),
    )
}

fn sync_tex_click(state: &mut State, page: usize, x_ratio: f32, y_ratio: f32) -> Task<Msg> {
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
            let bytes = fs::read(&pdf).map_err(|error| error.to_string())?;
            let (width, height) =
                oxi_pdf::page_dimensions(bytes, page).map_err(|error| error.to_string())?;
            let x = (x_ratio.clamp(0.0, 1.0) * width).max(0.0);
            let y = (y_ratio.clamp(0.0, 1.0) * height).max(0.0);
            SyncTex::new(path, pdf)
                .pdf_to_tex(page + 1, x, y)
                .ok_or_else(|| "nessun risultato SyncTeX per questo punto".to_string())
        },
        move |result| Msg::SyncTexBackwardDone(tab, result),
    )
}

fn lsp_context(state: &State) -> Option<(LspServer, PathBuf, String, u64, u64)> {
    let path = active_path(state)?;
    let server = LspServer::for_path(&path)?;
    let editor = state.active().and_then(|tab| state.documents.get(&tab))?;
    let (line, column) = editor.lsp_position();
    Some((server, path, editor.text().to_string(), line, column))
}

fn start_lsp_completion(state: &mut State) -> Task<Msg> {
    if !state.settings.autocomplete_enabled() || !state.settings.autocomplete_lsp() {
        state.status =
            "Completamento LSP disattivato nelle Preferenze (Autocompletamento)".to_string();
        return Task::none();
    }
    let Some((server, path, text, line, column)) = lsp_context(state) else {
        state.status = "Nessun server LSP per il documento".to_string();
        return Task::none();
    };
    state.lsp_running = true;
    state.status = format!("LSP: completion con {}", server.program);
    Task::perform(
        async move {
            oxi_lsp::completion(&server, &path, &text, line, column, Duration::from_secs(6))
                .map_err(|error| error.to_string())
        },
        Msg::LspCompletionDone,
    )
}

fn start_lsp_hover(state: &mut State) -> Task<Msg> {
    let Some((server, path, text, line, column)) = lsp_context(state) else {
        state.status = "Nessun server LSP per il documento".to_string();
        return Task::none();
    };
    state.lsp_running = true;
    state.status = format!("LSP: hover con {}", server.program);
    Task::perform(
        async move {
            oxi_lsp::hover(&server, &path, &text, line, column, Duration::from_secs(6))
                .map_err(|error| error.to_string())
        },
        Msg::LspHoverDone,
    )
}

/// Posizione LSP (riga 0-based, colonna in unità UTF-16) per un offset byte.
fn lsp_pos_of(text: &str, byte: usize) -> (u64, u64) {
    let upto = &text[..byte.min(text.len())];
    let line = upto.matches('\n').count() as u64;
    let start = upto.rfind('\n').map_or(0, |i| i + 1);
    (line, upto[start..].encode_utf16().count() as u64)
}

fn start_lsp_code_actions(state: &mut State) -> Task<Msg> {
    let Some((server, path, text, _, _)) = lsp_context(state) else {
        state.status = "Nessun server LSP per il documento".to_string();
        return Task::none();
    };
    let Some(editor) = state.active_editor() else {
        return Task::none();
    };
    let selection = editor.selection();
    let (start_line, start_column) = lsp_pos_of(&text, selection.anchor.0 as usize);
    let (end_line, end_column) = lsp_pos_of(&text, selection.head.0 as usize);
    state.lsp_running = true;
    state.status = format!("LSP: azioni rapide con {}", server.program);
    Task::perform(
        async move {
            oxi_lsp::code_actions(
                &server,
                &path,
                &text,
                start_line,
                start_column,
                end_line,
                end_column,
                Duration::from_secs(6),
            )
            .map_err(|error| error.to_string())
        },
        Msg::LspCodeActionsDone,
    )
}

fn start_lsp_definition(state: &mut State) -> Task<Msg> {
    let Some((server, path, text, line, column)) = lsp_context(state) else {
        state.status = "Nessun server LSP per il documento".to_string();
        return Task::none();
    };
    state.lsp_running = true;
    state.status = format!("LSP: definizione con {}", server.program);
    Task::perform(
        async move {
            oxi_lsp::definition(&server, &path, &text, line, column, Duration::from_secs(6))
                .map_err(|error| error.to_string())
        },
        Msg::LspDefinitionDone,
    )
}

fn start_lsp_references(state: &mut State) -> Task<Msg> {
    let Some((server, path, text, line, column)) = lsp_context(state) else {
        state.status = "Nessun server LSP per il documento".to_string();
        return Task::none();
    };
    state.lsp_running = true;
    state.status = format!("LSP: riferimenti con {}", server.program);
    Task::perform(
        async move {
            oxi_lsp::references(&server, &path, &text, line, column, Duration::from_secs(6))
                .map_err(|error| error.to_string())
        },
        Msg::LspReferencesDone,
    )
}

fn start_lsp_format(state: &mut State) -> Task<Msg> {
    let Some((server, path, text, _, _)) = lsp_context(state) else {
        state.status = "Nessun server LSP per il documento".to_string();
        return Task::none();
    };
    let tab_size = state.active_tab_width() as u64;
    let insert_spaces = !state.active_use_tabs();
    state.lsp_running = true;
    state.status = format!("LSP: formattazione con {}", server.program);
    Task::perform(
        async move {
            oxi_lsp::formatting(
                &server,
                &path,
                &text,
                tab_size,
                insert_spaces,
                Duration::from_secs(6),
            )
            .map_err(|error| error.to_string())
        },
        Msg::LspFormatDone,
    )
}

fn start_lsp_rename(state: &mut State, new_name: String) -> Task<Msg> {
    if new_name.trim().is_empty() {
        state.status = "Rinomina: nome vuoto".to_string();
        return Task::none();
    }
    let Some((server, path, text, line, column)) = lsp_context(state) else {
        state.status = "Nessun server LSP per il documento".to_string();
        return Task::none();
    };
    state.lsp_running = true;
    state.status = format!("LSP: rinomina in {new_name:?}");
    Task::perform(
        async move {
            oxi_lsp::rename(
                &server,
                &path,
                &text,
                line,
                column,
                &new_name,
                Duration::from_secs(6),
            )
            .map_err(|error| error.to_string())
        },
        Msg::LspRenameDone,
    )
}

/// Confronta percorsi anche quando uno è relativo o passa da un symlink: il
/// server LSP restituisce sempre URI canonici, il modello conserva il percorso
/// con cui il file è stato aperto.
fn same_file_path(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    a.canonicalize()
        .ok()
        .zip(b.canonicalize().ok())
        .is_some_and(|(a, b)| a == b)
}

fn apply_lsp_edits(state: &mut State, path: &Path, edits: &[oxi_lsp::TextEdit]) -> bool {
    let snapshot = state.model.snapshot();
    if let Some(tab) = snapshot
        .tabs
        .iter()
        .find(|tab| {
            tab.path
                .as_deref()
                .is_some_and(|open| same_file_path(open, path))
        })
        .map(|tab| tab.id)
    {
        if state.active() != Some(tab) {
            state.model.apply(Command::ActivateTab(tab));
        }
        let before = state
            .documents
            .get(&tab)
            .map(|editor| editor.text().to_string())
            .unwrap_or_default();
        state.edit_with(|source, _| {
            Some(textops::Edit {
                start: 0,
                end: source.len(),
                text: oxi_lsp::apply_text_edits(source, edits),
                selection: (0, 0),
            })
        });
        return state
            .documents
            .get(&tab)
            .is_some_and(|editor| editor.text() != before);
    }
    // File non aperto: applica su disco.
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    let updated = oxi_lsp::apply_text_edits(&text, edits);
    fs::write(path, updated).is_ok()
}

/// Parola (range byte, testo) attorno al cursore; solo lettere/underscore.
fn word_at_cursor(editor: &oxi_editor::Editor) -> Option<(usize, usize, String)> {
    let text = editor.text();
    let at = editor.cursor().0 as usize;
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let start = text[..at.min(text.len())]
        .char_indices()
        .rev()
        .find(|&(_, c)| !is_word(c))
        .map_or(0, |(i, c)| i + c.len_utf8());
    let end = text[at.min(text.len())..]
        .char_indices()
        .find(|&(_, c)| !is_word(c))
        .map_or(text.len(), |(i, _)| at + i);
    if start >= end {
        return None;
    }
    Some((start, end, text[start..end].to_string()))
}

/// Distanza di Levenshtein sulle `char` (suggerimenti ortografici).
fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            cur[j + 1] = (prev[j + 1] + 1).min(cur[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// Suggerimenti per una parola dal dizionario hunspell installato: forme
/// radice della `.dic` a distanza ≤2, ordinate per distanza poi lunghezza.
fn spell_suggestions(word: &str, language_code: &str) -> Vec<String> {
    let dict = match language_code {
        "en" => "en_US",
        "de" => "de_DE",
        "fr" => "fr_FR",
        "es" => "es_ES",
        "pl" => "pl_PL",
        _ => "it_IT",
    };
    let candidates = [
        PathBuf::from(format!("/usr/share/hunspell/{dict}.dic")),
        paths::config_dir()
            .join("hunspell")
            .join(format!("{dict}.dic")),
    ];
    let Some(path) = candidates.into_iter().find(|p| p.is_file()) else {
        return Vec::new();
    };
    let Ok(content) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    let target = word.to_lowercase();
    let max_dist = if word.chars().count() <= 4 { 1 } else { 2 };
    let mut scored: Vec<(usize, usize, String)> = Vec::new();
    for line in content.lines().skip(1) {
        let root = line.split('/').next().unwrap_or_default().trim();
        if root.is_empty() || root.chars().count() < 3 {
            continue;
        }
        let lower = root.to_lowercase();
        if (lower.chars().count() as i64 - target.chars().count() as i64).abs() > max_dist as i64 {
            continue;
        }
        let dist = levenshtein(&target, &lower);
        if dist <= max_dist && dist > 0 {
            scored.push((dist, root.chars().count(), root.to_string()));
        }
    }
    scored.sort();
    scored.dedup_by(|a, b| a.2 == b.2);
    scored.truncate(8);
    scored.into_iter().map(|(_, _, word)| word).collect()
}

/// Wikilink `[[target]]`/`[[target|label]]` sulla riga del cursore.
fn wikilink_at_cursor(editor: &oxi_editor::Editor) -> Option<String> {
    let text = editor.text();
    let at = editor.cursor().0 as usize;
    let line_start = text[..at.min(text.len())].rfind('\n').map_or(0, |i| i + 1);
    let line_end = text[at.min(text.len())..]
        .find('\n')
        .map_or(text.len(), |i| at + i);
    let line = &text[line_start..line_end];
    let caret = at - line_start;
    let open = line[..caret].rfind("[[")?;
    let close = line[caret..].find("]]")? + caret;
    let inner = &line[open + 2..close];
    let target = inner.split('|').next().unwrap_or_default().trim();
    (!target.is_empty()).then(|| target.to_string())
}

/// Chiave LaTeX al cursore dentro `\cmd{...}`: `(chiave, è_citazione)`.
fn latex_key_at_cursor(editor: &oxi_editor::Editor) -> Option<(String, bool)> {
    let text = editor.text();
    let at = editor.cursor().0 as usize;
    let upto = &text[..at.min(text.len())];
    let open = upto.rfind('{')?;
    let after = &text[at.min(text.len())..];
    let close_rel = after.find('}')?;
    let key = text[open + 1..at + close_rel].trim().to_string();
    if key.is_empty() || key.contains('\n') {
        return None;
    }
    // Comando prima della graffa (lettere e `*`).
    let before = &upto[..open];
    let cmd_start = before
        .char_indices()
        .rev()
        .find(|&(_, c)| !(c.is_alphabetic() || c == '*'))
        .map_or(0, |(i, c)| i + c.len_utf8());
    let cmd = before[cmd_start..].trim_start_matches('\\');
    let is_cite = cmd.starts_with("cite");
    let is_ref = matches!(
        cmd,
        "ref" | "eqref" | "pageref" | "autoref" | "cref" | "Cref"
    );
    (is_cite || is_ref).then_some((key, is_cite))
}

/// Salto semantico: `\ref{key}` → `\label{key}`; `\cite{key}` → voce `.bib`.
fn semantic_jump(state: &mut State) {
    let Some(editor) = state.active_editor() else {
        return;
    };
    let Some((key, is_cite)) = latex_key_at_cursor(editor) else {
        state.status = "Nessun riferimento \\ref/\\cite al cursore".to_string();
        return;
    };
    let Some((path, text, files)) = state.active_latex_sources() else {
        state.status = "Nessun progetto LaTeX attivo".to_string();
        return;
    };
    if is_cite {
        for file in &files {
            let is_current = path
                .as_ref()
                .is_some_and(|p| p.canonicalize().ok() == file.canonicalize().ok());
            let content = if is_current {
                text.clone()
            } else {
                fs::read_to_string(file).unwrap_or_default()
            };
            if file.extension().is_some_and(|e| e == "bib") {
                for (i, line) in content.lines().enumerate() {
                    if line.contains(&format!("{{{key},")) || line.contains(&format!("{{{key} ")) {
                        if state.open_path_at(file.clone(), i as u64 + 1, 1) {
                            state.status = format!("Voce {key} in {}", file.display());
                        }
                        return;
                    }
                }
            }
        }
        state.status = format!("Voce bibliografica {key} non trovata");
        return;
    }
    let mut sources = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for file in files {
        let canonical = file.canonicalize().unwrap_or_else(|_| file.clone());
        if !seen.insert(canonical) {
            continue;
        }
        let is_current = path
            .as_ref()
            .is_some_and(|p| p.canonicalize().ok() == file.canonicalize().ok());
        let content = if is_current {
            text.clone()
        } else {
            fs::read_to_string(&file).unwrap_or_default()
        };
        sources.push(IndexedSource::new(Some(file), content));
    }
    let index = LatexIndex::build(sources, path.clone());
    match index.definitions.iter().find(|def| def.key == key) {
        Some(def) => match &def.file {
            Some(file) => {
                let label = file.display().to_string();
                if state.open_path_at(file.clone(), def.line as u64 + 1, 1) {
                    state.status = format!("Definizione di {key} in {label}");
                }
            }
            None => {
                if let Some(editor) = state.active_editor_mut() {
                    let at = editor.offset_for(def.line as u64, 0);
                    editor.set_selection(Selection::caret(at));
                    editor.ensure_cursor_visible();
                    state.status = format!("Definizione di {key} in questo file");
                }
            }
        },
        None => state.status = format!("Etichetta {key} non trovata nel progetto"),
    }
}

/// Apre il target di un wikilink Markdown relativo al documento attivo.
fn open_wikilink_target(state: &mut State, target: &str) {
    let Some(dir) =
        active_path(state).and_then(|path| path.parent().map(std::path::Path::to_path_buf))
    else {
        state.status = "Documento senza percorso: wikilink non risolvibile".to_string();
        return;
    };
    let target_path = PathBuf::from(target);
    let mut candidates = vec![dir.join(&target_path)];
    if target_path.extension().is_none() {
        candidates.push(dir.join(format!("{target}.md")));
    }
    match candidates.iter().find(|candidate| candidate.is_file()) {
        Some(found) => {
            if state.open_path_at(found.clone(), 1, 1) {
                state.status = format!("Aperto {target}");
            }
        }
        None => state.status = format!("Wikilink «{target}» non trovato"),
    }
}

/// URL semplice http/https/ftp con host, come `is_url` upstream.
fn is_simple_url(value: &str) -> bool {
    let value = value.trim();
    let Some(rest) = value
        .strip_prefix("http://")
        .or_else(|| value.strip_prefix("https://"))
        .or_else(|| value.strip_prefix("ftp://"))
    else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    !host.is_empty() && !value.contains(char::is_whitespace)
}

/// URL immagine: schema valido e percorso con estensione immagine nota.
fn is_image_url_simple(value: &str) -> bool {
    if !is_simple_url(value) {
        return false;
    }
    let path = value
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    [
        ".png", ".jpg", ".jpeg", ".gif", ".webp", ".svg", ".bmp", ".ico", ".tif", ".tiff",
    ]
    .iter()
    .any(|ext| path.ends_with(ext))
}

/// Voci LanguageTool dell'ultimo controllo che toccano il cursore:
/// `(inizio byte, fine byte, messaggio, suggerimenti)`. Il formato è
/// quello di `parse_languagetool_in` nel plugin: `offset N (+L) [regola]
/// messaggio → s1, s2 «…»`; gli offset sono in caratteri del testo.
fn languagetool_entries_at(
    output: &str,
    text: &str,
    caret: usize,
) -> Vec<(usize, usize, String, Vec<String>)> {
    let char_to_byte = |char_offset: usize| -> usize {
        text.char_indices()
            .nth(char_offset)
            .map_or(text.len(), |(byte, _)| byte)
    };
    let mut out = Vec::new();
    for line in output.lines() {
        let Some(rest) = line.strip_prefix("offset ") else {
            continue;
        };
        let Some((off, rest)) = rest.split_once(" (+") else {
            continue;
        };
        let Ok(offset) = off.parse::<usize>() else {
            continue;
        };
        let Some((len, rest)) = rest.split_once(") ") else {
            continue;
        };
        let Ok(length) = len.parse::<usize>() else {
            continue;
        };
        let start = char_to_byte(offset);
        let end = char_to_byte(offset + length);
        if caret < start || caret > end {
            continue;
        }
        let body = rest.split("] ").nth(1).unwrap_or(rest);
        let (message, suggestions) = match body.split_once(" → ") {
            Some((msg, sugg)) => {
                let sugg = sugg
                    .split(" «")
                    .next()
                    .unwrap_or(sugg)
                    .split(", ")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
                (msg.trim().to_string(), sugg)
            }
            None => (body.trim().to_string(), Vec::new()),
        };
        out.push((start, end, message, suggestions));
    }
    out
}

fn spell_task(state: &mut State) -> Task<Msg> {
    let Some(editor) = state.active_editor() else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    let selected = editor.selected_text();
    let text = if selected.trim().is_empty() {
        editor.text().to_string()
    } else {
        selected.to_string()
    };
    let dictionary = match state.settings.dictionary_language().as_str() {
        "en" => "en_US",
        "de" => "de_DE",
        "fr" => "fr_FR",
        "es" => "es_ES",
        "pl" => "pl_PL",
        _ => "it_IT",
    };
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let path =
        std::env::temp_dir().join(format!("oxipad-spell-{}-{stamp}.txt", std::process::id()));
    if let Err(error) = fs::write(&path, text) {
        state.status = format!("Ortografia: {error}");
        return Task::none();
    }
    state.status = "Controllo ortografico…".to_string();
    Task::perform(
        async move {
            let output = std::process::Command::new("hunspell")
                .args(["-l", "-d", dictionary, &path.to_string_lossy()])
                .output();
            let _ = fs::remove_file(&path);
            match output {
                Ok(output) if output.status.success() => {
                    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
                }
                Ok(output) => {
                    let detail = String::from_utf8_lossy(&output.stderr);
                    let detail = detail.trim();
                    Err(if detail.is_empty() {
                        format!("hunspell è uscito con {}", output.status)
                    } else {
                        format!("hunspell ({dictionary}): {detail}")
                    })
                }
                Err(error) => Err(error.to_string()),
            }
        },
        Msg::SpellDone,
    )
}

/// Suggerimento installazione quando il server LSP non si avvia.
fn lsp_error_hint(error: &str) -> String {
    if error.contains("No such file") || error.contains("os error 2") {
        format!(
            "{error} — installa il server LSP per questo linguaggio \
             o imposta la variabile OXIPAD_LSP_COMMAND"
        )
    } else {
        error.to_string()
    }
}

fn start_lsp(state: &mut State) -> Task<Msg> {
    if state.lsp_running {
        state.status = "LSP già in corso".to_string();
        return Task::none();
    }
    let Some(path) = active_path(state) else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    let Some(server) = LspServer::for_path(&path) else {
        state.status = format!("Nessun server LSP per {}", path.display());
        return Task::none();
    };
    let Some(editor) = state.active().and_then(|tab| state.documents.get(&tab)) else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    let text = editor.text().to_string();
    state.lsp_running = true;
    state.panels.bottom_open = true;
    state.panels.bottom_tab = 0;
    state.status = format!("LSP: avvio {}", server.program);
    Task::perform(
        async move {
            oxi_lsp::diagnostics(&server, &path, &text, Duration::from_secs(6))
                .map_err(|error| error.to_string())
        },
        Msg::LspDone,
    )
}

/// «Esegui», «Compila» e «Build&View» usano rispettivamente `run`, `compile`
/// e `build` del profilo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BuildMode {
    Run,
    Compile,
    Build,
}

fn start_build(state: &mut State) -> Task<Msg> {
    start_build_mode(state, BuildMode::Compile)
}

/// Accoda output al pannello build mantenendo il tetto
/// `build/output_max_lines` (le righe più vecchie cadono).
/// Porta lo scrollable del log in fondo (l'offset viene clampato
/// dal widget all'altezza del contenuto corrente).
fn build_log_bottom_task() -> Task<Msg> {
    operation::scroll_to(
        BUILD_LOG_ID,
        iced::widget::scrollable::AbsoluteOffset {
            x: None,
            y: Some(f32::MAX),
        },
    )
}

fn append_build_output(state: &mut State, chunk: &str) {
    state.build_output.push_str(chunk);
    state.build_output_lines += chunk.matches('\n').count();
    let max = state.settings.build_output_max_lines();
    if state.build_output_lines > max {
        let excess = state.build_output_lines - max;
        if let Some((index, _)) = state.build_output.match_indices('\n').nth(excess - 1) {
            state.build_output.drain(..=index);
        }
        state.build_output_lines = max;
    }
}

/// Chiusura di una build (streaming o classica): diagnostiche,
/// verdetto in statusbar e anteprima se il pannello è aperto.
/// Con `streamed` l'output è già stato mostrato in tempo reale.
/// Mostra un toast non modale; stesso testo = solo reset del timer (dedup).
fn show_toast(state: &mut State, text: String, action: Option<Msg>) {
    if matches!(&state.toast, Some((current, _, _)) if *current == text) {
        if let Some((_, shown, _)) = &mut state.toast {
            *shown = Instant::now();
        }
        return;
    }
    state.toast = Some((text, Instant::now(), action.map(Box::new)));
}

/// Nome file proposto per l'esportazione nel formato scelto.
fn export_name_for(state: &State, format: ExportFormat) -> String {
    let stem = active_path(state)
        .and_then(|path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| "documento".to_string());
    format!("{stem}.{}", format.extension())
}

/// Escape minimo per contenuti XML (DOCX/ODT/HTML).
fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// DOCX minimo (OOXML): un paragrafo per riga di testo.
fn export_docx(text: &str) -> Result<Vec<u8>, String> {
    use std::io::{Cursor, Write as _};
    let mut paragraphs = String::new();
    for line in text.lines() {
        paragraphs.push_str(&format!(
            "<w:p><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
            xml_escape(line)
        ));
    }
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
         <w:body>{paragraphs}<w:sectPr/></w:body></w:document>"
    );
    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
         <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
         <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
         <Override PartName=\"/word/document.xml\" \
         ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
         </Types>";
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
         <Relationship Id=\"rId1\" \
         Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" \
         Target=\"word/document.xml\"/></Relationships>";
    let mut buffer = Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut buffer);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("[Content_Types].xml", options)
            .map_err(|error| error.to_string())?;
        zip.write_all(content_types.as_bytes())
            .map_err(|error| error.to_string())?;
        zip.start_file("_rels/.rels", options)
            .map_err(|error| error.to_string())?;
        zip.write_all(rels.as_bytes())
            .map_err(|error| error.to_string())?;
        zip.start_file("word/document.xml", options)
            .map_err(|error| error.to_string())?;
        zip.write_all(document.as_bytes())
            .map_err(|error| error.to_string())?;
        zip.finish().map_err(|error| error.to_string())?;
    }
    Ok(buffer.into_inner())
}

/// ODT minimo (ODF 1.2): un paragrafo per riga di testo.
fn export_odt(text: &str) -> Result<Vec<u8>, String> {
    use std::io::{Cursor, Write as _};
    let mut paragraphs = String::new();
    for line in text.lines() {
        paragraphs.push_str(&format!("<text:p>{}</text:p>", xml_escape(line)));
    }
    let content = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <office:document-content \
         xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" \
         xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" \
         office:version=\"1.2\"><office:body><office:text>{paragraphs}</office:text>\
         </office:body></office:document-content>"
    );
    let manifest = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <manifest:manifest \
         xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" \
         manifest:version=\"1.2\">\
         <manifest:file-entry manifest:full-path=\"/\" \
         manifest:media-type=\"application/vnd.oasis.opendocument.text\"/>\
         <manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/>\
         </manifest:manifest>";
    let mut buffer = Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut buffer);
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        // Il mimetype deve essere la prima voce, senza compressione.
        zip.start_file("mimetype", stored)
            .map_err(|error| error.to_string())?;
        zip.write_all(b"application/vnd.oasis.opendocument.text")
            .map_err(|error| error.to_string())?;
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("content.xml", options)
            .map_err(|error| error.to_string())?;
        zip.write_all(content.as_bytes())
            .map_err(|error| error.to_string())?;
        zip.start_file("META-INF/manifest.xml", options)
            .map_err(|error| error.to_string())?;
        zip.write_all(manifest.as_bytes())
            .map_err(|error| error.to_string())?;
        zip.finish().map_err(|error| error.to_string())?;
    }
    Ok(buffer.into_inner())
}

/// HTML autonomo: Markdown convertito (pulldown-cmark, tabelle GFM),
/// altrimenti testo semplice in un blocco `pre`.
fn export_html(text: &str, markdown_document: bool, title: &str) -> String {
    let body = if markdown_document {
        let mut options = pulldown_cmark::Options::empty();
        options.insert(pulldown_cmark::Options::ENABLE_TABLES);
        options.insert(pulldown_cmark::Options::ENABLE_STRIKETHROUGH);
        options.insert(pulldown_cmark::Options::ENABLE_TASKLISTS);
        let parser = pulldown_cmark::Parser::new_ext(text, options);
        let mut html = String::new();
        pulldown_cmark::html::push_html(&mut html, parser);
        html
    } else {
        format!("<pre>{}</pre>", xml_escape(text))
    };
    format!(
        "<!DOCTYPE html>\n<html lang=\"it\"><head><meta charset=\"utf-8\">\
         <title>{}</title><style>body{{font-family:sans-serif;max-width:52rem;\
         margin:2rem auto;line-height:1.5;padding:0 1rem}}\
         pre{{background:#f4f4f4;padding:.8rem;overflow:auto}}\
         code{{font-family:monospace}}</style></head><body>\n{body}\n</body></html>\n",
        xml_escape(title)
    )
}

/// Esegue l'esportazione nel formato scelto e scrive il file.
fn start_export(state: &mut State, format: ExportFormat, path: PathBuf) -> Task<Msg> {
    let Some(text) = state
        .active_editor()
        .map(|editor| editor.text().to_string())
    else {
        state.status = "Nessun documento da esportare".to_string();
        return Task::none();
    };
    let markdown_document = active_path(state).is_some_and(|path| {
        path.extension()
            .and_then(OsStr::to_str)
            .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "md" | "markdown"))
    });
    let title = active_path(state)
        .and_then(|path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "documento".to_string());
    let bytes = match format {
        ExportFormat::Txt | ExportFormat::Tex => Ok(text.into_bytes()),
        ExportFormat::Pdf => Ok(page_pdf_for(&state.settings, &text)),
        ExportFormat::Html => Ok(export_html(&text, markdown_document, &title).into_bytes()),
        ExportFormat::Docx => export_docx(&text),
        ExportFormat::Odt => export_odt(&text),
    };
    let message =
        match bytes.and_then(|bytes| fs::write(&path, bytes).map_err(|error| error.to_string())) {
            Ok(()) => {
                let note = format!("Esportato {} in {}", format.label(), path.display());
                show_toast(state, note.clone(), None);
                note
            }
            Err(error) => format!("Esportazione non riuscita: {error}"),
        };
    state.status = message.clone();
    Task::perform(async move { message }, Msg::ExportFinished)
}

/// Apre il dialogo «Imposta pagina» con le bozze dagli attuali valori.
fn open_page_setup_dialog(state: &mut State) {
    let (paper, margins) = state.settings.page_setup();
    state.page_paper_draft = paper;
    state.page_margins_draft = margins.map(|m| m.to_string());
    state.page_landscape_draft = state.settings.page_landscape();
    state.page_printer = default_printer_label();
    state.page_setup_open = true;
    state.set_editor_keyboard(false);
}

fn finish_build(
    state: &mut State,
    result: Result<ProcessOutput, String>,
    streamed: bool,
) -> Task<Msg> {
    state.build_running = false;
    match result {
        Ok(output) => {
            let text = output.combined();
            if !streamed {
                append_build_output(state, &text);
                if !text.ends_with('\n') && !text.is_empty() {
                    append_build_output(state, "\n");
                }
            }
            let default_file = active_path(state).and_then(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            });
            state.build_diagnostics = match &state.build_profile_used {
                Some(profile) if profile.error_parser.eq_ignore_ascii_case("latex") => {
                    latex_log_diagnostics(state, profile, &text, default_file.as_deref())
                }
                Some(profile) if !profile.error_regex.is_empty() => parse_profile_diagnostics(
                    &text,
                    &profile.name,
                    default_file.as_deref(),
                    &profile.error_regex,
                    profile.error_file_group,
                    profile.error_line_group,
                    profile.error_column_group,
                ),
                _ => Vec::new(),
            };
            let verdict = if output.cancelled {
                "annullata".to_string()
            } else if output.timed_out {
                "timeout".to_string()
            } else {
                format!("uscita {:?}", output.status)
            };
            state.status = format!("Build {verdict} in {:.1} s", output.duration.as_secs_f64());
            show_toast(state, format!("Build {verdict}"), Some(Msg::BottomTab(0)));
        }
        Err(error) => {
            append_build_output(state, &format!("{error}\n"));
            state.status = format!("Build non avviata: {error}");
        }
    }
    state.refresh_file_browser();
    let mut task = if state.build_log_follow {
        build_log_bottom_task()
    } else {
        Task::none()
    };
    if state.panels.right_open {
        task = Task::batch([task, request_pdf_preview(state)]);
    }
    task
}

fn start_build_mode(state: &mut State, mode: BuildMode) -> Task<Msg> {
    if state.build_running {
        state.status = "Build già in corso".to_string();
        return Task::none();
    }
    let Some(path) = active_path(state) else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    let extension = path
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    // Come NotePadPQ (`build/save_before`): una build manuale compila ciò che
    // si vede nell'editor, non una versione obsoleta rimasta su disco.
    let dirty = state.active().is_some_and(|tab| {
        state
            .model
            .snapshot()
            .tabs
            .iter()
            .any(|entry| entry.id == tab && entry.modified)
    });
    if dirty && state.settings.save_before_build() {
        state.save_active();
        let still_dirty = state.active().is_some_and(|tab| {
            state
                .model
                .snapshot()
                .tabs
                .iter()
                .any(|entry| entry.id == tab && entry.modified)
        });
        if still_dirty {
            state.status = "Build annullata: salva o chiudi le modifiche al documento".to_string();
            return Task::none();
        }
    }
    let timeout = match state.settings.build_timeout() {
        0 => Duration::MAX,
        seconds => Duration::from_secs(seconds),
    };
    let keep_synctex = state.settings.keep_synctex();
    let clean_before = state.settings.clean_aux_before();
    let clean_after = state.settings.clean_aux_after();
    let retry = state.settings.latex_auto_clean_retry();

    if extension == "typ" {
        let text = document_text(state, &path);
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let output = path.with_extension("pdf");
        let output_name = output
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "output.pdf".to_string());
        let plan = BuildCommand {
            program: "typst".to_string(),
            args: vec!["compile".to_string(), name, output_name],
        };
        let Some(dir) = path.parent().map(Path::to_path_buf) else {
            state.status = "Il file non ha una cartella".to_string();
            return Task::none();
        };
        let _ = text;
        if state.settings.panel_always() {
            state.panels.bottom_open = true;
            state.panels.bottom_tab = 0;
        }
        state.build_running = true;
        state.build_profile_used = None;
        let cancel = process::CancelHandle::new();
        state.build_cancel = cancel.clone();
        state.build_output = format!("$ {}\n", plan.display());
        state.build_output_lines = 1;
        state.build_log_follow = true;
        return Task::perform(
            async move {
                run_build_command(plan, dir, timeout, cancel)
                    .await
                    .map_err(|error| format!("typst: {error}"))
            },
            Msg::BuildDone,
        );
    }

    let action = match mode {
        BuildMode::Run => BuildAction::Run,
        BuildMode::Compile => BuildAction::Compile,
        BuildMode::Build => BuildAction::Build,
    };
    let prepared = match prepare_build(state, &path, action) {
        Ok(prepared) => prepared,
        Err(error) => {
            state.status = error;
            return Task::none();
        }
    };
    if clean_before {
        aux::clean_aux_files(&prepared.base, keep_synctex);
    }
    state.panels.bottom_open = true;
    state.panels.bottom_tab = 0;
    state.build_running = true;
    state.build_profile_used = Some(prepared.profile.clone());
    let cancel = process::CancelHandle::new();
    state.build_cancel = cancel.clone();
    let mut header = if prepared.pipeline.is_empty() {
        format!(
            "$ {}  [{}: {}]\n",
            prepared.plan.display,
            prepared.profile_name,
            action.label()
        )
    } else {
        let mut header = format!(
            "$ pipeline ({} passi)  [{}: {}]\n",
            prepared.pipeline.len(),
            prepared.profile_name,
            action.label()
        );
        for (index, (step, _)) in prepared.pipeline.iter().enumerate() {
            header.push_str(&format!("  {}. {}\n", index + 1, step.display));
        }
        header
    };
    if let Some(hook) = &prepared.pre_hook {
        header.push_str(&format!("pre-hook: {}\n", hook.display));
    }
    if let Some(hook) = &prepared.post_hook {
        header.push_str(&format!("post-hook: {}\n", hook.display));
    }
    state.build_output_lines = header.matches('\n').count();
    state.build_output = header;
    state.build_log_follow = true;

    use futures::StreamExt as _;
    let (sender, receiver) = futures::channel::mpsc::unbounded::<BuildEvent>();
    std::thread::spawn(move || {
        let result = (|| -> Result<ProcessOutput, String> {
            let PreparedBuild {
                plan,
                pipeline,
                ramdisk_copy,
                pre_hook,
                post_hook,
                dir,
                env,
                base,
                aux_tools,
                ..
            } = prepared;
            let run_one = |launch: LaunchCommand| -> Result<ProcessOutput, String> {
                let program = launch.program.clone();
                process::run_streaming_with_env(
                    &launch.program,
                    &launch.args,
                    Some(&dir),
                    timeout,
                    &cancel,
                    &env,
                    &mut |line: &str| {
                        let _ = sender.unbounded_send(BuildEvent::Partial(line.to_string()));
                    },
                )
                .map_err(|error| format!("{program}: {error}"))
            };
            let mut output = ProcessOutput {
                program: plan.program.clone(),
                args: plan.args.clone(),
                status: Some(0),
                stdout: String::new(),
                stderr: String::new(),
                timed_out: false,
                cancelled: false,
                duration: Duration::ZERO,
            };
            if let Some(hook) = pre_hook {
                let hook_output = run_one(hook)?;
                let ok = hook_output.success();
                append_output(&mut output, hook_output);
                if !ok {
                    return Ok(output);
                }
            }
            let main_ok = if pipeline.is_empty() {
                let main_output = run_one(plan.clone())?;
                let ok = main_output.success();
                append_output(&mut output, main_output);
                ok
            } else {
                let mut ok = true;
                for (step, stop_on_error) in &pipeline {
                    let step_output = run_one(step.clone())?;
                    let step_ok = step_output.success();
                    append_output(&mut output, step_output);
                    if !step_ok {
                        ok = false;
                        if *stop_on_error {
                            break;
                        }
                    }
                }
                ok
            };
            for kind in &aux_tools {
                let Some(tool) = oxi_build::auxiliary_command(kind, &base) else {
                    continue;
                };
                let tool = LaunchCommand {
                    program: tool.program,
                    args: tool.args,
                    shell: false,
                    display: String::new(),
                };
                // Un tool assente non deve interrompere la build: la seconda
                // passata del motore riporta comunque lo stato reale.
                if let Ok(tool_output) = run_one(tool) {
                    append_output(&mut output, tool_output);
                }
            }
            if pipeline.is_empty() && !aux_tools.is_empty() {
                let second = run_one(plan.clone())?;
                append_output(&mut output, second);
            }
            if pipeline.is_empty()
                && retry
                && !main_ok
                && oxi_build::aux::is_stale_aux_error(&output.combined())
            {
                let removed = oxi_build::aux::clean_stale_aux_files(&base);
                if !removed.is_empty() {
                    let retried = run_one(plan)?;
                    let note = format!(
                        "Ausiliari obsoleti rimossi e build ritentata: {}\n",
                        removed.join(", ")
                    );
                    append_output(&mut output, retried);
                    output.stdout = format!("{note}{}", output.stdout);
                }
            }
            if let Some((tmpfs_dir, final_dir, stem)) = &ramdisk_copy
                && output.success()
            {
                finalize_ramdisk(&mut output, tmpfs_dir, final_dir, stem);
            }
            // Come NotePadPQ: il post-hook gira solo se la build è
            // riuscita, così un hook non può mascherare un fallimento.
            if let Some(hook) = post_hook
                && output.success()
                && let Ok(hook_output) = run_one(hook)
            {
                append_output(&mut output, hook_output);
            }
            if clean_after {
                oxi_build::aux::clean_aux_files(&base, keep_synctex);
            }
            Ok(output)
        })();
        let _ = sender.unbounded_send(BuildEvent::Done(result));
    });
    Task::stream(receiver.map(Msg::BuildStream))
}

fn append_output(total: &mut ProcessOutput, other: ProcessOutput) {
    // Lo stato si aggiorna anche per comandi silenziosi: un passo che
    // fallisce senza output non deve perdere il proprio exit status.
    total.status = other.status;
    total.timed_out |= other.timed_out;
    total.cancelled |= other.cancelled;
    total.duration += other.duration;
    if other.stdout.is_empty() && other.stderr.is_empty() {
        return;
    }
    if !total.stdout.is_empty() && !total.stdout.ends_with('\n') {
        total.stdout.push('\n');
    }
    total.stdout.push_str(&other.combined());
}

/// Copia PDF e SyncTeX dal tmpfs ramdisk alla directory finale
/// (come NotePadPQ `_finalize_ramdisk_output`); un PDF assente segna
/// la build come fallita invece di fingere successo.
fn finalize_ramdisk(output: &mut ProcessOutput, tmpfs_dir: &Path, final_dir: &Path, stem: &str) {
    let src_pdf = tmpfs_dir.join(format!("{stem}.pdf"));
    if !src_pdf.exists() {
        output.stdout.push_str(&format!(
            "RAM disk: PDF non trovato in {}\n",
            src_pdf.display()
        ));
        output.status = Some(1);
        return;
    }
    let result = (|| -> std::io::Result<()> {
        fs::create_dir_all(final_dir)?;
        fs::copy(&src_pdf, final_dir.join(format!("{stem}.pdf")))?;
        let src_sync = tmpfs_dir.join(format!("{stem}.synctex.gz"));
        if src_sync.exists() {
            fs::copy(&src_sync, final_dir.join(format!("{stem}.synctex.gz")))?;
        }
        Ok(())
    })();
    match result {
        Ok(()) => output.stdout.push_str(&format!(
            "RAM disk: output copiato in {}\n",
            final_dir.display()
        )),
        Err(error) => {
            output
                .stdout
                .push_str(&format!("RAM disk: copia fallita: {error}\n"));
            output.status = Some(1);
        }
    }
}

async fn run_build_command(
    command: BuildCommand,
    dir: PathBuf,
    timeout: Duration,
    cancel: process::CancelHandle,
) -> Result<ProcessOutput, String> {
    let program = command.program.clone();
    let (sender, receiver) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let result = process::run_cancellable(
            &command.program,
            &command.args,
            Some(&dir),
            timeout,
            &cancel,
        );
        let _ = sender.send(result);
    });
    match receiver.await {
        Ok(Ok(output)) => Ok(output),
        Ok(Err(error)) => Err(format!("{program}: {error}")),
        Err(_) => Err("build interrotta".to_string()),
    }
}

/// File sorgente/bibliografia del progetto attivo, per «Compila al cambio
/// dei file di progetto».
fn project_source_files(path: &Path) -> Vec<PathBuf> {
    fn walk(directory: &Path, depth: usize, out: &mut Vec<PathBuf>) {
        if depth > 5 {
            return;
        }
        let Ok(entries) = fs::read_dir(directory) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name == "target" || name == "node_modules" {
                continue;
            }
            if path.is_dir() {
                walk(&path, depth + 1, out);
            } else if matches!(
                path.extension().and_then(OsStr::to_str),
                Some("tex" | "ltx" | "latex" | "bib")
            ) {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    if let Some(parent) = path.parent() {
        walk(parent, 0, &mut files);
    }
    files
}

fn project_files_changed(state: &mut State) -> Option<Task<Msg>> {
    if !state.settings.trigger_on_file_change() || state.build_running {
        return None;
    }
    let path = active_path(state)?;
    if path.extension().and_then(OsStr::to_str) != Some("tex") {
        return None;
    }
    let files = project_source_files(&path);
    let mut changed = false;
    let mut seen = HashSet::new();
    for file in files {
        let stamp = fs::metadata(&file).and_then(|meta| meta.modified()).ok();
        seen.insert(file.clone());
        match state.project_watch.get(&file) {
            Some(previous) if *previous == stamp => {}
            Some(_) => changed = true,
            None => {}
        }
        state.project_watch.insert(file, stamp);
    }
    state.project_watch.retain(|file, _| seen.contains(file));
    changed.then(|| start_build(state))
}

/// Apre il menu contestuale dell'editor spostando il cursore sul
/// punto del click se è fuori dalla selezione (come Qt).
fn open_editor_context_menu(state: &mut State, panel: Option<usize>, x: f32, y: f32) {
    let tab = match panel {
        Some(panel) => state.split_panel_tab(panel),
        None => state.active(),
    };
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
    }
    state.context_menu = Some(EditorContextMenu { panel, x, y });
    state.set_editor_keyboard(false);
}

fn open_containing_folder(path: &Path) -> String {
    match path.parent() {
        Some(parent) => open_url(&format!("file://{}", parent.display())),
        None => "Nessuna cartella contenente".to_string(),
    }
}

/// Stato della sessione PTY del terminale (shell persistente).
struct TerminalSession {
    writer: Box<dyn std::io::Write + Send>,
    child: Box<dyn portable_pty::Child + Send>,
    /// Master della PTY: serve per `resize` quando il pannello cambia.
    master: Box<dyn portable_pty::MasterPty + Send>,
    /// Ultime dimensioni (colonne, righe) impostate sulla PTY.
    size: (u16, u16),
}

/// Directory del terminale: cartella scelta, poi documento, poi cwd.
fn terminal_dir_of(state: &State) -> PathBuf {
    state
        .terminal_dir
        .clone()
        .filter(|dir| !dir.as_os_str().is_empty())
        .or_else(|| {
            active_path(state).and_then(|path| {
                path.parent()
                    .filter(|parent| !parent.as_os_str().is_empty())
                    .map(Path::to_path_buf)
            })
        })
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Scrive byte grezzi nella PTY del terminale integrato (spawn se serve).
fn terminal_write_bytes(state: &mut State, bytes: &[u8]) -> Task<Msg> {
    use std::io::Write as _;
    if let Some(session) = state.terminal_session.as_mut() {
        let _ = session.writer.write_all(bytes);
        let _ = session.writer.flush();
        state.terminal_running = true;
        return Task::none();
    }
    match spawn_terminal_pty(state) {
        Ok(task) => {
            if let Some(session) = state.terminal_session.as_mut() {
                let _ = session.writer.write_all(bytes);
                let _ = session.writer.flush();
                state.terminal_running = true;
            }
            task
        }
        Err(error) => {
            state.status = format!("PTY non disponibile: {error}");
            Task::none()
        }
    }
}

/// Traduce un tasto nel byte stream della PTY (terminale integrato):
/// caratteri, Invio=CR, Backspace=DEL, frecce/control come escape.
fn terminal_key_bytes(key: &keyboard::Key, modifiers: keyboard::Modifiers) -> Option<Vec<u8>> {
    match key {
        keyboard::Key::Character(c) => {
            if modifiers.control() && !modifiers.alt() {
                let ch = c.chars().next()?;
                let code = ch as u32;
                ((64..=95).contains(&code) || ch.is_ascii_alphabetic())
                    .then(|| vec![((ch.to_ascii_uppercase() as u8) & 0x1f)])
            } else if modifiers.alt() && !modifiers.control() {
                let mut bytes = vec![0x1b];
                bytes.extend(c.bytes());
                Some(bytes)
            } else {
                Some(c.bytes().collect())
            }
        }
        keyboard::Key::Named(named) => match named {
            Named::Enter => Some(b"\r".to_vec()),
            Named::Tab => Some(b"\t".to_vec()),
            Named::Backspace => Some(vec![0x7f]),
            Named::ArrowUp => Some(b"\x1b[A".to_vec()),
            Named::ArrowDown => Some(b"\x1b[B".to_vec()),
            Named::ArrowRight => Some(b"\x1b[C".to_vec()),
            Named::ArrowLeft => Some(b"\x1b[D".to_vec()),
            Named::Home => Some(b"\x1b[H".to_vec()),
            Named::End => Some(b"\x1b[F".to_vec()),
            Named::Delete => Some(b"\x1b[3~".to_vec()),
            Named::PageUp => Some(b"\x1b[5~".to_vec()),
            Named::PageDown => Some(b"\x1b[6~".to_vec()),
            Named::Space => Some(b" ".to_vec()),
            _ => None,
        },
        _ => None,
    }
}

/// Avvia (o riusa) la shell persistente su PTY e scrive la riga corrente.
/// In caso di errore di spawn ripiega sul comando one-shot precedente.
fn start_terminal(state: &mut State) -> Task<Msg> {
    use std::io::Write as _;
    let line = std::mem::take(&mut state.terminal_input);
    if let Some(session) = state.terminal_session.as_mut() {
        if !line.is_empty() {
            let _ = writeln!(session.writer, "{line}");
            let _ = session.writer.flush();
            state.terminal_running = true;
        }
        return Task::none();
    }
    match spawn_terminal_pty(state) {
        Ok(task) => {
            if !line.is_empty()
                && let Some(session) = state.terminal_session.as_mut()
            {
                let _ = writeln!(session.writer, "{line}");
                let _ = session.writer.flush();
                state.terminal_running = true;
            }
            task
        }
        Err(error) => {
            state.status = format!("PTY non disponibile ({error}), uso comandi singoli");
            state.terminal_input = line;
            start_terminal_oneshot(state)
        }
    }
}

/// Dimensioni PTY (colonne, righe) derivate dalla geometria del pannello:
/// larghezza finestra meno pannelli laterali aperti; altezza dal pannello
/// inferiore meno header/pulsanti. Font terminale 11px: cella ≈6,6×15 px.
fn terminal_pty_size(state: &State) -> (u16, u16) {
    let hidden = |open: bool, width: u16| {
        if open && !state.focus_mode {
            f32::from(width)
        } else {
            0.0
        }
    };
    let left_w = hidden(state.panels.left_open, state.panels.left_width);
    let vertical_preview = matches!(
        menu::PreviewPosition::from_key(&state.settings.preview_position()),
        menu::PreviewPosition::Bottom
    );
    let right_w = if vertical_preview {
        0.0
    } else {
        hidden(state.panels.right_open, state.panels.right_width)
    };
    let avail_w = (state.window_size.0 - left_w - right_w - 16.0).max(160.0);
    let cols = (avail_w / 6.6) as u16;
    let avail_h = (f32::from(state.panels.bottom_height.max(120)) - 86.0).max(60.0);
    let rows = (avail_h / 15.0) as u16;
    (cols.clamp(20, 400), rows.clamp(4, 200))
}

/// Ridimensiona la PTY viva se la geometria del pannello è cambiata.
fn resize_terminal_pty(state: &mut State) {
    let Some(session) = state.terminal_session.as_ref() else {
        return;
    };
    let size = terminal_pty_size(state);
    if session.size == size {
        return;
    }
    let _ = session.master.resize(portable_pty::PtySize {
        rows: size.1,
        cols: size.0,
        pixel_width: 0,
        pixel_height: 0,
    });
    if let Some(session) = state.terminal_session.as_mut() {
        session.size = size;
    }
}

/// Contesto di sostituzione per le attività `tasks.json` dal documento
/// attivo: file, cursore, selezione, simbolo dell'outline al cursore.
fn task_context_for(state: &State, worktree_root: &Path) -> oxi_build::zed_tasks::TaskContext {
    let mut ctx = match active_path(state) {
        Some(path) => {
            oxi_build::zed_tasks::TaskContext::from_file(path, worktree_root.to_path_buf())
        }
        None => oxi_build::zed_tasks::TaskContext {
            worktree_root: Some(worktree_root.to_path_buf()),
            ..Default::default()
        },
    };
    if let Some(editor) = state.active_editor() {
        let (line, column) = editor.cursor_position();
        ctx.row = Some((line + 1) as usize);
        ctx.column = Some((column + 1) as usize);
        let selected = editor.selected_text();
        if !selected.is_empty() {
            ctx.selected_text = Some(selected.to_string());
        }
        ctx.language = Some(menu::language_label(editor.highlight_mode()).to_string());
        if let Some(tab) = state.active()
            && let Some(cache) = state.outline_cache.get(&tab)
        {
            ctx.symbol = cache
                .items
                .iter()
                .rev()
                .find(|item| item.line <= line)
                .map(|item| item.name.clone());
        }
    }
    ctx
}

/// Riga eseguibile per un'attività risolta: `cd` ed `export` codificati
/// nella riga stessa, così girano nel pannello build esistente.
fn task_shell_command(task: &oxi_build::zed_tasks::ResolvedTask) -> String {
    let mut line = String::new();
    if let Some(cwd) = &task.cwd {
        line.push_str(&format!(
            "cd {} && ",
            oxi_build::quote_shell_value(&cwd.to_string_lossy(), false)
        ));
    }
    for (key, value) in &task.env {
        line.push_str(&format!(
            "export {}={}; ",
            key,
            oxi_build::quote_shell_value(value, false)
        ));
    }
    line.push_str(&task.shell_line());
    line
}

fn spawn_terminal_pty(state: &mut State) -> Result<Task<Msg>, String> {
    use std::io::Read as _;
    let dir = terminal_dir_of(state);
    let shell = std::env::var("SHELL")
        .ok()
        .filter(|candidate| {
            Path::new(candidate).is_absolute()
                && std::fs::metadata(candidate).is_ok_and(|meta| {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        meta.permissions().mode() & 0o111 != 0
                    }
                    #[cfg(not(unix))]
                    {
                        true
                    }
                })
        })
        .unwrap_or_else(|| {
            if cfg!(windows) {
                "cmd.exe".to_string()
            } else {
                "/bin/sh".to_string()
            }
        });
    let system = portable_pty::native_pty_system();
    let (cols, rows) = terminal_pty_size(state);
    let pair = system
        .openpty(portable_pty::PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|error| error.to_string())?;
    let mut command = portable_pty::CommandBuilder::new(&shell);
    command.cwd(&dir);
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    let child = pair
        .slave
        .spawn_command(command)
        .map_err(|error| error.to_string())?;
    drop(pair.slave);
    let mut reader = pair
        .master
        .try_clone_reader()
        .map_err(|error| error.to_string())?;
    let writer = pair
        .master
        .take_writer()
        .map_err(|error| error.to_string())?;
    state.terminal_session = Some(TerminalSession {
        writer,
        child,
        master: pair.master,
        size: (cols, rows),
    });
    state.terminal_pty_active = true;
    use futures::StreamExt as _;
    let (sender, receiver) = futures::channel::mpsc::unbounded::<BuildEvent>();
    std::thread::spawn(move || {
        let mut buffer = [0u8; 8192];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(read) => {
                    let chunk = String::from_utf8_lossy(&buffer[..read]).into_owned();
                    if sender.unbounded_send(BuildEvent::Partial(chunk)).is_err() {
                        break;
                    }
                }
            }
        }
        let _ = sender.unbounded_send(BuildEvent::Done(Err("pty-eof".to_string())));
    });
    Ok(Task::stream(receiver.map(Msg::TerminalStream)))
}

fn stop_terminal_session(state: &mut State) {
    if let Some(mut session) = state.terminal_session.take() {
        let _ = session.child.kill();
        let _ = session.child.wait();
    }
    state.terminal_pty_active = false;
    state.terminal_running = false;
}

/// Rendering minimale del testo PTY: rimuove le sequenze ANSI e applica
/// `\r` (sovrascrittura riga) e backspace come un terminale semplice.
fn terminal_display_text(raw: &str) -> String {
    let mut lines: Vec<Vec<char>> = vec![Vec::new()];
    let mut col = 0usize;
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\x1b' => match chars.next() {
                Some('[') => {
                    for next in chars.by_ref() {
                        if ('@'..='~').contains(&next) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    for next in chars.by_ref() {
                        if next == '\x07' {
                            break;
                        }
                        if next == '\x1b' {
                            let _ = chars.next();
                            break;
                        }
                    }
                }
                Some('(') | Some(')') => {
                    let _ = chars.next();
                }
                _ => {}
            },
            '\n' => {
                lines.push(Vec::new());
                col = 0;
            }
            '\r' => {
                col = 0;
            }
            '\x08' | '\x7f' => {
                col = col.saturating_sub(1);
            }
            '\t' => {
                let next_stop = (col / 8 + 1) * 8;
                while col < next_stop {
                    let line = lines.last_mut().expect("riga");
                    if col < line.len() {
                        line[col] = ' ';
                    } else {
                        line.push(' ');
                    }
                    col += 1;
                }
            }
            ch if ch.is_control() => {}
            ch => {
                let line = lines.last_mut().expect("riga");
                if col < line.len() {
                    line[col] = ch;
                } else {
                    while line.len() < col {
                        line.push(' ');
                    }
                    line.push(ch);
                }
                col += 1;
            }
        }
    }
    lines
        .iter()
        .map(|line| line.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

fn start_terminal_oneshot(state: &mut State) -> Task<Msg> {
    let command = state.terminal_input.trim().to_string();
    if command.is_empty() || state.terminal_running {
        return Task::none();
    }
    let dir = state
        .terminal_dir
        .clone()
        .filter(|dir| !dir.as_os_str().is_empty())
        .or_else(|| {
            active_path(state).and_then(|path| {
                path.parent()
                    .filter(|parent| !parent.as_os_str().is_empty())
                    .map(Path::to_path_buf)
            })
        })
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));
    state.terminal_running = true;
    state.terminal_output.push_str(&format!("$ {command}\n"));
    use futures::StreamExt as _;
    let (sender, receiver) = futures::channel::mpsc::unbounded::<BuildEvent>();
    std::thread::spawn(move || {
        #[cfg(windows)]
        let (program, args) = ("cmd", vec!["/C".to_string(), command]);
        #[cfg(not(windows))]
        let (program, args) = ("sh", vec!["-lc".to_string(), command]);
        let result = process::run_streaming_with_env(
            program,
            &args,
            Some(&dir),
            Duration::from_secs(120),
            &process::CancelHandle::new(),
            &[],
            &mut |line: &str| {
                let _ = sender.unbounded_send(BuildEvent::Partial(line.to_string()));
            },
        )
        .map_err(|error| error.to_string());
        let _ = sender.unbounded_send(BuildEvent::Done(result));
    });
    Task::stream(receiver.map(Msg::TerminalStream))
}

fn view(state: &State) -> Element<'_, Msg> {
    let bench = oxi_editor::bench::view_begin();
    let element = view_inner(state);
    oxi_editor::bench::view_done(bench);
    if let Some(bench) = &state.p2_bench {
        bench.record_frame();
    }
    element
}

/// Splitter verticale (9 px) con cursore di resize e tooltip.
fn vertical_splitter<'a>(
    message: Msg,
    reset: Msg,
    tooltip_text: String,
    c: Chrome,
) -> Element<'a, Msg> {
    // Scanalatura sottile stile Qt (area di presa 9 px, linea 2 px).
    let groove =
        container(Space::new().width(Length::Fixed(2.0)).height(Length::Fill)).style(move |_| {
            container::Style {
                background: Some(Background::Color(c.border)),
                ..Default::default()
            }
        });
    let area: Element<'a, Msg> = mouse_area(
        row![
            Space::new().width(Length::Fixed(3.5)),
            groove,
            Space::new().width(Length::Fixed(3.5))
        ]
        .height(Length::Fill)
        .align_y(iced::Alignment::Center),
    )
    .on_press(message)
    .on_double_click(reset)
    .interaction(iced::mouse::Interaction::ResizingHorizontally)
    .into();
    iced::widget::tooltip::<Msg, iced::Theme, iced::Renderer>(
        area,
        menu_view::tooltip_box(&tooltip_text, c.panel_alt, c.border, c.text),
        iced::widget::tooltip::Position::Bottom,
    )
    .delay(std::time::Duration::from_millis(500))
    .into()
}

/// Splitter orizzontale (9 px) con cursore di resize e tooltip.
fn horizontal_splitter<'a>(
    message: Msg,
    reset: Msg,
    tooltip_text: String,
    c: Chrome,
) -> Element<'a, Msg> {
    let groove =
        container(Space::new().width(Length::Fill).height(Length::Fixed(2.0))).style(move |_| {
            container::Style {
                background: Some(Background::Color(c.border)),
                ..Default::default()
            }
        });
    let area: Element<'a, Msg> = mouse_area(
        column![
            Space::new().height(Length::Fixed(3.5)),
            groove,
            Space::new().height(Length::Fixed(3.5))
        ]
        .width(Length::Fill)
        .align_x(iced::Alignment::Center),
    )
    .on_press(message)
    .on_double_click(reset)
    .interaction(iced::mouse::Interaction::ResizingVertically)
    .into();
    iced::widget::tooltip::<Msg, iced::Theme, iced::Renderer>(
        area,
        menu_view::tooltip_box(&tooltip_text, c.panel_alt, c.border, c.text),
        iced::widget::tooltip::Position::Top,
    )
    .delay(std::time::Duration::from_millis(500))
    .into()
}

fn welcome_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let mut col = column![
        text("Benvenuto in OxiPad").size(28).color(c.text),
        text("L'editor di testo e LaTeX ispirato a NotePadPQ, interamente in Rust.")
            .size(13)
            .color(c.text_dim),
        dynamic_button(c, "Apri un file…", Msg::WelcomeAct(Action::Open)),
        dynamic_button(c, "Nuovo documento", Msg::WelcomeAct(Action::New)),
        dynamic_button(c, "Preferenze…", Msg::WelcomeAct(Action::Preferences)),
        dynamic_button(
            c,
            if state.settings.is_dark() {
                "Tema chiaro"
            } else {
                "Tema scuro"
            },
            Msg::WelcomeAct(Action::ToggleTheme),
        ),
    ]
    .spacing(10)
    .align_x(iced::Alignment::Center);
    let recent = state.settings.recent_files();
    if !recent.is_empty() {
        col = col.push(text("Recenti").size(13).color(c.text_dim));
        for path in recent.iter().take(5) {
            col = col.push(dynamic_button(
                c,
                &path.display().to_string(),
                Msg::WelcomeRecent(path.clone()),
            ));
        }
    }
    col = col.push(dynamic_button(c, "Chiudi", Msg::WelcomeClose));
    col = col.push(
        text("Le impostazioni di NotePadPQ 2.x trovate sul disco vengono importate automaticamente all'avvio.")
            .size(11)
            .color(c.text_dim),
    );
    container(col)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .padding(Padding::from(24))
        .into()
}

fn view_inner(state: &State) -> Element<'_, Msg> {
    if state.welcome {
        let c = chrome(state);
        let mut base = column![menubar_view(state), toolbars::hairline(c)].height(Length::Fill);
        if state.settings.toolbar() && !state.focus_mode {
            base = base.push(toolbar_view(state));
            base = base.push(toolbars::hairline(c));
        }
        base = base.push(welcome_view(state));
        if state.settings.statusbar() && !state.focus_mode {
            base = base.push(status_view(state));
        }
        return base.into();
    }
    let editor_area: Element<'_, Msg> = if state.split.is_some() {
        split_editor_area(state)
    } else {
        let mut col = column![tabs_view(state)];
        if let Some(bar) = breadcrumb_view(state) {
            col = col.push(bar);
        }
        col.push(editor_view(state)).height(Length::Fill).into()
    };
    let lang = i18n::effective_language(&state.settings);
    let tip = i18n::translate_key(&lang, "oxipad.tooltip.splitter_resize");
    let splitter_chrome = chrome(state);
    let splitter_left = vertical_splitter(
        Msg::StartResizeLeft,
        Msg::ResetPanelSize(ResizeKind::Left),
        tip.clone(),
        splitter_chrome,
    );
    let splitter_bottom = horizontal_splitter(
        Msg::StartResizeBottom,
        Msg::ResetPanelSize(ResizeKind::Bottom),
        tip.clone(),
        splitter_chrome,
    );
    let splitter_right = vertical_splitter(
        Msg::StartResizeRight,
        Msg::ResetPanelSize(ResizeKind::Right),
        tip.clone(),
        splitter_chrome,
    );
    let splitter_preview_left = vertical_splitter(
        Msg::StartResizePreviewLeft,
        Msg::ResetPanelSize(ResizeKind::PreviewLeft),
        tip.clone(),
        splitter_chrome,
    );
    let splitter_preview_bottom = horizontal_splitter(
        Msg::StartResizePreviewBottom,
        Msg::ResetPanelSize(ResizeKind::PreviewBottom),
        tip,
        splitter_chrome,
    );
    let preview_pos = state.settings.preview_position();
    let main: Element<'_, Msg> = if state.panels.right_open && !state.focus_mode {
        match preview_pos.as_str() {
            "bottom" => column![
                container(editor_area).height(Length::Fill),
                splitter_preview_bottom,
                right_panel(state, true),
            ]
            .height(Length::Fill)
            .into(),
            "left" => row![
                right_panel(state, false),
                splitter_preview_left,
                container(editor_area).width(Length::Fill),
            ]
            .height(Length::Fill)
            .into(),
            _ => row![
                container(editor_area).width(Length::Fill),
                splitter_right,
                right_panel(state, false),
            ]
            .height(Length::Fill)
            .into(),
        }
    } else {
        editor_area
    };
    let zoomed_left = state.panel_zoom && state.panels.left_open && !state.focus_mode;
    let zoomed_bottom =
        state.panel_zoom && !zoomed_left && state.panels.bottom_open && !state.focus_mode;
    let main: Element<'_, Msg> = if zoomed_left {
        left_panel(state)
    } else if zoomed_bottom {
        bottom_panel(state)
    } else {
        main
    };
    let main: Element<'_, Msg> =
        if !zoomed_left && !zoomed_bottom && state.panels.left_open && !state.focus_mode {
            if state.settings.left_panel_on_right() {
                row![
                    container(main).width(Length::Fill),
                    splitter_left,
                    left_panel(state),
                ]
                .height(Length::Fill)
                .into()
            } else {
                row![
                    left_panel(state),
                    splitter_left,
                    container(main).width(Length::Fill)
                ]
                .height(Length::Fill)
                .into()
            }
        } else {
            main
        };
    let main: Element<'_, Msg> =
        if !zoomed_left && !zoomed_bottom && state.panels.bottom_open && !state.focus_mode {
            column![
                container(main).height(Length::Fill),
                splitter_bottom,
                bottom_panel(state),
            ]
            .height(Length::Fill)
            .into()
        } else {
            main
        };

    let c = chrome(state);
    let mut base = column![menubar_view(state), toolbars::hairline(c)].height(Length::Fill);
    if state.settings.toolbar() && !state.focus_mode {
        base = base.push(toolbar_view(state));
        base = base.push(toolbars::hairline(c));
    }
    if !state.focus_mode
        && let Some(bar) = lang_toolbar_view(state)
    {
        base = base.push(bar);
        base = base.push(toolbars::hairline(c));
    }
    base = base.push(main);
    if let Some((message_text, _, action)) = &state.toast {
        let c = chrome(state);
        let mut row = row![
            text(message_text.clone()).size(12).color(c.text),
            Space::new().width(Length::Fill),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);
        if action.is_some() {
            row = row.push(settings_button(c, "Apri", Msg::ToastAction));
        }
        row = row.push(settings_button(c, "✕", Msg::ToastDismiss));
        base = base.push(
            container(row)
                .padding(Padding::from([4.0, 12.0]))
                .style(move |_| container::Style {
                    background: Some(Background::Color(c.panel_alt)),
                    ..Default::default()
                }),
        );
    }
    if state.settings.statusbar() && !state.focus_mode {
        base = base.push(status_view(state));
    }

    let mut root = stack![base];
    if state.palette_open {
        root = root.push(palette_overlay(state));
    }
    if state.tab_drag.is_some() && state.split.is_none() {
        root = root.push(tab_edge_overlay(state));
    }
    if state.goto_anything_open {
        root = root.push(goto_anything_overlay(state));
    }
    if state.goto_open {
        root = root.push(goto_overlay(state));
    }
    if state.sort_dialog {
        root = root.push(sort_dialog_overlay(state));
    }
    if state.prompt.is_some() {
        root = root.push(prompt_overlay(state));
    }
    if state.info.is_some() {
        root = root.push(info_overlay(state));
    }
    if state.settings_open {
        root = root.push(settings_overlay(state));
    }
    // Il chooser deve stare sopra le Preferenze: "Scegli lingua…"
    // lo apriva dietro il pannello impostazioni (invisibile).
    if state.chooser.is_some() {
        root = root.push(chooser_overlay(state));
    }
    if state.color_picker.is_some() {
        root = root.push(color_picker_overlay(state));
    }
    if state.regex_tester.is_some() {
        root = root.push(regex_tester_overlay(state));
    }
    if state.refcheck_open {
        root = root.push(refcheck_overlay(state));
    }
    if state.ai_open {
        root = root.push(ai_overlay(state));
    }
    if state.lt_open {
        root = root.push(languagetool_overlay(state));
    }
    if state.fmt_open {
        root = root.push(formatter_overlay(state));
    }
    if state.th_editor_open {
        root = root.push(theme_editor_overlay(state));
    }
    if state.profiles_ui.is_some() {
        root = root.push(profiles_overlay(state));
    }
    if state.math_preview.is_some() {
        root = root.push(math_preview_overlay(state));
    }
    if state.table_dialog.is_some() {
        root = root.push(table_editor_overlay(state));
    }
    if state.customize_toolbar_open {
        root = root.push(toolbar_customize_overlay(state));
    }
    if state.pending_plugin.is_some() {
        root = root.push(password_overlay(state));
    }
    if state.completion_open {
        root = root.push(completion_overlay(state));
    }
    if state.pending_spreadsheet_save.is_some() {
        root = root.push(spreadsheet_save_overlay(state));
    }
    if state.pending_odt_save.is_some() {
        root = root.push(odt_save_overlay(state));
    }
    if state.pending_quit || state.pending_window_close.is_some() {
        root = root.push(window_close_overlay(
            chrome(state),
            state.settings.is_dark(),
        ));
    }
    if state.confirm_replace {
        root = root.push(replace_overlay(state));
    }
    if state.confirm_close.is_some() {
        root = root.push(confirm_overlay(chrome(state), state.settings.is_dark()));
    }
    if state.confirm_reload {
        root = root.push(reload_overlay(chrome(state), state.settings.is_dark()));
    }
    if state.find_open {
        root = root.push(find_overlay(state));
    }
    if state.popup_menu.is_some() {
        root = root.push(popup_overlay(state));
    }
    if state.page_setup_open {
        root = root.push(page_setup_overlay(state));
    }
    if state.print_open {
        root = root.push(print_overlay(state));
    }
    if state.open_top.is_some() || state.popup.is_some() {
        root = root.push(menu_overlay(state));
    }
    root.into()
}

fn panel_tab(label: &'static str, active: bool, message: Msg, c: Chrome) -> Element<'static, Msg> {
    let background = if active {
        Background::Color(c.tab_active)
    } else {
        Background::Color(c.bar)
    };
    mouse_area(
        container(text(label).size(12))
            .padding(Padding::from([5.0, 10.0]))
            .style(move |_| container::Style {
                background: Some(background),
                border: Border {
                    color: if active { c.border } else { Color::TRANSPARENT },
                    width: 1.0,
                    radius: iced::border::Radius {
                        top_left: 6.0,
                        top_right: 6.0,
                        bottom_right: 0.0,
                        bottom_left: 0.0,
                    },
                },
                ..Default::default()
            }),
    )
    .on_press(message)
    .into()
}

/// Righe necessarie alle schede del pannello sinistro: con la larghezza
/// iniziale (240 px) una sola riga sborda sopra la scheda dell'editor e
/// nasconde la ×; le schede vanno quindi a capo.
/// Dimensioni (numero di linguette) di ogni riga dell'intestazione
/// del pannello laterale, bilanciate: disabilitando delle voci le
/// rimanenti si riallineano invece di restare sparse su più righe.
fn left_tab_row_sizes(width: u16, count: usize) -> Vec<usize> {
    if count == 0 {
        return Vec::new();
    }
    let capacity = (width / 64).max(1) as usize;
    let rows = count.div_ceil(capacity);
    let base = count / rows;
    let rem = count % rows;
    (0..rows).map(|i| base + usize::from(i < rem)).collect()
}

fn left_panel(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let width = state.panels.left_width.max(160);
    let tab = |label, active, message| panel_tab(label, active, message, c);
    let visible = state.settings.visible_left_indices();
    let active_tab = if visible.contains(&state.panels.left_tab) {
        state.panels.left_tab
    } else {
        visible.first().copied().unwrap_or(0)
    };
    let labels = ["File", "Outline", "Plugins", "Find", "Progetto"];
    let sizes = left_tab_row_sizes(width, visible.len());
    let mut header_col = column![].spacing(1);
    let mut rest: &[usize] = &visible;
    for (row_index, size) in sizes.iter().enumerate() {
        let (chunk, tail) = rest.split_at((*size).min(rest.len()));
        rest = tail;
        let mut row_el = row![].spacing(1);
        for &index in chunk {
            row_el = row_el.push(tab(labels[index], active_tab == index, Msg::LeftTab(index)));
        }
        if row_index + 1 == sizes.len() {
            row_el = row_el.push(Space::new().width(Length::Fill)).push(tab(
                "×",
                false,
                Msg::ToggleLeftPanel,
            ));
        }
        header_col = header_col.push(row_el);
    }
    let header: Element<'_, Msg> = header_col.into();
    let body: Element<'_, Msg> = match active_tab {
        1 => outline_view(state),
        2 => plugins_view(state),
        3 => search_view(state),
        4 => project_view(state),
        5 => include_list_view(state),
        6 => git_view(state),
        _ => file_browser_view(state),
    };
    container(column![header, body].height(Length::Fill))
        .width(Length::Fixed(f32::from(width)))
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

fn file_browser_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let mut list = column![].spacing(0);
    for entry in &state.file_browser_entries {
        let expanded = entry.is_dir && state.expanded_dirs.contains(&entry.path);
        let included = entry
            .canonical
            .as_ref()
            .is_some_and(|path| state.project_includes.contains(path));
        let icon = if entry.is_dir {
            if expanded { "▾" } else { "▸" }
        } else if included {
            "◆"
        } else {
            "·"
        };
        let indent = 8.0 + entry.depth as f32 * 12.0;
        let item = mouse_area(
            container(
                text(format!("{icon} {}", entry.name))
                    .size(12)
                    .font(if entry.is_dir {
                        Font::DEFAULT
                    } else {
                        Font::MONOSPACE
                    }),
            )
            .width(Length::Fill)
            .padding(Padding::from([3.0, indent]))
            .style(move |_| container::Style {
                background: if included {
                    Some(Background::Color(c.panel_alt))
                } else {
                    None
                },
                ..Default::default()
            }),
        )
        .on_press(if entry.is_dir {
            Msg::FileBrowserToggle(entry.path.clone())
        } else {
            Msg::FileBrowserOpen(entry.path.clone())
        })
        .on_right_press({
            let dir = if entry.is_dir {
                entry.path.clone()
            } else {
                entry
                    .path
                    .parent()
                    .map_or_else(|| state.file_browser_root.clone(), Path::to_path_buf)
            };
            let root_target = dir.clone();
            let reveal_dir = entry
                .path
                .parent()
                .map_or_else(|| state.file_browser_root.clone(), Path::to_path_buf);
            Msg::PopupOpen(vec![
                PopupItem::Item(
                    "Apri".to_string(),
                    if entry.is_dir {
                        Msg::FileBrowserToggle(entry.path.clone())
                    } else {
                        Msg::FileBrowserOpen(entry.path.clone())
                    },
                ),
                PopupItem::Item(
                    "Nuovo file".to_string(),
                    Msg::FileBrowserNewFile(dir.clone()),
                ),
                PopupItem::Item("Nuova cartella".to_string(), Msg::FileBrowserNewFolder(dir)),
                PopupItem::Item(
                    "Rinomina…".to_string(),
                    Msg::FileBrowserRename(entry.path.clone()),
                ),
                PopupItem::Item(
                    "Elimina".to_string(),
                    Msg::FileBrowserDelete(entry.path.clone()),
                ),
                PopupItem::Sep,
                PopupItem::Item(
                    "Imposta come root".to_string(),
                    Msg::FileBrowserSetRoot(root_target),
                ),
                PopupItem::Item(
                    "Mostra nel file manager".to_string(),
                    Msg::OpenExternalUrl(format!("file://{}", reveal_dir.display())),
                ),
            ])
        });
        list = list.push(item);
    }
    if state.file_browser_entries.is_empty() {
        list = list
            .push(container(text("Cartella vuota").size(11)).padding(Padding::from([6.0, 8.0])));
    }
    let header = row![
        panel_tab("..", false, Msg::FileBrowserUp, c),
        panel_tab("⟳", false, Msg::FileBrowserRefresh, c),
        text(state.file_browser_root.display().to_string()).size(10),
    ]
    .spacing(4)
    .padding(Padding::from([4.0, 4.0]));
    column![header, scrollable(list).height(Length::Fill)]
        .height(Length::Fill)
        .into()
}

/// Pannello Include List: file inclusi dal progetto LaTeX (come upstream),
/// con inserimento rapido di `\include`/`\input`/`\bibliography`.
fn include_list_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let mut files: Vec<PathBuf> = state.project_includes.iter().cloned().collect();
    files.sort();
    let mut list = column![].spacing(0);
    for path in &files {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let is_bib = path.extension().is_some_and(|ext| ext == "bib");
        let mut items = vec![
            PopupItem::Item("Vai al file".to_string(), Msg::ProjectOpen(path.clone())),
            PopupItem::Item(
                "Inserisci \\include".to_string(),
                Msg::IncludeInsert("include".to_string(), path.clone()),
            ),
            PopupItem::Item(
                "Inserisci \\input".to_string(),
                Msg::IncludeInsert("input".to_string(), path.clone()),
            ),
        ];
        if is_bib {
            items.push(PopupItem::Item(
                "Inserisci \\bibliography".to_string(),
                Msg::IncludeInsert("bibliography".to_string(), path.clone()),
            ));
        }
        items.push(PopupItem::Item("Aggiorna".to_string(), Msg::IncludeRefresh));
        list = list.push(
            mouse_area(
                container(
                    column![
                        text(name).size(12).font(Font::MONOSPACE),
                        text(path.display().to_string()).size(9),
                    ]
                    .spacing(0),
                )
                .width(Length::Fill)
                .padding(Padding::from([3.0, 8.0]))
                .style(move |_| container::Style {
                    background: None,
                    ..Default::default()
                }),
            )
            .on_press(Msg::ProjectOpen(path.clone()))
            .on_right_press(Msg::PopupOpen(items)),
        );
    }
    if files.is_empty() {
        list = list.push(
            container(text("Nessun file incluso: apri il documento LaTeX principale").size(11))
                .padding(Padding::from([6.0, 8.0])),
        );
    }
    let header = container(
        row![
            text("File inclusi").size(11),
            Space::new().width(Length::Fill),
            panel_tab("⟳", false, Msg::IncludeRefresh, c),
            text(format!("{}", files.len())).size(10),
        ]
        .spacing(4)
        .padding(Padding::from([4.0, 6.0])),
    )
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(c.panel_alt)),
        ..Default::default()
    });
    column![header, scrollable(list).height(Length::Fill)]
        .height(Length::Fill)
        .into()
}

/// Scheda Git: stato del repository in sezioni (staged / da preparare /
/// non tracciati) con stage/unstage per file e menu della branca.
fn git_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let Some((root, entries, branch)) = &state.git_tab_snapshot else {
        return container(
            text("Nessun repository Git per questa cartella (⟳ per riprovare)")
                .size(11)
                .color(c.text_dim),
        )
        .padding(Padding::from([6.0, 8.0]))
        .height(Length::Fill)
        .into();
    };
    let root = root.clone();
    let branch_label = branch.clone().unwrap_or_else(|| "HEAD".to_string());
    let header = container(
        row![
            dynamic_button(c, &format!("⑂ {branch_label} ▾"), Msg::GitBranchMenu),
            Space::new().width(Length::Fill),
            panel_tab("⟳", false, Msg::GitRefresh, c),
        ]
        .spacing(4)
        .padding(Padding::from([4.0, 6.0])),
    )
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(c.panel_alt)),
        ..Default::default()
    });
    let mut list = column![].spacing(0);
    let sections: [(&str, Vec<&gitview::RepoEntry>); 3] = [
        (
            "Preparati (staged)",
            entries
                .iter()
                .filter(|e| !e.is_untracked() && e.staged != ' ')
                .collect(),
        ),
        (
            "Modifiche (worktree)",
            entries
                .iter()
                .filter(|e| !e.is_untracked() && e.unstaged != ' ')
                .collect(),
        ),
        (
            "Non tracciati",
            entries.iter().filter(|e| e.is_untracked()).collect(),
        ),
    ];
    for (title, group) in &sections {
        list = list.push(
            container(text(*title).size(11).color(c.text_dim)).padding(Padding::from([6.0, 8.0])),
        );
        if group.is_empty() {
            list = list.push(
                container(text("—").size(11).color(c.text_dim)).padding(Padding::from([2.0, 20.0])),
            );
            continue;
        }
        let staged_section = *title == "Preparati (staged)";
        for entry in group {
            let relative = PathBuf::from(&entry.path);
            let full = root.join(&relative);
            let check = if staged_section { "☑" } else { "☐" };
            let codes = format!("{}{}", entry.staged, entry.unstaged);
            list = list.push(
                row![
                    dynamic_button(c, check, Msg::GitStage(relative.clone(), !staged_section),),
                    mouse_area(
                        container(
                            text(format!("{}  {}", codes, entry.path))
                                .size(11)
                                .font(Font::MONOSPACE)
                                .width(Length::Fill),
                        )
                        .padding(Padding::from([3.0, 4.0]))
                        .width(Length::Fill),
                    )
                    .on_press(Msg::ProjectOpen(full.clone()))
                    .on_right_press(Msg::PopupOpen(vec![
                        PopupItem::Item("Apri".to_string(), Msg::ProjectOpen(full.clone()),),
                        PopupItem::Item(
                            if staged_section {
                                "Rimuovi dalla preparazione".to_string()
                            } else {
                                "Prepara (stage)".to_string()
                            },
                            Msg::GitStage(relative.clone(), !staged_section),
                        ),
                        PopupItem::Item(
                            "Copia percorso".to_string(),
                            Msg::CopyText(full.display().to_string()),
                        ),
                    ])),
                ]
                .spacing(4)
                .align_y(iced::Alignment::Center)
                .padding(Padding::from([0.0, 4.0])),
            );
        }
    }
    column![header, scrollable(list).height(Length::Fill)]
        .height(Length::Fill)
        .into()
}

fn project_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let files = state.project_files();
    let mut list = column![].spacing(0);
    for path in &files {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let directory = path
            .parent()
            .map(|parent| parent.display().to_string())
            .unwrap_or_default();
        list = list.push(
            mouse_area(
                container(
                    column![
                        text(name).size(12).font(Font::MONOSPACE),
                        text(directory).size(9),
                    ]
                    .spacing(0),
                )
                .width(Length::Fill)
                .padding(Padding::from([3.0, 8.0]))
                .style(move |_| container::Style {
                    background: None,
                    ..Default::default()
                }),
            )
            .on_press(Msg::ProjectOpen(path.clone()))
            .on_right_press(Msg::PopupOpen(vec![
                PopupItem::Item("Apri".to_string(), Msg::ProjectOpen(path.clone())),
                PopupItem::Item(
                    "Rimuovi dal progetto".to_string(),
                    Msg::ProjectRemoveFile(path.clone()),
                ),
                PopupItem::Item(
                    "Copia percorso".to_string(),
                    Msg::CopyText(path.display().to_string()),
                ),
            ])),
        );
    }
    if files.is_empty() {
        list = list.push(
            container(text("Nessun file di progetto").size(11)).padding(Padding::from([6.0, 8.0])),
        );
    }
    let header = container(
        row![
            text("File del progetto").size(11),
            Space::new().width(Length::Fill),
            panel_tab("+", false, Msg::ProjectAddFilePick, c),
            text(format!("{}", files.len())).size(10),
        ]
        .spacing(4)
        .padding(Padding::from([4.0, 6.0])),
    )
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(c.panel_alt)),
        ..Default::default()
    });
    column![header, scrollable(list).height(Length::Fill)]
        .height(Length::Fill)
        .into()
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
    if state.panels.left_open && state.panels.left_tab == 1 {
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
    let c = chrome(state);
    let target = state.tab_drag.as_ref().and_then(|drag| drag.target);
    let strip = |edge: TabDragTarget, width: Length, height: Length| {
        let active = target == Some(edge);
        mouse_area(
            container(Space::new().width(width).height(height)).style(move |_| container::Style {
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
    let _ = c;
    column![
        strip(TabDragTarget::EdgeTop, Length::Fill, Length::Fixed(28.0)),
        row![
            strip(TabDragTarget::EdgeLeft, Length::Fixed(28.0), Length::Fill),
            Space::new().width(Length::Fill).height(Length::Fill),
            strip(TabDragTarget::EdgeRight, Length::Fixed(28.0), Length::Fill),
        ]
        .height(Length::Fill),
        strip(TabDragTarget::EdgeBottom, Length::Fill, Length::Fixed(28.0)),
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

/// Barra di navigazione (breadcrumbs): file corrente e catena di sezioni
/// dell'outline che contiene il cursore; click su un segmento salta lì.
fn breadcrumb_view(state: &State) -> Option<Element<'_, Msg>> {
    if !state.settings.breadcrumbs_enabled() || state.focus_mode {
        return None;
    }
    let tab = state.active()?;
    let editor = state.documents.get(&tab)?;
    let items = &state.outline_cache.get(&tab)?.items;
    if items.is_empty() {
        return None;
    }
    let (cursor_line, _) = editor.cursor_position();
    let mut chain: Vec<usize> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        if item.line > cursor_line {
            break;
        }
        while chain.last().is_some_and(|&i| items[i].level >= item.level) {
            chain.pop();
        }
        chain.push(index);
    }
    let c = chrome(state);
    let mut row = row![].spacing(4).align_y(iced::Alignment::Center);
    if let Some(path) = active_path(state) {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        row = row.push(text(name).size(11).color(c.text_dim));
    }
    for &index in &chain {
        row = row.push(text("›").size(11).color(c.text_dim)).push(
            mouse_area(text(items[index].name.clone()).size(11).color(c.text))
                .on_press(Msg::OutlineJumpTo(index)),
        );
    }
    Some(
        container(row)
            .padding(Padding::from([2.0, 8.0]))
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(c.bar)),
                ..Default::default()
            })
            .into(),
    )
}

fn outline_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let items = state
        .active()
        .and_then(|tab| state.outline_cache.get(&tab))
        .map(|cache| cache.items.as_slice())
        .unwrap_or(&[]);
    // Preselezione alla Zed: evidenzia la voce che contiene il cursore.
    let cursor_line = state
        .active_editor()
        .map(|editor| editor.cursor_position().0)
        .unwrap_or(0);
    let current = items.iter().rposition(|item| item.line <= cursor_line);
    let mut list = column![].spacing(0);
    for (index, item) in items.iter().enumerate() {
        let indent = f32::from(item.level.saturating_sub(1)) * 10.0;
        let drag = state.outline_drag.as_ref();
        let is_target = drag.is_some_and(|d| d.target == Some(index) && d.src != index);
        let is_source = drag.is_some_and(|d| d.src == index) || current == Some(index);
        if is_target {
            list = list.push(
                container(Space::new().width(Length::Fill).height(Length::Fixed(2.0))).style(
                    move |_| container::Style {
                        background: Some(Background::Color(Color::from_rgb8(0x30, 0x8c, 0xc6))),
                        ..Default::default()
                    },
                ),
            );
        }
        list = list.push(
            iced::widget::tooltip(
                mouse_area(
                    container(text(item.name.clone()).size(12).width(Length::Fill))
                        .padding(Padding::from([3.0, 8.0 + indent]))
                        .width(Length::Fill)
                        .style(move |_| container::Style {
                            background: is_source.then_some(Background::Color(c.panel_alt)),
                            ..Default::default()
                        }),
                )
                .on_press(Msg::OutlineDragStart(index))
                .on_right_press(Msg::PopupOpen(vec![
                    PopupItem::Item("Vai alla riga".to_string(), Msg::OutlineDragStart(index)),
                    PopupItem::Item("Copia nome".to_string(), Msg::CopyText(item.name.clone())),
                    PopupItem::Item("Aggiorna struttura".to_string(), Msg::OutlineRefresh),
                ]))
                .on_enter(Msg::OutlineDragHover(index)),
                menu_view::tooltip_box(&item.kind, c.panel_alt, c.border, c.text),
                iced::widget::tooltip::Position::Bottom,
            )
            .delay(std::time::Duration::from_millis(500)),
        );
    }
    if items.is_empty() {
        list = list.push(
            container(text("Nessuna sezione: apri un file LaTeX").size(11))
                .padding(Padding::from([6.0, 8.0])),
        );
    }
    scrollable(list).height(Length::Fill).into()
}

/// Righe dei pannelli dichiarativi di un plugin (widgets, non pixel).
fn plugin_panel_rows<'a>(
    state: &'a State,
    plugin_id: &'a str,
    manifest: &'a oxi_plugin::Manifest,
    c: Chrome,
) -> Vec<Element<'a, Msg>> {
    let mut rows = Vec::new();
    for panel in &manifest.panels {
        rows.push(
            container(text(panel.title.clone()).size(12).color(c.text))
                .padding(Padding::from([4.0, 8.0]))
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(c.bar)),
                    ..Default::default()
                })
                .into(),
        );
        for widget in &panel.widgets {
            match widget {
                oxi_plugin::PanelWidget::Label { text: label_text } => {
                    rows.push(
                        container(text(label_text.clone()).size(11).color(c.text_dim))
                            .padding(Padding::from([2.0, 8.0]))
                            .width(Length::Fill)
                            .into(),
                    );
                }
                oxi_plugin::PanelWidget::Input { id, placeholder } => {
                    let key = (plugin_id.to_string(), panel.id.clone(), id.clone());
                    // Il percorso del plugin Database parte dall'impostazione
                    // salvata finché l'utente non digita nel campo.
                    let saved_db_path;
                    let value = match state.plugin_panel_inputs.get(&key) {
                        Some(value) => value.as_str(),
                        None => {
                            saved_db_path = if plugin_id == "oxipad.db" && id == "database" {
                                state.settings.database_path()
                            } else {
                                String::new()
                            };
                            saved_db_path.as_str()
                        }
                    };
                    rows.push(
                        mouse_area(
                            container(
                                text_input(placeholder.as_str(), value)
                                    .style(qt_line_edit_style(c))
                                    .on_input(move |input| {
                                        Msg::PluginPanelInput(
                                            plugin_id.to_string(),
                                            panel.id.clone(),
                                            id.clone(),
                                            input,
                                        )
                                    })
                                    .padding(Padding::from([4.0, 8.0])),
                            )
                            .width(Length::Fill)
                            .padding(Padding::from([2.0, 8.0])),
                        )
                        .on_press(Msg::PluginPanelFocus)
                        .into(),
                    );
                }
                oxi_plugin::PanelWidget::Checkbox { id, label, default } => {
                    let key = (plugin_id.to_string(), panel.id.clone(), id.clone());
                    let value = state
                        .plugin_panel_checks
                        .get(&key)
                        .copied()
                        .unwrap_or(*default);
                    rows.push(
                        container(
                            iced::widget::Checkbox::new(value)
                                .label(label.clone())
                                .on_toggle(move |checked| {
                                    Msg::PluginPanelCheck(
                                        plugin_id.to_string(),
                                        panel.id.clone(),
                                        id.clone(),
                                        checked,
                                    )
                                })
                                .size(16.0)
                                .text_size(12.0)
                                .style(move |_, _status| iced::widget::checkbox::Style {
                                    background: Background::Color(c.panel),
                                    icon_color: c.text,
                                    border: Border {
                                        color: c.border,
                                        width: 1.0,
                                        radius: 3.0.into(),
                                    },
                                    text_color: Some(c.text),
                                }),
                        )
                        .width(Length::Fill)
                        .padding(Padding::from([2.0, 8.0]))
                        .into(),
                    );
                }
                oxi_plugin::PanelWidget::Button { command, label } => {
                    rows.push(
                        container(dynamic_button(
                            c,
                            label,
                            Msg::PluginPanelButton(
                                plugin_id.to_string(),
                                panel.id.clone(),
                                command.clone(),
                            ),
                        ))
                        .width(Length::Fill)
                        .padding(Padding::from([2.0, 8.0]))
                        .into(),
                    );
                }
            }
        }
    }
    rows
}

fn plugins_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let mut list = column![].spacing(2);
    for plugin in state.plugins.plugins() {
        let manifest = plugin.manifest();
        list = list.push(
            container(text(manifest.name.clone()).size(12).font(Font::DEFAULT))
                .padding(Padding::from([6.0, 8.0]))
                .width(Length::Fill),
        );
        for command in &manifest.commands {
            list = list.push(
                mouse_area(
                    container(
                        text(format!("  {}", command.title))
                            .size(12)
                            .width(Length::Fill),
                    )
                    .padding(Padding::from([3.0, 12.0]))
                    .width(Length::Fill),
                )
                .on_press(Msg::RunPlugin(manifest.id.clone(), command.id.clone())),
            );
        }
        for row in plugin_panel_rows(state, &manifest.id, manifest, c) {
            list = list.push(row);
        }
    }
    for plugin in &state.external_plugins {
        list = list.push(
            container(text(format!("{} (WASM)", plugin.manifest.name)).size(12))
                .padding(Padding::from([6.0, 8.0]))
                .width(Length::Fill),
        );
        for command in &plugin.manifest.commands {
            list = list.push(
                mouse_area(
                    container(
                        text(format!("  {}", command.title))
                            .size(12)
                            .width(Length::Fill),
                    )
                    .padding(Padding::from([3.0, 12.0]))
                    .width(Length::Fill),
                )
                .on_press(Msg::RunPlugin(
                    plugin.manifest.id.clone(),
                    command.id.clone(),
                )),
            );
        }
        for row in plugin_panel_rows(state, &plugin.manifest.id, &plugin.manifest, c) {
            list = list.push(row);
        }
    }
    if !state.plugin_note.is_empty() {
        list = list.push(
            container(text(state.plugin_note.clone()).size(10)).padding(Padding::from([4.0, 8.0])),
        );
    }
    if !state.plugin_output.is_empty() {
        list = list.push(
            container(
                text(state.plugin_output.clone())
                    .size(10)
                    .font(Font::MONOSPACE),
            )
            .padding(Padding::from([4.0, 8.0])),
        );
    }
    scrollable(list).height(Length::Fill).into()
}

fn search_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let input = text_input("Cerca nella cartella...", &state.search_query)
        .style(qt_line_edit_style(chrome(state)))
        .id(SEARCH_INPUT)
        .on_input(Msg::SearchInput)
        .on_submit(Msg::SearchRun)
        .width(Length::Fill)
        .padding(Padding::from([4.0, 8.0]));
    let filter_input = text_input("Filtro: *.py;*.txt;*.md;*.tex", &state.search_filter)
        .style(qt_line_edit_style(chrome(state)))
        .id(SEARCH_FILTER_INPUT)
        .on_input(Msg::SearchFilterInput)
        .width(Length::Fill)
        .padding(Padding::from([4.0, 8.0]));
    let exclude_input = text_input("Escludi: *.log;target", &state.search_exclude)
        .style(qt_line_edit_style(chrome(state)))
        .id(SEARCH_EXCLUDE_INPUT)
        .on_input(Msg::SearchExcludeInput)
        .width(Length::Fill)
        .padding(Padding::from([4.0, 8.0]));
    let case_label = if state.search_case { "Aa ✓" } else { "Aa" };
    let regex_label = if state.search_regex { ".* ✓" } else { ".*" };
    let whole_label = if state.search_whole_word {
        "Parola ✓"
    } else {
        "Parola"
    };
    let mut history_row = row![].spacing(4);
    for entry in state.search_history.iter().take(5) {
        history_row = history_row.push(dynamic_button(c, entry, Msg::SearchInput(entry.clone())));
    }
    let controls = column![
        input,
        row![filter_input, exclude_input].spacing(4),
        row![
            setting_button(case_label, Msg::SearchToggleCase),
            setting_button(regex_label, Msg::SearchToggleRegex),
            setting_button(whole_label, Msg::SearchToggleWholeWord),
            setting_button(
                if state.search_replace_open {
                    "↔ ✓"
                } else {
                    "↔"
                },
                Msg::SearchReplaceToggle
            ),
            setting_button("Cerca", Msg::SearchRun),
        ]
        .spacing(4),
        history_row,
    ]
    .spacing(4)
    .padding(Padding::from([4.0, 4.0]));
    let mut replace_row: Element<'_, Msg> = Space::new().height(Length::Fixed(0.0)).into();
    if state.search_replace_open {
        replace_row = row![
            text_input("Sostituisci con...", &state.search_replace)
                .style(qt_line_edit_style(chrome(state)))
                .id(SEARCH_REPLACE_INPUT)
                .on_input(Msg::SearchReplaceInput)
                .on_submit(Msg::SearchReplaceAsk)
                .padding(Padding::from([4.0, 8.0])),
            setting_button("Tutti", Msg::SearchReplaceAsk),
        ]
        .spacing(4)
        .padding(Padding::from([0.0, 4.0]))
        .into();
    }
    let mut list = column![].spacing(0);
    let mut current: Option<&Path> = None;
    for hit in &state.search_results {
        if current != Some(hit.path.as_path()) {
            current = Some(hit.path.as_path());
            let name = hit
                .path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| hit.path.display().to_string());
            list = list.push(
                container(text(name).size(11).font(Font::DEFAULT))
                    .padding(Padding::from([5.0, 6.0])),
            );
        }
        let result = mouse_area(
            container(
                text(format!("{}: {}", hit.line, hit.text.trim()))
                    .size(11)
                    .font(Font::MONOSPACE)
                    .width(Length::Fill),
            )
            .padding(Padding::from([2.0, 14.0]))
            .width(Length::Fill),
        )
        .on_press(Msg::SearchOpen(hit.path.clone(), hit.line))
        .on_right_press(Msg::PopupOpen(vec![
            PopupItem::Item(
                "Vai alla riga".to_string(),
                Msg::SearchOpen(hit.path.clone(), hit.line),
            ),
            PopupItem::Item(
                "Copia testo".to_string(),
                Msg::CopyText(hit.text.trim().to_string()),
            ),
            PopupItem::Item(
                "Copia posizione".to_string(),
                Msg::CopyText(format!("{}:{}", hit.path.display(), hit.line)),
            ),
            PopupItem::Sep,
            PopupItem::Item(
                "Copia tutto".to_string(),
                Msg::CopyText(
                    state
                        .search_results
                        .iter()
                        .map(|h| format!("{}:{}: {}", h.path.display(), h.line, h.text.trim()))
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
            ),
            PopupItem::Item(
                "Copia CSV".to_string(),
                Msg::CopyText(
                    state
                        .search_results
                        .iter()
                        .map(|h| {
                            format!(
                                "{},{},\"{}\"",
                                h.path.display(),
                                h.line,
                                h.text.trim().replace('"', "\"\"")
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
            ),
            PopupItem::Item(
                "Sostituisci nel file".to_string(),
                Msg::SearchReplaceHit(hit.path.clone(), hit.line),
            ),
        ]));
        list = list.push(result);
    }
    if !state.search_note.is_empty() {
        list = list.push(
            container(text(state.search_note.clone()).size(10)).padding(Padding::from([4.0, 6.0])),
        );
    }
    column![controls, replace_row, scrollable(list).height(Length::Fill)]
        .height(Length::Fill)
        .into()
}

fn replace_overlay(state: &State) -> Element<'_, Msg> {
    let panel = container(
        column![
            text("Sostituire in tutti i file?").size(15),
            text(format!(
                "{} → {} sotto {}",
                state.search_query,
                state.search_replace,
                state.file_browser_root.display()
            ))
            .size(11),
            text(format!(
                "Filtro: {} · Escludi: {}",
                state.search_filter, state.search_exclude
            ))
            .size(10),
            text("I documenti modificati non salvati vengono saltati.").size(10),
            row![
                Space::new().width(Length::Fill),
                setting_button("Annulla", Msg::SearchReplaceCancel),
                setting_button("Sostituisci", Msg::SearchReplaceConfirm),
            ]
            .spacing(8),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(520.0))
    .padding(Padding::from(16))
    .style(move |_| container::Style {
        background: Some(Background::Color(chrome(state).panel_alt)),
        border: Border {
            color: chrome(state).border,
            width: 1.0,
            radius: 4.0.into(),
        },
        ..Default::default()
    });
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

fn spreadsheet_view(state: &State) -> Element<'_, Msg> {
    let Some(tab) = state.active() else {
        return text("Nessun documento attivo").size(12).into();
    };
    let Some((_, table)) = state.spreadsheet_cache.get(&tab) else {
        return text("Anteprima tabella non disponibile").size(12).into();
    };
    let controls = row![
        text_input("Valore cella", &state.spreadsheet_cell)
            .style(qt_line_edit_style(chrome(state)))
            .on_input(Msg::SpreadsheetInput)
            .on_submit(Msg::SpreadsheetCommit)
            .padding(Padding::from([3.0, 8.0])),
        setting_button("Applica", Msg::SpreadsheetCommit),
        setting_button("Riga +", Msg::SpreadsheetAddRow),
        setting_button("Riga −", Msg::SpreadsheetDeleteRow),
        setting_button("Col +", Msg::SpreadsheetAddColumn),
        setting_button("Col −", Msg::SpreadsheetDeleteColumn),
        setting_button(",", Msg::SpreadsheetDelimiter(',')),
        setting_button(";", Msg::SpreadsheetDelimiter(';')),
        setting_button("Tab", Msg::SpreadsheetDelimiter('\t')),
        setting_button("Salva", Msg::SpreadsheetSave),
        setting_button("Salva come…", Msg::SpreadsheetSaveAs),
        setting_button("Importa", Msg::SpreadsheetImport),
    ]
    .spacing(4)
    .padding(Padding::from([4.0, 6.0]));
    if table.rows.is_empty() {
        return column![
            controls,
            container(text("Apri o importa un file .csv/.tsv").size(12)).padding(Padding::from(8)),
        ]
        .height(Length::Fill)
        .into();
    }
    let mut grid = column![].spacing(0);
    for (row_index, row) in table.rows.iter().take(2000).enumerate() {
        let mut line = row![].spacing(0);
        line = line.push(
            container(
                text(format!("{row_index:>4}"))
                    .size(11)
                    .font(Font::MONOSPACE),
            )
            .width(Length::Fixed(52.0))
            .padding(Padding::from([2.0, 4.0])),
        );
        for (col_index, field) in row.iter().take(64).enumerate() {
            let selected = state.spreadsheet_selection == Some((row_index, col_index));
            let background = if selected {
                Color::from_rgb(0.22, 0.32, 0.48)
            } else {
                Color::TRANSPARENT
            };
            line = line.push(
                mouse_area(
                    container(text(field.clone()).size(11).font(Font::MONOSPACE))
                        .width(Length::Fixed(140.0))
                        .padding(Padding::from([2.0, 4.0]))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(background)),
                            ..Default::default()
                        }),
                )
                .on_press(Msg::SpreadsheetSelect(row_index, col_index)),
            );
        }
        grid = grid.push(line);
    }
    column![
        controls,
        scrollable(
            scrollable(grid).direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::default(),
            ))
        )
        .height(Length::Fill)
        .width(Length::Fill),
    ]
    .height(Length::Fill)
    .into()
}

fn clipboard_view(state: &State) -> Element<'_, Msg> {
    let empty = state.clipboard_history.is_empty();
    let mut list = column![].spacing(0);
    for (index, entry) in state.clipboard_history.iter().enumerate() {
        let preview: String = entry.chars().take(120).collect();
        list = list.push(
            mouse_area(
                container(
                    text(preview.replace('\n', " ⏎ "))
                        .size(11)
                        .font(Font::MONOSPACE)
                        .width(Length::Fill),
                )
                .padding(Padding::from([3.0, 8.0]))
                .width(Length::Fill),
            )
            .on_press(Msg::ClipboardUse(index))
            .on_right_press(Msg::PopupOpen(vec![
                PopupItem::Item("Incolla".to_string(), Msg::ClipboardUse(index)),
                PopupItem::Sep,
                PopupItem::Item(
                    "Copia negli appunti".to_string(),
                    Msg::CopyText(entry.clone()),
                ),
                PopupItem::Item(
                    "Rimuovi dalla cronologia".to_string(),
                    Msg::ClipboardRemove(index),
                ),
                PopupItem::Item("Pulisci cronologia".to_string(), Msg::ClipboardClearHistory),
            ])),
        );
    }
    if empty {
        list = list.push(
            container(text("La cronologia si riempie con Copia/Taglia").size(11))
                .padding(Padding::from([6.0, 8.0])),
        );
    }
    scrollable(list).height(Length::Fill).into()
}

fn bottom_panel(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let header = row![
        panel_tab("Build", state.panels.bottom_tab == 0, Msg::BottomTab(0), c),
        panel_tab(
            "Terminal",
            state.panels.bottom_tab == 1,
            Msg::BottomTab(1),
            c
        ),
        panel_tab("Clip", state.panels.bottom_tab == 3, Msg::BottomTab(3), c),
        panel_tab("Data", state.panels.bottom_tab == 4, Msg::BottomTab(4), c),
        Space::new().width(Length::Fill),
        panel_tab("×", false, Msg::ToggleBottomPanel, c),
    ]
    .spacing(1);
    let body: Element<'_, Msg> = match state.panels.bottom_tab {
        1 => terminal_view(state),
        3 => clipboard_view(state),
        4 => spreadsheet_view(state),
        _ => build_view(state),
    };
    container(column![header, body].height(Length::Fill))
        .height(Length::Fixed(f32::from(
            state.panels.bottom_height.max(120),
        )))
        .width(Length::Fill)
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

fn right_panel(state: &State, vertical: bool) -> Element<'_, Msg> {
    let c = chrome(state);
    let header = row![
        container(text("Anteprima").size(11).color(c.text_dim)).padding(Padding::from([4.0, 8.0])),
        Space::new().width(Length::Fill),
        panel_tab("×", false, Msg::ToggleRightPanel, c),
    ]
    .spacing(1);
    container(column![header, preview_view(state)].height(Length::Fill))
        .height(if vertical {
            Length::Fixed(f32::from(state.settings.preview_height()))
        } else {
            Length::Fill
        })
        .width(if vertical {
            Length::Fill
        } else {
            Length::Fixed(f32::from(state.panels.right_width.max(240)))
        })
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

fn build_view(state: &State) -> Element<'_, Msg> {
    let path = active_path(state);
    // Cache per (tab, revisione, mtime): prima document_text+resolve
    // (clone documento, letture FS profili, scan progetto) giravano
    // a ogni frame con la linguetta Build visibile.
    let tab = state.active();
    let revision = state
        .active_editor()
        .map_or(0, oxi_editor::Editor::revision);
    let stamp = path.as_deref().map_or(0, mtime_nanos);
    let cached_profile = tab.and_then(|tab| {
        state
            .build_profile_cache
            .borrow()
            .as_ref()
            .and_then(|cache| {
                (cache.0 == tab && cache.1 == revision && cache.2 == stamp)
                    .then(|| (cache.3.clone(), cache.4, cache.5, cache.6))
            })
    });
    let (profile_name, has_run, has_compile, has_build) = match cached_profile {
        Some(cached) => cached,
        None => {
            let document = path
                .as_deref()
                .map(|path| document_text(state, path))
                .unwrap_or_default();
            let resolved = path.as_deref().and_then(|path| {
                resolve_document_profile(&state.profile_store, &state.settings, path, &document)
            });
            let computed = (
                resolved
                    .as_ref()
                    .map(|(name, _)| name.clone())
                    .unwrap_or_else(|| "nessuno".to_string()),
                resolved
                    .as_ref()
                    .is_some_and(|(_, profile)| profile.has_action(BuildAction::Run)),
                resolved
                    .as_ref()
                    .is_some_and(|(_, profile)| profile.has_action(BuildAction::Compile)),
                resolved
                    .as_ref()
                    .is_some_and(|(_, profile)| profile.has_action(BuildAction::Build)),
            );
            if let Some(tab) = tab {
                *state.build_profile_cache.borrow_mut() = Some((
                    tab,
                    revision,
                    stamp,
                    computed.0.clone(),
                    computed.1,
                    computed.2,
                    computed.3,
                ));
            }
            computed
        }
    };
    let action_button = |action: BuildAction, label: &str, msg: Msg| -> Element<'_, Msg> {
        let enabled = match action {
            BuildAction::Run => has_run,
            BuildAction::Compile => has_compile,
            BuildAction::Build => has_build,
        };
        if enabled {
            dynamic_button(chrome(state), label, msg)
        } else {
            text(format!("{label} (assente)"))
                .size(12)
                .color(chrome(state).text_dim)
                .into()
        }
    };
    let buttons = row![
        action_button(BuildAction::Run, "Esegui (F5)", Msg::Activate(Action::Run)),
        action_button(BuildAction::Compile, "Compila (F6)", Msg::BuildStart),
        action_button(
            BuildAction::Build,
            "Build & View",
            Msg::Activate(Action::BuildAndView)
        ),
        setting_button("Interrompi", Msg::Activate(Action::StopBuild)),
        setting_button("Copia log", Msg::CopyBuildLog),
        setting_button("Profili…", Msg::Activate(Action::BuildProfiles)),
        setting_button("Pulisci ausiliari", Msg::Activate(Action::CleanAuxNow)),
        setting_button("LSP", Msg::LspStart),
        text(format!("profilo: {profile_name}")).size(11),
        text(if state.build_running || state.lsp_running {
            "in corso…"
        } else {
            ""
        })
        .size(11),
    ]
    .spacing(8)
    .padding(Padding::from([6.0, 8.0]));
    let output = if state.build_output.is_empty() {
        "Premi Build per compilare il documento LaTeX attivo."
    } else {
        state.build_output.as_str()
    };
    let mut diagnostics = column![].spacing(0);
    for (diag_index, diagnostic) in state.build_diagnostics.iter().enumerate() {
        let file = diagnostic.file.clone().unwrap_or_default();
        let line = diagnostic.line.unwrap_or(1) as u64;
        let column = diagnostic.column.unwrap_or(1) as u64;
        let label = format!(
            "{}:{}:{}  {}",
            if file.is_empty() { "log" } else { &file },
            line,
            column,
            diagnostic.message
        );
        let path = diagnostic_path(state, diagnostic);
        let fixable = diagnostic_fixable(state, diagnostic);
        let row: Element<'_, Msg> = if let Some(path) = path {
            let main: Element<'_, Msg> = mouse_area(
                container(
                    text(label)
                        .size(10)
                        .font(Font::MONOSPACE)
                        .width(Length::Fill),
                )
                .padding(Padding::from([2.0, 8.0]))
                .width(Length::Fill),
            )
            .on_press(Msg::DiagnosticOpen(path, line, column))
            .into();
            if fixable {
                row![
                    main,
                    setting_button("Correggi", Msg::DiagnosticFix(diag_index)),
                ]
                .spacing(4)
                .into()
            } else {
                main
            }
        } else {
            container(text(label).size(10).font(Font::MONOSPACE))
                .padding(Padding::from([2.0, 8.0]))
                .into()
        };
        diagnostics = diagnostics.push(row);
    }
    column![
        buttons,
        diagnostics,
        scrollable(text(output).size(11).font(Font::MONOSPACE))
            .id(BUILD_LOG_ID)
            .on_scroll(|viewport| {
                Msg::BuildLogScrolled(
                    viewport.absolute_offset().y + viewport.bounds().height
                        >= viewport.content_bounds().height - 1.0,
                )
            })
            .height(Length::Fill)
            .width(Length::Fill),
    ]
    .height(Length::Fill)
    .into()
}

/// Righe visualizzate del terminale: ultime `TERMINAL_VISIBLE_LINES` dopo
/// il filtraggio ANSI. Restituisce `(indice prima riga, righe)`.
fn terminal_display_lines(state: &State) -> (usize, Vec<String>) {
    const WINDOW: usize = 400;
    if state.terminal_output.is_empty() {
        return (
            0,
            vec![
                "Shell pronta: clicca qui dentro e digita (Invio esegue, Ctrl+C interrompe)"
                    .to_string(),
            ],
        );
    }
    let text = terminal_display_text(&state.terminal_output);
    let all: Vec<String> = text.lines().map(str::to_string).collect();
    let start = all.len().saturating_sub(WINDOW);
    (start, all[start..].to_vec())
}

/// Primo riferimento `percorso:riga[:colonna]` in una riga di terminale.
fn terminal_line_link(line: &str) -> Option<(String, u64, u64)> {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b':' {
            let num_start = i + 1;
            let mut j = num_start;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > num_start
                && let Ok(line_no) = line[num_start..j].parse::<u64>()
                && line_no > 0
            {
                {
                    let mut col = 0u64;
                    let mut end = j;
                    if bytes.get(j) == Some(&b':') {
                        let col_start = j + 1;
                        let mut k = col_start;
                        while k < bytes.len() && bytes[k].is_ascii_digit() {
                            k += 1;
                        }
                        if k > col_start
                            && let Ok(parsed) = line[col_start..k].parse::<u64>()
                        {
                            col = parsed;
                            end = k;
                        }
                    }
                    let mut start = i;
                    while start > 0 {
                        let b = bytes[start - 1];
                        if b.is_ascii_alphanumeric()
                            || matches!(b, b'/' | b'.' | b'_' | b'-' | b'+' | b'~')
                        {
                            start -= 1;
                        } else {
                            break;
                        }
                    }
                    let path = &line[start..i];
                    if (path.contains('.') || path.contains('/'))
                        && !path.contains("://")
                        && !path.starts_with("//")
                    {
                        let _ = end;
                        return Some((path.to_string(), line_no, col));
                    }
                }
            }
        }
        i += 1;
    }
    None
}

fn terminal_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let ctrl_c = setting_button("Ctrl+C", Msg::TerminalCtrl('\x03'));
    let restart = setting_button("Riavvia", Msg::TerminalRestart);
    let stop = setting_button("Stop", Msg::TerminalStop);
    let clear = setting_button("Pulisci", Msg::TerminalClear);
    let (start, mut lines) = terminal_display_lines(state);
    if state.terminal_focused
        && let Some(last) = lines.last_mut()
    {
        last.push('▊');
    }
    let mut rows = column![].spacing(0).width(Length::Fill);
    if start > 0 {
        rows = rows.push(
            text(format!("… {start} righe precedenti omesse"))
                .size(11)
                .font(Font::MONOSPACE)
                .color(c.text_dim),
        );
    }
    for (index, line) in lines.iter().enumerate() {
        let label = if line.is_empty() {
            " ".to_string()
        } else {
            line.clone()
        };
        rows = rows.push(
            mouse_area(text(label).size(11).font(Font::MONOSPACE).color(c.text))
                .on_press(Msg::TerminalFocus)
                .on_double_click(Msg::TerminalLineOpen(start + index)),
        );
    }
    let output: Element<'_, Msg> = scrollable(
        container(rows)
            .padding(Padding::from([4.0, 8.0]))
            .width(Length::Fill),
    )
    .id(TERMINAL_SCROLL_ID)
    .height(Length::Fill)
    .width(Length::Fill)
    .into();
    column![
        row![ctrl_c, restart, stop, clear]
            .spacing(6)
            .padding(Padding::from([6.0, 8.0])),
        output,
    ]
    .height(Length::Fill)
    .into()
}

/// Pulsante della barra anteprima con tooltip nella lingua attiva.
fn preview_button<'a>(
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

fn preview_button_dyn<'a>(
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

fn preview_view(state: &State) -> Element<'_, Msg> {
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
        if let Some(editor) = &cache.source_editor {
            // Fallback per documenti enormi: sorgente virtualizzata.
            let palette = theme_palette(&state.settings);
            return editor.view_with(palette).map(Msg::MarkdownPreviewEditor);
        }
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
        if !has_mermaid {
            // Via veloce: una sola vista per tutti gli item (quella
            // per-item ricostruisce migliaia di viste a ogni frame).
            return scrollable(
                container(markdown::view(cache.items.iter(), theme).map(|_uri| Msg::Nothing))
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
            .into();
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
                    markdown::view(std::iter::once(item), theme.clone()).map(|_uri| Msg::Nothing),
                );
            }
        }
        return scrollable(container(blocks).padding(Padding::from(8)))
            .id(MD_PREVIEW_ID)
            .direction(iced::widget::scrollable::Direction::Vertical(
                iced::widget::scrollable::Scrollbar::new()
                    .width(12.0)
                    .scroller_width(10.0),
            ))
            .height(Length::Fill)
            .width(Length::Fill)
            .into();
    }
    let pdf = match (&state.print_preview, state.active()) {
        (Some((preview_tab, preview_path)), Some(tab)) if *preview_tab == tab => {
            preview_path.clone()
        }
        _ => project_pdf_path(state).unwrap_or_else(|| path.with_extension("pdf")),
    };
    if pdf.is_file() {
        let Some(tab) = state.active() else {
            return text("Nessun documento attivo").size(12).into();
        };
        if let Some(preview) = state.pdf_previews.get(&tab) {
            let c = chrome(state);
            let lang = i18n::effective_language(&state.settings);
            let tip = |key: &str| Some(i18n::translate_key(&lang, key));
            let on_off = |on: bool, label: &str| format!("{} {label}", if on { "●" } else { "○" });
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
                    text_input("", &state.pdf_page_text)
                        .style(qt_line_edit_style(c))
                        .on_input(Msg::PdfPageInput)
                        .on_submit(Msg::PdfPageSubmit)
                        .padding(Padding::from([2.0, 4.0]))
                        .size(11.0)
                        .width(Length::Fixed(46.0)),
                    text(format!("/ {}", preview.pages))
                        .size(11)
                        .color(c.text_dim),
                    preview_button(c, "▶", Msg::PdfPage(1), tip("tooltip.preview_next")),
                    preview_button(c, "−", Msg::PdfZoom(-0.25), tip("tooltip.preview_zoom_out")),
                    dynamic_button(
                        c,
                        &format!("{:.0}%", preview.zoom * 100.0),
                        Msg::PdfZoomCustom
                    ),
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
                .align_y(iced::Alignment::Center),
                row![
                    preview_button_dyn(
                        c,
                        &on_off(state.settings.preview_crop_enabled(), "Taglio"),
                        Msg::PdfToggleCrop,
                        None
                    ),
                    preview_button_dyn(
                        c,
                        &on_off(state.settings.preview_continuous(), "Continuo"),
                        Msg::PdfToggleContinuous,
                        None
                    ),
                    preview_button_dyn(
                        c,
                        &on_off(state.settings.preview_sync_cursor(), "Sync"),
                        Msg::PdfToggleSync,
                        None
                    ),
                    preview_button_dyn(
                        c,
                        &on_off(state.settings.preview_sync_highlight(), "Evidenzia"),
                        Msg::PdfToggleSyncHighlight,
                        None
                    ),
                    preview_button(
                        c,
                        "TeX→PDF",
                        Msg::SyncTexForward,
                        tip("tooltip.preview_synctex")
                    ),
                    preview_button(
                        c,
                        "PDF→TeX",
                        Msg::SyncTexBackward,
                        tip("tooltip.preview_synctex")
                    ),
                    preview_button(
                        c,
                        "\u{1f517}",
                        Msg::PdfToggleLinks,
                        tip("tooltip.preview_links_toggle"),
                    ),
                ]
                .spacing(3)
                .padding(Padding::from([0.0, 6.0]))
                .align_y(iced::Alignment::Center),
            ]
            .spacing(3);

            if state.settings.preview_crop_enabled() {
                let margins = state.settings.preview_crop_margins();
                let values = [margins.0, margins.1, margins.2, margins.3];
                let mut crop_row = row![].spacing(4).padding(Padding::from([0.0, 8.0]));
                for (edge, label) in ["Alto", "Basso", "Sinistra", "Destra"].iter().enumerate() {
                    crop_row = crop_row
                        .push(text(label.to_string()).size(10).color(c.text_dim))
                        .push(setting_button("−", Msg::PdfCropStep(edge as u8, -5)))
                        .push(text(format!("{}", values[edge] as i64)).size(10))
                        .push(setting_button("+", Msg::PdfCropStep(edge as u8, 5)));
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
                if !state.settings.preview_links_highlight() {
                    return Vec::new();
                }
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
                scrollable(pages)
                    .id(PDF_PREVIEW_ID)
                    .direction(direction)
                    .on_scroll(move |viewport| {
                        let offset = viewport.absolute_offset().y;
                        let first = ((offset - 8.0).max(0.0) / (page_h + 8.0)).floor() as usize;
                        Msg::PdfVisiblePage(first.min(total_pages.saturating_sub(1)))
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
    let content: String = editor.text().chars().take(8000).collect();
    column![
        text("Preview testo (Markdown/PDF renderer in arrivo)").size(11),
        scrollable(text(content).size(11).font(Font::MONOSPACE))
            .height(Length::Fill)
            .width(Length::Fill),
    ]
    .spacing(4)
    .padding(Padding::from(6))
    .height(Length::Fill)
    .into()
}

/// Linguetta documento stile Qt6: attiva con accento superiore,
/// angoli superiori arrotondati e bordo; inattiva attenuata.
fn doc_tab(c: Chrome, label: String, active: bool) -> Element<'static, Msg> {
    let accent = if active {
        Color::from_rgb8(0x30, 0x8c, 0xc6)
    } else {
        Color::TRANSPARENT
    };
    container(
        column![
            container(Space::new().height(Length::Fixed(2.0)))
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(accent)),
                    ..Default::default()
                }),
            text(label)
                .size(13)
                .color(if active { c.text } else { c.text_dim }),
        ]
        .spacing(3)
        .width(Length::Shrink)
        .padding(Padding::from([4.0, 12.0]))
        .align_x(iced::Alignment::Center),
    )
    .style(move |_| container::Style {
        background: Some(Background::Color(if active { c.panel } else { c.tab_idle })),
        border: Border {
            color: if active { c.border } else { Color::TRANSPARENT },
            width: 1.0,
            radius: iced::border::Radius {
                top_left: 6.0,
                top_right: 6.0,
                bottom_right: 0.0,
                bottom_left: 0.0,
            },
        },
        ..Default::default()
    })
    .into()
}

fn tabs_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let snapshot = state.model.snapshot();
    let mut tabs = row![].spacing(1).height(Length::Fixed(34.0));
    for tab in snapshot.tabs.iter() {
        let title = match &tab.title {
            TabTitle::Untitled => "Untitled".to_string(),
            TabTitle::Name(name) => name.clone(),
        };
        let active = snapshot.active == Some(tab.id);
        let label = if tab.modified {
            format!("* {title}")
        } else {
            title
        };
        let item = doc_tab(c, label, active);
        tabs = tabs.push(
            mouse_area(item)
                .on_press(Msg::TabDragStart(tab.id))
                .on_enter(Msg::TabDragHoverPanel(
                    state.panel_of.get(&tab.id).copied().unwrap_or(0),
                ))
                .on_right_press(Msg::TabContextMenu(tab.id)),
        );
        tabs = tabs.push(
            mouse_area(container(text("×").size(13)).padding(Padding::from([4.0, 6.0])))
                .on_press(Msg::CloseTab(tab.id)),
        );
    }
    let base: Element<'_, Msg> = container(tabs)
        .width(Length::Fill)
        .padding(Padding::from([0.0, 0.0]))
        .style(move |_| container::Style {
            background: Some(Background::Color(c.bar)),
            ..Default::default()
        })
        .into();
    match state.tab_context {
        Some(tab) => stack![base, tab_context_overlay(state, tab)].into(),
        None => base,
    }
}

fn panel_tabs_view(state: &State, panel: usize) -> Element<'_, Msg> {
    let c = chrome(state);
    let snapshot = state.model.snapshot();
    let mut tabs = row![
        container(text(if panel == 0 { "①" } else { "②" }).size(11))
            .padding(Padding::from([6.0, 6.0])),
    ]
    .spacing(1)
    .height(Length::Fixed(34.0));
    for tab in snapshot.tabs.iter() {
        if state.panel_of.get(&tab.id).copied().unwrap_or(0) != panel {
            continue;
        }
        let title = match &tab.title {
            TabTitle::Untitled => "Untitled".to_string(),
            TabTitle::Name(name) => name.clone(),
        };
        let active = state.split_panel_tab(panel) == Some(tab.id);
        let label = if tab.modified {
            format!("* {title}")
        } else {
            title
        };
        let item = doc_tab(c, label, active);
        tabs = tabs.push(
            mouse_area(item)
                .on_press(Msg::TabDragStart(tab.id))
                .on_right_press(Msg::TabContextMenu(tab.id))
                .on_enter(Msg::TabDragHoverPanel(panel)),
        );
        tabs = tabs.push(
            mouse_area(container(text("×").size(13)).padding(Padding::from([4.0, 6.0])))
                .on_press(Msg::CloseTab(tab.id)),
        );
    }
    container(tabs)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c.bar)),
            ..Default::default()
        })
        .into()
}

fn panel_editor_view(state: &State, panel: usize) -> Element<'_, Msg> {
    let tab = state.split_panel_tab(panel);
    let readonly = tab.is_some_and(|tab| state.readonly.contains(&tab));
    if readonly {
        return text("File non UTF-8: la modifica arriva con D-15")
            .size(14)
            .into();
    }
    let palette = theme_palette(&state.settings);
    let background = palette.background;
    let line_color = if state.settings.is_dark() {
        Color::from_rgb(0.38, 0.46, 0.55)
    } else {
        Color::from_rgb(0.72, 0.76, 0.80)
    };
    let body: Element<'_, Msg> = match tab.and_then(|tab| state.documents.get(&tab)) {
        Some(editor) => {
            let editor_element = editor
                .view_with(palette)
                .map(move |action| Msg::PanelEditor(panel, action));
            let mut body = row![
                container(editor_element)
                    .width(Length::Fill)
                    .height(Length::Fill),
                scrollbar_view_for(editor, state.settings.is_dark(), Some(panel)),
            ]
            .height(Length::Fill);
            if state.settings.show_minimap() {
                body = body.push(minimap_view(
                    editor,
                    background,
                    line_color,
                    state.settings.minimap_hover_preview(),
                ));
            }
            body.into()
        }
        None => text("Nessun documento").size(14).into(),
    };
    let base: Element<'_, Msg> = container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(background)),
            ..Default::default()
        })
        .into();
    match &state.context_menu {
        Some(cm) if cm.panel == Some(panel) => stack![base, editor_context_overlay(state)].into(),
        _ => base,
    }
}

/// Editor con striscia dei tab e scrollbar propri, per la vista divisa.
fn split_panel(state: &State, panel: usize) -> Element<'_, Msg> {
    column![
        panel_tabs_view(state, panel),
        panel_editor_view(state, panel)
    ]
    .height(Length::Fill)
    .into()
}

fn split_editor_area(state: &State) -> Element<'_, Msg> {
    let Some(split) = &state.split else {
        return column![tabs_view(state), editor_view(state)]
            .height(Length::Fill)
            .into();
    };
    let splitter: Element<'_, Msg> = mouse_area(
        container(if split.orientation.top_bottom() {
            Space::new().width(Length::Fill).height(Length::Fixed(5.0))
        } else {
            Space::new().width(Length::Fixed(5.0)).height(Length::Fill)
        })
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.22, 0.25, 0.30))),
            ..Default::default()
        }),
    )
    .on_press(Msg::StartResizeSplit)
    .into();
    let ratio = split.ratio.clamp(20, 80);
    let first = Length::FillPortion(ratio);
    let second = Length::FillPortion(100 - ratio);
    if split.orientation.top_bottom() {
        column![
            container(split_panel(state, 0)).height(first),
            splitter,
            container(split_panel(state, 1)).height(second),
        ]
        .height(Length::Fill)
        .into()
    } else {
        row![
            container(split_panel(state, 0)).width(first),
            splitter,
            container(split_panel(state, 1)).width(second),
        ]
        .height(Length::Fill)
        .into()
    }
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
    let Some(tab) = state.active() else {
        return Task::none();
    };
    let Some(path) = active_path(state) else {
        return Task::none();
    };
    match Editor::open(&path) {
        Ok(mut editor) => {
            state.settings.apply(&mut editor);
            editor.set_keyboard_enabled(state.editor_keyboard);
            state
                .doc_stats
                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
            state.documents.insert(tab, editor);
            state.model.apply(Command::SetModified {
                tab,
                modified: false,
            });
            state.refresh_outline();
            state.refresh_markdown();
            state.status = format!("Ricaricato {}", path.display());
        }
        Err(error) => state.status = format!("{}: {error}", path.display()),
    }
    Task::none()
}

/// Costanti di aiuto (nessuna rete nei test).
/// Hash breve del commit generato da `build.rs` (\`OXIPAD_GIT_HASH\`
/// in CI, altrimenti `git rev-parse` del checkout).
const GIT_HASH: &str = include_str!(concat!(env!("OUT_DIR"), "/git_hash.txt"));

const OXI_RELEASES_URL: &str = "https://github.com/buzzqw/OxiPad/releases/latest";
const PAYPAL_URL: &str = "https://www.paypal.com/cgi-bin/webscr?cmd=_donations&business=azanzani@gmail.com&item_name=Support+OxiPad+Project";

/// Ricarica il documento attivo quando il file cambia (follow file, tail -f),
/// conservando il cursore dove possibile.
/// Salva tutti i documenti modificati con percorso (autosave al focus loss).
fn save_all_documents(state: &mut State) {
    let tabs: Vec<TabId> = state
        .model
        .snapshot()
        .tabs
        .iter()
        .filter(|tab| tab.modified && tab.path.is_some())
        .map(|tab| tab.id)
        .collect();
    for tab in &tabs {
        state.save_tab(*tab);
    }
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
            name.push_str(".autosave");
            dir.join(name)
        } else {
            let mut autosave = path.clone().into_os_string();
            autosave.push(".autosave");
            PathBuf::from(autosave)
        };
        let _ = fs::write(&target, editor.text());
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

fn follow_file_tick(state: &mut State) {
    // `file/follow_file` e `file/autoreload_on_change` condividono il
    // ricaricamento da disco (mai su buffer modificati, come upstream).
    if !state.settings.follow_file() && !state.settings.autoreload_on_change() {
        return;
    }
    let Some(tab) = state.active() else {
        return;
    };
    let Some(path) = active_path(state) else {
        return;
    };
    let Ok(meta) = fs::metadata(&path) else {
        return;
    };
    let stamp = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    let stamp = (stamp, meta.len());
    match state.follow_mtimes.get(&tab) {
        Some(previous) if *previous == stamp => return,
        None => {
            state.follow_mtimes.insert(tab, stamp);
            return;
        }
        Some(_) => {}
    }
    // Come NotePadPQ: non sovrascrivere un buffer con modifiche non salvate.
    // Il file verrà ricaricato al prossimo cambiamento dopo il salvataggio.
    let modified = state
        .model
        .snapshot()
        .tabs
        .iter()
        .any(|entry| entry.id == tab && entry.modified);
    if modified {
        state.follow_mtimes.insert(tab, stamp);
        state.status = format!(
            "Segui file: {} ha modifiche non salvate, ricarica rimandata",
            path.display()
        );
        return;
    }
    let selection = state.documents.get(&tab).map(Editor::selection);
    match Editor::open(&path) {
        Ok(mut editor) => {
            let settings = state.settings.clone();
            settings.apply(&mut editor);
            editor.set_keyboard_enabled(state.editor_keyboard);
            if let Some(selection) = selection {
                editor.set_selection(selection);
            }
            state
                .doc_stats
                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
            state.documents.insert(tab, editor);
            state.model.apply(Command::SetModified {
                tab,
                modified: false,
            });
            state.follow_mtimes.insert(tab, stamp);
            state.refresh_outline();
            state.refresh_markdown();
            state.status = format!("Segui file: ricaricato {}", path.display());
        }
        Err(error) => state.status = format!("{}: {error}", path.display()),
    }
}

/// Avvia il download dell'aggiornamento su un thread: eventi di progresso
/// via canale, verifica dimensione e (se pubblicato) hash SHA-256.
fn start_update_download(url: String, expected_size: usize, sha_url: Option<String>) -> Task<Msg> {
    use futures::StreamExt as _;
    let (sender, receiver) = futures::channel::mpsc::unbounded::<UpdateEvent>();
    std::thread::spawn(move || {
        let result = download_update_thread(&url, expected_size, sha_url.as_deref(), &sender);
        let _ = sender.unbounded_send(UpdateEvent::Done(result));
    });
    Task::stream(receiver.map(Msg::UpdateDownloadStream))
}

fn download_update_thread(
    url: &str,
    expected_size: usize,
    sha_url: Option<&str>,
    sender: &futures::channel::mpsc::UnboundedSender<UpdateEvent>,
) -> Result<PathBuf, String> {
    use sha2::Digest as _;
    use std::io::{Read, Write};
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(600))
        .build();
    let expected_sha = match sha_url {
        Some(sha_url) => {
            let text = agent
                .get(sha_url)
                .set("User-Agent", "oxipad")
                .call()
                .map_err(|error| error.to_string())?
                .into_string()
                .map_err(|error| error.to_string())?;
            let hex: String = text
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .chars()
                .filter(|c| c.is_ascii_hexdigit())
                .take(64)
                .collect();
            if hex.len() != 64 {
                return Err("file .sha256 illeggibile".to_string());
            }
            Some(hex.to_ascii_lowercase())
        }
        None => None,
    };
    let response = agent
        .get(url)
        .set("User-Agent", "oxipad")
        .call()
        .map_err(|error| error.to_string())?;
    let total = response
        .header("Content-Length")
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|size| *size > 0)
        .unwrap_or(expected_size);
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let path = std::env::temp_dir().join(format!("oxipad-update-{}-{stamp}", std::process::id()));
    let mut file = fs::File::create(&path).map_err(|error| error.to_string())?;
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
                    let _ = fs::remove_file(&path);
                    return Err("aggiornamento oltre il limite di 512 MB".to_string());
                }
                let _ = sender.unbounded_send(UpdateEvent::Progress(received, total));
            }
            Err(error) => {
                let _ = fs::remove_file(&path);
                return Err(error.to_string());
            }
        }
    }
    drop(file);
    if expected_size > 0 && received != expected_size {
        let _ = fs::remove_file(&path);
        return Err(format!(
            "dimensione scaricata {received} ≠ attesa {expected_size}"
        ));
    }
    if let Some(expected) = expected_sha {
        let actual = format!("{:x}", hasher.finalize());
        if actual != expected {
            let _ = fs::remove_file(&path);
            return Err("SHA-256 non corrispondente: download scartato".to_string());
        }
    }
    Ok(path)
}

/// Sostituisce il binario in esecuzione con quello scaricato: prima salva
/// il binario corrente come `oxipad.bak` (rollback manuale), poi copia
/// accanto all'eseguibile, permessi di esecuzione, rename atomico.
/// Restituisce una nota con l'esito del backup.
fn apply_update(path: &Path) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let dir = exe.parent().ok_or("eseguibile senza cartella")?;
    let backup = dir.join("oxipad.bak");
    let backup_note = match fs::copy(&exe, &backup) {
        Ok(_) => format!(" (precedente salvato in {})", backup.display()),
        Err(_) => String::new(),
    };
    let staged = dir.join("oxipad.new");
    fs::copy(path, &staged).map_err(|error| error.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(&staged)
            .map_err(|error| error.to_string())?
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&staged, permissions).map_err(|error| error.to_string())?;
    }
    fs::rename(&staged, &exe).map_err(|error| {
        let _ = fs::remove_file(&staged);
        error.to_string()
    })?;
    let _ = fs::remove_file(path);
    Ok(backup_note)
}

/// PDF di stampa con formato e margini di «Imposta pagina» (mm → pt).
fn page_pdf_for(settings: &AppSettings, text: &str) -> Vec<u8> {
    let (paper, margins) = settings.page_setup();
    let margins_pt = margins.map(|mm| mm as f32 * 72.0 / 25.4);
    oxi_pdf::text_pdf_with_page_oriented(text, &paper, margins_pt, settings.page_landscape())
}

/// Stampa il documento con `lpr` su un PDF temporaneo impaginato secondo
/// «Imposta pagina» (formato/margini rispettati dal MediaBox). Nei test la
/// stampa è simulata (`OXIPAD_NO_PRINT`) per non inviare nulla alla stampante.
/// Etichetta della stampante predefinita (`lpstat -d`), o fallback
/// generico quando CUPS non è presente/leggibile.
fn default_printer_label() -> String {
    let label = std::process::Command::new("lpstat")
        .arg("-d")
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| {
            let text = String::from_utf8_lossy(&out.stdout);
            text.split(':')
                .nth(1)
                .map_or_else(String::new, |name| name.trim().to_string())
        })
        .unwrap_or_default();
    if label.is_empty() {
        "Predefinita di sistema (CUPS)".to_string()
    } else {
        label
    }
}

fn print_document(name: &str, text: &str, settings: &AppSettings) -> Result<String, String> {
    let (paper, margins_mm) = settings.page_setup();
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let path =
        std::env::temp_dir().join(format!("oxipad-print-{}-{stamp}.pdf", std::process::id()));
    let pdf = page_pdf_for(settings, text);
    fs::write(&path, pdf).map_err(|error| format!("Stampa: {error}"))?;
    if std::env::var_os("OXIPAD_NO_PRINT").is_some() {
        let _ = fs::remove_file(&path);
        let orient = if settings.page_landscape() {
            "orizzontale"
        } else {
            "verticale"
        };
        return Ok(format!(
            "Stampa simulata: {name} ({} righe, {paper} {orient} margini {} {} {} {} mm, lpr non invocato nei test)",
            text.lines().count(),
            margins_mm[0],
            margins_mm[1],
            margins_mm[2],
            margins_mm[3]
        ));
    }
    // `lpr` prima, `lp` come fallback (stesso spooler CUPS).
    let mut last_error = String::new();
    for program in ["lpr", "lp"] {
        match std::process::Command::new(program).arg(&path).status() {
            Ok(status) if status.success() => {
                let _ = fs::remove_file(&path);
                return Ok(format!("Stampa inviata: {name}"));
            }
            Ok(status) => last_error = format!("{program} è uscito con {status}"),
            Err(error) => last_error = format!("{program} non disponibile ({error})"),
        }
    }
    let _ = fs::remove_file(&path);
    Err(format!(
        "Stampa non riuscita: {last_error} — verifica che CUPS sia attivo (lpstat -d)"
    ))
}

/// Apre un URL con `xdg-open`; nei test registra solo l'URL.
fn open_url(url: &str) -> String {
    if std::env::var_os("OXIPAD_NO_OPEN").is_some() {
        return format!("Collegamento: {url}");
    }
    match std::process::Command::new("xdg-open").arg(url).status() {
        Ok(status) if status.success() => format!("Aperto nel browser: {url}"),
        Ok(status) => format!("xdg-open è uscito con {status}: {url}"),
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

/// Riesegue la macro registrata `times` volte (non registra durante il replay).
fn replay_macro(state: &mut State, times: usize) {
    let steps = state.macro_steps.clone();
    if steps.is_empty() {
        state.status = "Nessuna macro registrata o caricata".to_string();
        return;
    }
    let was_recording = state.macro_recording;
    state.macro_recording = false;
    state.set_editor_keyboard(true);
    for _ in 0..times.max(1) {
        for step in &steps {
            if let Some(input) = macro_step_input(step) {
                let _ = update(state, Msg::Editor(EditorMsg::Key(input)));
            }
        }
    }
    state.macro_recording = was_recording;
    state.status = format!("Macro eseguita {times} volte ({} passi)", steps.len());
}

/// File della macro salvata (una sola, come il «Save Macro» di NotePadPQ).
fn macro_path() -> PathBuf {
    paths::config_dir().join("macro.json")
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

fn save_named_session(state: &mut State, name: &str) {
    let path = sessions_dir().join(format!("{}.json", sanitize_session_name(name)));
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    match state.workspace_snapshot().save(&path) {
        Ok(()) => state.status = format!("Sessione salvata in {}", path.display()),
        Err(error) => state.status = format!("Sessione non salvata: {error}"),
    }
}

fn load_named_session(state: &mut State, path: &Path) {
    // NotePadPQ chiude i tab correnti con Save/Discard/Cancel prima di
    // applicare la sessione. Qui non esiste ancora il ramo «Save» del
    // dialogo: rifiutare è l'unica scelta che non perde modifiche.
    if state.has_modified_documents() {
        state.status = "Sessione non caricata: salva o chiudi i documenti modificati".to_string();
        return;
    }
    match Workspace::load_or_default(path) {
        Ok(workspace) => {
            state.load_workspace(&workspace);
            state.status = format!("Sessione caricata: {}", session_name(path));
        }
        Err(error) => state.status = format!("Sessione non valida: {error}"),
    }
}

fn save_macro(state: &mut State) {
    if state.macro_steps.is_empty() {
        state.status = "Nessuna macro da salvare".to_string();
        return;
    }
    let path = macro_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    match serde_json::to_string_pretty(&state.macro_steps) {
        Ok(json) => match fs::write(&path, json) {
            Ok(()) => state.status = format!("Macro salvata in {}", path.display()),
            Err(error) => state.status = format!("Macro non salvata: {error}"),
        },
        Err(error) => state.status = format!("Macro non serializzabile: {error}"),
    }
}

fn load_macro(state: &mut State) {
    let path = macro_path();
    match fs::read_to_string(&path) {
        Ok(json) => match serde_json::from_str::<Vec<MacroStep>>(&json) {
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
        },
        Err(error) => state.status = format!("Macro non caricata: {error}"),
    }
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
    if !path.exists() {
        state.status = format!("File non trovato: {}", path.display());
        return Task::none();
    }
    let events = state.model.apply(Command::OpenPaths(vec![path]));
    state.handle_events(events);
    Task::none()
}

fn file_properties(state: &mut State) {
    let Some(path) = active_path(state) else {
        state.status = "Il documento non ha un percorso".to_string();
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
    let size = metadata.as_ref().map_or(0, fs::Metadata::len);
    let modified = metadata.and_then(|meta| meta.modified().ok()).map_or_else(
        || "—".to_string(),
        |time| {
            let datetime: chrono::DateTime<chrono::Local> = time.into();
            datetime.format("%Y-%m-%d %H:%M:%S").to_string()
        },
    );
    let text = editor.text();
    let encoding = detected_encoding.unwrap_or_else(|| {
        if text.starts_with('\u{feff}') {
            "UTF-8 con BOM".to_string()
        } else {
            "UTF-8".to_string()
        }
    });
    let (words, chars, lines) = textops::word_count(text);
    let eol = if text.contains("\r\n") {
        "CRLF"
    } else if text.contains('\r') {
        "CR"
    } else {
        "LF"
    };
    state.info = Some((
        format!("Proprietà: {}", path.display()),
        format!(
            "Percorso: {}\nDimensione: {size} byte\nModificato: {modified}\nRighe: {lines}\nParole: {words}\nCaratteri: {chars}\nCodifica: {encoding}\nFine riga: {eol}",
            path.display()
        ),
    ));
}

fn clone_document(state: &mut State) {
    let Some(source) = state.active() else {
        return;
    };
    let (text, mode) = {
        let Some(editor) = state.documents.get(&source) else {
            return;
        };
        (editor.text().to_string(), editor.highlight_mode())
    };
    state.model.apply(Command::NewUntitled);
    state.insert_empty_tab();
    if let Some(tab) = state.active()
        && let Some(editor) = state.documents.get_mut(&tab)
    {
        editor.set_highlight_mode(mode);
        editor.insert(&text);
        editor.set_selection(Selection::caret(ByteOffset(0)));
        state
            .doc_stats
            .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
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
        let text = fs::read_to_string(bib).unwrap_or_default();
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

/// Apre un file `.bib` in un nuovo tab (come NotePadPQ).
fn import_bibtex(state: &mut State, path: &Path) {
    // Come NotePadPQ (`_import_bibtex_file`): il file .bib si apre in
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

/// Riquadro «Dashboard progetto».
fn project_dashboard(state: &mut State) {
    let Some((path, text, files)) = state.active_latex_sources() else {
        state.status = "Il documento non è LaTeX".to_string();
        return;
    };
    let root = path
        .as_ref()
        .map(|path| resolve_project_root(path, Some(&text)));
    let output_dir = root
        .as_ref()
        .and_then(|root| root.parent().map(Path::to_path_buf));
    let pdf = root.as_ref().map(|root| root.with_extension("pdf"));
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
        engine: state.settings.build_engine(),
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
    state.info = Some((
        "Dashboard progetto".to_string(),
        latex_tools::dashboard_report(&overview),
    ));
    state.status = format!(
        "Dashboard: {}",
        root.map_or_else(
            || "progetto senza percorso".to_string(),
            |root| root.display().to_string(),
        )
    );
}

/// Esegue un processore ausiliario nella cartella del documento.
fn run_auxiliary_tool(state: &mut State, tool: latex_tools::AuxTool) {
    let Some(path) = active_path(state) else {
        state.status = "Nessun documento attivo".to_string();
        return;
    };
    let root = resolve_project_root(&path, state.active_editor().map(Editor::text));
    let directory = root.parent().unwrap_or_else(|| Path::new("."));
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
    let body = match process::run(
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
            state.status = if output.cancelled {
                format!("{}: annullato", tool.label())
            } else if output.timed_out {
                format!("{}: timeout", tool.label())
            } else if output.success() {
                format!("{}: eseguito", tool.label())
            } else {
                format!("{}: uscita {:?}", tool.label(), output.status)
            };
            body
        }
        Err(error) => {
            state.status = format!("{}: {error}", tool.label());
            format!(
                "Impossibile eseguire {} in {}: {error}",
                tool.program(),
                directory.display()
            )
        }
    };
    state.info = Some((tool.label().to_string(), body));
}

/// Esegue ChkTeX/lacheck/latexindent/tex-fmt scelto dalla palette.
fn run_external_tool_action(state: &mut State, tool: &str) {
    let Some(text) = state
        .active_editor()
        .map(|editor| editor.text().to_string())
    else {
        state.status = "Nessun documento attivo".to_string();
        return;
    };
    match latex_tools::run_external_tool(tool, &text) {
        Ok(run) => {
            if let Some(formatted) = run.formatted {
                if formatted != text {
                    state.edit_with(|_, _| {
                        Some(textops::Edit {
                            start: 0,
                            end: text.len(),
                            text: formatted.clone(),
                            selection: (0, 0),
                        })
                    });
                    state.status = format!("{tool}: documento formattato");
                } else {
                    state.status = format!("{tool}: nessuna modifica");
                }
                return;
            }
            let body = if run.output.trim().is_empty() {
                format!("{tool}: nessun avviso")
            } else {
                run.output
            };
            state.info = Some((tool.to_string(), body));
            state.status = format!("{tool}: controllo completato");
        }
        Err(error) => {
            state.info = Some((tool.to_string(), error));
            state.status = format!("{tool}: errore");
        }
    }
}

/// Dopo il salvataggio, esegue ChkTeX se l'utente l'ha attivato.
fn chktex_after_save(state: &mut State, path: &Path) {
    if !state.settings.chktex_on_save()
        || !path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("tex"))
    {
        return;
    }
    let source = fs::read_to_string(path).unwrap_or_default();
    let summary = match latex_tools::run_external_tool("chktex", &source) {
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
    };
    state.status = format!("Salvato {} — {summary}", path.display());
}

/// Salta al segnalibro successivo/precedente, con avvolgimento.
/// Elenco delle definizioni (`\label`) del progetto LaTeX.
fn latex_global_references(state: &mut State) {
    // Checkable upstream: un secondo click chiude il pannello.
    if state
        .info
        .as_ref()
        .is_some_and(|(title, _)| title == "Riferimenti LaTeX globali")
    {
        state.info = None;
        return;
    }
    let Some((path, text, files)) = state.active_latex_sources() else {
        state.status = "Il documento non è LaTeX".to_string();
        return;
    };
    let mut sources = Vec::new();
    let mut seen = HashSet::new();
    for file in files {
        let Ok(canonical) = file.canonicalize() else {
            continue;
        };
        if !seen.insert(canonical) {
            continue;
        }
        let is_current = path
            .as_ref()
            .and_then(|path| path.canonicalize().ok())
            .zip(file.canonicalize().ok())
            .is_some_and(|(a, b)| a == b);
        let content = if is_current {
            text.clone()
        } else {
            fs::read_to_string(&file).unwrap_or_default()
        };
        sources.push(IndexedSource::new(Some(file), content));
    }
    let index = LatexIndex::build(sources, path.clone());
    let body = if index.definitions.is_empty() {
        "Nessuna etichetta nel progetto.\n".to_string()
    } else {
        index
            .definitions
            .iter()
            .map(|item| {
                let file = item
                    .file
                    .as_ref()
                    .map_or_else(String::new, |path| path.display().to_string());
                format!("{}  —  {file}:{}", item.key, item.line + 1)
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    state.info = Some(("Riferimenti LaTeX globali".to_string(), body));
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
/// (`_paste_with_indent` di NotePadPQ). Se il cursore è a metà riga, lascia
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
    let leading = |line: &str| line.len() - line.trim_start().len();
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
            let stripped = if line.len() >= min_indent {
                &line[min_indent..]
            } else {
                line.trim_start()
            };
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

/// Diff unificato tra il documento attivo e un file, nel riquadro informazioni.
fn compare_with_file(state: &mut State, path: &Path) {
    let Some(editor) = state.active_editor() else {
        state.status = "Nessun documento attivo".to_string();
        return;
    };
    let left = editor.text().to_string();
    let right = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            state.status = format!("{}: {error}", path.display());
            return;
        }
    };
    let diff = similar::TextDiff::from_lines(&left, &right);
    let body = diff
        .unified_diff()
        .context_radius(3)
        .header(&active_name(state), &path.display().to_string())
        .to_string();
    state.info = Some((
        format!("Confronto con {}", path.display()),
        if body.trim().is_empty() {
            "I due testi sono identici.\n".to_string()
        } else {
            body
        },
    ));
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

fn run_action(state: &mut State, action: Action) -> Task<Msg> {
    state.close_menus();
    if matches!(
        action,
        Action::New
            | Action::NewFromTemplate(_)
            | Action::Open
            | Action::OpenRecent(_)
            | Action::OpenSelectedFile
    ) {
        state.welcome = false;
    }
    match action {
        Action::New => {
            state.model.apply(Command::NewUntitled);
            state.insert_empty_tab();
            state.status = "Nuovo documento".to_string();
        }
        Action::NewFromTemplate(template) => {
            state.model.apply(Command::NewUntitled);
            state.insert_empty_tab();
            if let Some(tab) = state.active()
                && let Some(editor) = state.documents.get_mut(&tab)
            {
                let probe = PathBuf::from(format!("modello.{}", template.extension()));
                editor.set_highlight_mode(HighlightMode::for_path(&probe));
                editor.insert(template.body());
                editor.set_selection(Selection::caret(ByteOffset(0)));
                state
                    .doc_stats
                    .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
                state.model.apply(Command::SetModified {
                    tab,
                    modified: true,
                });
            }
            state.refresh_outline();
            state.status = "Nuovo documento da modello".to_string();
        }
        Action::Open => {
            state.status = "Scegli i file da aprire...".to_string();
            return Task::perform(open_dialog(), Msg::OpenPicked);
        }
        Action::OpenSelectedFile => return open_selected_file(state),
        Action::OpenRecent(path) => {
            if path.is_file() {
                let events = state.model.apply(Command::OpenPaths(vec![path]));
                state.handle_events(events);
            } else {
                state.status = format!("{}: file non trovato, rimosso dai recenti", path.display());
                state.settings.remove_recent(&path);
            }
        }
        Action::ClearRecent => {
            state.settings.clear_recent();
            state.status = "Elenco dei file recenti svuotato".to_string();
        }
        Action::Save => {
            if active_path(state).is_none() {
                return save_as_task(state);
            }
            state.save_active();
            if state.settings.trigger_on_save() {
                return start_build(state);
            }
        }
        Action::SaveAs => {
            if let Some(tab) = state.active() {
                if state.odt_sources.contains_key(&tab) {
                    state.pending_odt_save = Some(tab);
                    return Task::none();
                }
                if state.spreadsheet_sources.contains_key(&tab) {
                    state.pending_spreadsheet_save = Some(tab);
                    return Task::none();
                }
            }
            return save_as_task(state);
        }
        Action::SaveAll => {
            let tabs: Vec<TabId> = state
                .model
                .snapshot()
                .tabs
                .iter()
                .filter(|tab| tab.modified && tab.path.is_some())
                .map(|tab| tab.id)
                .collect();
            for tab in &tabs {
                state.save_tab(*tab);
            }
            let untitled: Vec<TabId> = state
                .model
                .snapshot()
                .tabs
                .iter()
                .filter(|tab| tab.modified && tab.path.is_none())
                .map(|tab| tab.id)
                .collect();
            if let Some(first) = untitled.first().copied() {
                // Come upstream: la prima scheda senza nome va salvata con
                // nome (le altre seguono a un successivo Salva tutto).
                state.status = format!(
                    "Salvati {} documenti; {} senza nome: salvo il primo con nome",
                    tabs.len(),
                    untitled.len()
                );
                let _ = update(state, Msg::Tab(first));
                return save_as_task(state);
            }
            state.status = format!("Salvati {} documenti", tabs.len());
            if state.settings.trigger_on_save() {
                return start_build(state);
            }
        }
        Action::Reload => {
            let modified = state.active().is_some_and(|id| {
                state
                    .model
                    .snapshot()
                    .tabs
                    .iter()
                    .any(|tab| tab.id == id && tab.modified)
            });
            if modified {
                state.confirm_reload = true;
                state.set_editor_keyboard(false);
                return Task::none();
            }
            return reload_active(state);
        }
        Action::DiffSaved => {
            if let Some(path) = active_path(state) {
                compare_with_file(state, &path);
            } else {
                state.status = "Il documento non ha un percorso".to_string();
            }
        }
        Action::FileProperties => file_properties(state),
        Action::CloneDocument => clone_document(state),
        Action::Close => {
            if let Some(tab) = state.active() {
                state.close(Command::CloseTab {
                    tab,
                    unsaved: UnsavedPolicy::Ask,
                });
            }
        }
        Action::CloseOthers => {
            if let Some(keep) = state.active() {
                state.close(Command::CloseOthers {
                    keep,
                    unsaved: UnsavedPolicy::Ask,
                });
            }
        }
        Action::CloseAll => state.close(Command::CloseAll {
            unsaved: UnsavedPolicy::Ask,
        }),
        Action::Quit => {
            if state.has_modified_documents() {
                state.pending_quit = true;
                state.pending_window_close = None;
            } else {
                state.save_workspace();
                state.settings.flush_usage_counts();
                return iced::exit();
            }
        }
        Action::Undo => state.undo_active(false),
        Action::Redo => state.undo_active(true),
        Action::Cut => return state.copy_selection(true),
        Action::Copy => return state.copy_selection(false),
        Action::Paste => {
            // Smart-paste LaTeX upstream: con un'immagine negli appunti si
            // apre la procedura guidata (nome file + \includegraphics).
            let is_latex = state
                .active_editor()
                .is_some_and(|e| e.highlight_mode() == HighlightMode::Latex);
            if is_latex {
                return Task::perform(
                    async {
                        arboard::Clipboard::new()
                            .ok()
                            .and_then(|mut cb| cb.get_image().ok())
                            .map(|img| {
                                (img.width as u32, img.height as u32, img.bytes.into_owned())
                            })
                    },
                    Msg::PasteImage,
                );
            }
            return iced::clipboard::read().map(Msg::Paste);
        }
        Action::SelectAll => {
            if let Some(editor) = state.active_editor_mut() {
                let len = editor.buffer().len_bytes();
                editor.set_selection(Selection {
                    anchor: ByteOffset(0),
                    head: ByteOffset(len),
                });
            }
        }
        Action::SelectNextOccurrence => {
            let changed = state
                .active_editor_mut()
                .is_some_and(|editor| editor.select_next_occurrence());
            if !changed {
                state.status = "Nessuna occorrenza successiva".to_string();
            }
        }
        Action::SelectAllOccurrences => {
            let changed = state
                .active_editor_mut()
                .is_some_and(|editor| editor.select_all_occurrences());
            if !changed {
                state.status = "Nessuna occorrenza da selezionare".to_string();
            }
        }
        Action::AddCursorAbove => {
            let changed = state
                .active_editor_mut()
                .is_some_and(|editor| editor.add_cursor_above());
            if !changed {
                state.status = "Nessuna riga sopra per un cursore".to_string();
            }
        }
        Action::AddCursorBelow => {
            let changed = state
                .active_editor_mut()
                .is_some_and(|editor| editor.add_cursor_below());
            if !changed {
                state.status = "Nessuna riga sotto per un cursore".to_string();
            }
        }
        Action::InsertIncrementalNumbers => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            let mut stats = None;
            {
                let Some(editor) = state.documents.get_mut(&tab) else {
                    return Task::none();
                };
                if !editor.is_read_only() && editor.insert_incremental_numbers() {
                    stats = Some((editor.line_count(), editor.buffer().len_bytes()));
                }
            }
            if let Some(stats) = stats {
                state.doc_stats.insert(tab, stats);
                state.model.apply(Command::SetModified {
                    tab,
                    modified: true,
                });
                state.status = "Numeri incrementali inseriti".to_string();
                if state.panels.left_open && state.panels.left_tab == 1 {
                    state.refresh_outline();
                }
                if state.panels.right_open {
                    state.refresh_markdown();
                }
            } else {
                state.status = "Servono almeno due cursori".to_string();
            }
        }
        Action::RemoveExtraCursors => {
            let changed = state
                .active_editor_mut()
                .is_some_and(|editor| editor.clear_extra_selections());
            if changed {
                state.status = "Cursori extra rimossi".to_string();
            }
        }
        Action::DeleteSelection => {
            state.edit_with(textops::delete_forward);
        }
        Action::Lines(op) => {
            let tab_width = state.active_tab_width();
            state.edit_with(|text, sel| textops::line_op(text, sel, op, tab_width));
        }
        Action::SortLinesDialog => {
            state.sort_dialog = true;
            state.sort_choice = SortChoice::default();
            state.set_editor_keyboard(false);
        }
        Action::RemoveEveryNthDialog => {
            state.prompt = Some(Prompt {
                title: "Rimuovi ogni N-esima riga".to_string(),
                hint: "N (2–100): toglie la N-esima, 2N-esima, … riga".to_string(),
                value: "2".to_string(),
                kind: PromptKind::RemoveEveryNth,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Action::Case(case) => {
            state.edit_with(|text, sel| textops::change_case(text, sel, case));
        }
        Action::Markup(style) => {
            let mode = state
                .active_editor()
                .map_or(HighlightMode::Plain, Editor::highlight_mode);
            match style.delimiters(mode) {
                Some((before, after)) => {
                    state.edit_with(|text, sel| Some(textops::wrap(text, sel, before, after)));
                }
                None => {
                    state.status =
                        "Grassetto/corsivo/barrato: disponibile in Markdown e LaTeX".to_string();
                }
            }
        }
        Action::AlignTable => {
            apply_text_transform(state, "Tabella allineata", tools::align_table);
        }
        Action::ConvertTableMarkdown => {
            apply_text_transform(
                state,
                "Tabella convertita in Markdown",
                tools::table_to_markdown,
            );
        }
        Action::ConvertTableLatex => {
            apply_text_transform(state, "Tabella convertita in LaTeX", tools::table_to_latex);
        }
        Action::ColumnEditor => {
            state.prompt = Some(Prompt {
                title: "Editor a colonne".to_string(),
                hint: "Colonna e testo: «3,abc» (1-based)".to_string(),
                value: "1,".to_string(),
                kind: PromptKind::ColumnEditor,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Action::WrapLines => {
            state.prompt = Some(Prompt {
                title: "A capo righe/blocco".to_string(),
                hint: "Larghezza colonne (20–500)".to_string(),
                value: "80".to_string(),
                kind: PromptKind::WrapLines,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Action::SmartIndent => {
            let unit = if state.active_use_tabs() {
                "\t".to_string()
            } else {
                " ".repeat(state.active_tab_width())
            };
            let mut changed = false;
            state.edit_with(|text, sel| {
                let edit = textops::smart_indent(text, sel, &unit);
                changed = edit.is_some();
                edit
            });
            state.status = if changed {
                "Rientro intelligente applicato".to_string()
            } else {
                "Rientro intelligente: nessuna modifica".to_string()
            };
        }
        Action::FormatDocument => {
            let detected = state
                .active_editor()
                .map(|editor| textops::detect_document_format(editor.text()));
            match detected {
                Some(Some(_)) => {
                    // JSON/XML: formattazione interna come upstream.
                    let mut message = String::new();
                    state.edit_with(|text, _| match textops::format_document(text) {
                        Ok(edit) => Some(edit),
                        Err(error) => {
                            message = error;
                            None
                        }
                    });
                    state.status = if message.is_empty() {
                        "Documento formattato".to_string()
                    } else {
                        message
                    };
                }
                Some(None) => {
                    // Altri linguaggi: formatter esterno omonimo dal plugin
                    // (rustfmt, black, gofmt, prettier, latexindent, …).
                    let mode = state
                        .active_editor()
                        .map_or(HighlightMode::Plain, Editor::highlight_mode);
                    let path = active_path(state).unwrap_or_default();
                    match formatter_command_for(&mode, &path) {
                        Some(command) => {
                            return run_plugin_message(
                                state,
                                "oxipad.formatter".to_string(),
                                command.to_string(),
                                None,
                            );
                        }
                        None => {
                            state.status = "Formatta documento: supporta JSON e XML; per \
                                             gli altri linguaggi usa il plugin di formattazione"
                                .to_string();
                        }
                    }
                }
                None => state.status = "Nessun documento attivo".to_string(),
            }
        }
        Action::WrapEnvironment => {
            state.prompt = Some(Prompt {
                title: "Avvolgi in ambiente".to_string(),
                hint: "Nome ambiente (es. itemize, center, div)".to_string(),
                value: "itemize".to_string(),
                kind: PromptKind::WrapEnvironment,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Action::InsertLineBreak => {
            // Rispetta il fine riga del documento, come Invio nell'editor:
            // su un file CRLF non deve nascere una riga LF mista.
            state.edit_with(|text, sel| {
                let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
                Some(textops::insert(text, sel, eol, None))
            });
        }
        Action::CommentLines | Action::UncommentLines => {
            let prefix = state
                .active_editor()
                .and_then(|editor| menu::comment_prefix(editor.highlight_mode()));
            match prefix {
                Some(prefix) => {
                    let uncomment = matches!(action, Action::UncommentLines);
                    state.edit_with(|text, sel| {
                        textops::comment_lines(text, sel, prefix, uncomment)
                    });
                }
                None => state.status = "Nessun commento di riga per questo linguaggio".to_string(),
            }
        }
        Action::ToggleComment => {
            let prefix = state
                .active_editor()
                .and_then(|editor| menu::comment_prefix(editor.highlight_mode()));
            match prefix {
                Some(prefix) => {
                    state.edit_with(|text, sel| textops::toggle_comment(text, sel, prefix));
                }
                None => state.status = "Nessun commento di riga per questo linguaggio".to_string(),
            }
        }
        Action::InsertDateTime => {
            // Stesso default di NotePadPQ (`action_insert_date`): secondi
            // inclusi e cursore subito dopo il testo inserito.
            let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
            state.edit_with(|text, sel| Some(textops::insert(text, sel, &now, None)));
        }
        Action::Wrap(before, after) => {
            state.edit_with(|text, sel| Some(textops::wrap(text, sel, before, after)));
        }
        Action::Insert(inserted) => {
            state.edit_with(|text, sel| Some(textops::insert(text, sel, inserted, None)));
        }
        Action::InsertCaret(inserted, at) => {
            state.edit_with(|text, sel| Some(textops::insert(text, sel, inserted, Some(at))));
        }
        Action::Env(name, options) => {
            state.edit_with(|text, sel| Some(textops::insert_env(text, sel, name, options)));
        }
        Action::MagicComment(line) => {
            state.edit_with(|_, sel| Some(textops::insert_at_top(sel, line)));
        }
        Action::SurroundEnv(name) => {
            // NotePadPQ `surround_selection`: senza selezione, la riga corrente.
            state.edit_with(|text, sel| {
                let (mut a, mut b) = (sel.0.min(sel.1), sel.0.max(sel.1));
                if a == b {
                    a = text[..a].rfind('\n').map_or(0, |i| i + 1);
                    b = text[a..].find('\n').map_or(text.len(), |i| a + i);
                }
                let wrapped = oxi_latex::structure::wrap_with_environment(&text[a..b], name, "");
                let end = a + wrapped.len();
                Some(textops::Edit {
                    start: a,
                    end: b,
                    text: wrapped,
                    selection: (end, end),
                })
            });
        }
        Action::ToggleMath => {
            let mut found = true;
            state.edit_with(|text, sel| {
                let (line, column) = textops::byte_to_char_position(text, sel.1);
                let Some(edit) = oxi_latex::structure::toggle_math_delimiters(text, line, column)
                else {
                    found = false;
                    return None;
                };
                let start =
                    textops::char_position_to_byte(text, edit.start_line, edit.start_column);
                let end = textops::char_position_to_byte(text, edit.end_line, edit.end_column);
                let caret = (start + edit.replacement.len()).min(start + edit.replacement.len());
                Some(textops::Edit {
                    start,
                    end,
                    text: edit.replacement,
                    selection: (caret, caret),
                })
            });
            if !found {
                state.status = "Nessun delimitatore matematico sotto il cursore.".to_string();
            }
        }
        Action::PromoteSection | Action::DemoteSection => {
            let delta = if action == Action::PromoteSection {
                -1
            } else {
                1
            };
            let mut possible = true;
            state.edit_with(|text, sel| {
                let (line, _) = textops::byte_to_char_position(text, sel.1);
                let edits = oxi_latex::structure::section_shift_edits(text, line, delta);
                if edits.is_empty() {
                    possible = false;
                    return None;
                }
                // Tutte le modifiche in un solo passo di annullamento.
                let spans: Vec<(usize, usize, String)> = edits
                    .iter()
                    .map(|e| {
                        (
                            textops::char_position_to_byte(text, e.line, e.start_column),
                            textops::char_position_to_byte(text, e.line, e.end_column),
                            e.replacement.clone(),
                        )
                    })
                    .collect();
                let first = spans.iter().map(|s| s.0).min()?;
                let last = spans.iter().map(|s| s.1).max()?;
                let mut sorted = spans.clone();
                sorted.sort_by_key(|s| s.0);
                let mut out = String::new();
                let mut cursor = first;
                let mut caret = first;
                let last_edit = edits.last().map(|e| (e.line, e.start_column));
                for (start, end, replacement) in &sorted {
                    out.push_str(&text[cursor..*start]);
                    if last_edit.map(|(l, c)| textops::char_position_to_byte(text, l, c))
                        == Some(*start)
                    {
                        caret = first + out.len();
                    }
                    out.push_str(replacement);
                    cursor = *end;
                }
                out.push_str(&text[cursor..last]);
                Some(textops::Edit {
                    start: first,
                    end: last,
                    text: out,
                    selection: (caret, caret),
                })
            });
            if !possible {
                state.status = "Impossibile spostare la sezione.".to_string();
            }
        }
        Action::RefLabel(next) => {
            let mut any = true;
            state.edit_with(|text, sel| {
                let edit = textops::ref_to_label(text, sel, next);
                any = edit.is_some();
                edit
            });
            if !any {
                state.status = "Nessuna \\label nel documento".to_string();
            }
        }
        Action::InsertImage => {
            return Task::perform(image_dialog(active_path(state)), Msg::ImagePicked);
        }
        Action::BibFormat | Action::BibSort(_) => {
            let mut changed = true;
            state.edit_with(|text, _| {
                let result = match action {
                    Action::BibSort(by) => oxi_bibtex::format::sort_bibtex(text, by),
                    _ => oxi_bibtex::format::format_bibtex(text, "  ", true, true),
                };
                changed = result != text;
                changed.then_some(textops::Edit {
                    start: 0,
                    end: text.len(),
                    text: result,
                    selection: (0, 0),
                })
            });
            state.status = match (action, changed) {
                (_, false) => "Il file BibTeX non necessita di modifiche.".to_string(),
                (Action::BibSort(_), true) => "File BibTeX ordinato.".to_string(),
                _ => "File BibTeX formattato.".to_string(),
            };
        }
        Action::BibDuplicates => {
            if let Some(editor) = state.active_editor() {
                let duplicates = oxi_bibtex::format::find_duplicate_keys(editor.text());
                state.info = Some((
                    "Chiavi BibTeX duplicate".to_string(),
                    if duplicates.is_empty() {
                        "Nessuna chiave duplicata.".to_string()
                    } else {
                        duplicates
                            .iter()
                            .map(|(key, count)| format!("{key}: {count} volte"))
                            .collect::<Vec<_>>()
                            .join("\n")
                    },
                ));
            }
        }
        Action::ChooseCitation => choose_citation(state),
        Action::BibWizard => {
            let items = latex_tools::BIB_TYPES
                .iter()
                .map(|entry| format!("@{} — {}", entry.kind, entry.label))
                .collect();
            state.chooser = Some(Chooser {
                title: "BibTeX Wizard".to_string(),
                items,
                kind: ChooserKind::BibWizard,
                data: Vec::new(),
            });
            state.set_editor_keyboard(false);
        }
        Action::BibImport => {
            state.status = "Scegli il file BibTeX da importare...".to_string();
            return Task::perform(open_dialog(), |paths| {
                Msg::BibImportPicked(paths.into_iter().next())
            });
        }
        Action::Table(op) => {
            if op == latex_tools::TableOp::Dialog {
                return open_table_dialog(state);
            }
            let mut error = None;
            let mut applied = false;
            state.edit_with(|text, sel| match latex_tools::table_edit(text, sel.1, op) {
                Ok(edit) => {
                    applied = true;
                    Some(textops::Edit {
                        start: edit.start,
                        end: edit.end,
                        text: edit.text,
                        selection: edit.selection,
                    })
                }
                Err(message) => {
                    error = Some(message);
                    None
                }
            });
            state.status = error.unwrap_or_else(|| {
                if applied {
                    format!("Tabella: {}", op.label())
                } else {
                    "Modifica non applicata".to_string()
                }
            });
        }
        Action::LatexWizard => {
            let items = latex_tools::WIZARD_TEMPLATES
                .iter()
                .map(|(label, _, _)| (*label).to_string())
                .collect();
            state.chooser = Some(Chooser {
                title: "Assistente LaTeX".to_string(),
                items,
                kind: ChooserKind::LatexWizard,
                data: Vec::new(),
            });
            state.set_editor_keyboard(false);
        }
        Action::SymbolPalette => {
            let items = latex_tools::SYMBOLS
                .iter()
                .map(|(category, command)| format!("{category:<12} {command}"))
                .collect();
            state.chooser = Some(Chooser {
                title: "Palette simboli LaTeX".to_string(),
                items,
                kind: ChooserKind::Symbols,
                data: Vec::new(),
            });
            state.set_editor_keyboard(false);
        }
        Action::ProjectDashboard => project_dashboard(state),
        Action::BuildRecipes => {
            let Some(path) = active_path(state) else {
                state.status = "Nessun documento attivo".to_string();
                return Task::none();
            };
            let project = project_profiles(&path);
            let names: Vec<String> = state
                .profile_store
                .entries(&project)
                .iter()
                .map(|entry| entry.profile.name.clone())
                .collect();
            if names.is_empty() {
                state.status = "Nessun profilo disponibile per questo documento".to_string();
                return Task::none();
            }
            state.chooser = Some(Chooser {
                title: "Ricette di compilazione".to_string(),
                items: names,
                kind: ChooserKind::Recipe,
                data: Vec::new(),
            });
            state.set_editor_keyboard(false);
        }
        Action::Toolchain => {
            state.info = Some((
                "Verifica toolchain".to_string(),
                latex_tools::toolchain_report(),
            ));
            state.status = "Toolchain LaTeX verificata".to_string();
        }
        Action::ExternalTools => {
            if !latex_tools::any_external_tool() {
                state.status = "Nessuno strumento LaTeX esterno installato".to_string();
                state.info = Some((
                    "Strumenti LaTeX esterni".to_string(),
                    "Nessuno tra chktex, lacheck, latexindent e tex-fmt è installato.\n\
                     Installa TeX Live (o il pacchetto che li contiene) e riprova."
                        .to_string(),
                ));
                return Task::none();
            }
            let items = latex_tools::EXTERNAL_TOOLS
                .iter()
                .map(|(tool, description)| {
                    let available = std::process::Command::new(tool)
                        .arg("--version")
                        .output()
                        .is_ok();
                    let state = if available { "installato" } else { "mancante" };
                    format!("{description}  [{state}]")
                })
                .collect();
            state.chooser = Some(Chooser {
                title: "Strumenti LaTeX esterni".to_string(),
                items,
                kind: ChooserKind::ExternalTools,
                data: Vec::new(),
            });
            state.set_editor_keyboard(false);
        }
        Action::ToggleChktexOnSave => {
            let enabled = state.settings.toggle_chktex_on_save();
            state.status = format!(
                "ChkTeX automatico al salvataggio: {}",
                if enabled { "attivo" } else { "disattivo" }
            );
        }
        Action::RunAux(tool) => run_auxiliary_tool(state, tool),
        Action::CopyPath | Action::CopyName => {
            if let Some(path) = active_path(state) {
                let value = if action == Action::CopyPath {
                    path.display().to_string()
                } else {
                    path.file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default()
                };
                state.remember_clipboard(&value);
                state.status = format!("Copiato: {value}");
                return iced::clipboard::write(value);
            }
        }
        Action::ClipboardHistory => {
            state.panels.bottom_open = true;
            state.panels.bottom_tab = 3;
            // Semina anche da ciò che è stato copiato fuori dall'app
            // (la cronologia interna da sola sembrava "non fare nulla").
            return iced::clipboard::read().map(Msg::ClipboardSeed);
        }
        Action::Preferences => state.settings_open = true,
        Action::OpenSettingsFile => {
            let path = state.settings.path().to_path_buf();
            if state.open_path_at(path.clone(), 1, 1) {
                state.status = format!("Impostazioni: {}", path.display());
            } else {
                state.status = format!("Impossibile aprire {}", path.display());
            }
        }
        Action::ToolsMacroRecord => {
            state.macro_recording = true;
            state.macro_steps.clear();
            state.status = "Registrazione macro avviata".to_string();
        }
        Action::ToolsMacroStop => {
            state.macro_recording = false;
            let count = state.macro_steps.len();
            state.status = format!("Registrazione fermata: {count} passi");
        }
        Action::ToolsMacroPlay => replay_macro(state, 1),
        Action::ToolsMacroPlayN => {
            state.prompt = Some(Prompt {
                title: "Esegui macro N volte".to_string(),
                hint: "Numero di ripetizioni (1–100)".to_string(),
                value: "2".to_string(),
                kind: PromptKind::PlayMacroN,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Action::ToolsMacroSave => save_macro(state),
        Action::ToolsMacroLoad => load_macro(state),
        Action::ToolsSessionManager => {
            let mut items = vec![
                "Salva sessione corrente…".to_string(),
                "Elimina sessione…".to_string(),
            ];
            items.extend(session_files().iter().map(|path| session_name(path)));
            state.chooser = Some(Chooser {
                title: "Sessioni nominate".to_string(),
                items,
                kind: ChooserKind::Sessions,
                data: Vec::new(),
            });
            state.set_editor_keyboard(false);
        }
        Action::ToolsCompareFiles => {
            state.status = "Scegli il file da confrontare...".to_string();
            return Task::perform(open_dialog(), |paths| {
                Msg::ComparePicked(paths.into_iter().next())
            });
        }
        Action::ToolsColorPicker => {
            state.color_picker = Some(ColorPickerState {
                input: "#308CC6".to_string(),
            });
            state.set_editor_keyboard(false);
            return operation::focus(COLOR_INPUT);
        }
        Action::ToolsRegexTester => {
            let pattern = state.find_query.clone();
            let report = regex_tester_report(state, &pattern);
            state.regex_tester = Some(RegexTesterState { pattern, report });
            state.set_editor_keyboard(false);
            return operation::focus(REGEX_TESTER_INPUT);
        }
        Action::ToolsNumberConverter => {
            let initial = current_text_or_selection(state).0.trim().to_string();
            state.prompt = Some(Prompt {
                title: "Convertitore numerico".to_string(),
                hint: "Numero decimale, 0x…, 0o… o 0b…".to_string(),
                value: initial,
                kind: PromptKind::NumberConverter,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Action::ToolsColumnStats => {
            let (sample, selected) = current_text_or_selection(state);
            let report = tools::column_stats(&sample);
            let scope = if selected { "selezione" } else { "documento" };
            state.info = Some((format!("Statistiche ({scope})"), report));
        }
        Action::ToolsLoremIpsum => {
            state.prompt = Some(Prompt {
                title: "Genera testo segnaposto".to_string(),
                hint: "Numero di paragrafi (1–20)".to_string(),
                value: "3".to_string(),
                kind: PromptKind::LoremIpsum,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Action::ToolsTextConverter => {
            state.chooser = Some(Chooser {
                title: "Converti testo".to_string(),
                items: tools::CONVERSIONS
                    .iter()
                    .map(|(label, _)| (*label).to_string())
                    .collect(),
                kind: ChooserKind::TextConvert,
                data: Vec::new(),
            });
            state.set_editor_keyboard(false);
        }
        Action::ToolsShortcutEditor => {
            let menus = state.menus();
            let mut targets = Vec::new();
            let mut items = Vec::new();
            for (path, entry) in menu::leaves(&menus) {
                if let Entry::Item { shortcut, .. } = entry
                    && !shortcut.is_empty()
                {
                    items.push(format!("{shortcut:<18} {path}"));
                    targets.push((path, shortcut.to_string()));
                }
            }
            state.shortcut_targets = targets;
            state.chooser = Some(Chooser {
                title: "Editor scorciatoie: scegli la voce".to_string(),
                items,
                kind: ChooserKind::Shortcuts,
                data: Vec::new(),
            });
            state.set_editor_keyboard(false);
        }
        Action::ToolsReloadConfig => {
            state.settings = AppSettings::load_from(
                state.settings.path().to_path_buf(),
                paths::legacy_settings_path(),
            );
            state.apply_settings();
            state.status = format!(
                "Configurazione ricaricata da {}",
                state.settings.path().display()
            );
        }
        Action::ToolsOpenTerminal => {
            let external = state.settings.terminal_cmd();
            if !external.is_empty()
                && let Some(dir) = active_path(state)
                    .and_then(|path| path.parent().map(std::path::Path::to_path_buf))
            {
                let command = external.replace("{DIR}", &dir.display().to_string());
                state.terminal_dir = Some(dir.clone());
                state.status = format!("Terminale esterno: {command}");
                return Task::perform(
                    async move {
                        let mut parts = command.split_whitespace();
                        let program = parts.next().unwrap_or_default().to_string();
                        let args: Vec<String> = parts.map(str::to_string).collect();
                        std::process::Command::new(&program)
                            .args(&args)
                            .current_dir(&dir)
                            .spawn()
                            .map_err(|error| error.to_string())
                            .map(|_| ())
                    },
                    Msg::ExternalTerminalDone,
                );
            }
            state.terminal_dir =
                active_path(state).and_then(|path| path.parent().map(std::path::Path::to_path_buf));
            state.panels.bottom_open = true;
            state.panels.bottom_tab = 1;
            state.set_editor_keyboard(true);
            state.status = active_path(state)
                .and_then(|path| path.parent().map(std::path::Path::to_path_buf))
                .map_or_else(
                    || "Terminale aperto".to_string(),
                    |dir| format!("Terminale in {}", dir.display()),
                );
        }
        Action::Find | Action::Replace => {
            let selected = state
                .active_editor()
                .map(|editor| editor.selected_text().to_string())
                .filter(|text| !text.is_empty() && !text.contains('\n'));
            state.find_open = true;
            state.replace_open = action == Action::Replace;
            if let Some(selected) = selected {
                state.find_query = selected;
            }
            refresh_find(state);
            state.set_editor_keyboard(false);
            return operation::focus(FIND_INPUT);
        }
        Action::FindNext | Action::FindPrevious => {
            if state.find_query.is_empty() {
                return run_action(state, Action::Find);
            }
            if state.find_matches.is_empty() || !find_matches_are_current(state) {
                refresh_find_from_cursor(state, action == Action::FindNext);
            }
            if state.find_matches.is_empty() {
                state.status = format!("«{}» non trovato", state.find_query);
            } else {
                find_step(state, action == Action::FindNext);
            }
        }
        Action::FindInFiles | Action::ReplaceInFiles => {
            state.panels.left_open = true;
            state.panels.left_tab = 3;
            state.search_replace_open = action == Action::ReplaceInFiles;
            state.set_editor_keyboard(false);
            return operation::focus(SEARCH_INPUT);
        }
        Action::GotoAnything => {
            state.goto_anything_open = true;
            state.goto_anything_query.clear();
            state.goto_anything_selection = 0;
            let targets = goto_targets(state);
            state.goto_anything_all = targets;
            state.set_editor_keyboard(false);
            return operation::focus(GOTO_ANYTHING_INPUT);
        }
        Action::GotoLine => {
            state.goto_open = true;
            state.goto_query.clear();
            state.set_editor_keyboard(false);
            return operation::focus(GOTO_INPUT);
        }
        Action::ToggleBookmark => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            let Some(line) = state
                .active_editor()
                .map(|editor| editor.cursor_position().0)
            else {
                return Task::none();
            };
            let marks = state.bookmarks.entry(tab).or_default();
            if !marks.remove(&line) {
                marks.insert(line);
            }
            let added = marks.contains(&line);
            state.status = format!(
                "Segnalibro riga {}: {}",
                line + 1,
                if added { "aggiunto" } else { "rimosso" }
            );
        }
        Action::NextBookmark => {
            goto_bookmark(state, true);
        }
        Action::PreviousBookmark => {
            goto_bookmark(state, false);
        }
        Action::ClearBookmarks => {
            if let Some(tab) = state.active() {
                state.bookmarks.remove(&tab);
                state.status = "Segnalibri rimossi".to_string();
            }
        }
        Action::MarkWithColor(color) => {
            let Some(editor) = state.active_editor_mut() else {
                return Task::none();
            };
            if editor.selection().is_empty() {
                let count = editor.mark_word_at_cursor(color);
                state.status = format!("Colore {color}: {count} occorrenze evidenziate");
            } else if editor.mark_selection(color) {
                state.status = format!("Marcato con colore {color}");
            } else {
                state.status = format!("Marchio colore {color} rimosso");
            }
        }
        Action::ClearMarks => {
            if let Some(editor) = state.active_editor_mut() {
                editor.clear_marks();
            }
            state.status = "Marchi rimossi".to_string();
        }
        Action::OpenContainingFolder => match active_path(state) {
            Some(path) => state.status = open_containing_folder(&path),
            None => state.status = "Nessun documento attivo".to_string(),
        },
        Action::PinRecentToggle => match active_path(state) {
            Some(path) => {
                let pinned = state.settings.toggle_pinned(&path);
                state.status = format!(
                    "{}: {}",
                    if pinned {
                        "Fissato nei recenti"
                    } else {
                        "Rimosso dai fissati"
                    },
                    path.display()
                );
            }
            None => state.status = "Nessun documento attivo".to_string(),
        },
        Action::Palette => {
            state.palette_open = true;
            state.palette_query.clear();
            state.palette_selection = 0;
            state.set_editor_keyboard(false);
            return Task::batch([
                operation::focus(PALETTE_INPUT),
                operation::scroll_to(
                    PALETTE_LIST,
                    iced::widget::scrollable::AbsoluteOffset {
                        x: Some(0.0),
                        y: Some(0.0),
                    },
                ),
            ]);
        }
        Action::ToggleToolbar => return update(state, Msg::SettingToggle(SettingKind::Toolbar)),
        Action::CustomizeToolbar => {
            state.customize_toolbar_open = true;
            state.set_editor_keyboard(false);
            state.status = "Personalizza barra degli strumenti".to_string();
        }
        Action::ToggleQuickSearch => {
            state.settings.toggle_quick_search();
            state.status = on_off("Barra di ricerca rapida", state.settings.quick_search());
            if state.settings.quick_search() && state.settings.toolbar() {
                // Il campo di ricerca rapida prende il fuoco: senza questo
                // anche l'editor riceveva i tasti digitati e li inseriva nel
                // documento. Un clic nell'editor riattiva la tastiera.
                state.set_editor_keyboard(false);
                return operation::focus(QUICK_SEARCH_INPUT);
            }
            if !state.settings.quick_search() {
                state.set_editor_keyboard(true);
            }
        }
        Action::ToggleLangToolbar => {
            state.settings.toggle_lang_toolbar();
            state.status = on_off("Barra LaTeX/Markdown", state.settings.lang_toolbar());
        }
        Action::ToggleStatusbar => {
            return update(state, Msg::SettingToggle(SettingKind::Statusbar));
        }
        Action::ToggleLineNumbers => {
            return update(state, Msg::SettingToggle(SettingKind::LineNumbers));
        }
        Action::ToggleBreadcrumbs => {
            let value = state.settings.toggle_breadcrumbs();
            state.status = on_off("Barra di navigazione", value);
        }
        Action::TogglePanelZoom => {
            state.panel_zoom = !state.panel_zoom;
            state.status = on_off("Pannello ingrandito", state.panel_zoom);
        }
        Action::ToggleFoldMargin => {
            state.settings.toggle_fold_margin();
            state.apply_settings();
            state.status = on_off("Margine di piegatura", state.settings.show_fold_margin());
        }
        Action::ToggleWordWrap => return update(state, Msg::SettingToggle(SettingKind::WordWrap)),
        Action::ToggleMinimap => return update(state, Msg::SettingToggle(SettingKind::Minimap)),
        Action::ToggleMinimapHover => {
            state.settings.toggle_minimap_hover_preview();
            state.status = on_off(
                "Anteprima minimappa",
                state.settings.minimap_hover_preview(),
            );
        }
        Action::ToggleShowWhitespace => {
            state.settings.toggle_show_whitespace();
            state.apply_settings();
            state.status = on_off(
                "Spazi e tabulazioni visibili",
                state.settings.show_whitespace(),
            );
        }
        Action::ToggleShowEol => {
            state.settings.toggle_show_eol();
            state.apply_settings();
            state.status = on_off("Fine riga visibile", state.settings.show_eol());
        }
        Action::ToggleTypewriterMode => {
            state.settings.toggle_typewriter_mode();
            state.apply_settings();
            state.status = on_off(
                "Modalità macchina da scrivere",
                state.settings.typewriter_mode(),
            );
        }
        Action::ToggleFocusMode => {
            state.focus_mode = !state.focus_mode;
            state.settings.set_focus_mode(state.focus_mode);
            state.status = on_off("Modalità senza distrazioni", state.focus_mode);
        }
        Action::ToggleGitGutter => {
            state.settings.toggle_git_gutter();
            state.apply_settings();
            state.git_cache.clear();
            state.ensure_git();
            state.status = on_off("Variazioni Git nel margine", state.settings.git_gutter());
            // Accendere la vista senza mostrare lo stato del repository
            // sembrava "non succedere nulla": apri il resoconto porcelain.
            if state.settings.git_gutter()
                && let Some(path) = active_path(state)
            {
                state.info = Some(("Stato Git".to_string(), gitview::status_report(&path)));
            }
        }
        Action::ToggleGitBlame => {
            state.settings.toggle_git_blame_inline();
            state.apply_settings();
            state.git_cache.clear();
            state.ensure_git();
            state.status = on_off("Git Blame per riga", state.settings.git_blame_inline());
            if state.settings.git_blame_inline()
                && let Some(path) = active_path(state)
            {
                state.info = Some(("Stato Git".to_string(), gitview::status_report(&path)));
            }
        }
        Action::ToggleTheme => return update(state, Msg::SettingToggle(SettingKind::Theme)),
        Action::ZoomIn | Action::ZoomOut | Action::ZoomReset => {
            if let Some(split) = &mut state.split {
                let panel = split.active_panel;
                let size = split.zoom[panel];
                split.zoom[panel] = match action {
                    Action::ZoomIn => (size + 1).min(48),
                    Action::ZoomOut => (size - 1).max(8),
                    _ => 11,
                };
                if split.sync_zoom {
                    let zoom = split.zoom[panel];
                    split.zoom[1 - panel] = zoom;
                }
                state.apply_split_zoom(0);
                state.apply_split_zoom(1);
                let size = state.split.as_ref().map_or(size, |split| split.zoom[panel]);
                state.status = format!("Dimensione carattere pannello: {size}");
                return Task::none();
            }
            let size = state.settings.font_size();
            match action {
                Action::ZoomIn => state.settings.set_font_size(size + 1),
                Action::ZoomOut => state.settings.set_font_size(size - 1),
                _ => state.settings.reset_font_size(),
            };
            state.apply_settings();
            state.status = format!("Dimensione carattere: {}", state.settings.font_size());
        }
        Action::SplitSideBySide => {
            state.open_split(SplitOrientation::SideBySide);
        }
        Action::SplitTopBottom => {
            state.open_split(SplitOrientation::TopBottom);
        }
        Action::RotateSplit => {
            state.rotate_split();
        }
        Action::MoveTabToOtherPanel => {
            state.move_tab_to_other_panel();
        }
        Action::ToggleSyncCursor => state.toggle_split_cursor_sync(),
        Action::ToggleSyncZoom => state.toggle_split_zoom_sync(),
        Action::CloseSplitView => {
            state.close_split_view();
        }
        Action::ClosePanel => {
            state.close_active_panel();
        }
        Action::ToggleLeftPanel => return update(state, Msg::ToggleLeftPanel),
        Action::LeftPanel(index) => {
            // Click su una scheda non attiva (o nascosta): la mostra e la
            // attiva. Click sulla scheda già attiva e visibile: la nasconde.
            // Almeno una scheda resta visibile.
            let visible = state.settings.visible_left_indices();
            let label = menu::LEFT_TABS[index];
            let already_shown = visible.contains(&index)
                && state.panels.left_open
                && state.panels.left_tab == index;
            if already_shown {
                if visible.len() <= 1 {
                    state.status = "Almeno un pannello deve restare visibile".to_string();
                } else {
                    state.settings.toggle_left_panel(index);
                    if let Some(first) = state.settings.visible_left_indices().first() {
                        state.panels.left_tab = *first;
                    }
                    state.status = format!("Pannello nascosto: {label}");
                }
            } else {
                if !visible.contains(&index) {
                    state.settings.toggle_left_panel(index);
                }
                state.panels.left_open = true;
                state.panels.left_tab = index;
                state.status = format!("Pannello: {label}");
                if index == 1
                    && let Some(tab) = state.active()
                {
                    state.outline_cache.remove(&tab);
                    state.refresh_outline();
                }
                if index == 6 {
                    return update(state, Msg::GitRefresh);
                }
            }
        }
        Action::ToggleLeftPanelSide => {
            let right = !state.settings.left_panel_on_right();
            state.settings.set_left_panel_side(right);
            state.status = if right {
                "Pannello laterale a destra".to_string()
            } else {
                "Pannello laterale a sinistra".to_string()
            };
        }
        Action::SetPreviewPosition(position) => {
            state.settings.set_preview_position(position.key());
            state.status = format!("Anteprima: {}", position.label().to_lowercase());
        }
        Action::ToggleBottomPanel => return update(state, Msg::ToggleBottomPanel),
        Action::BottomPanel(index) => return update(state, Msg::BottomTab(index)),
        Action::ToggleRightPanel => return update(state, Msg::ToggleRightPanel),
        Action::ToggleProjectManager => {
            if state.panels.left_open && state.panels.left_tab == 4 {
                state.panels.left_open = false;
                state.status = "Project Manager nascosto".to_string();
            } else {
                state.focus_mode = false;
                state.settings.set_focus_mode(false);
                state.panels.left_open = true;
                state.panels.left_tab = 4;
                state.status = format!("Project Manager: {} file", state.project_files().len());
            }
        }
        Action::FindOpenDocuments => {
            state.prompt = Some(Prompt {
                title: "Cerca nei documenti aperti".to_string(),
                hint: "Testo da cercare in tutti i documenti aperti".to_string(),
                value: state.find_query.clone(),
                kind: PromptKind::FindOpenDocuments,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Action::GotoMatch => goto_matching(state),
        Action::TogglePlainTextMode => {
            let path = active_path(state);
            if let Some(tab) = state.active()
                && let Some(editor) = state.documents.get_mut(&tab)
            {
                let mode = if editor.highlight_mode() == HighlightMode::Plain {
                    path.map_or(HighlightMode::Latex, |path| HighlightMode::for_path(&path))
                } else {
                    HighlightMode::Plain
                };
                editor.set_highlight_mode(mode);
                state.status = format!("Linguaggio: {}", menu::language_label(mode));
            }
        }
        Action::CharacterPanel => {
            // Checkable upstream: un secondo click chiude il pannello.
            if state
                .info
                .as_ref()
                .is_some_and(|(title, _)| title == "Pannello caratteri")
            {
                state.info = None;
            } else if let Some(editor) = state.active_editor() {
                let (line, column) = editor.cursor_position();
                let text = editor.text();
                let at = editor.cursor().0 as usize;
                let ch = text[at..]
                    .chars()
                    .next()
                    .or_else(|| text[..at].chars().next_back());
                let body = match ch {
                    Some(c) => {
                        let bytes = c.to_string().into_bytes();
                        let hex = bytes
                            .iter()
                            .map(|byte| format!("{byte:02X}"))
                            .collect::<Vec<_>>()
                            .join(" ");
                        format!(
                            "Carattere: {:?}\nCode point: U+{:04X}\nDecimale: {}\nUTF-8: {hex}\nRiga: {}\nColonna: {}",
                            c,
                            u32::from(c),
                            u32::from(c),
                            line + 1,
                            column + 1
                        )
                    }
                    None => "Nessun carattere al cursore.".to_string(),
                };
                state.info = Some(("Pannello caratteri".to_string(), body));
            }
        }
        Action::GlobalLatexReferences => latex_global_references(state),
        Action::LatexRefCheck => {
            state.open_refcheck();
            state.set_editor_keyboard(false);
            return Task::none();
        }
        Action::SetLanguage(mode) => {
            if let Some(editor) = state.active_editor_mut() {
                editor.set_highlight_mode(mode);
                state.status = format!("Linguaggio: {}", menu::language_label(mode));
                state.refresh_outline();
            }
        }
        Action::SetLanguageAuto => {
            let mode = active_path(state)
                .map_or(HighlightMode::Plain, |path| HighlightMode::for_path(&path));
            if let Some(editor) = state.active_editor_mut() {
                editor.set_highlight_mode(mode);
                state.status = format!("Linguaggio: {} (automatico)", menu::language_label(mode));
                state.refresh_outline();
            }
        }
        Action::NextLanguage => cycle_highlight(state),
        Action::ToggleReadOnly => {
            if let Some(editor) = state.active_editor_mut() {
                let value = !editor.is_read_only();
                editor.set_read_only(value);
                state.status = if value {
                    "Documento in sola lettura".to_string()
                } else {
                    "Documento modificabile".to_string()
                };
            }
        }
        Action::ToggleAutoIndent => {
            let value = state.settings.toggle_auto_indent();
            state.apply_settings();
            state.status = format!(
                "Rientro automatico: {}",
                if value { "attivo" } else { "disattivo" }
            );
        }
        Action::ToggleAutoIndentPaste => {
            let value = state.settings.toggle_auto_indent_paste();
            state.status = format!(
                "Auto-indenta su incolla: {}",
                if value { "attivo" } else { "disattivo" }
            );
        }
        Action::ToggleAutoClose => {
            let value = state.settings.toggle_auto_close();
            state.apply_settings();
            state.status = format!(
                "Chiusura automatica parentesi: {}",
                if value { "attiva" } else { "disattiva" }
            );
        }
        Action::ToggleSmartTypography => {
            let value = state.settings.toggle_smart_typography();
            state.apply_settings();
            state.status = format!(
                "Tipografia intelligente: {}",
                if value { "attiva" } else { "disattiva" }
            );
        }
        Action::ToggleParagraphFocus => {
            let value = state.settings.toggle_paragraph_focus();
            state.apply_settings();
            state.status = format!(
                "Focus paragrafo: {}",
                if value { "attivo" } else { "disattivo" }
            );
        }
        Action::ToggleFollowFile => {
            let value = state.settings.toggle_follow_file();
            state.follow_mtimes.clear();
            if value {
                if let Some(tab) = state.active()
                    && let Some(path) = active_path(state)
                    && let Ok(meta) = fs::metadata(&path)
                {
                    let stamp = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                    state.follow_mtimes.insert(tab, (stamp, meta.len()));
                }
                state.status = "Segui file attivo: ricarica quando il file cambia".to_string();
            } else {
                state.status = "Segui file disattivato".to_string();
            }
        }
        Action::FoldAll => {
            let count = state.active_editor_mut().map_or(0, Editor::fold_all);
            state.status = format!("Piegati {count} blocchi");
        }
        Action::UnfoldAll => {
            if let Some(editor) = state.active_editor_mut() {
                editor.unfold_all();
            }
            state.status = "Blocchi espansi".to_string();
        }
        Action::SetEncoding(choice) => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            state.encodings.insert(tab, choice);
            let bom = match choice {
                menu::EncodingChoice::Utf8Bom => Some(oxi_encoding::Bom::Utf8),
                menu::EncodingChoice::Utf16Le => Some(oxi_encoding::Bom::Utf16Le),
                menu::EncodingChoice::Utf16Be => Some(oxi_encoding::Bom::Utf16Be),
                _ => None,
            };
            let label = choice.detection_label();
            if let Some(detection) = state.detections.get_mut(&tab) {
                detection.label = label;
                detection.bom = bom;
            } else {
                state.detections.insert(
                    tab,
                    oxi_encoding::Detection {
                        label,
                        bom,
                        confidence: Some(1.0),
                        method: oxi_encoding::Method::Guess,
                        needs_review: false,
                        line_ending: oxi_encoding::LineEnding::Lf,
                    },
                );
            }
            state.status = format!("Codifica al salvataggio: {}", choice.label());
        }
        Action::SetIndentTabs(use_tabs) => {
            state.settings.set_use_tabs(use_tabs);
            state.apply_settings();
            state.status = if use_tabs {
                "Rientro con tabulazioni".to_string()
            } else {
                "Rientro con spazi".to_string()
            };
        }
        Action::IndentWidth => {
            state.prompt = Some(Prompt {
                title: "Larghezza rientro".to_string(),
                hint: "Colonne per livello di rientro (1–16)".to_string(),
                value: state.settings.tab_width().to_string(),
                kind: PromptKind::IndentWidth,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Action::ToggleSpellCheck => {
            let enabled = state.settings.toggle_spell_check();
            state.status = if enabled {
                "Controllo ortografico attivo".to_string()
            } else {
                "Controllo ortografico disattivo".to_string()
            };
            if enabled {
                return spell_task(state);
            }
        }
        Action::SpellReview => return spell_task(state),
        Action::SetDictionary(code) => {
            state.settings.set_dictionary_language(code);
            state.status = format!("Lingua dizionario: {code}");
            if state.settings.spell_check() {
                return spell_task(state);
            }
        }
        Action::SetLineEnding(choice) => {
            let sequence = choice.sequence();
            state.edit_with(|text, _| {
                let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
                let converted = if sequence == "\n" {
                    normalized
                } else {
                    normalized.replace('\n', sequence)
                };
                (converted != text).then_some(textops::Edit {
                    start: 0,
                    end: text.len(),
                    text: converted,
                    selection: (0, 0),
                })
            });
            state.status = format!("Fine riga: {}", choice.label());
        }
        Action::ToggleBom => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            let mut detection =
                state
                    .detections
                    .get(&tab)
                    .cloned()
                    .unwrap_or(oxi_encoding::Detection {
                        label: "UTF-8",
                        bom: None,
                        confidence: Some(1.0),
                        method: oxi_encoding::Method::Utf8Strict,
                        needs_review: false,
                        line_ending: oxi_encoding::LineEnding::Lf,
                    });
            detection.bom = if detection.bom.is_some() {
                None
            } else {
                Some(oxi_encoding::Bom::Utf8)
            };
            let enabled = detection.bom.is_some();
            if matches!(detection.label, "UTF-8" | "UTF-8-SIG" | "UTF-8 BOM") {
                state.encodings.insert(
                    tab,
                    if enabled {
                        menu::EncodingChoice::Utf8Bom
                    } else {
                        menu::EncodingChoice::Utf8
                    },
                );
            }
            state.detections.insert(tab, detection);
            state.status = format!(
                "BOM Unicode: {}",
                if enabled {
                    "scritto al salvataggio"
                } else {
                    "rimosso"
                }
            );
        }
        Action::WordCount => {
            if let Some(editor) = state.active_editor() {
                let selected = editor.selected_text();
                let (scope, source) = if selected.is_empty() {
                    ("Documento", editor.text())
                } else {
                    ("Selezione", selected)
                };
                let (words, chars, lines) = textops::word_count(source);
                let no_spaces = source.chars().filter(|c| !c.is_whitespace()).count();
                state.info = Some((
                    "Conteggio parole".to_string(),
                    format!(
                        "{scope}\n\nParole: {words}\nCaratteri: {chars}\nCaratteri (senza spazi): {no_spaces}\nRighe: {lines}"
                    ),
                ));
            }
        }
        Action::WordFrequency => {
            let (source, selected) = current_text_or_selection(state);
            let report = tools::word_frequency(&source);
            let scope = if selected { "selezione" } else { "documento" };
            state.info = Some((format!("Frequenza parole ({scope})"), report));
        }
        Action::WritingGoal => {
            state.prompt = Some(Prompt {
                title: "Obiettivo di scrittura".to_string(),
                hint: "Parole da raggiungere (0 per rimuovere)".to_string(),
                value: state.writing_goal.to_string(),
                kind: PromptKind::WritingGoal,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Action::ToggleTask => {
            let changed = {
                let mut edit = None;
                state.edit_with(|text, sel| {
                    edit = textops::toggle_checklist(text, sel);
                    edit.clone()
                });
                edit.is_some()
            };
            if !changed {
                state.status = "La riga non è un'attività Markdown (- [ ] / - [x])".to_string();
            }
        }
        Action::MarkdownToc => {
            let mut applied = false;
            state.edit_with(|text, sel| {
                let at = sel.0.min(text.len());
                let edit = tools::markdown_toc(text, at);
                applied = true;
                Some(edit)
            });
            if applied {
                state.status = "Indice Markdown inserito/aggiornato".to_string();
            }
        }
        Action::MarkdownWikilink => {
            state.status = "Scegli il documento da collegare...".to_string();
            return Task::perform(open_dialog(), |paths| {
                Msg::WikilinkPicked(paths.into_iter().next())
            });
        }
        Action::MarkdownBacklinks => markdown_backlinks(state),
        Action::RemoveMarkers => {
            state.find_matches.clear();
            state.find_index = 0;
            state.status = "Marcatori rimossi".to_string();
        }
        Action::RemoveErrors => {
            state.build_diagnostics.clear();
            state.build_output.clear();
            state.build_output_lines = 0;
            state.status = "Indicatori di errore rimossi".to_string();
        }
        Action::PageSetup => {
            open_page_setup_dialog(state);
        }
        Action::Print => {
            if state.active_editor().is_none() {
                state.status = "Nessun documento da stampare".to_string();
            } else {
                state.page_printer = default_printer_label();
                state.print_open = true;
                state.set_editor_keyboard(false);
            }
        }
        Action::RestoreRecentPick => {
            let items: Vec<String> = state
                .settings
                .recent_files()
                .iter()
                .map(|path| path.display().to_string())
                .collect();
            if items.is_empty() {
                state.status = "Nessun file recente".to_string();
            } else {
                state.chooser = Some(Chooser {
                    title: "Ripristina file recente".to_string(),
                    data: items.clone(),
                    items,
                    kind: ChooserKind::Recents,
                });
                state.set_editor_keyboard(false);
            }
        }
        Action::PrintPreview => {
            // Come il dialogo Qt: anteprima impaginata del testo corrente
            // secondo «Imposta pagina», anche senza build compilata.
            let Some(tab) = state.active() else {
                state.status = "Nessun documento attivo".to_string();
                return Task::none();
            };
            let Some(text) = state
                .active_editor()
                .map(|editor| editor.text().to_string())
            else {
                state.status = "Nessun documento attivo".to_string();
                return Task::none();
            };
            let (paper, margins) = state.settings.page_setup();
            let stamp = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |duration| duration.as_nanos());
            let path = std::env::temp_dir().join(format!(
                "oxipad-print-preview-{}-{stamp}.pdf",
                std::process::id()
            ));
            match fs::write(&path, page_pdf_for(&state.settings, &text)) {
                Ok(()) => {
                    state.print_preview = Some((tab, path));
                    state.panels.right_open = true;
                    state.refresh_markdown();
                    state.status = format!(
                        "Anteprima di stampa: {paper}, margini {} {} {} {} mm",
                        margins[0], margins[1], margins[2], margins[3]
                    );
                    return request_pdf_preview(state);
                }
                Err(error) => {
                    state.status = format!("Anteprima di stampa non riuscita: {error}");
                    return Task::none();
                }
            }
        }
        Action::GeneratePdf => {
            let name = active_name_pdf(state);
            state.status = "Scegli dove generare il PDF...".to_string();
            return Task::perform(save_as_dialog(name), Msg::GeneratePdfPicked);
        }
        Action::ExportAs => {
            if state.active_editor().is_none() {
                state.status = "Nessun documento da esportare".to_string();
            } else {
                state.chooser = Some(Chooser {
                    title: "Esporta come".to_string(),
                    items: EXPORT_FORMATS
                        .iter()
                        .map(|f| f.label().to_string())
                        .collect(),
                    kind: ChooserKind::ExportFormat,
                    data: EXPORT_FORMATS
                        .iter()
                        .map(|f| f.extension().to_string())
                        .collect(),
                });
                state.set_editor_keyboard(false);
            }
        }
        Action::Build => return start_build(state),
        Action::Run => return start_build_mode(state, BuildMode::Run),
        Action::BuildOnly => return start_build_mode(state, BuildMode::Build),
        Action::BuildAndView => {
            state.panels.right_open = true;
            return start_build_mode(state, BuildMode::Build);
        }
        Action::StopBuild => {
            if state.build_running {
                state.build_cancel.cancel();
                state.status = "Build annullata".to_string();
            } else {
                state.status = "Nessuna build in corso".to_string();
            }
        }
        Action::BuildProfiles => {
            profiles_open(state);
            state.status = "Profili di compilazione".to_string();
        }
        Action::ProjectTasks => {
            let dir = active_path(state)
                .and_then(|path| path.parent().map(Path::to_path_buf))
                .unwrap_or_else(|| state.file_browser_root.clone());
            // tasks.json utente (formato Zed, interop inclusa) risolti sul
            // documento attivo, poi le attività scoperte per progetto.
            let ctx = task_context_for(state, &dir);
            let templates = oxi_build::zed_tasks::load_tasks(&[dir.clone(), paths::config_dir()]);
            let mut names: Vec<String> = Vec::new();
            let mut commands: Vec<String> = Vec::new();
            for task in oxi_build::zed_tasks::resolve_tasks(&templates, &ctx) {
                names.push(task.label.clone());
                commands.push(task_shell_command(&task));
            }
            for task in oxi_build::tasks::discover_tasks(&dir) {
                names.push(task.name);
                commands.push(task.cmd);
            }
            if names.is_empty() {
                state.status = format!("Nessuna attività di progetto in {}", dir.display());
                return Task::none();
            }
            state.chooser = Some(Chooser {
                title: format!("Attività di progetto — {}", dir.display()),
                items: names,
                kind: ChooserKind::ProjectTask,
                data: commands,
            });
            state.set_editor_keyboard(false);
        }
        Action::NextError => return goto_diagnostic(state, true),
        Action::PreviousError => return goto_diagnostic(state, false),
        Action::CleanAuxNow => {
            let Some(path) = active_path(state) else {
                state.status = "Nessun documento attivo".to_string();
                return Task::none();
            };
            let base = aux::auxiliary_base(&path);
            let removed = aux::clean_aux_files(&base, state.settings.keep_synctex());
            state.status = if removed.is_empty() {
                "Nessun file ausiliario da rimuovere".to_string()
            } else {
                format!(
                    "Rimossi {} file ausiliari: {}",
                    removed.len(),
                    removed.join(", ")
                )
            };
        }
        Action::ToggleCleanAuxBefore => {
            state.settings.toggle_clean_aux_before();
            state.status = on_off(
                "Pulisci ausiliari prima di compilare",
                state.settings.clean_aux_before(),
            );
        }
        Action::ToggleCleanAuxAfter => {
            state.settings.toggle_clean_aux_after();
            state.status = on_off(
                "Pulisci ausiliari dopo la compilazione",
                state.settings.clean_aux_after(),
            );
        }
        Action::ToggleKeepSynctex => {
            state.settings.toggle_keep_synctex();
            state.status = on_off("Conserva .synctex.gz", state.settings.keep_synctex());
        }
        Action::ToggleDraftMode => {
            state.settings.toggle_draft_mode();
            state.status = on_off("Modalità bozza (senza PDF)", state.settings.draft_mode());
        }
        Action::ToggleAuxiliaryAuto => {
            state.settings.toggle_latex_auxiliary_auto();
            state.status = on_off(
                "Strumenti ausiliari automatici",
                state.settings.latex_auxiliary_auto(),
            );
        }
        Action::ToggleAutoCleanRetry => {
            state.settings.toggle_latex_auto_clean_retry();
            state.status = on_off(
                "Auto-pulizia ausiliari obsoleti",
                state.settings.latex_auto_clean_retry(),
            );
        }
        Action::ToggleBuildOnSave => {
            state.settings.toggle_trigger_on_save();
            state.status = on_off("Compila al salvataggio", state.settings.trigger_on_save());
        }
        Action::ToggleBuildOnEdit => {
            state.settings.toggle_trigger_on_edit();
            state.status = on_off(
                "Compila durante la modifica",
                state.settings.trigger_on_edit(),
            );
        }
        Action::ToggleBuildOnFileChange => {
            state.settings.toggle_trigger_on_file_change();
            state.status = on_off(
                "Compila al cambio dei file di progetto",
                state.settings.trigger_on_file_change(),
            );
        }
        Action::ToggleUnifiedErrors => {
            state.settings.toggle_unified_errors();
            state.status = on_off(
                "Errori unificati LSP + Build",
                state.settings.unified_errors(),
            );
        }
        Action::BuildProfile(profile) => {
            let Some(path) = active_path(state) else {
                state.status = "Nessun documento attivo".to_string();
                return Task::none();
            };
            let extension = profile_extension(&path);
            let project = project_profiles(&path);
            if state.profile_store.get(&profile).is_none() && !project.contains_key(&profile) {
                state.status = format!("Profilo sconosciuto: {profile}");
                return Task::none();
            }
            match state
                .profile_store
                .set_profile_override(&extension, &profile)
            {
                Ok(()) => {
                    if let Some(selected) = state.profile_store.get(&profile) {
                        let lower = profile.to_lowercase();
                        let engine = if lower.contains("xelatex") {
                            Some("xelatex")
                        } else if lower.contains("lualatex") {
                            Some("lualatex")
                        } else if lower.contains("tectonic") {
                            Some("tectonic")
                        } else if lower.contains("pdflatex") {
                            Some("pdflatex")
                        } else {
                            None
                        };
                        if let Some(engine) = engine
                            && selected
                                .normalized_extensions()
                                .iter()
                                .any(|ext| matches!(ext.as_str(), ".tex" | ".ltx" | ".latex"))
                        {
                            state.settings.set_build_engine(engine);
                        }
                    }
                    state.status = format!("Profilo {extension}: {profile}");
                }
                Err(error) => state.status = format!("Profili non salvati: {error}"),
            }
        }
        Action::BuildProfileAuto => {
            let Some(path) = active_path(state) else {
                state.status = "Nessun documento attivo".to_string();
                return Task::none();
            };
            let extension = profile_extension(&path);
            match state.profile_store.clear_profile_override(&extension) {
                Ok(()) => {
                    let active = active_profile_name(state).unwrap_or_else(|| "nessuno".into());
                    state.status = format!("Profilo {extension}: automatico ({active})");
                }
                Err(error) => state.status = format!("Profili non salvati: {error}"),
            }
        }
        Action::Preview => {
            if state.panels.right_open {
                state.panels.right_open = false;
                state.status = "Anteprima chiusa".to_string();
                return Task::none();
            }
            state.panels.right_open = true;
            state.refresh_markdown();
            return request_pdf_preview(state);
        }
        Action::MathPreview => return math_preview_action(state),
        Action::SyncTexForward => return sync_tex_forward(state),
        Action::LspDiagnostics => return start_lsp(state),
        Action::LspComplete => {
            state.refresh_local_completion(true);
            // Fallback LSP solo se abilitato nelle Preferenze; il popup
            // locale si apre comunque (Ctrl+Spazio esplicito upstream).
            if state.settings.autocomplete_lsp() {
                return start_lsp_completion(state);
            }
            if state.completion_open {
                state.status = format!(
                    "Completamento: {} suggerimenti",
                    state.completion_items.len()
                );
            }
            return Task::none();
        }
        Action::LspHover => return start_lsp_hover(state),
        Action::LspDefinition => return start_lsp_definition(state),
        Action::LspCodeActions => return start_lsp_code_actions(state),
        Action::LspReferences => return start_lsp_references(state),
        Action::LspRename => {
            let selected = state
                .active_editor()
                .map(|editor| editor.selected_text().to_string())
                .unwrap_or_default();
            state.prompt = Some(Prompt {
                title: "Rinomina simbolo".to_string(),
                hint: "Nuovo nome".to_string(),
                value: selected,
                kind: PromptKind::LspRename,
            });
            state.set_editor_keyboard(false);
            state.status = "Rinomina simbolo: inserisci il nuovo nome".to_string();
            return operation::focus(PROMPT_INPUT);
        }
        Action::LspFormat => return start_lsp_format(state),
        Action::Plugin(plugin, command) => return update(state, Msg::RunPlugin(plugin, command)),
        Action::ActivateTab(tab) => return update(state, Msg::Tab(tab)),
        Action::NextTab => {
            state.model.apply(Command::ActivateMru(1));
            if let Some(tab) = state.active() {
                return update(state, Msg::Tab(tab));
            }
        }
        Action::Shortcuts => {
            let menus = state.menus();
            let mut body = String::new();
            for (path, entry) in menu::leaves(&menus) {
                if let Entry::Item { shortcut, .. } = entry
                    && !shortcut.is_empty()
                {
                    body.push_str(&format!("{shortcut:<18} {path}\n"));
                }
            }
            body.push_str("\nCon un menu aperto: ↑ ↓ per scegliere, → ← per sottomenu e menu vicini, Invio per eseguire, Esc per chiudere. F10 apre la barra dei menu.");
            state.info = Some(("Scorciatoie da tastiera".to_string(), body));
        }
        Action::Manual => open_manual(state),
        Action::CheckUpdates => {
            // Solo su richiesta esplicita: nessun controllo automatico
            // all'avvio. Nei test `OXIPAD_NO_UPDATE_CHECK` evita la rete.
            if std::env::var_os("OXIPAD_NO_UPDATE_CHECK").is_some() {
                state.info = Some((
                    "Controlla aggiornamenti".to_string(),
                    format!(
                        "OxiPad {versione} (commit {hash})\n\nPagina delle release:\n{URL}\n\nNessuna connessione è stata aperta nei test: apri il collegamento nel browser.",
                        versione = env!("CARGO_PKG_VERSION"),
                        hash = GIT_HASH,
                        URL = OXI_RELEASES_URL,
                    ),
                ));
                return Task::none();
            }
            state.status = "Controllo aggiornamenti…".to_string();
            return Task::perform(
                async {
                    let agent = ureq::AgentBuilder::new()
                        .timeout(std::time::Duration::from_secs(8))
                        .build();
                    let response = agent
                        .get("https://api.github.com/repos/buzzqw/OxiPad/releases/latest")
                        .set("User-Agent", "oxipad")
                        .call()
                        .map_err(|error| error.to_string())?;
                    let body: serde_json::Value =
                        response.into_json().map_err(|error| error.to_string())?;
                    let tag = body
                        .get("tag_name")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("?")
                        .to_string();
                    let url = body
                        .get("html_url")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or(OXI_RELEASES_URL)
                        .to_string();
                    let asset = body
                        .get("assets")
                        .and_then(serde_json::Value::as_array)
                        .and_then(|assets| {
                            let arch = std::env::consts::ARCH;
                            let found = assets.iter().find_map(|asset| {
                                let name = asset.get("name")?.as_str()?;
                                let lower = name.to_ascii_lowercase();
                                // Convenzione asset: `oxipad-<tag>-linux-<arch>`
                                // (binario grezzo) oppure `<arch>.bin`.
                                let is_binary = lower.starts_with("oxipad")
                                    && (lower.ends_with(arch)
                                        || lower.ends_with(&format!("{arch}.bin")));
                                if !is_binary {
                                    return None;
                                }
                                let download = asset.get("browser_download_url")?.as_str()?;
                                let size = asset.get("size")?.as_u64()? as usize;
                                Some((name.to_string(), download.to_string(), size))
                            })?;
                            let (name, download, size) = found;
                            let sha_url = assets.iter().find_map(|asset| {
                                let candidate = asset.get("name")?.as_str()?;
                                if candidate != format!("{name}.sha256") {
                                    return None;
                                }
                                asset
                                    .get("browser_download_url")?
                                    .as_str()
                                    .map(str::to_string)
                            });
                            Some((download, size, sha_url))
                        });
                    Ok::<(String, String, Option<(String, usize, Option<String>)>), String>((
                        tag, url, asset,
                    ))
                },
                Msg::UpdateCheckDone,
            );
        }
        Action::SupportProject => {
            let status = open_url(PAYPAL_URL);
            state.status = status;
        }
        Action::About => {
            state.info = Some((
                "Informazioni su OxiPad".to_string(),
                format!(
                    "OxiPad {} (commit {})\n\nEditor di testo e LaTeX scritto in Rust (iced).\nLicenza Apache-2.0.",
                    env!("CARGO_PKG_VERSION"),
                    GIT_HASH
                ),
            ));
        }
    }
    Task::none()
}

async fn image_dialog(document: Option<PathBuf>) -> Option<(PathBuf, Option<PathBuf>)> {
    let base = document.and_then(|path| path.parent().map(Path::to_path_buf));
    #[cfg(test)]
    return menu_audit::dialog_open()
        .into_iter()
        .next()
        .map(|image| (image, base));
    #[cfg(not(test))]
    {
        let mut dialog = rfd::AsyncFileDialog::new()
            .add_filter("Immagini", &["png", "jpg", "jpeg", "pdf", "eps", "svg"]);
        if let Some(base) = &base {
            dialog = dialog.set_directory(base);
        }
        dialog
            .pick_file()
            .await
            .map(|handle| (handle.path().to_path_buf(), base))
    }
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

fn find_matches_for_state(state: &State, editor: &Editor) -> Result<Vec<(u64, u64)>, String> {
    compute_find_matches(
        editor.text(),
        &state.find_query,
        state.find_regex,
        state.find_case_sensitive,
        state.find_whole_word,
        find_range(state, editor),
    )
}

/// Diagnostiche LaTeX di una build: se esiste il `.log` nella
/// directory output (o accanto al root), lo parsa per intero
/// (`parse_latex_log`) e lo unisce alle diagnostiche riga-per-riga
/// dell'output; senza log resta il parser di output.
/// Tipi della Function List mostrabili/nascondibili (sezioni LaTeX).
const FUNCTION_LIST_KINDS: &[&str] = &[
    "part",
    "chapter",
    "section",
    "subsection",
    "subsubsection",
    "paragraph",
    "subparagraph",
];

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

/// Chiave linguaggio del formatter per un documento (come la mappa
/// lexer upstream più il fallback per estensione).
/// Comando del plugin formatter per il linguaggio del documento.
fn formatter_command_for(mode: &HighlightMode, path: &Path) -> Option<&'static str> {
    match formatter_language(mode, path)?.as_str() {
        "rust" => Some("rustfmt"),
        "python" => Some("black"),
        "go" => Some("gofmt"),
        "javascript" | "typescript" | "json" => Some("prettier"),
        "c_cpp" | "cpp" | "c" => Some("clang_format"),
        "bash" | "sh" | "shell" => Some("shfmt"),
        "latex" => Some("latexindent"),
        _ => None,
    }
}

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
) -> String {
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
        return text;
    };
    let args = serde_json::json!({
        "text": text,
        "language": language,
        "formatter_command": command,
        "path": path.to_string_lossy(),
    });
    match plugin.call("format", &args) {
        Ok(value) => value
            .get("replacement")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
            .unwrap_or(text),
        Err(_) => text,
    }
}

/// Firma (hash) dei tipi nascosti nella Function List: la cache
/// dell'outline si invalida quando cambia.
fn function_list_filter_sig(settings: &AppSettings) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut kinds: Vec<String> = settings
        .hidden_kinds()
        .iter()
        .filter(|(_, hidden)| **hidden)
        .map(|(kind, _)| kind.clone())
        .collect();
    kinds.extend(settings.latex_hidden_kinds());
    kinds.extend(settings.disabled_presets());
    kinds.sort();
    kinds.dedup();
    let mut hasher = DefaultHasher::new();
    kinds.hash(&mut hasher);
    hasher.finish()
}

/// Pianifica (con debounce da `preview/delay_ms`) il SyncTeX in
/// avanti quando il cursore si muove e il follow è attivo.
/// Scroll proporzionale dell'anteprima Markdown alla riga del
/// cursore (frazione sul totale righe: gli item non conservano la
/// riga sorgente, quindi sync per posizione relativa).
fn markdown_scroll_sync_task(state: &State) -> Option<Task<Msg>> {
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
fn pdf_page_scroll_task(state: &State, tab: TabId, page: usize) -> Option<Task<Msg>> {
    let preview = state.pdf_previews.get(&tab)?;
    if !preview.continuous {
        return None;
    }
    let display_w = (preview_panel_width(state) - 16.0).max(120.0);
    let page_h =
        (display_w * preview.page_size.1.max(1.0) / preview.page_size.0.max(1.0)).max(80.0);
    let y = 8.0 + page as f32 * (page_h + 8.0);
    Some(operation::scroll_to(
        PDF_PREVIEW_ID,
        iced::widget::scrollable::AbsoluteOffset {
            x: None,
            y: Some(y),
        },
    ))
}

fn maybe_schedule_sync_follow(state: &mut State) -> Option<Task<Msg>> {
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
    state.find_matches.clear();
    state.find_index = 0;
    state.find_error = None;
    let Some(tab) = state.active() else { return };
    let Some(editor) = state.documents.get(&tab) else {
        return;
    };
    match find_matches_for_state(state, editor) {
        Ok(matches) => state.find_matches = matches,
        Err(error) => {
            state.find_error = Some(error);
            return;
        }
    }
    if let Some((start, end)) = state.find_matches.first().copied()
        && let Some(editor) = state.documents.get_mut(&tab)
    {
        editor.set_selection(oxi_editor::Selection {
            anchor: oxi_editor::ByteOffset(start),
            head: oxi_editor::ByteOffset(end),
        });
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
    let (start, end) = state.find_matches[index];
    if let Some(tab) = state.active()
        && let Some(editor) = state.documents.get_mut(&tab)
    {
        editor.set_selection(oxi_editor::Selection {
            anchor: oxi_editor::ByteOffset(start),
            head: oxi_editor::ByteOffset(end),
        });
    }
}

fn find_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let count = if state.find_query.is_empty() {
        String::new()
    } else if state.find_matches.is_empty() {
        "nessun risultato".to_string()
    } else {
        format!("{} di {}", state.find_index + 1, state.find_matches.len())
    };
    let input = text_input("Trova nel documento…", &state.find_query)
        .style(qt_line_edit_style(c))
        .id(FIND_INPUT)
        .on_input(Msg::FindInput)
        .on_submit(Msg::FindStep(true))
        .padding(Padding::from([6.0, 10.0]));
    let mut body = column![
        row![
            input,
            text(count).size(11).color(c.text_dim),
            settings_button(c, "↑", Msg::FindStep(false)),
            settings_button(c, "↓", Msg::FindStep(true)),
        ]
        .spacing(6)
        .align_y(iced::alignment::Vertical::Center),
    ]
    .spacing(6);
    let toggle = |label: &str, on: bool, message: Msg| {
        dynamic_button(
            c,
            &format!("{} {label}", if on { "●" } else { "○" }),
            message,
        )
    };
    body = body.push(
        row![
            toggle("Aa", state.find_case_sensitive, Msg::FindToggleCase),
            toggle(".*", state.find_regex, Msg::FindToggleRegex),
            toggle("Parola", state.find_whole_word, Msg::FindToggleWhole),
            toggle(
                "Selezione",
                state.find_in_selection,
                Msg::FindToggleInSelection
            ),
            toggle("Avvolge", state.find_wrap, Msg::FindToggleWrap),
        ]
        .spacing(4),
    );
    if let Some(error) = &state.find_error {
        body = body.push(text(error.clone()).size(10).color(c.text_dim));
    }
    if state.replace_open {
        let replace = text_input("Sostituisci con…", &state.replace_text)
            .style(qt_line_edit_style(c))
            .id(REPLACE_INPUT)
            .on_input(Msg::ReplaceInput)
            .on_submit(Msg::ReplaceOne)
            .padding(Padding::from([6.0, 10.0]));
        body = body.push(
            row![
                replace,
                settings_button(c, "Sostituisci", Msg::ReplaceOne),
                settings_button(c, "Tutti", Msg::ReplaceAll),
            ]
            .spacing(6)
            .align_y(iced::alignment::Vertical::Center),
        );
    }
    body = body.push(
        text("Invio: successiva  ·  Shift+Invio / Shift+F3: precedente  ·  Esc: chiudi")
            .size(10)
            .color(c.text_dim),
    );
    let panel = container(body)
        .width(Length::Fixed(600.0))
        .padding(Padding::from(10))
        .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Top)
            .padding(Padding::from([6.0, 0.0])),
    )
    .on_press(Msg::FindClose)
    .into()
}

fn window_close_overlay(c: Chrome, dark: bool) -> Element<'static, Msg> {
    let panel = container(
        column![
            text("Ci sono documenti modificati non salvati.")
                .size(15)
                .color(c.text),
            text("Chiudere comunque?").size(13).color(c.text),
            row![
                Space::new().width(Length::Fill),
                setting_button("Annulla", Msg::CancelWindowClose),
                setting_button("Chiudi senza salvare", Msg::ConfirmWindowClose),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(430.0))
    .padding(Padding::from(16))
    .style(move |_| {
        let mut style = overlay_style(c, dark);
        style.border.color = Color::from_rgb(0.45, 0.25, 0.25);
        style
    });
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

fn reload_overlay(c: Chrome, dark: bool) -> Element<'static, Msg> {
    let panel = container(
        column![
            text("Il documento ha modifiche non salvate.")
                .size(15)
                .color(c.text),
            text("Ricaricare dal disco e scartare le modifiche?")
                .size(13)
                .color(c.text),
            row![
                Space::new().width(Length::Fill),
                setting_button("Annulla", Msg::ReloadCancel),
                setting_button("Ricarica", Msg::ReloadConfirm),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(460.0))
    .padding(Padding::from(16))
    .style(move |_| {
        let mut style = overlay_style(c, dark);
        style.border.color = Color::from_rgb(0.45, 0.25, 0.25);
        style
    });
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

fn odt_save_overlay(state: &State) -> Element<'_, Msg> {
    let source = state
        .pending_odt_save
        .and_then(|tab| state.odt_sources.get(&tab))
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    let panel = container(
        column![
            text("Il documento è stato importato da ODT").size(15),
            text(format!("Origine: {source}")).size(11),
            text("Il formato ODT non può essere riscritto in modo sicuro.").size(11),
            text("Verrà salvato solo un file Markdown (.md). Formattazione, stili e oggetti originali non sono garantiti.").size(11),
            row![
                Space::new().width(Length::Fill),
                setting_button("Annulla", Msg::SaveOdtCancel),
                setting_button("Salva .md", Msg::SaveOdtConfirm),
            ]
            .spacing(8),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(560.0))
    .padding(Padding::from(16))
    .style(move |_| container::Style {
        background: Some(Background::Color(chrome(state).panel_alt)),
        border: Border {
            color: chrome(state).border,
            width: 1.0,
            radius: 4.0.into(),
        },
        ..Default::default()
    });
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

fn spreadsheet_save_overlay(state: &State) -> Element<'_, Msg> {
    let source = state
        .pending_spreadsheet_save
        .and_then(|tab| state.spreadsheet_sources.get(&tab))
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    let panel = container(
        column![
            text("Il foglio è stato importato da Excel/ODS").size(15),
            text(format!("Origine: {source}")).size(11),
            text("Il file originale non può essere riscritto in modo sicuro.").size(11),
            text("Verrà salvato solo un file CSV. Formule, formattazione, più fogli e tipi originali non sono garantiti.").size(11),
            row![
                Space::new().width(Length::Fill),
                setting_button("Annulla", Msg::SaveSpreadsheetCancel),
                setting_button("Salva CSV", Msg::SaveSpreadsheetConfirm),
            ]
            .spacing(8),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(560.0))
    .padding(Padding::from(16))
    .style(move |_| container::Style {
        background: Some(Background::Color(chrome(state).panel_alt)),
        border: Border {
            color: chrome(state).border,
            width: 1.0,
            radius: 4.0.into(),
        },
        ..Default::default()
    });
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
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
            "yaml" | "yml" => "yaml",
            "json" => "json",
            _ => "",
        },
    }
}

/// Blocco upstream: commento LaTeX ( `%` non escapato) o corpo verbatim
/// ancora aperto prima del cursore.
fn latex_completion_blocked(before_caret: &str) -> bool {
    // Passaggio singolo sui byte (prima: 7 scansioni `matches().count()`
    // sull'intero prefisso a ogni tasto). Solo l'ultimo 1 MiB conta:
    // un ambiente verbatim aperto oltre quella finestra è trascurato
    // (approssimazione dichiarata, come per gli env aperti in fondo).
    const VERBATIM_ENVS: &[&[u8]] = &[
        b"verbatim",
        b"Verbatim",
        b"lstlisting",
        b"minted",
        b"BVerbatim",
        b"LVerbatim",
    ];
    let bytes = before_caret.as_bytes();
    let start = bytes.len().saturating_sub(1_048_576);
    let bytes = &bytes[start..];
    let mut backslashes = 0usize;
    let mut in_comment = false;
    let mut verbatim_depth = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if in_comment {
            if b == b'\n' {
                in_comment = false;
            }
            i += 1;
            continue;
        }
        if b == b'\\' {
            // \begin{verbatim} / \end{verbatim} (confronto senza allocazioni).
            for (word, is_begin) in [(b"begin" as &[u8], true), (b"end" as &[u8], false)] {
                let prefix_len = word.len() + 2;
                if bytes.len() - i > prefix_len && bytes[i + 1..].starts_with(word) {
                    let name_at = i + 1 + word.len();
                    if bytes[name_at] == b'{'
                        && let Some(close_rel) =
                            bytes[name_at + 1..].iter().position(|&c| c == b'}')
                    {
                        let name = &bytes[name_at + 1..name_at + 1 + close_rel];
                        if VERBATIM_ENVS.contains(&name) {
                            if is_begin {
                                verbatim_depth += 1;
                            } else {
                                verbatim_depth = verbatim_depth.saturating_sub(1);
                            }
                            i = name_at + 1 + close_rel + 1;
                            backslashes = 0;
                            break;
                        }
                    }
                }
            }
            backslashes += 1;
            i += 1;
            continue;
        }
        if b == b'%' && backslashes.is_multiple_of(2) {
            in_comment = true;
        }
        backslashes = 0;
        i += 1;
    }
    verbatim_depth > 0 || in_comment
}

fn open_environments_before(before_caret: &str) -> Vec<String> {
    // Scansione byte senza allocazioni nel loop (prima: `format!` per
    // ago a ogni backslash). Finestra limitata all'ultimo 1 MiB: gli
    // ambienti aperti prima sono trascurati (approssimazione come
    // in `latex_completion_blocked`).
    let bytes_all = before_caret.as_bytes();
    let start = bytes_all.len().saturating_sub(1_048_576);
    let bytes = &bytes_all[start..];
    let mut stack: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i + 1 < bytes.len() {
        if bytes[i] == b'\\' {
            for (word, is_begin) in [(b"begin" as &[u8], true), (b"end" as &[u8], false)] {
                let name_at = i + 1 + word.len();
                if bytes.len() - i >= word.len() + 2
                    && &bytes[i + 1..name_at] == word
                    && bytes[name_at] == b'{'
                    && let Some(close_rel) = bytes[name_at + 1..].iter().position(|&c| c == b'}')
                {
                    let name = &before_caret[start + name_at + 1..start + name_at + 1 + close_rel];
                    if is_begin {
                        stack.push(name.to_string());
                    } else if let Some(pos) = stack.iter().rposition(|open| open == name) {
                        stack.truncate(pos);
                    }
                    i = name_at + 1 + close_rel + 1;
                    break;
                }
            }
            i += 1;
            continue;
        }
        i += 1;
    }
    stack.reverse();
    stack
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

/// Dialogo «Controllo riferimenti LaTeX» (checker TeXstudio-like):
/// non definiti, duplicati, inutilizzati, con salto alla riga.
fn refcheck_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let mut list = column![].spacing(2);
    if state.refcheck_items.is_empty() {
        list = list.push(
            text("Nessun problema: riferimenti e citazioni sono definiti.")
                .size(13)
                .color(c.text),
        );
    }
    for (index, (kind, key, file, line)) in state.refcheck_items.iter().enumerate() {
        let where_text = file.as_ref().map_or_else(String::new, |path| {
            format!("{}:{}", path.display(), line + 1)
        });
        list = list.push(
            mouse_area(
                container(
                    row![
                        text(kind.clone())
                            .size(12)
                            .color(c.text_dim)
                            .width(Length::Fixed(150.0)),
                        text(key.clone())
                            .size(13)
                            .color(c.text)
                            .font(Font::MONOSPACE)
                            .width(Length::Fill),
                        text(where_text).size(11).color(c.text_dim),
                    ]
                    .spacing(8),
                )
                .padding(Padding::from([4.0, 8.0]))
                .width(Length::Fill),
            )
            .on_press(Msg::RefCheckGoto(index)),
        );
    }
    let panel = container(
        column![
            row![
                text("Controllo riferimenti LaTeX").size(18).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::RefCheckClose),
            ]
            .spacing(8),
            settings_divider(c),
            scrollable(list).height(Length::Fill),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(680.0))
    .height(Length::FillPortion(1))
    .padding(Padding::from(20))
    .style(move |_| container::Style {
        background: Some(Background::Color(c.panel_alt)),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    });
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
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

fn completion_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let mut list = column![].spacing(0);
    let selected = state.completion_selected;
    if !state.completion_items.is_empty() {
        for (index, item) in state.completion_items.iter().take(80).enumerate() {
            let label = if item.detail.is_empty() {
                item.label.clone()
            } else {
                format!("{}  · {}", item.label, item.detail)
            };
            let highlight = index == selected;
            let fg = if highlight { Color::WHITE } else { c.text };
            list = list.push(
                mouse_area(
                    container(
                        text(label)
                            .size(12)
                            .font(Font::MONOSPACE)
                            .color(fg)
                            .width(Length::Fill),
                    )
                    .padding(Padding::from([3.0, 8.0]))
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(if highlight {
                            Color::from_rgb8(0x30, 0x8c, 0xc6)
                        } else {
                            c.panel_alt
                        })),
                        ..Default::default()
                    }),
                )
                .on_press(Msg::CompletionPick(index)),
            );
        }
    } else {
        for (index, item) in state.lsp_completions.iter().take(80).enumerate() {
            let label = match &item.detail {
                Some(detail) if !detail.is_empty() => format!("{}  · {detail}", item.label),
                _ => item.label.clone(),
            };
            list = list.push(
                mouse_area(
                    container(
                        text(label)
                            .size(12)
                            .font(Font::MONOSPACE)
                            .width(Length::Fill),
                    )
                    .padding(Padding::from([3.0, 8.0]))
                    .width(Length::Fill),
                )
                .on_press(Msg::CompletionPick(index)),
            );
        }
    }
    let panel = container(
        column![
            row![
                text("Completamenti").size(14),
                Space::new().width(Length::Fill),
                setting_button("×", Msg::CompletionClose),
            ],
            scrollable(list).height(Length::Fixed(320.0)),
        ]
        .spacing(8),
    )
    .width(Length::Fixed(520.0))
    .padding(Padding::from(12))
    .style(move |_| container::Style {
        background: Some(Background::Color(chrome(state).panel_alt)),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: 4.0.into(),
        },
        ..Default::default()
    });
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

fn password_overlay(state: &State) -> Element<'_, Msg> {
    let input = text_input("Password", &state.plugin_password)
        .style(qt_line_edit_style(chrome(state)))
        .id(PASSWORD_INPUT)
        .on_input(Msg::PluginPassword)
        .on_submit(Msg::PluginPasswordSubmit)
        .padding(Padding::from([5.0, 8.0]));
    let panel = container(
        column![
            text("Password per il plugin").size(14),
            input,
            row![
                Space::new().width(Length::Fill),
                setting_button("Annulla", Msg::PluginPasswordCancel),
                setting_button("Esegui", Msg::PluginPasswordSubmit),
            ]
            .spacing(8),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(360.0))
    .padding(Padding::from(16))
    .style(move |_| container::Style {
        background: Some(Background::Color(chrome(state).panel_alt)),
        border: Border {
            color: chrome(state).border,
            width: 1.0,
            radius: 4.0.into(),
        },
        ..Default::default()
    });
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

fn setting_button(label: &'static str, message: Msg) -> Element<'static, Msg> {
    iced::widget::button(text(label).size(12))
        .on_press(message)
        .padding(Padding::from([4.0, 10.0]))
        .style(
            |theme: &iced::Theme, status: iced::widget::button::Status| {
                // Stile pulsante Qt6/Fusion dal tema corrente (niente più
                // bottoni scuri fissi sul tema chiaro).
                let dark = color_lum(theme.palette().background) < 0.5;
                let (base, fg, border) = if dark {
                    (
                        Color::from_rgb8(0x2f, 0x35, 0x3c),
                        Color::from_rgb8(0xe8, 0xea, 0xec),
                        Color::from_rgb8(0x4a, 0x52, 0x5c),
                    )
                } else {
                    (
                        Color::from_rgb8(0xec, 0xec, 0xec),
                        Color::from_rgb8(0x1c, 0x1c, 0x1e),
                        Color::from_rgb8(0xa8, 0xa8, 0xa8),
                    )
                };
                let background = match status {
                    iced::widget::button::Status::Hovered => {
                        color_mix(base, Color::WHITE, if dark { 0.12 } else { 0.55 })
                    }
                    iced::widget::button::Status::Pressed => {
                        color_mix(base, Color::BLACK, if dark { 0.30 } else { 0.12 })
                    }
                    _ => base,
                };
                iced::widget::button::Style {
                    background: Some(Background::Color(background)),
                    text_color: fg,
                    border: Border {
                        color: border,
                        width: 1.0,
                        radius: 4.0.into(),
                    },
                    shadow: Default::default(),
                    snap: false,
                }
            },
        )
        .into()
}
fn color_lum(color: Color) -> f32 {
    0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b
}

/// Miscela lineare tra due colori (`t`: 0 = a, 1 = b).
fn color_mix(a: Color, b: Color, t: f32) -> Color {
    Color::from_rgb(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
    )
}

/// Pulsante in stile Qt6/Fusion: superficie appena più scura del
/// pannello, hover schiarito, pressed scurito, bordo intenso.
fn chrome_button_style(
    c: Chrome,
    radius: f32,
) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
    move |_, status| {
        let dark = color_lum(c.panel) < 0.5;
        // Base tra pannello e barra: `panel_alt` viene da
        // `caret_line_bg` (giallo crema nel tema Light), non va bene
        // come fondo pulsante. In scuro la base va schiarita verso
        // il bianco, altrimenti il pulsante si confonde col pannello.
        let base = color_mix(c.panel, c.bar, 0.55);
        let base = if dark {
            color_mix(base, Color::WHITE, 0.12)
        } else {
            base
        };
        let background = match status {
            iced::widget::button::Status::Hovered => {
                color_mix(base, Color::WHITE, if dark { 0.10 } else { 0.55 })
            }
            iced::widget::button::Status::Pressed => color_mix(
                base,
                if dark { Color::BLACK } else { c.text },
                if dark { 0.30 } else { 0.12 },
            ),
            _ => base,
        };
        let border_color = if dark {
            color_mix(c.border, Color::WHITE, 0.15)
        } else {
            color_mix(c.border, Color::BLACK, 0.10)
        };
        iced::widget::button::Style {
            background: Some(Background::Color(background)),
            text_color: c.text,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: iced::border::Radius {
                    top_left: radius,
                    top_right: radius,
                    bottom_right: radius,
                    bottom_left: radius,
                },
            },
            shadow: Default::default(),
            snap: false,
        }
    }
}

/// Stile `text_input` Qt6/Fusion: sfondo input (bianco in chiaro,
/// scurito in scuro), bordo del tema, anello di focus blu accent.
fn qt_line_edit_style(
    c: Chrome,
) -> impl Fn(&iced::Theme, iced::widget::text_input::Status) -> iced::widget::text_input::Style {
    move |_, status| {
        let dark = color_lum(c.panel) < 0.5;
        let focused = matches!(status, iced::widget::text_input::Status::Focused { .. });
        iced::widget::text_input::Style {
            background: Background::Color(if dark {
                color_mix(c.panel, Color::BLACK, 0.35)
            } else {
                Color::WHITE
            }),
            border: Border {
                color: if focused {
                    Color::from_rgb8(0x30, 0x8c, 0xc6)
                } else {
                    c.border
                },
                width: if focused { 1.5 } else { 1.0 },
                radius: 3.0.into(),
            },
            icon: c.text_dim,
            placeholder: c.text_dim,
            value: c.text,
            selection: Color::from_rgba8(0x30, 0x8c, 0xc6, 0.35),
        }
    }
}

fn settings_button(c: Chrome, label: &'static str, message: Msg) -> Element<'static, Msg> {
    iced::widget::button(text(label).size(13).color(c.text))
        .on_press(message)
        .padding(Padding::from([7.0, 16.0]))
        .style(chrome_button_style(c, 5.0))
        .into()
}

fn dynamic_button<'a>(c: Chrome, label: &str, message: Msg) -> Element<'a, Msg> {
    iced::widget::button(text(label.to_string()).size(12).color(c.text))
        .on_press(message)
        .padding(Padding::from([5.0, 10.0]))
        .style(chrome_button_style(c, 4.0))
        .into()
}

fn settings_divider(c: Chrome) -> Element<'static, Msg> {
    container(Space::new().height(Length::Fixed(1.0)))
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c.border)),
            ..Default::default()
        })
        .into()
}

fn settings_numeric_row(
    c: Chrome,
    label: &str,
    value: String,
    minus: Msg,
    plus: Msg,
) -> Element<'static, Msg> {
    // Spinbox Qt-like: valore centrato e frecce ▲▼ impilate a destra.
    let mini = |glyph: &'static str, msg: Msg| {
        mouse_area(
            container(text(glyph).size(9).color(c.text))
                .width(Length::Fixed(24.0))
                .height(Length::Fixed(13.0))
                .center_x(Length::Fixed(24.0))
                .center_y(Length::Fixed(13.0)),
        )
        .on_press(msg)
    };
    row![
        text(label.to_string())
            .size(14)
            .color(c.text)
            .width(Length::Fill),
        container(
            row![
                text(value)
                    .size(14)
                    .color(c.text)
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center),
                container(Space::new().width(Length::Fixed(1.0)).height(Length::Fill)).style(
                    move |_| container::Style {
                        background: Some(Background::Color(c.border)),
                        ..Default::default()
                    }
                ),
                column![mini("▲", plus), mini("▼", minus)].spacing(1),
            ]
            .spacing(4)
            .align_y(iced::Alignment::Center),
        )
        .width(Length::Fixed(136.0))
        .height(Length::Fixed(28.0))
        .padding(Padding::from([2.0, 6.0]))
        .style(move |_| container::Style {
            background: Some(Background::Color(c.panel)),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        }),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center)
    .into()
}

fn settings_toggle_row(
    c: Chrome,
    label: &str,
    value: bool,
    kind: SettingKind,
) -> Element<'static, Msg> {
    // Checkbox built-in iced (equivalente Qt): stati hover/disabled dal widget.
    iced::widget::Checkbox::new(value)
        .label(label.to_string())
        .on_toggle(move |_| Msg::SettingToggle(kind))
        .size(16.0)
        .text_size(14.0)
        .width(Length::Fill)
        .style(move |_, _status| iced::widget::checkbox::Style {
            background: Background::Color(c.panel),
            icon_color: c.text,
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 3.0.into(),
            },
            text_color: Some(c.text),
        })
        .into()
}

fn settings_group<'a>(c: Chrome, title: &str, body: Element<'a, Msg>) -> Element<'a, Msg> {
    let bordered = container(body)
        .width(Length::Fill)
        .padding(Padding {
            top: 16.0,
            bottom: 12.0,
            left: 12.0,
            right: 12.0,
        })
        .style(move |_| container::Style {
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        });
    let title_bar = container(
        container(text(title.to_string()).size(13).color(c.text))
            .padding(Padding::from([0.0, 4.0]))
            .style(move |_| container::Style {
                background: Some(Background::Color(c.panel)),
                ..Default::default()
            }),
    )
    .width(Length::Fill)
    .height(Length::Fixed(18.0))
    .center_y(Length::Fixed(18.0))
    .padding(Padding {
        top: 0.0,
        bottom: 0.0,
        left: 10.0,
        right: 0.0,
    });
    stack![bordered, title_bar].width(Length::Fill).into()
}

/// Riga PickList Qt-like: label fissa + tendina built-in.
fn choice_row(
    c: Chrome,
    label: &str,
    options: Vec<String>,
    current: String,
    on_select: fn(String) -> Msg,
) -> Element<'static, Msg> {
    row![
        text(label.to_string())
            .size(14)
            .color(c.text)
            .width(Length::Fixed(220.0)),
        iced::widget::PickList::new(options, Some(current), on_select)
            .width(Length::Fill)
            .padding(Padding::from([5.0, 10.0]))
            .text_size(13.0)
            .style(move |_, _status| iced::widget::pick_list::Style {
                text_color: c.text,
                placeholder_color: c.text_dim,
                handle_color: c.text_dim,
                background: Background::Color(c.panel),
                border: Border {
                    color: c.border,
                    width: 1.0,
                    radius: 4.0.into(),
                },
            }),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center)
    .into()
}

/// Riga combo Qt-like: label a larghezza fissa + campo bordato con ▾.
fn combo_row(c: Chrome, label: &str, value: String, message: Msg) -> Element<'static, Msg> {
    mouse_area(
        container(
            row![
                text(label.to_string())
                    .size(14)
                    .color(c.text)
                    .width(Length::Fixed(220.0)),
                container(
                    row![
                        text(value).size(13).color(c.text).width(Length::Fill),
                        text("▾").size(12).color(c.text_dim),
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                )
                .width(Length::Fill)
                .padding(Padding::from([5.0, 10.0]))
                .style(move |_| container::Style {
                    background: Some(Background::Color(c.panel)),
                    border: Border {
                        color: c.border,
                        width: 1.0,
                        radius: 4.0.into(),
                    },
                    ..Default::default()
                }),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        )
        .width(Length::Fill),
    )
    .on_press(message)
    .into()
}

fn profile_input<'a>(c: Chrome, label: &str, value: &str, field: ProfileField) -> Element<'a, Msg> {
    column![
        text(label.to_string()).size(11).color(c.text_dim),
        text_input("", value)
            .style(qt_line_edit_style(c))
            .on_input(move |value| Msg::ProfilesField(field, value))
            .size(12)
            .padding(Padding::from([4.0, 6.0])),
    ]
    .spacing(2)
    .into()
}

fn profiles_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(ui) = &state.profiles_ui else {
        return Space::new().into();
    };
    let active = active_profile_name(state).unwrap_or_default();

    let mut list = column![].spacing(2);
    for (index, entry) in ui.entries.iter().enumerate() {
        let selected = index == ui.selected && !ui.is_new;
        let marker = if entry.profile.name == active {
            "▶"
        } else {
            " "
        };
        let label = format!(
            "{marker} {}  · {}",
            entry.profile.name,
            entry.source.label()
        );
        let background = if selected {
            Some(Background::Color(c.tab_active))
        } else {
            None
        };
        list = list.push(
            mouse_area(
                container(text(label).size(12).color(c.text))
                    .padding(Padding::from([4.0, 6.0]))
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        background,
                        ..Default::default()
                    }),
            )
            .on_press(Msg::ProfilesSelect(index)),
        );
    }
    if ui.is_new {
        list = list.push(
            container(
                text(format!("✎ {} (non salvato)", ui.draft.name))
                    .size(12)
                    .color(c.text),
            )
            .padding(Padding::from([4.0, 6.0])),
        );
    }

    let left = column![
        text("Profili disponibili").size(13).color(c.text),
        text(format!(
            "Estensione documento: {}",
            if ui.extension.is_empty() {
                "nessuna"
            } else {
                &ui.extension
            }
        ))
        .size(11)
        .color(c.text_dim),
        scrollable(list).height(Length::Fill),
        row![
            dynamic_button(c, "Nuovo", Msg::ProfilesNew),
            dynamic_button(c, "Duplica", Msg::ProfilesDuplicate),
            dynamic_button(c, "▲", Msg::ProfilesMove(-1)),
            dynamic_button(c, "▼", Msg::ProfilesMove(1)),
        ]
        .spacing(6),
        row![
            dynamic_button(
                c,
                &format!(
                    "Imposta per {}",
                    if ui.extension.is_empty() {
                        "l'estensione"
                    } else {
                        &ui.extension
                    }
                ),
                Msg::ProfilesSetActive,
            ),
            dynamic_button(c, "Automatico", Msg::ProfilesClearActive),
        ]
        .spacing(6),
    ]
    .spacing(8)
    .width(Length::Fixed(300.0));

    let d = &ui.draft;
    let groups = row![
        column![
            text("Gruppo file").size(11).color(c.text_dim),
            text_input("1", &d.error_file_group)
                .on_input(|value| Msg::ProfilesField(ProfileField::ErrorFileGroup, value))
                .size(12)
                .padding(Padding::from([4.0, 6.0])),
        ]
        .spacing(2)
        .width(Length::FillPortion(1)),
        column![
            text("Gruppo riga").size(11).color(c.text_dim),
            text_input("2", &d.error_line_group)
                .on_input(|value| Msg::ProfilesField(ProfileField::ErrorLineGroup, value))
                .size(12)
                .padding(Padding::from([4.0, 6.0])),
        ]
        .spacing(2)
        .width(Length::FillPortion(1)),
        column![
            text("Gruppo colonna").size(11).color(c.text_dim),
            text_input("0", &d.error_column_group)
                .on_input(|value| Msg::ProfilesField(ProfileField::ErrorColumnGroup, value))
                .size(12)
                .padding(Padding::from([4.0, 6.0])),
        ]
        .spacing(2)
        .width(Length::FillPortion(1)),
    ]
    .spacing(8);

    let source = ui.source.label();
    // Campi solo-LaTeX (parser errori latex, backend bibliografico)
    // mostrati solo per i profili LaTeX: per gli altri sono fuorvianti.
    let is_latex_profile = {
        let ext_latex = d.extensions.split([' ', ',', ';']).any(|ext| {
            matches!(
                ext.trim().trim_start_matches('.'),
                "tex" | "ltx" | "sty" | "cls" | "bib"
            )
        });
        let cmds = format!("{} {} {}", d.compile, d.build, d.run).to_lowercase();
        ext_latex
            || [
                "latexmk",
                "pdflatex",
                "xelatex",
                "lualatex",
                "tectonic",
                "arara",
                "bibtex",
                "biber",
                "makeindex",
                "latex ",
            ]
            .iter()
            .any(|needle| cmds.contains(needle))
    };
    let mut details = column![
        row![
            text(format!("Dettaglio profilo · {source}"))
                .size(14)
                .color(c.text),
            Space::new().width(Length::Fill),
            dynamic_button(c, "Salva profilo", Msg::ProfilesSave),
            dynamic_button(c, "Ripristina", Msg::ProfilesReset),
            dynamic_button(c, "Elimina", Msg::ProfilesDelete),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center),
        text(
            "Variabili: ${FILE}, ${DIR}, ${FILENAME}, ${BASENAME}, ${BASEFILE}, ${EXT}, \
             ${LINE}, ${COL}, ${OUTDIR}, ${ROOT}"
        )
        .size(10)
        .color(c.text_dim),
        profile_input(c, "Nome", &d.name, ProfileField::Name),
        profile_input(
            c,
            "Estensioni (separate da spazio o virgola)",
            &d.extensions,
            ProfileField::Extensions
        ),
        profile_input(c, "Compila →", &d.compile, ProfileField::Compile),
        profile_input(c, "Esegui →", &d.run, ProfileField::Run),
        profile_input(c, "Build →", &d.build, ProfileField::Build),
        profile_input(
            c,
            "Directory output (vuota = cartella del progetto)",
            &d.output_directory,
            ProfileField::OutputDirectory
        ),
        row![
            text("Build su RAM disk (tmpfs, $XDG_RUNTIME_DIR)")
                .size(13)
                .color(c.text)
                .width(Length::Fill),
            text(if d.ramdisk { "On" } else { "Off" })
                .size(12)
                .color(c.text_dim),
            settings_button(
                c,
                if d.ramdisk { "Disattiva" } else { "Attiva" },
                Msg::ProfilesField(ProfileField::Ramdisk, (!d.ramdisk).to_string()),
            ),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center),
        if is_latex_profile {
            row![
                container(profile_input(
                    c,
                    "Error parser (latex o vuoto)",
                    &d.error_parser,
                    ProfileField::ErrorParser
                ))
                .width(Length::FillPortion(1)),
                container(profile_input(
                    c,
                    "Error regex",
                    &d.error_regex,
                    ProfileField::ErrorRegex
                ))
                .width(Length::FillPortion(2)),
            ]
            .spacing(8)
            .into()
        } else {
            profile_input(c, "Error regex", &d.error_regex, ProfileField::ErrorRegex)
        },
        groups,
        if is_latex_profile {
            row![
                container(profile_input(
                    c,
                    "Backend bibliografico (auto/bibtex/biber/none)",
                    &d.bib_backend,
                    ProfileField::BibBackend
                ))
                .width(Length::FillPortion(1)),
                container(profile_input(
                    c,
                    "Env (NOME=valore; NOME2=valore2)",
                    &d.env,
                    ProfileField::Env
                ))
                .width(Length::FillPortion(2)),
            ]
            .spacing(8)
            .into()
        } else {
            profile_input(
                c,
                "Env (NOME=valore; NOME2=valore2)",
                &d.env,
                ProfileField::Env,
            )
        },
        row![
            container(profile_input(
                c,
                "Hook pre-build",
                &d.pre_hook,
                ProfileField::PreHook
            ))
            .width(Length::FillPortion(1)),
            container(profile_input(
                c,
                "Hook post-build",
                &d.post_hook,
                ProfileField::PostHook
            ))
            .width(Length::FillPortion(1)),
        ]
        .spacing(8),
        profile_input(
            c,
            "Pipeline (nome | comando | stop_on_error; passo2 | ...)",
            &d.pipeline,
            ProfileField::Pipeline
        ),
    ]
    .spacing(8);
    let project = ui
        .project_config
        .as_ref()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "nessun .notepadpq-build.json nel progetto".to_string());
    details = details.push(text(project).size(10).color(c.text_dim));
    if !ui.message.is_empty() {
        details = details.push(text(ui.message.clone()).size(11).color(c.text));
    }

    let right = scrollable(details).height(Length::Fill);

    let body = row![
        left,
        container(Space::new().width(Length::Fixed(1.0)))
            .height(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(c.border)),
                ..Default::default()
            }),
        right,
    ]
    .spacing(14)
    .height(Length::Fill);

    let panel = container(
        column![
            row![
                text("Profili di compilazione").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::ProfilesClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            body,
        ]
        .spacing(12),
    )
    .width(Length::Fixed(980.0))
    .max_height(state.window_size.1 - 80.0)
    .padding(Padding::from(20))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::ProfilesClose)
    .into()
}

/// Report live del tester regex: campione = selezione o documento,
/// limitato a 1.000.000 caratteri per non bloccare la UI a ogni tasto.
fn regex_tester_report(state: &State, pattern: &str) -> String {
    let (sample, _) = current_text_or_selection(state);
    let truncated = sample.chars().count() > 1_000_000;
    let sample: String = if truncated {
        sample.chars().take(1_000_000).collect()
    } else {
        sample
    };
    let prefix = if truncated {
        "(campione limitato a 1.000.000 caratteri)\n"
    } else {
        ""
    };
    match tools::regex_report(pattern, &sample) {
        Ok(report) => format!("{prefix}{report}"),
        Err(error) => format!("{prefix}Espressione non valida: {error}"),
    }
}

/// Overlay «Selettore colore» (traduttore upstream): input con
/// anteprima e rappresentazioni CSS/RGB/HSL inseribili o copiabili.
fn color_picker_overlay(state: &State) -> Element<'_, Msg> {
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
            row = row.push(settings_button(
                c,
                "Inserisci",
                Msg::ColorInsert(value.clone()),
            ));
            row = row.push(settings_button(c, "Copia", Msg::ColorCopy(value.clone())));
        }
        rows = rows.push(row);
    }
    let swatch_color = parsed.map(|(r, g, b)| Color::from_rgb8(r, g, b));
    let panel = container(
        column![
            row![
                text("Selettore colore").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::ColorClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            row![
                text_input("Colore (#RGB, nome CSS, rgb(…))", &picker.input)
                    .style(qt_line_edit_style(c))
                    .id(COLOR_INPUT)
                    .on_input(Msg::ColorInput)
                    .padding(Padding::from([6.0, 10.0]))
                    .width(Length::Fill),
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
                }),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            if parsed.is_none() {
                text("Colore non valido").size(12).color(c.text_dim)
            } else {
                text("Rappresentazioni:").size(12).color(c.text_dim)
            },
            rows,
        ]
        .spacing(12),
    )
    .width(Length::Fixed(520.0))
    .padding(Padding::from(24))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::ColorClose)
    .into()
}

/// Overlay «Tester espressioni regolari» con risultati live.
fn regex_tester_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(tester) = &state.regex_tester else {
        return Space::new().into();
    };
    let panel = container(
        column![
            row![
                text("Tester espressioni regolari").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::RegexTesterClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            text("Campione: selezione o documento corrente")
                .size(12)
                .color(c.text_dim),
            text_input("Espressione regolare", &tester.pattern)
                .style(qt_line_edit_style(c))
                .id(REGEX_TESTER_INPUT)
                .on_input(Msg::RegexTesterInput)
                .padding(Padding::from([6.0, 10.0])),
            scrollable(text(tester.report.clone()).size(12).color(c.text))
                .height(Length::Fixed(220.0)),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(560.0))
    .padding(Padding::from(24))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::RegexTesterClose)
    .into()
}

/// Overlay «Impostazioni LanguageTool» (come il dialogo plugin
/// upstream): endpoint HTTP, comando del server locale, lingua e
/// limite caratteri; persistiti in `languagetool/*`.
/// Dialogo «Impostazioni AI»: endpoint/modello nelle impostazioni, chiave
/// API nel file segreti dedicato (0600). Campo vuoto = non cambiare.
fn ai_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let field = |label: &'static str, value: &str, index: u8| {
        let id = match index {
            0 => AI_ENDPOINT_INPUT,
            1 => AI_MODEL_INPUT,
            _ => AI_KEY_INPUT,
        };
        row![
            text(label)
                .size(13)
                .color(c.text)
                .width(Length::Fixed(150.0)),
            text_input("", value)
                .style(qt_line_edit_style(c))
                .id(id)
                .on_input(move |input| Msg::AiInput(index, input))
                .padding(Padding::from([6.0, 10.0]))
                .width(Length::Fill),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center)
    };
    let key_field = row![
        text("Chiave API")
            .size(13)
            .color(c.text)
            .width(Length::Fixed(150.0)),
        text_input(
            if state.settings.ai_api_key().is_empty() {
                "non impostata"
            } else {
                "•••••••• (invariata se vuoto)"
            },
            &state.ai_key_draft,
        )
        .secure(true)
        .style(qt_line_edit_style(c))
        .id(AI_KEY_INPUT)
        .on_input(|input| Msg::AiInput(2, input))
        .padding(Padding::from([6.0, 10.0]))
        .width(Length::Fill),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);
    let panel = container(
        column![
            row![
                text("Impostazioni AI").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::AiClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            field("Endpoint", &state.ai_endpoint, 0),
            field("Modello", &state.ai_model, 1),
            key_field,
            text("Endpoint vuoto = OpenAI di default; modello vuoto = gpt-4o-mini. La chiave è salvata in un file segreti separato (permessi 0600), mai in settings.toml. Le variabili OXIPAD_AI_* hanno precedenza.")
                .size(11)
                .color(c.text_dim),
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Salva", Msg::AiSave),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(560.0))
    .padding(Padding::from(24))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center),
    )
    .on_press(Msg::AiClose)
    .into()
}

fn languagetool_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let field = |label: &'static str, value: &str, index: u8| {
        let id = match index {
            0 => LT_ENDPOINT_INPUT,
            1 => LT_COMMAND_INPUT,
            2 => LT_LANGUAGE_INPUT,
            _ => LT_MAX_INPUT,
        };
        row![
            text(label)
                .size(13)
                .color(c.text)
                .width(Length::Fixed(150.0)),
            text_input("", value)
                .style(qt_line_edit_style(c))
                .id(id)
                .on_input(move |input| Msg::LtInput(index, input))
                .padding(Padding::from([6.0, 10.0]))
                .width(Length::Fill),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center)
    };
    let panel = container(
        column![
            row![
                text("Impostazioni LanguageTool").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::LtClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            settings_toggle_row(
                c,
                "Controllo grammaticale attivo",
                state.settings.languagetool_enabled(),
                SettingKind::LanguageToolEnabled
            ),
            settings_toggle_row(
                c,
                "Avvio automatico server locale",
                state.settings.languagetool_auto_start(),
                SettingKind::LanguageToolAutoStart
            ),
            field("Endpoint", &state.lt_endpoint, 0),
            field("Comando server", &state.lt_command, 1),
            field("Lingua", &state.lt_language, 2),
            field("Max caratteri", &state.lt_max_chars, 3),
            text("Auto-avvio: se il server locale non risponde, il controllo lo avvia (se il binario è nel PATH) e riprova una volta; disattivarlo lascia solo l'errore spiegato. Il controllo grammaticale segue l'interruttore «Controllo grammaticale».")
                .size(11)
                .color(c.text_dim),
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Salva", Msg::LtSave),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(560.0))
    .padding(Padding::from(24))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::LtClose)
    .into()
}

/// Overlay «Preferenze Formatter» (come upstream): un comando per
/// linguaggio, stato di disponibilità nel PATH e format-on-save.
fn formatter_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let mut rows = column![].spacing(8);
    for (index, (lang, _)) in FORMATTER_LANGS.iter().enumerate() {
        let command = state
            .fmt_commands
            .get(index)
            .map(String::as_str)
            .unwrap_or_default();
        let exe = command.split_whitespace().next().unwrap_or_default();
        let status = match latex_tools::resolve_in_path(exe) {
            Some(path) => format!("trovato: {}", path.display()),
            None => "non trovato nel PATH".to_string(),
        };
        rows = rows.push(
            row![
                text(lang.to_string())
                    .size(13)
                    .color(c.text)
                    .width(Length::Fixed(95.0)),
                text_input("", command)
                    .style(qt_line_edit_style(c))
                    .id(iced::widget::Id::from(format!("oxi-fmt-{index}")))
                    .on_input(move |value| Msg::FmtInput(index as u8, value))
                    .padding(Padding::from([5.0, 8.0]))
                    .width(Length::Fill),
                text(status)
                    .size(11)
                    .color(c.text_dim)
                    .width(Length::Fixed(190.0)),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        );
    }
    let panel =
        container(
            column![
            row![
                text("Preferenze Formatter").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::FmtClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            text("Comando per linguaggio (vuoto = default). `{stdin}` o `-` = stdin del formatter.")
                .size(11)
                .color(c.text_dim),
            rows,
            dynamic_button(
                c,
                &format!(
                    "{} Formatta automaticamente al salvataggio",
                    if state.fmt_draft_on_save { "●" } else { "○" }
                ),
                Msg::FmtToggleOnSave,
            ),
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Salva", Msg::FmtSave),
            ]
            .spacing(8),
        ]
            .spacing(12),
        )
        .width(Length::Fixed(720.0))
        .padding(Padding::from(24))
        .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::FmtClose)
    .into()
}

/// Overlay «Modifica tema»: colori UI del tema attivo salvati come
/// tema personalizzato (token e resto invariati dal tema di base).
fn theme_editor_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let mut rows = column![].spacing(8);
    for (index, key) in themes::THEME_UI_KEYS.iter().enumerate() {
        let value = state
            .th_fields
            .get(index)
            .map(String::as_str)
            .unwrap_or_default();
        rows = rows.push(
            row![
                text(key.to_string())
                    .size(13)
                    .color(c.text)
                    .width(Length::Fixed(150.0)),
                text_input("#rrggbb", value)
                    .style(qt_line_edit_style(c))
                    .on_input(move |input| Msg::ThemeEditorInput(index as u8, input))
                    .padding(Padding::from([6.0, 10.0]))
                    .width(Length::Fill),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        );
    }
    let panel = container(
        column![
            row![
                text("Modifica tema").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::ThemeEditorClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            {
                // Anteprima dal vivo: campione colorato con i token del tema
                // corrente (i campi UI qui sotto ne cambiano lo sfondo).
                let palette = theme_palette(&state.settings);
                let seg = |label: &'static str, class: oxi_editor::HighlightClass| {
                    text(label)
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(palette.syntax.color(class))
                };
                container(
                    column![
                        row![
                            seg("fn ", oxi_editor::HighlightClass::Keyword),
                            seg("main", oxi_editor::HighlightClass::Function),
                            seg("() {  ", oxi_editor::HighlightClass::Default),
                            seg("// commento", oxi_editor::HighlightClass::Comment),
                        ],
                        row![
                            seg("    return ", oxi_editor::HighlightClass::Keyword),
                            seg("\"testo\"", oxi_editor::HighlightClass::String),
                            seg(" + ", oxi_editor::HighlightClass::Operator),
                            seg("42", oxi_editor::HighlightClass::Number),
                        ],
                    ]
                    .spacing(2),
                )
                .padding(Padding::from([8.0, 10.0]))
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(palette.background)),
                    ..Default::default()
                })
            },
            row![
                text("Nome")
                    .size(13)
                    .color(c.text)
                    .width(Length::Fixed(150.0)),
                text_input("Nome del tema", &state.th_name)
                    .style(qt_line_edit_style(c))
                    .on_input(|value| Msg::ThemeEditorInput(
                        themes::THEME_UI_KEYS.len() as u8,
                        value
                    ))
                    .padding(Padding::from([6.0, 10.0]))
                    .width(Length::Fill),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            rows,
            text("Il salvataggio crea (o sostituisce) un tema personalizzato e lo attiva.")
                .size(11)
                .color(c.text_dim),
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Salva e attiva", Msg::ThemeEditorSave),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(520.0))
    .padding(Padding::from(24))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::ThemeEditorClose)
    .into()
}

/// Menu contestuale dell'editor (click destro): azioni su
/// selezione e marchi, ancorato al punto del click.
/// Menu popup contestuale generico (outline, file browser, clipboard,
/// toolbar, risultati): ancorato all'ultima posizione del mouse.
fn popup_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(menu) = &state.popup_menu else {
        return Space::new().into();
    };
    let mut list = column![].spacing(4);
    for entry in &menu.items {
        match entry {
            PopupItem::Item(label, message) => {
                list = list.push(dynamic_button(c, label, message.clone()));
            }
            PopupItem::Sep => {
                list = list.push(settings_divider(c));
            }
        }
    }
    let panel = container(scrollable(list).height(Length::Shrink))
        .max_height(520.0)
        .width(Length::Fixed(260.0))
        .padding(Padding::from(10))
        .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(
            column![
                Space::new().height(Length::Fixed(menu.y.max(0.0))),
                row![
                    Space::new().width(Length::Fixed(menu.x.max(0.0))),
                    mouse_area(panel).on_press(Msg::PanelPress)
                ],
            ]
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .on_press(Msg::PopupClose)
    .into()
}

fn editor_context_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(cm) = &state.context_menu else {
        return Space::new().into();
    };
    let item = |label: &'static str, action: Action| {
        settings_button(c, label, Msg::ContextMenuRun(action))
    };
    let item_dyn = |label: String, message: Msg| dynamic_button(c, &label, message);
    let item_off = |label: &'static str| {
        container(text(label).size(13).color(c.text_dim))
            .padding(Padding::from([7.0, 16.0]))
            .width(Length::Fill)
            .into()
    };
    let item_off_short = |label: &str| {
        container(text(label.to_string()).size(13).color(c.text_dim))
            .padding(Padding::from([7.0, 16.0]))
            .width(Length::Fill)
            .into()
    };
    let editor = state.active_editor();
    let has_selection = editor.is_some_and(|e| !e.selection().is_empty());
    let read_only = editor.is_some_and(|e| e.is_read_only());
    let spell_on = state.settings.spell_check();
    let word = editor.and_then(word_at_cursor).filter(|(_, _, w)| {
        w.chars().count() >= 3 && !w.chars().all(|c| !c.is_alphabetic() || c.is_uppercase())
    });
    let is_markdown = editor.is_some_and(|e| e.highlight_mode() == HighlightMode::Markdown);
    let is_latex = editor.is_some_and(|e| e.highlight_mode() == HighlightMode::Latex);
    let wikilink = if is_markdown {
        editor.and_then(wikilink_at_cursor)
    } else {
        None
    };
    let latex_key = if is_latex {
        editor.and_then(latex_key_at_cursor)
    } else {
        None
    };
    let selection_text = editor
        .map(|e| e.selected_text().to_string())
        .unwrap_or_default();
    let tabular = {
        let lines: Vec<&str> = selection_text.lines().filter(|l| !l.is_empty()).collect();
        lines.len() >= 2
            && (selection_text.contains('\t')
                || lines.iter().all(|l| l.contains(',') || l.contains(';')))
    };
    let mut items: Vec<Element<'_, Msg>> = Vec::new();
    if has_selection && !read_only {
        items.push(item("Taglia", Action::Cut));
    } else {
        items.push(item_off("Taglia"));
    }
    if has_selection {
        items.push(item("Copia", Action::Copy));
    } else {
        items.push(item_off("Copia"));
    }
    items.push(item("Incolla", Action::Paste));
    items.push(settings_divider(c));
    items.push(item("Seleziona tutto", Action::SelectAll));
    if spell_on {
        items.push(settings_divider(c));
        let current = state.settings.dictionary_language();
        for (code, label) in [
            ("it", "Italiano"),
            ("en", "English"),
            ("de", "Deutsch"),
            ("fr", "Français"),
            ("es", "Español"),
            ("pl", "Polski"),
        ] {
            let mark = if current == code { "✓ " } else { "  " };
            items.push(item_dyn(
                format!("Dizionario: {mark}{label}"),
                Msg::ContextMenuRun(Action::SetDictionary(code)),
            ));
        }
        if let Some((start, end, ref word_text)) = word {
            let code = state.settings.dictionary_language();
            for suggestion in spell_suggestions(word_text, &code) {
                items.push(item_dyn(
                    suggestion.clone(),
                    Msg::SpellReplace(start, end, suggestion),
                ));
            }
            items.push(item_dyn(
                format!("Aggiungi «{word_text}» al dizionario"),
                Msg::SpellAddWord(word_text.clone()),
            ));
            items.push(item_dyn(
                format!("Ignora «{word_text}»"),
                Msg::SpellIgnoreWord(word_text.clone()),
            ));
        }
    }
    if let Some(editor_ref) = editor {
        let caret = editor_ref.cursor().0 as usize;
        let lt = languagetool_entries_at(&state.plugin_output, editor_ref.text(), caret);
        if !lt.is_empty() {
            items.push(settings_divider(c));
            for (start, end, message, suggestions) in &lt {
                items.push(item_off_short(&format!("LanguageTool: {message}")));
                items.push(item_dyn(
                    "Seleziona nel documento".to_string(),
                    Msg::SpellSelect(*start, *end),
                ));
                for suggestion in suggestions {
                    items.push(item_dyn(
                        format!("Sostituisci con: {suggestion}"),
                        Msg::SpellReplace(*start, *end, suggestion.clone()),
                    ));
                }
            }
        }
    }
    if tabular {
        items.push(settings_divider(c));
        items.push(item(
            "Converti in tabella Markdown",
            Action::ConvertTableMarkdown,
        ));
        items.push(item(
            "Converti in tabella LaTeX tabularx",
            Action::ConvertTableLatex,
        ));
    }
    items.push(settings_divider(c));
    items.push(item("Vai al corrispondente", Action::GotoMatch));
    if let Some(target) = wikilink {
        items.push(item_dyn(
            format!("Apri wikilink «{target}»"),
            Msg::OpenWikilink(target),
        ));
    }
    if latex_key.is_some() {
        items.push(item_dyn(
            "Vai alla definizione".to_string(),
            Msg::SemanticJump,
        ));
    }
    if let Some((_, _, word_text)) = &word {
        items.push(settings_divider(c));
        items.push(item_dyn(
            format!("texdoc: {word_text}"),
            Msg::OpenExternalUrl(format!("https://texdoc.org/serve/{word_text}/0")),
        ));
        items.push(item_dyn(
            format!("CTAN: {word_text}"),
            Msg::OpenExternalUrl(format!(
                "https://ctan.org/search?phrase={}",
                word_text.replace(' ', "%20")
            )),
        ));
    }
    items.push(settings_divider(c));
    items.push(item_dyn(
        "Chiedi all'AI".to_string(),
        Msg::ContextMenuRun(Action::Plugin("oxipad.ai".to_string(), "chat".to_string())),
    ));
    items.push(item_dyn(
        "Cerca su Wikipedia".to_string(),
        Msg::ContextMenuRun(Action::Plugin(
            "oxipad.websearch".to_string(),
            "wikipedia".to_string(),
        )),
    ));
    items.push(item_dyn(
        "Cerca sul web (DuckDuckGo)".to_string(),
        Msg::ContextMenuRun(Action::Plugin(
            "oxipad.websearch".to_string(),
            "duckduckgo".to_string(),
        )),
    ));
    items.push(settings_divider(c));
    for color in 1..=5u8 {
        let label: &'static str = match color {
            1 => "Segna con colore 1",
            2 => "Segna con colore 2",
            3 => "Segna con colore 3",
            4 => "Segna con colore 4",
            _ => "Segna con colore 5",
        };
        items.push(item(label, Action::MarkWithColor(color)));
    }
    items.push(item("Rimuovi tutti i mark", Action::ClearMarks));
    let count = items.len();
    let mut list = column![].spacing(4);
    for entry in items {
        list = list.push(entry);
    }
    let panel_content: Element<'_, Msg> = if count > 14 {
        scrollable(list).height(Length::Fixed(480.0)).into()
    } else {
        list.into()
    };
    let panel = container(panel_content)
        .width(Length::Fixed(290.0))
        .padding(Padding::from(10))
        .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(
            column![
                Space::new().height(Length::Fixed(cm.y.max(0.0))),
                row![
                    Space::new().width(Length::Fixed(cm.x.max(0.0))),
                    mouse_area(panel).on_press(Msg::PanelPress)
                ],
            ]
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .on_press(Msg::ContextMenuClose)
    .into()
}

/// Menu contestuale di una scheda: apri cartella, pin nei recenti,
/// chiusura e ricarica del documento.
fn tab_context_overlay(state: &State, tab: TabId) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let path = state
        .model
        .snapshot()
        .tabs
        .iter()
        .find(|entry| entry.id == tab)
        .and_then(|entry| entry.path.clone());
    let pinned = path
        .as_ref()
        .is_some_and(|path| state.settings.pinned_paths().contains(path));
    let item = |label: &'static str, action: Action| {
        settings_button(c, label, Msg::TabContextRun(action, tab))
    };
    let item_off = |label: &'static str| {
        container(text(label).size(13).color(c.text_dim))
            .padding(Padding::from([7.0, 16.0]))
            .width(Length::Fill)
            .into()
    };
    let has_path = path.is_some();
    let mut rows: Vec<Element<'_, Msg>> = vec![
        item("Chiudi", Action::Close),
        item("Chiudi gli altri", Action::CloseOthers),
        item("Chiudi tutti", Action::CloseAll),
        settings_divider(c),
    ];
    if has_path {
        rows.push(item("Copia percorso del file", Action::CopyPath));
        rows.push(item(
            "Apri cartella contenente",
            Action::OpenContainingFolder,
        ));
        rows.push(item("Apri terminale qui", Action::ToolsOpenTerminal));
    } else {
        rows.push(item_off("Copia percorso del file"));
        rows.push(item_off("Apri cartella contenente"));
        rows.push(item_off("Apri terminale qui"));
    }
    rows.push(settings_divider(c));
    rows.push(item("Clona documento", Action::CloneDocument));
    if pinned {
        rows.push(item("Rimuovi dai fissati", Action::PinRecentToggle));
    } else {
        rows.push(item("Fissa nei recenti", Action::PinRecentToggle));
    }
    let mut list = column![].spacing(4);
    for entry in rows {
        list = list.push(entry);
    }
    let panel = container(list)
        .width(Length::Fixed(240.0))
        .padding(Padding::from(10))
        .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(
            column![
                Space::new().height(Length::Fixed(36.0)),
                row![
                    Space::new().width(Length::Fixed(8.0)),
                    mouse_area(panel).on_press(Msg::PanelPress)
                ],
            ]
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .on_press(Msg::ContextMenuClose)
    .into()
}

fn settings_overlay(state: &State) -> Element<'_, Msg> {
    let settings = &state.settings;
    let c = chrome(state);
    let tab_names = [
        "Editor",
        "Aspetto",
        "File",
        "Completamento",
        "Anteprima",
        "Build",
        "Function List",
        "AI",
        "Lingua",
    ];
    // Linguette di lunghezza uguale: FillPortion(1) ciascuna riempie
    // la larghezza del pannello (niente più "Function List" su due
    // righe e "Lingua" tagliata fuori).
    let mut tab_row = row![].spacing(4);
    for (index, name) in tab_names.iter().enumerate() {
        let active = state.settings_tab == index;
        let bg = if active { c.panel } else { c.tab_idle };
        tab_row = tab_row.push(
            mouse_area(
                container(text(*name).size(11).color(c.text))
                    .width(Length::FillPortion(1))
                    .align_x(iced::Alignment::Center)
                    .padding(Padding::from([6.0, 4.0]))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(bg)),
                        border: Border {
                            color: c.border,
                            width: 1.0,
                            radius: iced::border::Radius {
                                top_left: 6.0,
                                top_right: 6.0,
                                bottom_right: 0.0,
                                bottom_left: 0.0,
                            },
                        },
                        ..Default::default()
                    }),
            )
            .on_press(Msg::SettingsTab(index)),
        );
    }
    let mut body = column![].spacing(12);
    match state.settings_tab {
        0 => {
            body = body.push(settings_group(
                c,
                "Editor",
                column![
                    text("Editor").size(12).color(c.text_dim),
                    settings_numeric_row(
                        c,
                        "Dimensione carattere",
                        settings.font_size().to_string(),
                        Msg::SettingsFont(-1),
                        Msg::SettingsFont(1),
                    ),
                    settings_numeric_row(
                        c,
                        "Larghezza tab",
                        settings.tab_width().to_string(),
                        Msg::SettingsTabWidth(-1),
                        Msg::SettingsTabWidth(1),
                    ),
                    settings_numeric_row(
                        c,
                        "Larghezza pannello laterale",
                        state.panels.left_width.to_string(),
                        Msg::SettingsLeftWidth(-20),
                        Msg::SettingsLeftWidth(20),
                    ),
                    combo_row(
                        c,
                        "Famiglia carattere",
                        settings
                            .font_family()
                            .unwrap_or_else(|| "Automatica".to_string()),
                        Msg::SettingsFontFamilyPrompt
                    ),
                    settings_toggle_row(
                        c,
                        "Numeri di riga",
                        settings.show_line_numbers(),
                        SettingKind::LineNumbers
                    ),
                    settings_toggle_row(
                        c,
                        "Word wrap",
                        settings.word_wrap(),
                        SettingKind::WordWrap
                    ),
                    settings_toggle_row(
                        c,
                        "Minimap",
                        settings.show_minimap(),
                        SettingKind::Minimap
                    ),
                    settings_toggle_row(
                        c,
                        "Usa tabulazioni (invece di spazi)",
                        settings.use_tabs(),
                        SettingKind::UseTabs
                    ),
                    settings_toggle_row(
                        c,
                        "Indentazione automatica",
                        settings.auto_indent(),
                        SettingKind::AutoIndent
                    ),
                    settings_toggle_row(
                        c,
                        "Abilita modalità Vim",
                        settings.vim_mode_enabled(),
                        SettingKind::VimMode
                    ),
                    settings_numeric_row(
                        c,
                        "Colonna guida (0 = spenta)",
                        settings.edge_column().to_string(),
                        Msg::SettingsEdgeColumn(-1),
                        Msg::SettingsEdgeColumn(1),
                    ),
                    settings_numeric_row(
                        c,
                        "Zona morta dattilografo (righe)",
                        settings.typewriter_deadzone().to_string(),
                        Msg::SettingsTypewriterDeadzone(-1),
                        Msg::SettingsTypewriterDeadzone(1),
                    ),
                ]
                .spacing(12)
                .into(),
            ));
        }
        1 => {
            body = body.push(settings_group(
                c,
                "Aspetto",
                column![
                    text("Aspetto").size(12).color(c.text_dim),
                    row![
                        text("Tema attivo")
                            .size(14)
                            .color(c.text)
                            .width(Length::Fill),
                        text(settings.theme_name()).size(12).color(c.text_dim),
                        settings_button(c, "Scegli tema…", Msg::ThemeChoose),
                        settings_button(c, "Importa…", Msg::ThemeImport),
                        settings_button(c, "Esporta…", Msg::ThemeExport),
                        settings_button(c, "Modifica tema…", Msg::ThemeEditorOpen),
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                    settings_toggle_row(
                        c,
                        "Segui tema di sistema",
                        settings.follow_system_theme(),
                        SettingKind::FollowSystemTheme,
                    ),
                    settings_toggle_row(c, "Toolbar", settings.toolbar(), SettingKind::Toolbar),
                    settings_toggle_row(
                        c,
                        "Statusbar",
                        settings.statusbar(),
                        SettingKind::Statusbar
                    ),
                ]
                .spacing(12)
                .into(),
            ));
        }
        2 => {
            body = body.push(settings_group(
                c,
                "File",
                column![
                    text("File").size(12).color(c.text_dim),
                    choice_row(
                        c,
                        "Encoding predefinito",
                        [
                            "UTF-8",
                            "UTF-8-BOM",
                            "Latin-1",
                            "CP1252",
                            "GB2312",
                            "UTF-16"
                        ]
                        .iter()
                        .map(|v| v.to_string())
                        .collect(),
                        settings.default_encoding(),
                        Msg::SettingsEncodingPick
                    ),
                    choice_row(
                        c,
                        "Line ending predefinito",
                        ["LF", "CRLF", "CR"].iter().map(|v| v.to_string()).collect(),
                        settings.default_line_ending_name().to_string(),
                        Msg::SettingsLineEndingPick
                    ),
                    settings_toggle_row(
                        c,
                        "Crea backup al salvataggio (.bak)",
                        settings.backup_on_save(),
                        SettingKind::BackupOnSave
                    ),
                    settings_toggle_row(
                        c,
                        "Rimuovi spazi in coda al salvataggio",
                        settings.trim_trailing_on_save(),
                        SettingKind::TrimTrailing
                    ),
                    settings_toggle_row(
                        c,
                        "Aggiungi nuova riga a fine file",
                        settings.add_newline_eof(),
                        SettingKind::AddNewlineEof
                    ),
                    settings_toggle_row(
                        c,
                        "Autosave alla perdita di focus",
                        settings.autosave_on_focus_loss(),
                        SettingKind::AutosaveOnFocusLoss
                    ),
                    settings_toggle_row(
                        c,
                        "Ricarica file modificati su disco",
                        settings.autoreload_on_change(),
                        SettingKind::AutoreloadOnChange
                    ),
                    settings_toggle_row(
                        c,
                        "Carica i documenti solo all'attivazione (sessione)",
                        settings.defer_session_tabs(),
                        SettingKind::DeferSessionTabs
                    ),
                    settings_numeric_row(
                        c,
                        "Differisci i tab sotto (MB, 0 = mai)",
                        settings.defer_tabs_threshold_mb().to_string(),
                        Msg::SettingsDeferThreshold(-1),
                        Msg::SettingsDeferThreshold(1),
                    ),
                    settings_numeric_row(
                        c,
                        "Numero massimo file recenti",
                        settings.recent_max().to_string(),
                        Msg::SettingsRecentMax(-5),
                        Msg::SettingsRecentMax(5),
                    ),
                    settings_toggle_row(
                        c,
                        "Autobackup periodico dei buffer modificati",
                        settings.autobackup_enabled(),
                        SettingKind::AutobackupEnabled
                    ),
                    settings_toggle_row(
                        c,
                        "Autosave nella directory di backup",
                        settings.autosave_to_backup(),
                        SettingKind::AutosaveToBackup
                    ),
                    settings_numeric_row(
                        c,
                        "Intervallo autobackup (minuti)",
                        settings.autobackup_interval_min().to_string(),
                        Msg::SettingsAutobackupInterval(-1),
                        Msg::SettingsAutobackupInterval(1),
                    ),
                    combo_row(
                        c,
                        "Directory autobackup",
                        if settings.autobackup_dir().is_empty() {
                            "accanto al file".to_string()
                        } else {
                            settings.autobackup_dir()
                        },
                        Msg::SettingsAutobackupDirPrompt
                    ),
                    settings_divider(c),
                    text("Sessione").size(12).color(c.text_dim),
                    settings_toggle_row(
                        c,
                        "Ripristina sessione",
                        settings.restore_session(),
                        SettingKind::RestoreSession
                    ),
                    settings_toggle_row(
                        c,
                        "Ripristina buffer non salvati",
                        settings.restore_unsaved_buffers(),
                        SettingKind::RestoreUnsaved
                    ),
                ]
                .spacing(12)
                .into(),
            ));
        }
        3 => {
            body = body.push(settings_group(
                c,
                "Autocompletamento",
                column![
                    text("Autocompletamento").size(12).color(c.text_dim),
                    settings_toggle_row(
                        c,
                        "Abilita autocompletamento",
                        settings.autocomplete_enabled(),
                        SettingKind::AutocompleteEnabled
                    ),
                    row![
                        dynamic_button(
                            c,
                            &format!(
                                "{} Parole da tutti i tab",
                                if settings.autocomplete_flag("cross_tab") {
                                    "●"
                                } else {
                                    "○"
                                }
                            ),
                            Msg::SettingsAutocompleteToggle("cross_tab"),
                        ),
                        dynamic_button(
                            c,
                            &format!(
                                "{} Snippet",
                                if settings.autocomplete_flag("snippets") {
                                    "●"
                                } else {
                                    "○"
                                }
                            ),
                            Msg::SettingsAutocompleteToggle("snippets"),
                        ),
                        dynamic_button(
                            c,
                            &format!(
                                "{} Dizionari API",
                                if settings.autocomplete_flag("api_dict") {
                                    "●"
                                } else {
                                    "○"
                                }
                            ),
                            Msg::SettingsAutocompleteToggle("api_dict"),
                        ),
                        dynamic_button(
                            c,
                            &format!(
                                "{} LSP",
                                if settings.autocomplete_flag("lsp") {
                                    "●"
                                } else {
                                    "○"
                                }
                            ),
                            Msg::SettingsAutocompleteToggle("lsp"),
                        ),
                    ]
                    .spacing(8),
                    settings_numeric_row(
                        c,
                        "Attiva dopo (caratteri)",
                        settings.autocomplete_threshold().to_string(),
                        Msg::SettingsAutocompleteThreshold(-1),
                        Msg::SettingsAutocompleteThreshold(1),
                    ),
                    combo_row(
                        c,
                        "Directory CWL (latex/cwl_directories)",
                        settings.cwl_directories().join("; "),
                        Msg::SettingsCwlPrompt
                    ),
                ]
                .spacing(12)
                .into(),
            ));
        }
        4 => {
            body = body.push(settings_group(
                c,
                "Anteprima",
                column![
                    text("Anteprima").size(12).color(c.text_dim),
                    settings_numeric_row(
                        c,
                        "Ritardo anteprima (ms)",
                        settings.preview_delay_ms().to_string(),
                        Msg::SettingsPreviewDelay(-100),
                        Msg::SettingsPreviewDelay(100),
                    ),
                    settings_toggle_row(
                        c,
                        "Sincronizzazione cursore ↔ anteprima",
                        settings.preview_sync_cursor(),
                        SettingKind::PreviewSyncCursor
                    ),
                    settings_toggle_row(
                        c,
                        "Rendering diagrammi Mermaid",
                        settings.preview_mermaid(),
                        SettingKind::PreviewMermaid
                    ),
                    combo_row(
                        c,
                        "Visualizzatore PDF esterno",
                        settings
                            .preview_external_viewer()
                            .unwrap_or_else(|| "predefinito".to_string()),
                        Msg::SettingsExternalViewerPrompt
                    ),
                ]
                .spacing(12)
                .into(),
            ));
        }
        5 => {
            body = body.push(settings_group(
                c,
                "Build",
                column![
                    text("Build").size(12).color(c.text_dim),
                    settings_toggle_row(
                        c,
                        "Salva prima di compilare",
                        settings.save_before_build(),
                        SettingKind::SaveBeforeBuild
                    ),
                    settings_toggle_row(
                        c,
                        "Rispetta % !TEX program",
                        settings.respect_magic_program(),
                        SettingKind::RespectMagicProgram
                    ),
                    settings_toggle_row(
                        c,
                        "Tieni sempre visibile il pannello di output",
                        settings.panel_always(),
                        SettingKind::PanelAlways
                    ),
                    settings_toggle_row(
                        c,
                        "Compila automaticamente al salvataggio",
                        settings.trigger_on_save(),
                        SettingKind::TriggerOnSave
                    ),
                    settings_toggle_row(
                        c,
                        "Errori unificati (LSP + Build)",
                        settings.unified_errors(),
                        SettingKind::UnifiedErrors
                    ),
                    settings_numeric_row(
                        c,
                        "Timeout compilazione (s, 0 = mai)",
                        settings.build_timeout().to_string(),
                        Msg::SettingsTimeout(-30),
                        Msg::SettingsTimeout(30),
                    ),
                    settings_numeric_row(
                        c,
                        "Max righe output",
                        settings.build_output_max_lines().to_string(),
                        Msg::SettingsOutputMax(-1000),
                        Msg::SettingsOutputMax(1000),
                    ),
                    combo_row(
                        c,
                        "Terminale esterno (build/terminal_cmd)",
                        if settings.terminal_cmd().is_empty() {
                            "automatico (pannello interno)".to_string()
                        } else {
                            settings.terminal_cmd()
                        },
                        Msg::SettingsTerminalPrompt
                    ),
                ]
                .spacing(12)
                .into(),
            ));
        }
        6 => {
            body = body.push(settings_group(
                c,
                "Function List",
                column![
                    text("Function List").size(12).color(c.text_dim),
                    FUNCTION_LIST_KINDS
                        .iter()
                        .fold(column![].spacing(4), |rows, kind| {
                            let hidden =
                                settings.hidden_kinds().get(*kind).copied().unwrap_or(false);
                            rows.push(dynamic_button(
                                c,
                                &format!("{} Mostra {}", if hidden { "○" } else { "●" }, kind),
                                Msg::FunctionListToggleKind((*kind).to_string()),
                            ))
                        }),
                    text("Preset per linguaggio").size(12).color(c.text_dim),
                    function_presets::bundled_presets().iter().fold(
                        column![].spacing(4),
                        |rows, preset| {
                            let disabled = settings.disabled_presets().contains(&preset.language);
                            let label = if preset.display_name.is_empty() {
                                preset.language.clone()
                            } else {
                                preset.display_name.clone()
                            };
                            rows.push(dynamic_button(
                                c,
                                &format!("{} {}", if disabled { "○" } else { "●" }, label),
                                Msg::FlPresetToggle(preset.language.clone()),
                            ))
                        }
                    ),
                    settings_toggle_row(
                        c,
                        "Parser di progetto per LaTeX multi-file",
                        settings.latex_prefer_project_parser(),
                        SettingKind::LatexProjectParser
                    ),
                ]
                .spacing(12)
                .into(),
            ));
        }
        7 => {
            body = body.push(settings_group(
                c,
                "AI",
                column![
                    text("AI").size(12).color(c.text_dim),
                    {
                        let endpoint = settings.ai_endpoint();
                        text(format!(
                            "Endpoint: {}",
                            if endpoint.is_empty() {
                                "(default OpenAI)"
                            } else {
                                endpoint.as_str()
                            }
                        ))
                        .size(12)
                        .color(c.text)
                    },
                    {
                        let model = settings.ai_model();
                        text(format!(
                            "Modello: {}",
                            if model.is_empty() {
                                "(default gpt-4o-mini)"
                            } else {
                                model.as_str()
                            }
                        ))
                        .size(12)
                        .color(c.text)
                    },
                    row![
                        settings_button(c, "Impostazioni AI…", Msg::AiOpen),
                        Space::new().width(Length::Fill),
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                    text("Le variabili d'ambiente OXIPAD_AI_* hanno precedenza sulle impostazioni salvate qui.")
                        .size(11)
                        .color(c.text_dim),
                ]
                .spacing(12)
                .into(),
            ));
        }
        _ => {
            body = body.push(settings_group(c, "Lingua", column![
            text("Lingua").size(12).color(c.text_dim),
            row![
                text("Interfaccia")
                    .size(14)
                    .color(c.text)
                    .width(Length::Fill),
                text(i18n::language_display(
                    &i18n::effective_language(&state.settings)
                ))
                .size(12)
                .color(c.text_dim),
                settings_button(c, "Scegli lingua…", Msg::LanguageChoose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            text("I menu seguono la lingua scelta; il resto dell'interfaccia resta in italiano finché la traduzione non è completa.")
                .size(11)
                .color(c.text_dim),
            settings_divider(c),
            text("LanguageTool").size(12).color(c.text_dim),
            settings_toggle_row(
                c,
                "Controllo grammaticale",
                settings.languagetool_enabled(),
                SettingKind::LanguageToolEnabled
            ),
            row![
                settings_button(c, "Impostazioni LanguageTool…", Msg::LtOpen),
                Space::new().width(Length::Fill),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),

            settings_divider(c),
            text("Formatter").size(12).color(c.text_dim),
            row![
                settings_button(c, "Impostazioni formatter…", Msg::FmtOpen),
                Space::new().width(Length::Fill),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            ]
            .spacing(12).into()));
        }
    }
    let panel = container(
        column![
            row![
                text("Preferenze").size(16).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "✕", Msg::SettingsClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            tab_row,
            scrollable(body).height(Length::Shrink),
            settings_divider(c),
            text(format!("File: {}", settings.path().display()))
                .size(11)
                .color(c.text_dim),
            row![
                settings_button(c, "Ripristina predefiniti", Msg::SettingsResetDefaults),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::SettingsClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        ]
        .spacing(12)
        .height(Length::Shrink),
    )
    .width(Length::Fixed(800.0))
    .height(Length::Shrink)
    .padding(Padding::from(24))
    .style(move |_| container::Style {
        background: Some(Background::Color(c.panel)),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    });
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

/// Overlay «Personalizza barra degli strumenti…»: mostra/nasconde i pulsanti
/// della barra principale, con ripristino dei default.
/// Pulizia lista toolbar come upstream: niente separatori doppi, né in
/// testa né in coda, né lista di soli separatori.
fn toolbar_cleanup(items: &mut Vec<String>) {
    let mut cleaned: Vec<String> = Vec::with_capacity(items.len());
    for item in items.drain(..) {
        if item == "|" && cleaned.last().is_none_or(|last: &String| last == "|") {
            continue;
        }
        cleaned.push(item);
    }
    while cleaned.last().is_some_and(|last| last == "|") {
        cleaned.pop();
    }
    *items = if cleaned.iter().all(|item| item == "|") {
        toolbars::default_toolbar_items()
    } else {
        cleaned
    };
}

fn toolbar_customize_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let list = state.settings.toolbar_items();
    let query = state.toolbar_customize_query.trim().to_lowercase();
    let matches = |label: &str| query.is_empty() || label.to_lowercase().contains(&query);
    let catalog = toolbars::toolbar_items();
    let label_of = |key: &str| {
        catalog
            .iter()
            .find(|item| item.key == key)
            .map_or_else(|| key.to_string(), |item| item.label.to_string())
    };
    let mut rows = column![].spacing(4);
    rows = rows.push(
        text("Nella barra (ordine e separatori salvati)")
            .size(12)
            .color(c.text_dim)
            .width(Length::Fill),
    );
    for (index, key) in list.iter().enumerate() {
        let label = if key == "|" {
            "― separatore ―".to_string()
        } else {
            label_of(key)
        };
        if !matches(&label) {
            continue;
        }
        rows = rows.push(
            row![
                text(label).size(13).color(c.text).width(Length::Fill),
                settings_button(c, "▲", Msg::ToolbarMoveItem(index, -1)),
                settings_button(c, "▼", Msg::ToolbarMoveItem(index, 1)),
                settings_button(c, "Nascondi", Msg::ToolbarToggleItem(key.clone())),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center),
        );
    }
    let available: Vec<_> = catalog
        .iter()
        .filter(|item| !list.iter().any(|key| key == item.key) && matches(item.label))
        .collect();
    if !available.is_empty() {
        rows = rows.push(
            text("Disponibili")
                .size(12)
                .color(c.text_dim)
                .width(Length::Fill),
        );
        let mut group = "";
        for item in available {
            if item.group != group {
                group = item.group;
                rows = rows.push(
                    text(group.to_string())
                        .size(11)
                        .color(c.text_dim)
                        .width(Length::Fill),
                );
            }
            rows = rows.push(
                row![
                    text(item.label.to_string())
                        .size(13)
                        .color(c.text)
                        .width(Length::Fill),
                    settings_button(c, "Mostra", Msg::ToolbarToggleItem(item.key.to_string()),),
                ]
                .spacing(10)
                .align_y(iced::Alignment::Center),
            );
        }
    }
    let search = text_input("Cerca pulsante…", &state.toolbar_customize_query)
        .style(qt_line_edit_style(c))
        .on_input(Msg::ToolbarCustomizeSearch)
        .padding(Padding::from([6.0, 10.0]))
        .width(Length::Fill);
    let panel = container(
        column![
            row![
                text("Personalizza barra degli strumenti")
                    .size(20)
                    .color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::ToolbarClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            text("Scegli i pulsanti da mostrare nella barra principale.")
                .size(12)
                .color(c.text_dim),
            search,
            scrollable(rows).height(Length::Fixed(340.0)),
            settings_divider(c),
            row![
                settings_button(c, "Aggiungi separatore", Msg::ToolbarAddSeparator),
                settings_button(c, "Ripristina predefiniti", Msg::ToolbarReset),
                Space::new().width(Length::Fill),
            ]
            .spacing(8),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(560.0))
    .padding(Padding::from(24))
    .style(move |_| container::Style {
        background: Some(Background::Color(c.panel_alt)),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    });
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

fn confirm_overlay(c: Chrome, dark: bool) -> Element<'static, Msg> {
    let discard = mouse_area(
        container(text("Discard").size(13).color(Color::WHITE))
            .padding(Padding::from([6.0, 16.0]))
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.45, 0.20, 0.20))),
                border: Border {
                    color: Color::from_rgb(0.60, 0.28, 0.28),
                    width: 1.0,
                    radius: 3.0.into(),
                },
                ..Default::default()
            }),
    )
    .on_press(Msg::ResolveClose(CloseReply::Discard));
    let cancel = mouse_area(
        container(text("Cancel").size(13).color(c.text))
            .padding(Padding::from([6.0, 16.0]))
            .style(move |_| container::Style {
                background: Some(Background::Color(c.panel_alt)),
                border: Border {
                    color: c.border,
                    width: 1.0,
                    radius: 3.0.into(),
                },
                ..Default::default()
            }),
    )
    .on_press(Msg::ResolveClose(CloseReply::Cancel));
    let panel = container(
        column![
            text("Chiudere il documento senza salvare?")
                .size(15)
                .color(c.text),
            row![discard, cancel].spacing(8),
        ]
        .spacing(14),
    )
    .width(Length::Fixed(380.0))
    .padding(Padding::from(16))
    .style(move |_| overlay_style(c, dark));
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

/// Voci della palette: `(percorso, azione, scorciatoia)`. Solo voci attive;
/// il filtro richiede tutte le parole della ricerca, in qualsiasi ordine.
fn filtered_actions(state: &State) -> Vec<(String, Action, String)> {
    let words: Vec<&str> = state.palette_query.split_whitespace().collect();
    let menus = state.menus();
    let mut scored: Vec<(i32, String, Action, String)> = menu::leaves(&menus)
        .into_iter()
        .filter_map(|(path, entry)| match entry {
            Entry::Item {
                action,
                shortcut,
                enabled: true,
                ..
            } => {
                // Fuzzy per parola (sottosequenza con bonus di confine):
                // «salvat» trova «Salva tutto», «mn» trova «main».
                let mut total = 0i32;
                for word in &words {
                    total += oxi_fuzzy::score(word, &path)?.0;
                }
                Some((total, path, action.clone(), shortcut.to_string()))
            }
            _ => None,
        })
        .collect();
    // Stabile: a pari punteggio resta l'ordine dei menu.
    scored.sort_by_key(|(score, ..)| std::cmp::Reverse(*score));
    scored
        .into_iter()
        .take(60)
        .map(|(_, path, action, shortcut)| (path, action, shortcut))
        .collect()
}

/// Tiene la voce scelta della palette dentro le righe visibili: senza
/// questo, con più di 14 risultati le frecce spostavano la selezione su
/// comandi non disegnati e Invio ne eseguiva uno invisibile.
fn palette_scroll_task(state: &State) -> Task<Msg> {
    let top = (state.palette_selection as f32 - 6.0).max(0.0) * PALETTE_ROW_H;
    operation::scroll_to(
        PALETTE_LIST,
        iced::widget::scrollable::AbsoluteOffset {
            x: Some(0.0),
            y: Some(top),
        },
    )
}

fn palette_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let entries = filtered_actions(state);
    let mut list = column![].spacing(1);
    for (index, (path, action, shortcut)) in entries.iter().enumerate() {
        let selected = index == state.palette_selection;
        let background = if selected {
            if dark {
                Color::from_rgb(0.20, 0.42, 0.78)
            } else {
                Color::from_rgb(0.80, 0.87, 0.98)
            }
        } else {
            Color::TRANSPARENT
        };
        let fg = if selected && dark {
            Color::WHITE
        } else {
            c.text
        };
        let row = row![
            text(path.clone()).size(13).color(fg),
            Space::new().width(Length::Fill),
            text(shortcut.clone())
                .size(12)
                .color(if selected && dark { fg } else { c.text_dim }),
        ]
        .align_y(iced::alignment::Vertical::Center);
        let item = container(row)
            .width(Length::Fill)
            .padding(Padding::from([5.0, 10.0]))
            .style(move |_| container::Style {
                background: Some(Background::Color(background)),
                border: Border {
                    radius: 4.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });
        list = list.push(mouse_area(item).on_press(Msg::PaletteRun(action.clone())));
    }
    if entries.is_empty() {
        list = list.push(
            container(text("Nessun comando").size(12).color(c.text_dim))
                .padding(Padding::from([5.0, 10.0])),
        );
    }
    let input = text_input(
        "Cerca un comando… (es. «ordina», «salva tutto»)",
        &state.palette_query,
    )
    .style(qt_line_edit_style(c))
    .id(PALETTE_INPUT)
    .on_input(Msg::PaletteInput)
    .on_submit(Msg::PaletteSubmit)
    .padding(Padding::from([6.0, 10.0]));
    let list: Element<'_, Msg> = if entries.is_empty() {
        list.into()
    } else {
        scrollable(list)
            .id(PALETTE_LIST)
            .height(Length::Fixed(PALETTE_ROWS * PALETTE_ROW_H))
            .into()
    };
    let panel = container(column![input, list].spacing(6))
        .width(Length::Fixed(640.0))
        .padding(Padding::from(8))
        .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Top)
            .padding(Padding::from([60.0, 0.0])),
    )
    .on_press(Msg::PaletteClose)
    .into()
}

/// Interpreta `riga` o `riga:colonna` (1-based) per l'overlay «Vai a…».
fn parse_goto_anything_line(query: &str) -> Option<(u64, u64)> {
    let (line, column) = match query.split_once(':') {
        Some((line, column)) => (line, Some(column)),
        None => (query, None),
    };
    let line = line.parse::<u64>().ok().filter(|line| *line > 0)?;
    let column = match column {
        Some(column) => column.parse::<u64>().ok().filter(|column| *column > 0)?,
        None => 1,
    };
    Some((line, column))
}

/// I file di testo/sorgente valgono più degli artefatti di build (.aux,
/// .log, .pdf...) quando il filtro corrisponde a entrambi.
fn goto_file_rank(path: &Path) -> u8 {
    let extension = path
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    if matches!(
        extension.as_str(),
        "tex"
            | "md"
            | "markdown"
            | "txt"
            | "rs"
            | "py"
            | "c"
            | "h"
            | "cpp"
            | "hpp"
            | "js"
            | "ts"
            | "json"
            | "toml"
            | "yaml"
            | "yml"
            | "html"
            | "css"
            | "bib"
            | "typ"
            | "sh"
    ) {
        0
    } else {
        1
    }
}

/// Voci visibili: riga esplicita, poi file e simboli che contengono tutte le
/// parole cercate (come la palette comandi).
fn goto_anything_matches(state: &State) -> Vec<GotoTarget> {
    let query = state.goto_anything_query.trim().to_lowercase();
    let mut out = Vec::new();
    if let Some((line, column)) = parse_goto_anything_line(&query) {
        out.push(GotoTarget::line(line, column));
    }
    if query.is_empty() {
        out.extend(state.goto_anything_all.iter().cloned());
    } else {
        let words: Vec<&str> = query.split_whitespace().collect();
        let mut scored: Vec<(i32, GotoTarget)> = state
            .goto_anything_all
            .iter()
            .chain(state.goto_lsp_symbols.iter())
            .filter_map(|target| {
                let mut total = 0i32;
                for word in &words {
                    total += oxi_fuzzy::score(word, &target.haystack)?.0;
                }
                Some((total, target.clone()))
            })
            .collect();
        // Ranking storico primario (nome sopra percorso, sorgenti sopra
        // artefatti di build); il punteggio fuzzy ordina a parità.
        scored.sort_by(|(score_a, a), (score_b, b)| {
            let rank = |target: &GotoTarget| {
                let source_rank = match &target.kind {
                    GotoKind::File(path) => goto_file_rank(path),
                    GotoKind::Line { .. } | GotoKind::Symbol { .. } => 0,
                };
                (
                    !target.primary().to_lowercase().contains(&query),
                    source_rank,
                )
            };
            rank(a).cmp(&rank(b)).then_with(|| score_b.cmp(score_a))
        });
        out.extend(scored.into_iter().map(|(_, target)| target));
    }
    out.truncate(200);
    out
}

/// Tutte le voci dell'overlay per lo stato corrente. Calcolate all'apertura:
/// i file e i simboli non cambiano mentre si digita il filtro.
fn goto_targets(state: &State) -> Vec<GotoTarget> {
    let mut targets: Vec<GotoTarget> = goto_project_files(state)
        .into_iter()
        .map(GotoTarget::file)
        .collect();
    let path = active_path(state);
    if let Some((latex_path, text, files)) = state.active_latex_sources() {
        push_latex_symbols(&mut targets, latex_path.as_ref(), &text, files);
    } else if state
        .active_editor()
        .is_some_and(|editor| editor.highlight_mode() == HighlightMode::Markdown)
    {
        push_markdown_symbols(state, &mut targets, path);
    }
    targets
}

fn push_goto_file(files: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>, path: PathBuf) {
    if !path.is_file() {
        return;
    }
    let key = path.canonicalize().unwrap_or_else(|_| path.clone());
    if seen.insert(key) {
        files.push(path);
    }
}

fn collect_goto_files(
    directory: &Path,
    depth: usize,
    files: &mut Vec<PathBuf>,
    seen: &mut HashSet<PathBuf>,
) {
    if depth > 4 || files.len() >= 600 {
        return;
    }
    let Ok(read) = fs::read_dir(directory) else {
        return;
    };
    let mut entries: Vec<_> = read.flatten().collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            if BROWSER_SKIP.contains(&name.as_ref()) {
                continue;
            }
            collect_goto_files(&path, depth + 1, files, seen);
        } else {
            push_goto_file(files, seen, path);
        }
    }
}

fn goto_project_files(state: &State) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut seen = HashSet::new();
    for tab in state.model.snapshot().tabs.iter() {
        if let Some(path) = &tab.path {
            push_goto_file(&mut files, &mut seen, path.clone());
        }
    }
    if let Some((_, _, latex_files)) = state.active_latex_sources() {
        for file in latex_files {
            push_goto_file(&mut files, &mut seen, file);
        }
    }
    let start = active_path(state)
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| state.file_browser_root.clone());
    collect_goto_files(&start, 0, &mut files, &mut seen);
    files.sort_by(|a, b| {
        let name = |path: &PathBuf| {
            path.file_name()
                .map(|name| name.to_string_lossy().to_lowercase())
                .unwrap_or_default()
        };
        name(a)
            .cmp(&name(b))
            .then_with(|| a.to_string_lossy().cmp(&b.to_string_lossy()))
    });
    files.truncate(600);
    files
}

fn push_latex_symbols(
    targets: &mut Vec<GotoTarget>,
    path: Option<&PathBuf>,
    text: &str,
    files: Vec<PathBuf>,
) {
    let mut sources = Vec::new();
    let mut seen = HashSet::new();
    let current = path.and_then(|path| path.canonicalize().ok());
    if files.is_empty() {
        sources.push(IndexedSource::new(path.cloned(), text.to_string()));
    }
    for file in files {
        let canonical = file.canonicalize().unwrap_or_else(|_| file.clone());
        if !seen.insert(canonical.clone()) {
            continue;
        }
        let content = if current.as_ref() == Some(&canonical) {
            text.to_string()
        } else {
            fs::read_to_string(&file).unwrap_or_default()
        };
        sources.push(IndexedSource::new(Some(file), content));
    }
    let index = LatexIndex::build(sources, path.cloned());
    for section in &index.sections {
        targets.push(GotoTarget::symbol(
            format!("§ {} {}", section.icon, section.name),
            section.file.clone().or_else(|| path.cloned()),
            section.line as u64,
        ));
    }
    for definition in &index.definitions {
        if definition.kind == "label" {
            targets.push(GotoTarget::symbol(
                format!("\\label{{{}}}", definition.key),
                definition.file.clone().or_else(|| path.cloned()),
                definition.line as u64,
            ));
        }
    }
}

fn push_markdown_symbols(state: &State, targets: &mut Vec<GotoTarget>, path: Option<PathBuf>) {
    let Some(editor) = state.active_editor() else {
        return;
    };
    for (index, line) in editor.text().lines().enumerate() {
        let trimmed = line.trim_start();
        let level = trimmed.chars().take_while(|c| *c == '#').count();
        if level == 0 || level > 6 {
            continue;
        }
        let name = trimmed[level..].trim();
        if name.is_empty() {
            continue;
        }
        targets.push(GotoTarget::symbol(
            format!("{} {name}", "#".repeat(level)),
            path.clone(),
            index as u64,
        ));
    }
}

fn run_goto_target(state: &mut State, target: GotoTarget) {
    use GotoKind::{File, Line, Symbol};
    state.goto_anything_open = false;
    state.set_editor_keyboard(true);
    match target.kind {
        File(path) => {
            let label = path.display().to_string();
            if state.open_path_at(path, 1, 1) {
                state.status = format!("Aperto {label}");
            } else {
                state.status = format!("Impossibile aprire {label}");
            }
        }
        Line { line, column } => {
            let Some(editor) = state.active_editor_mut() else {
                return;
            };
            let at = textops::offset_of_line(editor.text(), line as usize, column as usize);
            editor.set_selection(Selection::caret(ByteOffset(at as u64)));
            editor.ensure_cursor_visible();
            state.status = format!("Riga {line}:{column}");
        }
        Symbol { path, line } => {
            let moved = if let Some(path) = path {
                state.open_path_at(path, line + 1, 1)
            } else if let Some(editor) = state.active_editor_mut() {
                let at = editor.offset_for(line, 0);
                editor.set_selection(Selection::caret(at));
                editor.ensure_cursor_visible();
                true
            } else {
                false
            };
            if moved {
                state.status = format!("Riga {}", line + 1);
            } else {
                state.status = "Simbolo non raggiungibile".to_string();
            }
        }
    }
}

fn goto_anything_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let entries = goto_anything_matches(state);
    let mut list = column![].spacing(1);
    for (index, target) in entries.iter().take(14).enumerate() {
        let selected = index == state.goto_anything_selection;
        let background = if selected {
            if dark {
                Color::from_rgb(0.20, 0.42, 0.78)
            } else {
                Color::from_rgb(0.80, 0.87, 0.98)
            }
        } else {
            Color::TRANSPARENT
        };
        let fg = if selected && dark {
            Color::WHITE
        } else {
            c.text
        };
        let item = container(text(target.label.clone()).size(13).color(fg))
            .width(Length::Fill)
            .padding(Padding::from([5.0, 10.0]))
            .style(move |_| container::Style {
                background: Some(Background::Color(background)),
                border: Border {
                    radius: 4.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });
        list = list.push(mouse_area(item).on_press(Msg::GotoAnythingRun(index)));
    }
    if entries.is_empty() {
        list = list.push(
            container(
                text("Nessun file, riga o simbolo")
                    .size(12)
                    .color(c.text_dim),
            )
            .padding(Padding::from([5.0, 10.0])),
        );
    }
    let input = text_input(
        "File, riga[:colonna] o simbolo… (es. «doc», «12:5», «Introduzione»)",
        &state.goto_anything_query,
    )
    .style(qt_line_edit_style(c))
    .id(GOTO_ANYTHING_INPUT)
    .on_input(Msg::GotoAnythingInput)
    .on_submit(Msg::GotoAnythingSubmit)
    .padding(Padding::from([6.0, 10.0]));
    let panel = container(
        column![
            text("Vai a…").size(13).color(c.text),
            input,
            list,
            text("Invio: apri  ·  ↑↓: scegli  ·  Esc: chiudi")
                .size(11)
                .color(c.text_dim),
        ]
        .spacing(6),
    )
    .width(Length::Fixed(720.0))
    .padding(Padding::from(8))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Top)
            .padding(Padding::from([60.0, 0.0])),
    )
    .on_press(Msg::GotoAnythingClose)
    .into()
}

/// Stile comune dei pannelli sovrapposti (palette, trova, vai a riga).
/// Niente `Shadow`: con tiny-skia viene disegnata sopra il contenuto.
fn overlay_style(c: Chrome, dark: bool) -> container::Style {
    container::Style {
        background: Some(Background::Color(if dark {
            c.panel_alt
        } else {
            Color::WHITE
        })),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

fn goto_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let total = state.active_editor().map_or(0, Editor::line_count);
    let input = text_input(
        &format!("Riga (1–{total}), opzionale :colonna"),
        &state.goto_query,
    )
    .style(qt_line_edit_style(c))
    .id(GOTO_INPUT)
    .on_input(Msg::GotoInput)
    .on_submit(Msg::GotoSubmit)
    .padding(Padding::from([6.0, 10.0]));
    let panel = container(
        column![
            text("Vai alla riga").size(13).color(c.text),
            input,
            text("Invio: vai  ·  Esc: chiudi")
                .size(11)
                .color(c.text_dim),
        ]
        .spacing(6),
    )
    .width(Length::Fixed(380.0))
    .padding(Padding::from(10))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Top)
            .padding(Padding::from([60.0, 0.0])),
    )
    .on_press(Msg::GotoClose)
    .into()
}

fn sort_dialog_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let mut choices = column![
        text("Ordina righe").size(13).color(c.text),
        text("Criterio").size(11).color(c.text_dim),
    ]
    .spacing(6);
    for choice in SORT_CHOICES {
        choices = choices.push(
            iced::widget::Radio::new(choice.label(), choice, Some(state.sort_choice), |picked| {
                Msg::SortPick(picked)
            })
            .text_size(12.0)
            .width(Length::Fill)
            .style(move |_, _status| iced::widget::radio::Style {
                background: Background::Color(c.panel),
                dot_color: c.text,
                border_width: 1.0,
                border_color: c.border,
                text_color: Some(c.text),
            }),
        );
    }
    let panel = container(
        column![
            choices,
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Annulla", Msg::SortClose),
                settings_button(c, "OK", Msg::SortSubmit),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(420.0))
    .padding(Padding::from(16))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center),
    )
    .on_press(Msg::SortClose)
    .into()
}

/// Dialogo «Imposta pagina» (formato, orientamento, margini, stampante),
/// sul modello dei dialoghi Qt di NotePadPQ.
fn page_setup_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let paper_button = |paper: &'static str| {
        let mark = if state.page_paper_draft == paper {
            "✓ "
        } else {
            ""
        };
        dynamic_button(
            c,
            &format!("{mark}{paper}"),
            Msg::PageSetupPaper(paper.to_string()),
        )
    };
    let orient_button = |label: &'static str, landscape: bool| {
        let mark = if state.page_landscape_draft == landscape {
            "✓ "
        } else {
            ""
        };
        dynamic_button(
            c,
            &format!("{mark}{label}"),
            Msg::PageSetupOrientation(landscape),
        )
    };
    let margin_field = |label: &'static str, index: u8| {
        column![
            text(label).size(11).color(c.text_dim),
            text_input("mm", &state.page_margins_draft[usize::from(index)])
                .style(qt_line_edit_style(c))
                .on_input(move |value| Msg::PageSetupMargin(index, value))
                .padding(Padding::from([5.0, 8.0])),
        ]
        .spacing(2)
        .width(Length::FillPortion(1))
    };
    let panel = container(
        column![
            text("Imposta pagina").size(18).color(c.text),
            text("Formato carta").size(12).color(c.text_dim),
            row![
                paper_button("A3"),
                paper_button("A4"),
                paper_button("A5"),
                paper_button("B5"),
                paper_button("Letter"),
                paper_button("Legal"),
            ]
            .spacing(6),
            text("Orientamento").size(12).color(c.text_dim),
            row![
                orient_button("Verticale", false),
                orient_button("Orizzontale", true),
            ]
            .spacing(6),
            text("Margini (mm)").size(12).color(c.text_dim),
            row![
                margin_field("Superiore", 0),
                margin_field("Inferiore", 1),
                margin_field("Sinistro", 2),
                margin_field("Destro", 3),
            ]
            .spacing(8),
            text(format!("Stampante: {}", state.page_printer))
                .size(12)
                .color(c.text_dim),
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Annulla", Msg::PageSetupClose),
                settings_button(c, "Salva", Msg::PageSetupSave),
            ]
            .spacing(8),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(520.0))
    .padding(Padding::from(20))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center),
    )
    .on_press(Msg::PageSetupClose)
    .into()
}

/// Dialogo «Stampa»: stampante predefinita e impostazione di pagina,
/// conferma esplicita prima dell'invio allo spooler.
fn print_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let (paper, margins) = state.settings.page_setup();
    let orient = if state.settings.page_landscape() {
        "orizzontale"
    } else {
        "verticale"
    };
    let panel = container(
        column![
            text("Stampa").size(18).color(c.text),
            text(format!("Documento: {}", active_name(state)))
                .size(13)
                .color(c.text),
            text(format!("Stampante: {}", state.page_printer))
                .size(12)
                .color(c.text_dim),
            text(format!(
                "Pagina: {paper} {orient} · margini {} {} {} {} mm",
                margins[0], margins[1], margins[2], margins[3]
            ))
            .size(12)
            .color(c.text_dim),
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Annulla", Msg::PrintClose),
                settings_button(c, "Stampa", Msg::PrintNow),
            ]
            .spacing(8),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(440.0))
    .padding(Padding::from(20))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center),
    )
    .on_press(Msg::PrintClose)
    .into()
}

fn prompt_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(prompt) = &state.prompt else {
        return Space::new().into();
    };
    let input = text_input(&prompt.hint, &prompt.value)
        .style(qt_line_edit_style(c))
        .id(PROMPT_INPUT)
        .on_input(Msg::PromptInput)
        .on_submit(Msg::PromptSubmit)
        .padding(Padding::from([6.0, 10.0]));
    let panel = container(
        column![
            text(prompt.title.clone()).size(13).color(c.text),
            input,
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Annulla", Msg::PromptClose),
                settings_button(c, "OK", Msg::PromptSubmit),
            ]
            .spacing(8),
        ]
        .spacing(8),
    )
    .width(Length::Fixed(420.0))
    .padding(Padding::from(16))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center),
    )
    .on_press(Msg::PromptClose)
    .into()
}

fn chooser_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(chooser) = &state.chooser else {
        return Space::new().into();
    };
    let mut list = column![text(chooser.title.clone()).size(13).color(c.text)].spacing(4);
    for (index, label) in chooser.items.iter().enumerate() {
        list = list.push(
            mouse_area(
                container(text(label.clone()).size(12).color(c.text))
                    .padding(Padding::from([5.0, 8.0]))
                    .width(Length::Fill),
            )
            .on_press(Msg::ChooserPick(index)),
        );
    }
    let panel = container(
        column![
            list,
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Annulla", Msg::ChooserClose),
            ]
            .spacing(8),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(360.0))
    .padding(Padding::from(16))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center),
    )
    .on_press(Msg::ChooserClose)
    .into()
}

fn info_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some((title, body)) = &state.info else {
        return Space::new().into();
    };
    let panel = container(
        column![
            row![
                text(title.clone()).size(15).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::InfoClose),
            ]
            .align_y(iced::alignment::Vertical::Center),
            scrollable(
                text(body.clone())
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(c.text)
            )
            .height(Length::Shrink),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(720.0))
    .max_height(state.window_size.1 - 120.0)
    .padding(Padding::from(16))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::InfoClose)
    .into()
}

/// Tasto premuto in forma di [`menu::Chord`]; `None` per i tasti che non
/// possono essere scorciatoie (lettere senza modificatori, frecce sinistra/
/// destra, ...).
fn pressed_chord(key: &keyboard::Key, modifiers: keyboard::Modifiers) -> Option<menu::Chord> {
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
    let menus = state.menus();
    let action = menu::action_for(&menus, &pressed)?;
    if action.editor_native() || (action.needs_editor_focus() && !state.editor_keyboard) {
        return None;
    }
    Some(run_action(state, action))
}

/// Esegue la ricerca rapida della toolbar con il motore di «Trova» e
/// seleziona l'occorrenza successiva (o precedente) rispetto alla selezione.
fn quick_search_run(state: &mut State, forward: bool) {
    let query = state.quick_search_query.trim().to_string();
    if query.is_empty() {
        return;
    }
    let Some(editor) = state.active_editor() else {
        return;
    };
    let text = editor.text().to_owned();
    let selection = editor.selection();
    let (start, end) = (selection.start().0, selection.end().0);
    let matches: Vec<(u64, u64)> = match compute_find_matches(
        &text,
        &query,
        state.find_regex,
        state.find_case_sensitive,
        state.find_whole_word,
        None,
    ) {
        Ok(matches) => matches,
        Err(error) => {
            state.find_error = Some(error);
            state.find_matches.clear();
            state.status = "Espressione di ricerca non valida".to_string();
            return;
        }
    };
    state.find_query = query.clone();
    if matches.is_empty() {
        state.find_matches.clear();
        state.find_index = 0;
        state.status = format!("«{query}» non trovato");
        return;
    }
    let count = matches.len();
    let cursor = if forward { end } else { start };
    let next = matches
        .iter()
        .position(|(at, _)| *at >= cursor)
        .unwrap_or(count);
    state.find_matches = matches;
    state.find_index = if forward {
        (next + count - 1) % count
    } else {
        next % count
    };
    find_step(state, forward);
    state.status = format!("«{query}»: {} di {count}", state.find_index + 1);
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
        case_insensitive: !state.find_case_sensitive,
        multiline: false,
        dot_all: false,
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
    if state.find_matches.is_empty() {
        state.status = "Nessuna occorrenza da sostituire".to_string();
        return;
    }
    let (start, end) = state.find_matches[state.find_index];
    let Some(editor) = state.active_editor() else {
        return;
    };
    let matched = editor.text()[start as usize..end as usize].to_string();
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
        return;
    }
    if !find_matches_are_current(state) {
        refresh_find(state);
    }
    let Some(editor) = state.active_editor() else {
        return;
    };
    let text = editor.text().to_string();
    let matches = state.find_matches.clone();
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
    state.edit_with(|source, _| {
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
    state.find_matches.clear();
    state.find_index = 0;
    state.status = format!("{count} sostituzioni");
}

/// Barra di scorrimento verticale dell'editor: clic sulla traccia per
/// saltare, trascinamento del cursore, rotella. Scorre con
/// `EditorMsg::Scroll`, come la rotella del mouse.
struct ScrollbarProgram {
    /// Righe visuali totali, visibili e prima visibile.
    total: f32,
    visible: f32,
    top: f32,
    track: Color,
    thumb: Color,
    thumb_active: Color,
    /// Pannello della vista divisa che riceve lo scorrimento.
    panel: Option<usize>,
}

impl ScrollbarProgram {
    fn thumb(&self, height: f32) -> (f32, f32) {
        if self.total <= self.visible || self.total <= 0.0 {
            return (0.0, height);
        }
        let size = (height * self.visible / self.total).clamp(24.0_f32.min(height), height);
        let range = (self.total - self.visible).max(1.0);
        let y = (height - size) * (self.top / range).clamp(0.0, 1.0);
        (y, size)
    }

    /// Prima riga per il cursore della barra con il bordo superiore in `y`.
    fn top_for(&self, y: f32, height: f32) -> f32 {
        let (_, size) = self.thumb(height);
        let span = (height - size).max(1.0);
        ((y / span).clamp(0.0, 1.0) * (self.total - self.visible).max(0.0)).round()
    }

    fn publish_delta(&self, delta: f32) -> Option<canvas::Action<Msg>> {
        (delta.abs() >= 1.0).then(|| {
            canvas::Action::publish(self.message(EditorMsg::Scroll { lines: delta })).and_capture()
        })
    }

    fn message(&self, action: EditorMsg) -> Msg {
        match self.panel {
            Some(panel) => Msg::PanelEditor(panel, action),
            None => Msg::Editor(action),
        }
    }
}

impl canvas::Program<Msg> for ScrollbarProgram {
    /// (Distanza puntatore-bordo cursore, ultima prima riga pubblicata).
    /// L'ultimo target pubblicato sta nello stato così gli eventi
    /// CursorMoved ravvicinati (mouse veloci, più eventi per frame)
    /// non ripubblicano lo stesso delta calcolato sul `top` fermo
    /// del widget: era la causa dei salti durante il trascinamento.
    type State = Option<(f32, f32)>;

    fn update(
        &self,
        grab: &mut Self::State,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Option<canvas::Action<Msg>> {
        use iced::mouse::{Button, Event as Mouse, ScrollDelta};
        let height = bounds.height;
        match event {
            iced::Event::Mouse(Mouse::ButtonPressed(Button::Left)) => {
                let position = cursor.position_in(bounds)?;
                let (y, size) = self.thumb(height);
                if position.y >= y && position.y <= y + size {
                    *grab = Some((position.y - y, self.top));
                    return Some(canvas::Action::request_redraw().and_capture());
                }
                // Clic sulla traccia: il cursore si centra sul punto.
                let target = self.top_for(position.y - size / 2.0, height);
                *grab = Some((size / 2.0, target));
                self.publish_delta(target - self.top)
            }
            iced::Event::Mouse(Mouse::CursorMoved { .. }) => {
                let (offset, last_target) = (*grab)?;
                let position = cursor.position()?;
                let target = self.top_for(position.y - bounds.y - offset, height);
                let delta = target - last_target;
                if delta.abs() < 1.0 {
                    return None;
                }
                *grab = Some((offset, target));
                self.publish_delta(delta)
            }
            iced::Event::Mouse(Mouse::ButtonReleased(Button::Left)) => {
                grab.take().map(|_| canvas::Action::request_redraw())
            }
            iced::Event::Mouse(Mouse::WheelScrolled { delta }) => {
                cursor.position_in(bounds)?;
                let lines = match delta {
                    ScrollDelta::Lines { y, .. } => -y * 3.0,
                    ScrollDelta::Pixels { y, .. } => -y / 18.0,
                };
                Some(
                    canvas::Action::publish(self.message(EditorMsg::Scroll { lines }))
                        .and_capture(),
                )
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        grab: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), self.track);
        if self.total > self.visible {
            let (y, size) = self.thumb(bounds.height);
            let hovered = cursor
                .position_in(bounds)
                .is_some_and(|p| p.y >= y && p.y <= y + size);
            let color = if grab.is_some() || hovered {
                self.thumb_active
            } else {
                self.thumb
            };
            let path = canvas::Path::rounded_rectangle(
                Point::new(2.0, y + 1.0),
                Size::new(bounds.width - 4.0, (size - 2.0).max(4.0)),
                3.0.into(),
            );
            frame.fill(&path, color);
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        grab: &Self::State,
        bounds: Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> iced::mouse::Interaction {
        if grab.is_some() {
            return iced::mouse::Interaction::Grabbing;
        }
        let (y, size) = self.thumb(bounds.height);
        let over_thumb = cursor
            .position_in(bounds)
            .is_some_and(|p| p.y >= y && p.y <= y + size);
        if over_thumb {
            iced::mouse::Interaction::Grab
        } else {
            iced::mouse::Interaction::Pointer
        }
    }
}

fn scrollbar_view(editor: &Editor, dark: bool) -> Element<'_, Msg> {
    scrollbar_view_for(editor, dark, None)
}

fn scrollbar_view_for(editor: &Editor, dark: bool, panel: Option<usize>) -> Element<'_, Msg> {
    let (track, thumb, thumb_active) = if dark {
        (
            Color::from_rgb(0.11, 0.13, 0.16),
            Color::from_rgb(0.30, 0.34, 0.40),
            Color::from_rgb(0.42, 0.47, 0.55),
        )
    } else {
        (
            Color::from_rgb(0.95, 0.95, 0.96),
            Color::from_rgb(0.75, 0.76, 0.79),
            Color::from_rgb(0.58, 0.60, 0.64),
        )
    };
    Canvas::new(ScrollbarProgram {
        total: editor.visual_line_count() as f32,
        visible: editor.viewport().0 as f32,
        top: editor.top_line() as f32,
        track,
        thumb,
        thumb_active,
        panel,
    })
    .width(Length::Fixed(16.0))
    .height(Length::Fill)
    .into()
}

fn minimap_view(editor: &Editor, background: Color, line: Color, hover: bool) -> Element<'_, Msg> {
    Canvas::new(MinimapProgram {
        editor,
        background,
        line,
        hover,
    })
    .width(Length::Fixed(120.0))
    .height(Length::Fill)
    .into()
}

/// Rettangolo di un link in frazioni dell'immagine renderizzata.
#[derive(Debug, Clone)]
struct PdfLinkHit {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    uri: Option<String>,
    dest_page: Option<usize>,
}

struct PdfClickProgram {
    page: usize,
    /// Marker SyncTeX in frazioni della pagina (x, y in 0..1).
    marker: Option<(f32, f32)>,
    /// Link cliccabili in frazioni dell'immagine (overlay upstream).
    links: Vec<PdfLinkHit>,
}

impl canvas::Program<Msg> for PdfClickProgram {
    type State = ();

    fn update(
        &self,
        _state: &mut Self::State,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Option<canvas::Action<Msg>> {
        if matches!(
            event,
            iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left))
        ) {
            let position = cursor.position_in(bounds)?;
            let x = if bounds.width > 0.0 {
                position.x / bounds.width
            } else {
                0.0
            };
            let y = if bounds.height > 0.0 {
                position.y / bounds.height
            } else {
                0.0
            };
            if let Some(hit) = self
                .links
                .iter()
                .find(|hit| x >= hit.x0 && x <= hit.x1 && y >= hit.y0 && y <= hit.y1)
            {
                return Some(
                    canvas::Action::publish(Msg::PdfLinkOpen(hit.uri.clone(), hit.dest_page))
                        .and_capture(),
                );
            }
            return Some(canvas::Action::publish(Msg::PdfClick(self.page, x, y)).and_capture());
        }
        None
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        // Niente da disegnare: nessun Frame (allocazione+blit di un
        // pixmap a pagina intera per pagina, a ogni frame, era il
        // collo principale della preview continua a CPU 100%).
        if self.links.is_empty() && self.marker.is_none() {
            return Vec::new();
        }
        let mut frame = Frame::new(renderer, bounds.size());
        if !self.links.is_empty() {
            // Un solo path per tutti i rettangoli: prima un fill+stroke
            // per link (centinaia per pagina-indice) costava ~0.7s/frame.
            let path = canvas::Path::new(|builder| {
                for hit in &self.links {
                    builder.rectangle(
                        Point::new(hit.x0 * bounds.width, hit.y0 * bounds.height),
                        Size::new(
                            ((hit.x1 - hit.x0) * bounds.width).max(2.0),
                            ((hit.y1 - hit.y0) * bounds.height).max(2.0),
                        ),
                    );
                }
            });
            frame.fill(
                &path,
                Color::from_rgba(30.0 / 255.0, 120.0 / 255.0, 1.0, 0.16),
            );
            frame.stroke(
                &path,
                canvas::Stroke::default().with_color(Color::from_rgba(
                    30.0 / 255.0,
                    120.0 / 255.0,
                    1.0,
                    0.82,
                )),
            );
        }
        if let Some((mx, my)) = self.marker {
            let x = (mx * bounds.width).clamp(0.0, (bounds.width - 10.0).max(0.0));
            let y = (my * bounds.height).clamp(0.0, (bounds.height - 10.0).max(0.0));
            frame.fill_rectangle(
                Point::new(x, y),
                Size::new(10.0, 10.0),
                Color::from_rgba8(255, 60, 60, 0.85),
            );
        }
        vec![frame.into_geometry()]
    }
}

struct MinimapProgram<'a> {
    editor: &'a Editor,
    background: Color,
    line: Color,
    hover: bool,
}

/// Posizione del mouse sulla minimappa, per l'anteprima della riga.
#[derive(Debug, Default)]
struct MinimapState {
    hover: Option<Point>,
}

impl canvas::Program<Msg> for MinimapProgram<'_> {
    type State = MinimapState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Option<canvas::Action<Msg>> {
        match event {
            iced::Event::Mouse(iced::mouse::Event::CursorMoved { .. }) if self.hover => {
                state.hover = cursor.position_in(bounds);
                Some(canvas::Action::request_redraw())
            }
            iced::Event::Mouse(iced::mouse::Event::CursorLeft) => {
                if state.hover.take().is_some() {
                    Some(canvas::Action::request_redraw())
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let bench = oxi_editor::bench::minimap_begin();
        let mut frame = Frame::new(renderer, bounds.size());
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), self.background);

        let line_count = self.editor.line_count().max(1);
        let row_h = (bounds.height / line_count as f32).max(1.0);
        let stride = ((line_count as f32 / bounds.height.max(1.0)).ceil() as u64).max(1);
        let mut y = 0.0_f32;
        let mut line_index = 0_u64;
        while line_index < line_count && y < bounds.height {
            let length = self.editor.line_text(line_index).chars().count().min(160);
            let width =
                (4.0 + (length as f32 / 160.0) * (bounds.width - 8.0)).clamp(4.0, bounds.width);
            frame.fill_rectangle(
                Point::new(2.0, y),
                Size::new(width, row_h.min(2.0)),
                self.line,
            );
            line_index += stride;
            y += row_h;
        }
        if self.hover
            && let Some(position) = state.hover
        {
            let line = minimap_line_at(position.y, bounds.height, line_count);
            let excerpt = minimap_excerpt(self.editor.line_text(line), 26);
            let box_h = 30.0_f32;
            let box_y = (position.y + 6.0).min(bounds.height - box_h).max(0.0);
            frame.fill_rectangle(
                Point::new(0.0, box_y),
                Size::new(bounds.width, box_h),
                Color::from_rgba(0.10, 0.12, 0.15, 0.94),
            );
            frame.fill_rectangle(Point::new(0.0, box_y), Size::new(2.0, box_h), self.line);
            frame.fill_text(iced::widget::canvas::Text {
                content: format!("Ln {}", line + 1),
                position: Point::new(5.0, box_y + 2.0),
                color: Color::from_rgb(0.70, 0.76, 0.84),
                size: Pixels(9.0),
                ..Default::default()
            });
            frame.fill_text(iced::widget::canvas::Text {
                content: excerpt,
                position: Point::new(5.0, box_y + 14.0),
                color: Color::from_rgb(0.86, 0.88, 0.92),
                size: Pixels(9.0),
                font: Font::MONOSPACE,
                ..Default::default()
            });
        }
        oxi_editor::bench::minimap_done(bench);
        vec![frame.into_geometry()]
    }
}

/// Riga della minimappa sotto `y` (0-based, limitata al documento).
fn minimap_line_at(y: f32, height: f32, line_count: u64) -> u64 {
    let total = line_count.max(1);
    let ratio = (y / height.max(1.0)).clamp(0.0, 1.0);
    ((ratio * total as f32).floor() as u64).min(total - 1)
}

/// Riga della minimappa troncata per l'anteprima.
fn minimap_excerpt(line: &str, max: usize) -> String {
    let line = line.trim_end_matches(['\r', '\n']);
    if line.chars().count() > max {
        let mut text: String = line.chars().take(max).collect();
        text.push('…');
        text
    } else {
        line.to_string()
    }
}

fn editor_view(state: &State) -> Element<'_, Msg> {
    let tab = state.active();
    let readonly = tab.is_some_and(|tab| state.readonly.contains(&tab));
    if readonly {
        return text("File non UTF-8: la modifica arriva con D-15")
            .size(14)
            .into();
    }
    let palette = theme_palette(&state.settings);
    let background = palette.background;
    let line_color = if state.settings.is_dark() {
        Color::from_rgb(0.38, 0.46, 0.55)
    } else {
        Color::from_rgb(0.72, 0.76, 0.80)
    };
    let body: Element<'_, Msg> = match tab.and_then(|tab| state.documents.get(&tab)) {
        Some(editor) => {
            let editor_element = editor.view_with(palette).map(Msg::Editor);
            let mut body = row![
                container(editor_element)
                    .width(Length::Fill)
                    .height(Length::Fill),
                scrollbar_view(editor, state.settings.is_dark()),
            ]
            .height(Length::Fill);
            if state.settings.show_minimap() {
                body = body.push(minimap_view(
                    editor,
                    background,
                    line_color,
                    state.settings.minimap_hover_preview(),
                ));
            }
            body.into()
        }
        None => text("Nessun documento").size(14).into(),
    };
    let base: Element<'_, Msg> = container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(background)),
            ..Default::default()
        })
        .into();
    match &state.context_menu {
        Some(cm) if cm.panel.is_none() => stack![base, editor_context_overlay(state)].into(),
        _ => base,
    }
}

fn status_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let (lines, bytes) = state
        .active()
        .and_then(|tab| state.doc_stats.get(&tab).copied())
        .unwrap_or((0, 0));
    let tab = state.active();
    let (line, column) = tab
        .and_then(|tab| state.documents.get(&tab))
        .map(|editor| editor.cursor_position())
        .unwrap_or((0, 0));
    let encoding = tab
        .and_then(|tab| state.detections.get(&tab))
        .map(|detection| detection.label)
        .unwrap_or("UTF-8");
    let language = tab
        .and_then(|tab| state.documents.get(&tab))
        .map(|editor| highlight_mode_label(editor.highlight_mode()))
        .unwrap_or("Plain");
    let overwrite = tab
        .and_then(|tab| state.documents.get(&tab))
        .is_some_and(|editor| editor.insert_mode());
    let mut details = format!(
        "{lines} righe  ·  {bytes} byte  ·  {encoding}  ·  Ln {}, Col {}",
        line + 1,
        column + 1
    );
    if overwrite {
        details.push_str("  ·  SOVRASCRIVI");
    }
    if state.settings.git_blame_inline()
        && let Some(info) = tab
            .and_then(|tab| state.git_cache.get(&tab))
            .and_then(|cache| cache.snapshot.blame_info.get(&line))
    {
        let short_sha: String = info.sha.chars().take(7).collect();
        let date = chrono::DateTime::from_timestamp(info.time, 0)
            .map_or_else(String::new, |dt| dt.format("%Y-%m-%d").to_string());
        if !info.author.is_empty() {
            details.push_str(&format!("  ·  {} {short_sha} {date}", info.author));
        }
    }
    if let Some(usage) = &state.usage {
        details.push_str("  ·  ");
        details.push_str(usage);
    }
    container(
        row![
            text(&state.status).size(12),
            Space::new().width(Length::Fill),
            setting_button(language, Msg::CycleHighlight),
            text(details).size(12),
        ]
        .spacing(8)
        .padding(Padding::from([4.0, 12.0])),
    )
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(c.bar)),
        ..Default::default()
    })
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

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
    }

    #[test]
    fn left_panel_tabs_wrap_before_overlapping_the_editor() {
        // 240 px (larghezza iniziale): due righe bilanciate, altrimenti
        // «Progetto» e la × finirebbero sopra la scheda dell'editor.
        assert_eq!(left_tab_row_sizes(240, 5), vec![3, 2]);
        assert_eq!(left_tab_row_sizes(160, 5), vec![2, 2, 1]);
        assert_eq!(left_tab_row_sizes(380, 5), vec![5]);
        assert_eq!(left_tab_row_sizes(900, 5), vec![5]);
        // Voci disabilitate: le rimanenti si riallineano su una riga.
        assert_eq!(left_tab_row_sizes(240, 2), vec![2]);
        assert_eq!(left_tab_row_sizes(240, 3), vec![3]);
        assert!(left_tab_row_sizes(240, 0).is_empty());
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
