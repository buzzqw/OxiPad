//! Menubar di OxiPad: modello dichiarativo, costruito a ogni frame dallo
//! stato reale.
//!
//! Sostituisce il dump della `QMenuBar` 2.3.0 (`fixtures/ui/menubar.json`):
//! lì 494 voci, di cui una ventina collegate. Qui ogni voce corrisponde a
//! un'[`Action`] eseguibile, spunte e abilitazioni riflettono lo stato vero e
//! le scorciatoie mostrate sono le stesse usate dal dispatcher da tastiera
//! (unica fonte: [`Entry::Item::shortcut`]). Vedi `docs/decisioni.md`, D-UI-1.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::PathBuf;

use oxi_editor::HighlightMode;
use oxi_ui_model::TabId;

use crate::latex_tools::{AuxTool, TableOp};
use crate::textops::{Case, LineOp};

/// Comandi eseguibili da menu, palette, toolbar e scorciatoie.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    // File
    New,
    NewFromTemplate(Template),
    Open,
    OpenSelectedFile,
    OpenRecent(PathBuf),
    ClearRecent,
    Save,
    SaveAs,
    SaveAll,
    Reload,
    DiffSaved,
    FileProperties,
    CloneDocument,
    GeneratePdf,
    PrintPreview,
    Print,
    PageSetup,
    RestoreRecentPick,
    ExportAs,
    Close,
    CloseOthers,
    CloseAll,
    Quit,
    // Modifica
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    DeleteSelection,
    // Modifica › Multicursore
    SelectNextOccurrence,
    SelectAllOccurrences,
    AddCursorAbove,
    AddCursorBelow,
    InsertIncrementalNumbers,
    RemoveExtraCursors,
    Lines(LineOp),
    /// `_build_menu_line` › «Ordina righe…»: dialogo con il criterio.
    SortLinesDialog,
    /// `_build_menu_line` › «Rimuovi ogni N-esima riga…».
    RemoveEveryNthDialog,
    Case(Case),
    ToggleComment,
    InsertDateTime,
    CopyPath,
    CopyName,
    ClipboardHistory,
    Preferences,
    // Inserimenti LaTeX/Markdown
    Markup(Markup),
    CommentLines,
    UncommentLines,
    AlignTable,
    ConvertTableMarkdown,
    ConvertTableLatex,
    ColumnEditor,
    WrapLines,
    SmartIndent,
    FormatDocument,
    WrapEnvironment,
    InsertLineBreak,
    Wrap(&'static str, &'static str),
    /// `_insert` di NotePadPQ: sostituisce la selezione, cursore in fondo.
    Insert(&'static str),
    /// Come `Insert`, con il cursore all'offset indicato dentro il testo.
    InsertCaret(&'static str, usize),
    /// `_insert_env(env, opzioni)`.
    Env(&'static str, &'static str),
    /// Commento magico in cima al file.
    MagicComment(&'static str),
    /// `surround_selection`: selezione (o riga) dentro un ambiente.
    SurroundEnv(&'static str),
    ToggleMath,
    PromoteSection,
    DemoteSection,
    /// `\ref` alla label successiva (`true`) o precedente.
    RefLabel(bool),
    InsertImage,
    BibFormat,
    BibSort(&'static str),
    BibDuplicates,
    /// «Scegli citazione…»: elenco delle chiavi `.bib` del progetto.
    ChooseCitation,
    /// «BibTeX Wizard…»: voce guidata campo per campo.
    BibWizard,
    /// «Importa file BibTeX…»: inserisce/aggiunge un file `.bib`.
    BibImport,
    /// «Modifica tabelle»: inserisce/elimina righe e colonne.
    Table(TableOp),
    // Strumenti progetto LaTeX
    LatexWizard,
    SymbolPalette,
    ProjectDashboard,
    BuildRecipes,
    Toolchain,
    ExternalTools,
    ToggleChktexOnSave,
    RunAux(AuxTool),
    // Cerca
    Find,
    FindNext,
    FindPrevious,
    Replace,
    FindInFiles,
    ReplaceInFiles,
    GotoAnything,
    GotoLine,
    ToggleBookmark,
    NextBookmark,
    PreviousBookmark,
    ClearBookmarks,
    MarkWithColor(u8),
    ClearMarks,
    FindOpenDocuments,
    GotoMatch,
    Palette,
    // Visualizza
    ToggleToolbar,
    CustomizeToolbar,
    ToggleQuickSearch,
    ToggleLangToolbar,
    ToggleStatusbar,
    ToggleLineNumbers,
    ToggleFoldMargin,
    ToggleWordWrap,
    ToggleMinimap,
    ToggleMinimapHover,
    ToggleTheme,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    SplitSideBySide,
    SplitTopBottom,
    RotateSplit,
    MoveTabToOtherPanel,
    ToggleSyncCursor,
    ToggleSyncZoom,
    CloseSplitView,
    ClosePanel,
    ToggleLeftPanel,
    LeftPanel(usize),
    ToggleBottomPanel,
    BottomPanel(usize),
    /// Anteprima PDF/Markdown nel pannello a destra.
    ToggleRightPanel,
    ToggleProjectManager,
    ToggleShowWhitespace,
    ToggleShowEol,
    ToggleFocusMode,
    ToggleTypewriterMode,
    ToggleGitGutter,
    ToggleGitBlame,
    CharacterPanel,
    GlobalLatexReferences,
    TogglePlainTextMode,
    // Documento
    SetLanguage(HighlightMode),
    SetLanguageAuto,
    NextLanguage,
    ToggleReadOnly,
    ToggleAutoIndent,
    ToggleAutoIndentPaste,
    ToggleAutoClose,
    ToggleSmartTypography,
    ToggleParagraphFocus,
    ToggleFollowFile,
    FoldAll,
    UnfoldAll,
    SetLineEnding(LineEndingChoice),
    SetEncoding(EncodingChoice),
    SetIndentTabs(bool),
    IndentWidth,
    ToggleSpellCheck,
    SpellReview,
    SetDictionary(&'static str),
    ToggleBom,
    WordCount,
    WordFrequency,
    WritingGoal,
    ToggleTask,
    MarkdownToc,
    MarkdownWikilink,
    MarkdownBacklinks,
    RemoveMarkers,
    RemoveErrors,
    // Compila
    Build,
    Run,
    BuildAndView,
    StopBuild,
    BuildProfiles,
    ProjectTasks,
    BuildProfile(String),
    BuildProfileAuto,
    NextError,
    PreviousError,
    CleanAuxNow,
    ToggleCleanAuxBefore,
    ToggleCleanAuxAfter,
    ToggleKeepSynctex,
    ToggleDraftMode,
    ToggleAuxiliaryAuto,
    ToggleAutoCleanRetry,
    ToggleBuildOnSave,
    ToggleBuildOnEdit,
    ToggleBuildOnFileChange,
    ToggleUnifiedErrors,
    Preview,
    SyncTexForward,
    LspDiagnostics,
    LspComplete,
    LspHover,
    LspDefinition,
    LspReferences,
    LspRename,
    LspFormat,
    // Plugin
    Plugin(String, String),
    // Strumenti
    ToolsMacroRecord,
    ToolsMacroStop,
    ToolsMacroPlay,
    ToolsMacroPlayN,
    ToolsMacroSave,
    ToolsMacroLoad,
    ToolsSessionManager,
    ToolsCompareFiles,
    ToolsColorPicker,
    ToolsRegexTester,
    ToolsNumberConverter,
    ToolsColumnStats,
    ToolsLoremIpsum,
    ToolsTextConverter,
    ToolsShortcutEditor,
    ToolsReloadConfig,
    ToolsOpenTerminal,
    // Finestre
    ActivateTab(TabId),
    NextTab,
    // Aiuto
    Shortcuts,
    Manual,
    CheckUpdates,
    SupportProject,
    About,
}

impl Action {
    /// Gestite direttamente dal widget editor (Ctrl+Z/Y/A e Del, che
    /// come in Qt agisce sul widget con fuoco): il dispatcher globale
    /// non le ripete, altrimenti agirebbero due volte o ruberebbero la
    /// digitazione normale.
    #[must_use]
    pub fn editor_native(&self) -> bool {
        matches!(
            self,
            Self::Undo | Self::Redo | Self::SelectAll | Self::DeleteSelection
        )
    }

    /// Modificano o leggono il documento: da tastiera valgono solo con il
    /// fuoco nell'editor (non mentre si scrive in un campo di ricerca).
    #[must_use]
    pub fn needs_editor_focus(&self) -> bool {
        matches!(
            self,
            Self::Cut
                | Self::Copy
                | Self::Paste
                | Self::DeleteSelection
                | Self::SelectNextOccurrence
                | Self::SelectAllOccurrences
                | Self::AddCursorAbove
                | Self::AddCursorBelow
                | Self::InsertIncrementalNumbers
                | Self::RemoveExtraCursors
                | Self::Lines(_)
                | Self::Case(_)
                | Self::Markup(_)
                | Self::InsertLineBreak
                | Self::ToggleTask
                | Self::MarkdownToc
                | Self::ToggleComment
                | Self::InsertDateTime
                | Self::SmartIndent
                | Self::FormatDocument
                | Self::Wrap(..)
                | Self::Insert(_)
                | Self::InsertCaret(..)
                | Self::Env(..)
                | Self::MagicComment(_)
                | Self::SurroundEnv(_)
                | Self::ToggleMath
                | Self::PromoteSection
                | Self::DemoteSection
                | Self::RefLabel(_)
                | Self::Table(_)
                | Self::ChooseCitation
        )
    }
}

/// Fine riga selezionabile dal menu Documento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEndingChoice {
    Lf,
    Crlf,
    Cr,
}

impl LineEndingChoice {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Lf => "LF (Unix)",
            Self::Crlf => "CRLF (Windows)",
            Self::Cr => "CR (Mac)",
        }
    }

    #[must_use]
    pub fn sequence(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::Crlf => "\r\n",
            Self::Cr => "\r",
        }
    }
}

/// Codifica di salvataggio selezionabile dal menu Documento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodingChoice {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Latin1,
    Latin15,
    Windows1252,
    Gb2312,
    Gbk,
    Big5,
    Koi8R,
    Ascii,
}

impl EncodingChoice {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Utf8Bom => "UTF-8 BOM",
            Self::Utf16Le => "UTF-16 LE",
            Self::Utf16Be => "UTF-16 BE",
            Self::Latin1 => "ISO-8859-1 (Latin-1)",
            Self::Latin15 => "ISO-8859-15",
            Self::Windows1252 => "Windows-1252",
            Self::Gb2312 => "GB2312",
            Self::Gbk => "GBK",
            Self::Big5 => "Big5",
            Self::Koi8R => "KOI8-R",
            Self::Ascii => "ASCII",
        }
    }

    /// Codifica dai nomi del combo «Encoding predefinito» di
    /// NotePadPQ (UTF-8, UTF-8-BOM, Latin-1, CP1252, GB2312, UTF-16)
    /// e dalle etichette del menu; `None` se sconosciuta.
    #[must_use]
    pub fn from_default_name(name: &str) -> Option<Self> {
        let normalized = name.trim().to_ascii_uppercase();
        const CHOICES: [EncodingChoice; 12] = [
            EncodingChoice::Utf8,
            EncodingChoice::Utf8Bom,
            EncodingChoice::Utf16Le,
            EncodingChoice::Utf16Be,
            EncodingChoice::Latin1,
            EncodingChoice::Latin15,
            EncodingChoice::Windows1252,
            EncodingChoice::Gb2312,
            EncodingChoice::Gbk,
            EncodingChoice::Big5,
            EncodingChoice::Koi8R,
            EncodingChoice::Ascii,
        ];
        for choice in CHOICES {
            if choice.label().to_ascii_uppercase() == normalized {
                return Some(choice);
            }
        }
        match normalized.as_str() {
            "UTF-8-BOM" | "UTF8-BOM" => Some(Self::Utf8Bom),
            "CP1252" | "WINDOWS-1252" => Some(Self::Windows1252),
            "LATIN-1" | "ISO-8859-1" => Some(Self::Latin1),
            "UTF-16" | "UTF-16LE" | "UTF-16-LE" => Some(Self::Utf16Le),
            "UTF-16BE" | "UTF-16-BE" => Some(Self::Utf16Be),
            _ => None,
        }
    }

    /// Codifica il testo, rifiutando i caratteri non rappresentabili.
    pub fn encode(self, text: &str) -> Result<Vec<u8>, String> {
        match self {
            Self::Utf8 => Ok(text.as_bytes().to_vec()),
            Self::Utf8Bom => {
                let mut out = vec![0xEF, 0xBB, 0xBF];
                out.extend_from_slice(text.as_bytes());
                Ok(out)
            }
            Self::Utf16Le | Self::Utf16Be => {
                let big = self == Self::Utf16Be;
                let mut out = if big {
                    vec![0xFE, 0xFF]
                } else {
                    vec![0xFF, 0xFE]
                };
                for unit in text.encode_utf16() {
                    let bytes = if big {
                        unit.to_be_bytes()
                    } else {
                        unit.to_le_bytes()
                    };
                    out.extend_from_slice(&bytes);
                }
                Ok(out)
            }
            Self::Ascii => text
                .chars()
                .map(|c| {
                    u8::try_from(c)
                        .ok()
                        .filter(|byte| byte.is_ascii())
                        .ok_or_else(|| format!("carattere non ASCII: {c:?}"))
                })
                .collect(),
            Self::Latin1 => text
                .chars()
                .map(|c| {
                    u8::try_from(u32::from(c)).map_err(|_| format!("carattere non Latin-1: {c:?}"))
                })
                .collect(),
            Self::Latin15 => text
                .chars()
                .map(|c| latin15_byte(c).ok_or_else(|| format!("carattere non ISO-8859-15: {c:?}")))
                .collect(),
            other => {
                let label = other.detection_label();
                let detection = oxi_encoding::Detection {
                    label,
                    bom: None,
                    confidence: Some(1.0),
                    method: oxi_encoding::Method::Guess,
                    needs_review: false,
                    line_ending: oxi_encoding::LineEnding::Lf,
                };
                oxi_encoding::encode_text(text, &detection).map_err(|error| error.to_string())
            }
        }
    }

    #[must_use]
    pub fn detection_label(self) -> &'static str {
        match self {
            Self::Windows1252 => "windows-1252",
            // La BOM è gestita da `detection.bom`: l'etichetta resta UTF-8.
            Self::Utf8Bom => "UTF-8",
            Self::Gb2312 | Self::Gbk => "GBK",
            Self::Big5 => "Big5",
            Self::Koi8R => "KOI8-R",
            other => other.label(),
        }
    }

    /// Deduce la codifica da un rilevamento (per le radio del menu).
    #[must_use]
    pub fn from_detection(label: &str, bom: bool) -> Self {
        match label {
            "UTF-8" => {
                if bom {
                    Self::Utf8Bom
                } else {
                    Self::Utf8
                }
            }
            "UTF-16LE" => Self::Utf16Le,
            "UTF-16BE" => Self::Utf16Be,
            "windows-1252" => Self::Windows1252,
            "GBK" | "gb18030" => Self::Gbk,
            "Big5" => Self::Big5,
            "KOI8-R" => Self::Koi8R,
            "x-mac-cyrillic" | "ASCII" => Self::Ascii,
            _ => Self::Utf8,
        }
    }
}

fn latin15_byte(c: char) -> Option<u8> {
    Some(match c {
        '€' => 0xA4,
        'Š' => 0xA6,
        'š' => 0xA8,
        'Ž' => 0xB4,
        'ž' => 0xB8,
        'Œ' => 0xBC,
        'œ' => 0xBD,
        'Ÿ' => 0xBE,
        _ => u8::try_from(u32::from(c)).ok()?,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Markup {
    Bold,
    Italic,
    Strike,
}
impl Markup {
    /// Delimitatori per il linguaggio corrente (NotePadPQ `_apply_markup`).
    #[must_use]
    pub fn delimiters(self, mode: HighlightMode) -> Option<(&'static str, &'static str)> {
        match (self, mode) {
            (Self::Bold, HighlightMode::Markdown) => Some(("**", "**")),
            (Self::Italic, HighlightMode::Markdown) => Some(("*", "*")),
            (Self::Strike, HighlightMode::Markdown) => Some(("~~", "~~")),
            (Self::Bold, HighlightMode::Latex) => Some(("\\textbf{", "}")),
            (Self::Italic, HighlightMode::Latex) => Some(("\\textit{", "}")),
            (Self::Strike, HighlightMode::Latex) => Some(("\\sout{", "}")),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Template {
    LatexArticle,
    LatexBeamer,
    LatexReport,
    Markdown,
    Typst,
    Html,
    Python,
    Rust,
    Bash,
    Cpp,
    JavaScript,
}

impl Template {
    #[must_use]
    pub fn body(self) -> &'static str {
        match self {
            Self::LatexArticle => {
                "\\documentclass[a4paper,11pt]{article}\n\\usepackage[utf8]{inputenc}\n\\usepackage[T1]{fontenc}\n\\usepackage[italian]{babel}\n\\usepackage{amsmath,amssymb}\n\\usepackage{graphicx}\n\\usepackage{hyperref}\n\n\\title{Titolo}\n\\author{Autore}\n\\date{\\today}\n\n\\begin{document}\n\\maketitle\n\n\\section{Introduzione}\n\n\n\\end{document}\n"
            }
            Self::LatexBeamer => {
                "\\documentclass{beamer}\n\\usetheme{Madrid}\n\\usepackage[italian]{babel}\n\n\\title{Titolo}\n\\author{Autore}\n\\date{\\today}\n\n\\begin{document}\n\n\\frame{\\titlepage}\n\n\\begin{frame}{Prima slide}\n  \\begin{itemize}\n    \\item \n  \\end{itemize}\n\\end{frame}\n\n\\end{document}\n"
            }
            Self::LatexReport => {
                "\\documentclass[a4paper,11pt]{report}\n\\usepackage[utf8]{inputenc}\n\\usepackage[T1]{fontenc}\n\\usepackage[italian]{babel}\n\\usepackage{graphicx}\n\\usepackage{hyperref}\n\n\\title{Titolo}\n\\author{Autore}\n\\date{\\today}\n\n\\begin{document}\n\\maketitle\n\\tableofcontents\n\n\\chapter{Introduzione}\n\n\\section{Contesto}\n\n\n\\end{document}\n"
            }
            Self::Markdown => "# Titolo\n\n## Sezione\n\nTesto.\n\n- punto\n- punto\n",
            Self::Typst => {
                "#set page(paper: \"a4\")\n#set text(lang: \"it\")\n\n= Titolo\n\n== Sezione\n\nTesto.\n"
            }
            Self::Html => {
                "<!DOCTYPE html>\n<html lang=\"it\">\n<head>\n  <meta charset=\"utf-8\">\n  <title>Titolo</title>\n</head>\n<body>\n\n</body>\n</html>\n"
            }
            Self::Python => {
                "#!/usr/bin/env python3\n\"\"\"Descrizione.\"\"\"\n\n\ndef main() -> None:\n    pass\n\n\nif __name__ == \"__main__\":\n    main()\n"
            }
            Self::Rust => "fn main() {\n    println!(\"Ciao, mondo!\");\n}\n",
            Self::Bash => "#!/usr/bin/env bash\nset -euo pipefail\n\n",
            Self::Cpp => {
                "#include <iostream>\n\nint main() {\n    std::cout << \"Ciao, mondo!\" << std::endl;\n    return 0;\n}\n"
            }
            Self::JavaScript => {
                "#!/usr/bin/env node\n\"use strict\";\n\nfunction main() {\n  console.log(\"Ciao, mondo!\");\n}\n\nmain();\n"
            }
        }
    }

    /// Estensione usata per scegliere l'evidenziazione.
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::LatexArticle | Self::LatexBeamer | Self::LatexReport => "tex",
            Self::Markdown => "md",
            Self::Typst => "typ",
            Self::Html => "html",
            Self::Python => "py",
            Self::Rust => "rs",
            Self::Bash => "sh",
            Self::Cpp => "cpp",
            Self::JavaScript => "js",
        }
    }
}

#[derive(Debug, Clone)]
pub enum Entry {
    Item {
        label: String,
        action: Action,
        shortcut: Cow<'static, str>,
        /// `Some(stato)` per le voci con spunta.
        check: Option<bool>,
        /// Scelta esclusiva nel gruppo (pallino radio invece della casella).
        radio: bool,
        enabled: bool,
        /// Chiave dell'icona (`Menu\x1fVoce` del set 2.3.0).
        icon: Option<&'static str>,
    },
    Sub {
        label: String,
        items: Vec<Entry>,
    },
    /// Riga informativa non cliccabile (es. "Nessun file recente").
    Note(String),
    Sep,
}

impl Entry {
    #[must_use]
    pub fn is_selectable(&self) -> bool {
        match self {
            Self::Item { enabled, .. } => *enabled,
            Self::Sub { items, .. } => !items.is_empty(),
            Self::Note(_) | Self::Sep => false,
        }
    }

    #[must_use]
    pub fn children(&self) -> &[Entry] {
        match self {
            Self::Sub { items, .. } => items,
            _ => &[],
        }
    }
}

#[derive(Debug, Clone)]
pub struct Menu {
    pub title: String,
    pub items: Vec<Entry>,
}

/// Plugin e comandi mostrati nel menu Plugin.
#[derive(Debug, Clone)]
pub struct PluginMenu {
    pub name: String,
    pub commands: Vec<(String, String, String)>,
}

/// Stato dell'applicazione rilevante per il menu.
#[derive(Debug, Clone)]
pub struct Context {
    pub has_doc: bool,
    pub has_path: bool,
    pub has_selection: bool,
    pub read_only: bool,
    pub mode: HighlightMode,
    pub toolbar: bool,
    pub quick_search: bool,
    pub lang_toolbar: bool,
    pub statusbar: bool,
    pub line_numbers: bool,
    pub fold_margin: bool,
    pub word_wrap: bool,
    pub minimap: bool,
    pub minimap_hover: bool,
    pub show_whitespace: bool,
    pub show_eol: bool,
    pub focus_mode: bool,
    pub typewriter_mode: bool,
    pub git_gutter: bool,
    pub git_blame: bool,
    pub dark: bool,
    pub left_open: bool,
    pub left_tab: usize,
    pub bottom_open: bool,
    pub bottom_tab: usize,
    pub right_open: bool,
    /// Vista divisa aperta e orientamento (sopra/sotto), sync e zoom.
    pub split_open: bool,
    pub split_sync_cursor: bool,
    pub split_sync_zoom: bool,
    pub auto_indent: bool,
    pub auto_indent_paste: bool,
    pub auto_close: bool,
    pub smart_typography: bool,
    pub paragraph_focus: bool,
    pub follow_file: bool,
    pub eol: &'static str,
    pub bom: bool,
    pub encoding: &'static str,
    pub use_tabs: bool,
    pub spell_check: bool,
    /// «ChkTeX automatico al salvataggio» (`latex/chktex_background`).
    pub chktex_on_save: bool,
    pub dictionary: String,
    pub build_profiles: Vec<String>,
    pub active_profile: String,
    pub build_running: bool,
    pub build_diagnostics: usize,
    pub clean_aux_before: bool,
    pub clean_aux_after: bool,
    pub keep_synctex: bool,
    pub draft_mode: bool,
    pub auxiliary_auto: bool,
    pub auto_clean_retry: bool,
    pub build_on_save: bool,
    pub build_on_edit: bool,
    pub build_on_file_change: bool,
    pub unified_errors: bool,
    pub recent: Vec<PathBuf>,
    /// Scorciatoie personalizzate (`percorso › voce` → chord).
    pub shortcut_overrides: BTreeMap<String, String>,
    /// `(id, titolo, attivo, modificato)`.
    pub tabs: Vec<(TabId, String, bool, bool)>,
    pub plugins: Vec<PluginMenu>,
}

struct Builder {
    items: Vec<Entry>,
}

impl Builder {
    fn new() -> Self {
        Self { items: Vec::new() }
    }

    fn item(&mut self, label: &str, action: Action, shortcut: &'static str) -> &mut Self {
        self.push(label, action, shortcut, None, true, None)
    }

    fn icon(
        &mut self,
        label: &str,
        action: Action,
        shortcut: &'static str,
        icon: &'static str,
    ) -> &mut Self {
        self.push(label, action, shortcut, None, true, Some(icon))
    }

    fn when(
        &mut self,
        enabled: bool,
        label: &str,
        action: Action,
        shortcut: &'static str,
    ) -> &mut Self {
        self.push(label, action, shortcut, None, enabled, None)
    }

    fn check(
        &mut self,
        label: &str,
        action: Action,
        shortcut: &'static str,
        checked: bool,
    ) -> &mut Self {
        self.push(label, action, shortcut, Some(checked), true, None)
    }

    fn push(
        &mut self,
        label: &str,
        action: Action,
        shortcut: &'static str,
        check: Option<bool>,
        enabled: bool,
        icon: Option<&'static str>,
    ) -> &mut Self {
        self.items.push(Entry::Item {
            label: label.to_string(),
            action,
            shortcut: Cow::Borrowed(shortcut),
            check,
            enabled,
            icon,
            radio: false,
        });
        self
    }

    /// Voce di un gruppo esclusivo (pannello attivo, linguaggio, motore...).
    fn radio(
        &mut self,
        label: &str,
        action: Action,
        shortcut: &'static str,
        selected: bool,
        enabled: bool,
    ) -> &mut Self {
        self.push(label, action, shortcut, Some(selected), enabled, None);
        if let Some(Entry::Item { radio, .. }) = self.items.last_mut() {
            *radio = true;
        }
        self
    }

    fn sub(&mut self, label: &str, items: Vec<Entry>) -> &mut Self {
        self.items.push(Entry::Sub {
            label: label.to_string(),
            items,
        });
        self
    }

    fn note(&mut self, label: &str) -> &mut Self {
        self.items.push(Entry::Note(label.to_string()));
        self
    }

    fn sep(&mut self) -> &mut Self {
        self.items.push(Entry::Sep);
        self
    }

    fn build(&mut self) -> Vec<Entry> {
        std::mem::take(&mut self.items)
    }
}

/// Costruisce l'intera menubar.
#[must_use]
pub fn build(ctx: &Context) -> Vec<Menu> {
    let mut menus = vec![
        Menu {
            title: "File".to_string(),
            items: file_menu(ctx),
        },
        Menu {
            title: "Modifica".to_string(),
            items: edit_menu(ctx),
        },
        Menu {
            title: "Testo".to_string(),
            items: text_menu(ctx),
        },
        Menu {
            title: "Righe".to_string(),
            items: line_menu(ctx),
        },
        Menu {
            title: "Cerca".to_string(),
            items: search_menu(ctx),
        },
        Menu {
            title: "Visualizza".to_string(),
            items: view_menu(ctx),
        },
        Menu {
            title: "Documento".to_string(),
            items: document_menu(ctx),
        },
        Menu {
            title: "Strumenti".to_string(),
            items: tools_menu(ctx),
        },
    ];
    match ctx.mode {
        HighlightMode::Latex if ctx.has_doc => menus.push(Menu {
            title: "LaTeX".to_string(),
            items: latex_menu(ctx),
        }),
        HighlightMode::Markdown if ctx.has_doc => menus.push(Menu {
            title: "Markdown".to_string(),
            items: markdown_menu(),
        }),
        _ => {}
    }
    menus.push(Menu {
        title: "Compila".to_string(),
        items: build_menu(ctx),
    });
    menus.push(Menu {
        title: "Plugin".to_string(),
        items: plugin_menu(ctx),
    });
    menus.push(Menu {
        title: "Finestre".to_string(),
        items: window_menu(ctx),
    });
    menus.push(Menu {
        title: "Aiuto".to_string(),
        items: help_menu(),
    });
    apply_shortcut_overrides(&mut menus, &ctx.shortcut_overrides);
    menus
}

/// Sostituisce le scorciatoie mostrate con quelle personalizzate.
fn apply_shortcut_overrides(menus: &mut [Menu], overrides: &BTreeMap<String, String>) {
    fn walk(prefix: &str, items: &mut [Entry], overrides: &BTreeMap<String, String>) {
        for entry in items {
            match entry {
                Entry::Item {
                    label, shortcut, ..
                } => {
                    let path = format!("{prefix} › {label}");
                    if let Some(chord) = overrides.get(&path) {
                        *shortcut = Cow::Owned(chord.clone());
                    }
                }
                Entry::Sub { label, items } => {
                    walk(&format!("{prefix} › {label}"), items, overrides);
                }
                Entry::Note(_) | Entry::Sep => {}
            }
        }
    }
    for menu in menus {
        walk(&menu.title, &mut menu.items, overrides);
    }
}

fn file_menu(ctx: &Context) -> Vec<Entry> {
    let doc = ctx.has_doc;
    let mut templates = Builder::new();
    templates
        .item(
            "LaTeX (article)",
            Action::NewFromTemplate(Template::LatexArticle),
            "",
        )
        .item(
            "LaTeX (beamer)",
            Action::NewFromTemplate(Template::LatexBeamer),
            "",
        )
        .item(
            "LaTeX (report)",
            Action::NewFromTemplate(Template::LatexReport),
            "",
        )
        .item("Markdown", Action::NewFromTemplate(Template::Markdown), "")
        .item("Typst", Action::NewFromTemplate(Template::Typst), "")
        .sep()
        .item("HTML", Action::NewFromTemplate(Template::Html), "")
        .item("Python", Action::NewFromTemplate(Template::Python), "")
        .item("Rust", Action::NewFromTemplate(Template::Rust), "")
        .item("Bash", Action::NewFromTemplate(Template::Bash), "")
        .item("C/C++", Action::NewFromTemplate(Template::Cpp), "")
        .item(
            "JavaScript",
            Action::NewFromTemplate(Template::JavaScript),
            "",
        );

    let mut recent = Builder::new();
    if ctx.recent.is_empty() {
        recent.note("Nessun file recente");
    } else {
        for (index, path) in ctx.recent.iter().take(15).enumerate() {
            let name = path.file_name().map_or_else(
                || path.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            );
            let parent = path
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            recent.item(
                &format!("{}  {name}   —  {parent}", index + 1),
                Action::OpenRecent(path.clone()),
                "",
            );
        }
        recent.sep().item("Svuota elenco", Action::ClearRecent, "");
    }

    let mut restore_recent = Builder::new();
    if ctx.recent.is_empty() {
        restore_recent.note("Nessun file recente");
    }
    for (index, path) in ctx.recent.iter().take(15).enumerate() {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        restore_recent.item(
            &format!("{}  {name}", index + 1),
            Action::OpenRecent(path.clone()),
            "",
        );
    }
    restore_recent
        .sep()
        .item("Apri file recente…", Action::RestoreRecentPick, "");
    let restore = {
        let mut b = Builder::new();
        b.sub("File recenti", restore_recent.build());
        b.build()
    };

    let mut b = Builder::new();
    b.icon("Nuovo", Action::New, "Ctrl+N", "File\x1fNew")
        .sub("Nuovo da modello", templates.build())
        .sep()
        .icon("Apri…", Action::Open, "Ctrl+O", "File\x1fOpen...")
        .item(
            "Apri file selezionato",
            Action::OpenSelectedFile,
            "Shift+Ctrl+O",
        )
        .sub("File recenti", recent.build())
        .sub("Ripristina come", restore)
        .sep();
    b.push(
        "Salva",
        Action::Save,
        "Ctrl+S",
        None,
        doc,
        Some("File\x1fSave"),
    )
    .push(
        "Salva con nome…",
        Action::SaveAs,
        "",
        None,
        doc,
        Some("File\x1fSave As..."),
    )
    .push(
        "Salva tutto",
        Action::SaveAll,
        "Ctrl+Shift+S",
        None,
        doc,
        Some("File\x1fSave All"),
    )
    .push(
        "Ricarica dal disco",
        Action::Reload,
        "Ctrl+Shift+R",
        None,
        ctx.has_path,
        Some("File\x1fReload from Disk"),
    )
    .when(
        ctx.has_path,
        "Confronta con il file salvato",
        Action::DiffSaved,
        "",
    )
    .sep()
    .when(doc, "Proprietà", Action::FileProperties, "Ctrl+Shift+V")
    .when(doc, "Imposta pagina…", Action::PageSetup, "")
    .sep()
    .when(doc, "Anteprima di stampa", Action::PrintPreview, "")
    .when(doc, "Stampa…", Action::Print, "Ctrl+P")
    .when(doc, "Genera PDF", Action::GeneratePdf, "")
    .when(doc, "Esporta come…", Action::ExportAs, "")
    .sep()
    .push(
        "Chiudi",
        Action::Close,
        "Ctrl+W",
        None,
        doc,
        Some("File\x1fClose"),
    )
    .push(
        "Chiudi gli altri",
        Action::CloseOthers,
        "",
        None,
        ctx.tabs.len() > 1,
        Some("File\x1fClose Others"),
    )
    .push(
        "Chiudi tutti",
        Action::CloseAll,
        "Ctrl+Shift+W",
        None,
        doc,
        Some("File\x1fClose All"),
    )
    .sep()
    .icon("Esci", Action::Quit, "Ctrl+Q", "File\x1fQuit");
    b.build()
}

fn edit_menu(ctx: &Context) -> Vec<Entry> {
    let doc = ctx.has_doc;
    let writable = doc && !ctx.read_only;
    let sel = ctx.has_selection;
    let mut multicursor = Builder::new();
    multicursor
        .when(
            doc,
            "Seleziona prossima occorrenza",
            Action::SelectNextOccurrence,
            "Ctrl+D",
        )
        .when(
            doc,
            "Seleziona tutte le occorrenze",
            Action::SelectAllOccurrences,
            "Ctrl+Shift+D",
        )
        .sep()
        .when(
            doc,
            "Aggiungi cursore sopra",
            Action::AddCursorAbove,
            "Ctrl+Alt+Up",
        )
        .when(
            doc,
            "Aggiungi cursore sotto",
            Action::AddCursorBelow,
            "Ctrl+Alt+Down",
        )
        .sep()
        .when(
            writable,
            "Inserisci numeri incrementali",
            Action::InsertIncrementalNumbers,
            "Ctrl+Shift+Alt+C",
        )
        .when(
            doc,
            "Rimuovi cursori extra",
            Action::RemoveExtraCursors,
            "Esc",
        );
    let mut b = Builder::new();
    b.push(
        "Annulla",
        Action::Undo,
        "Ctrl+Z",
        None,
        writable,
        Some("Edit\x1fUndo"),
    )
    .push(
        "Ripeti",
        Action::Redo,
        "Ctrl+Y",
        None,
        writable,
        Some("Edit\x1fRedo"),
    )
    .sep()
    .push(
        "Taglia",
        Action::Cut,
        "Ctrl+X",
        None,
        writable && sel,
        Some("Edit\x1fCut"),
    )
    .push(
        "Copia",
        Action::Copy,
        "Ctrl+C",
        None,
        sel,
        Some("Edit\x1fCopy"),
    )
    .push(
        "Incolla",
        Action::Paste,
        "Ctrl+V",
        None,
        writable,
        Some("Edit\x1fPaste"),
    )
    .item("Cronologia appunti…", Action::ClipboardHistory, "")
    .sep()
    .push(
        "Seleziona tutto",
        Action::SelectAll,
        "Ctrl+A",
        None,
        doc,
        Some("Edit\x1fSelect All"),
    )
    .when(writable, "Elimina", Action::DeleteSelection, "Del")
    .sub("Multicursore", multicursor.build())
    .sep()
    .when(
        writable,
        "Duplica riga",
        Action::Lines(LineOp::Duplicate),
        "",
    )
    .when(
        writable,
        "Elimina riga",
        Action::Lines(LineOp::Delete),
        "Ctrl+Shift+K",
    )
    .when(
        writable,
        "Sposta riga su",
        Action::Lines(LineOp::MoveUp),
        "Alt+Up",
    )
    .when(
        writable,
        "Sposta riga giù",
        Action::Lines(LineOp::MoveDown),
        "Alt+Down",
    )
    .when(
        writable,
        "Unisci righe",
        Action::Lines(LineOp::Join),
        "Ctrl+J",
    )
    .sep()
    .push(
        "Commenta/decommenta",
        Action::ToggleComment,
        "Ctrl+E",
        None,
        writable && comment_prefix(ctx.mode).is_some(),
        Some("Text\x1fToggle Comment"),
    )
    .push(
        "Aumenta rientro",
        Action::Lines(LineOp::Indent),
        "Ctrl+Shift+I",
        None,
        writable,
        Some("Text\x1fIncrease Indent"),
    )
    .push(
        "Riduci rientro",
        Action::Lines(LineOp::Outdent),
        "Ctrl+U",
        None,
        writable,
        Some("Text\x1fDecrease Indent"),
    )
    .push(
        "Inserisci data/ora",
        Action::InsertDateTime,
        "",
        None,
        writable,
        Some("Text\x1fInsert Date/Time"),
    )
    .sep()
    .push(
        "Copia percorso del file",
        Action::CopyPath,
        "",
        None,
        ctx.has_path,
        Some("Edit\x1fCopy File Path"),
    )
    .push(
        "Copia nome del file",
        Action::CopyName,
        "",
        None,
        ctx.has_path,
        Some("Edit\x1fCopy File Name"),
    );
    b.build()
}

fn text_menu(ctx: &Context) -> Vec<Entry> {
    let writable = ctx.has_doc && !ctx.read_only;
    let line = |label: &str, op: LineOp| Entry::Item {
        label: label.to_string(),
        action: Action::Lines(op),
        shortcut: "".into(),
        check: None,
        enabled: writable,
        icon: None,
        radio: false,
    };
    let case = |label: &str, case: Case, shortcut: &'static str| Entry::Item {
        label: label.to_string(),
        action: Action::Case(case),
        shortcut: shortcut.into(),
        check: None,
        enabled: writable,
        icon: None,
        radio: false,
    };
    let markup = |label: &str, style: Markup, shortcut: &'static str| Entry::Item {
        label: label.to_string(),
        action: Action::Markup(style),
        shortcut: shortcut.into(),
        check: None,
        enabled: writable && markup_available(ctx.mode, style),
        icon: None,
        radio: false,
    };
    let line_scope = if ctx.has_selection {
        "Selezione"
    } else {
        "Senza selezione: riga corrente"
    };
    vec![
        markup("Grassetto", Markup::Bold, "Ctrl+B"),
        markup("Corsivo", Markup::Italic, "Ctrl+I"),
        markup("Barrato", Markup::Strike, "Ctrl+Shift+X"),
        Entry::Sep,
        Entry::Item {
            label: "Commenta righe".to_string(),
            action: Action::CommentLines,
            shortcut: "".into(),
            check: None,
            enabled: writable && comment_prefix(ctx.mode).is_some(),
            icon: None,
            radio: false,
        },
        Entry::Item {
            label: "Decommenta righe".to_string(),
            action: Action::UncommentLines,
            shortcut: "".into(),
            check: None,
            enabled: writable && comment_prefix(ctx.mode).is_some(),
            icon: None,
            radio: false,
        },
        Entry::Sep,
        Entry::Item {
            label: "Allinea tabella".to_string(),
            action: Action::AlignTable,
            shortcut: "Alt+T".into(),
            check: None,
            enabled: writable,
            icon: None,
            radio: false,
        },
        Entry::Sub {
            label: "Converti in tabella".to_string(),
            items: vec![
                Entry::Item {
                    label: "Markdown".to_string(),
                    action: Action::ConvertTableMarkdown,
                    shortcut: "Ctrl+Alt+T".into(),
                    check: None,
                    enabled: writable,
                    icon: None,
                    radio: false,
                },
                Entry::Item {
                    label: "LaTeX tabularx".to_string(),
                    action: Action::ConvertTableLatex,
                    shortcut: "".into(),
                    check: None,
                    enabled: writable,
                    icon: None,
                    radio: false,
                },
            ],
        },
        Entry::Item {
            label: "Editor a colonne…".to_string(),
            action: Action::ColumnEditor,
            shortcut: "Alt+C".into(),
            check: None,
            enabled: writable,
            icon: None,
            radio: false,
        },
        Entry::Item {
            label: "A capo righe/blocco…".to_string(),
            action: Action::WrapLines,
            shortcut: "".into(),
            check: None,
            enabled: writable,
            icon: None,
            radio: false,
        },
        Entry::Item {
            label: "Avvolgi in ambiente…".to_string(),
            action: Action::WrapEnvironment,
            shortcut: "Alt+E".into(),
            check: None,
            enabled: writable,
            icon: None,
            radio: false,
        },
        Entry::Item {
            label: "Rientro intelligente".to_string(),
            action: Action::SmartIndent,
            shortcut: "".into(),
            check: None,
            enabled: writable,
            icon: None,
            radio: false,
        },
        Entry::Item {
            label: "Formatta documento".to_string(),
            action: Action::FormatDocument,
            shortcut: "Alt+Shift+F".into(),
            check: None,
            enabled: writable,
            icon: None,
            radio: false,
        },
        Entry::Item {
            label: "Inserisci a capo".to_string(),
            action: Action::InsertLineBreak,
            shortcut: "".into(),
            check: None,
            enabled: writable,
            icon: None,
            radio: false,
        },
        Entry::Sep,
        Entry::Note(line_scope.to_string()),
        case("MAIUSCOLO", Case::Upper, "Ctrl+Shift+U"),
        case("minuscolo", Case::Lower, "Ctrl+Alt+Shift+U"),
        case("Iniziali Maiuscole", Case::Title, ""),
        case("iNVERTI mAIUSCOLE", Case::Invert, "Ctrl+Alt+U"),
        Entry::Sep,
        line("Rimuovi spazi finali", LineOp::TrimTrailing),
        line("Tabulazioni → spazi", LineOp::TabsToSpaces),
        line("Spazi → tabulazioni (rientro)", LineOp::SpacesToTabs),
    ]
}

/// Menu Righe: stessa sequenza di `_build_menu_line` di NotePadPQ.
fn line_menu(ctx: &Context) -> Vec<Entry> {
    let writable = ctx.has_doc && !ctx.read_only;
    let line = |label: &str, op: LineOp| Entry::Item {
        label: label.to_string(),
        action: Action::Lines(op),
        shortcut: "".into(),
        check: None,
        enabled: writable,
        icon: None,
        radio: false,
    };
    vec![
        Entry::Item {
            label: "Ordina righe…".to_string(),
            action: Action::SortLinesDialog,
            shortcut: "".into(),
            check: None,
            enabled: writable,
            icon: None,
            radio: false,
        },
        Entry::Sep,
        line("Ordina righe crescente", LineOp::SortAsc),
        line("Ordina righe decrescente", LineOp::SortDesc),
        line("Ordina per lunghezza (↑)", LineOp::SortLengthAsc),
        line("Ordina per lunghezza (↓)", LineOp::SortLengthDesc),
        line("Ordina casualmente", LineOp::SortRandom),
        Entry::Sep,
        line("Rimuovi righe duplicate (ordinate)", LineOp::Dedup),
        line("Rimuovi righe duplicate (in ordine)", LineOp::Dedup),
        line("Rimuovi righe uniche", LineOp::RemoveUnique),
        line("Mantieni righe uniche", LineOp::KeepUnique),
        Entry::Sep,
        line("Rimuovi righe vuote", LineOp::RemoveEmpty),
        line("Rimuovi righe solo spazi", LineOp::RemoveWhitespace),
        Entry::Sep,
        Entry::Item {
            label: "Rimuovi ogni N-esima riga…".to_string(),
            action: Action::RemoveEveryNthDialog,
            shortcut: "".into(),
            check: None,
            enabled: writable,
            icon: None,
            radio: false,
        },
    ]
}

fn search_menu(ctx: &Context) -> Vec<Entry> {
    let doc = ctx.has_doc;
    let mut b = Builder::new();
    b.push(
        "Trova…",
        Action::Find,
        "Ctrl+F",
        None,
        doc,
        Some("Search\x1fFind..."),
    )
    .push(
        "Trova successivo",
        Action::FindNext,
        "F3",
        None,
        doc,
        Some("Search\x1fFind Next"),
    )
    .push(
        "Trova precedente",
        Action::FindPrevious,
        "Shift+F3",
        None,
        doc,
        Some("Search\x1fFind Previous"),
    )
    .push(
        "Sostituisci…",
        Action::Replace,
        "Ctrl+H",
        None,
        doc && !ctx.read_only,
        Some("Search\x1fReplace..."),
    )
    .sep()
    .icon(
        "Cerca nei file…",
        Action::FindInFiles,
        "Ctrl+Shift+F",
        "Search\x1fFind  Replace in Directory...",
    )
    .item(
        "Sostituisci nei file…",
        Action::ReplaceInFiles,
        "Ctrl+Shift+H",
    )
    .when(
        doc,
        "Cerca nei documenti aperti…",
        Action::FindOpenDocuments,
        "",
    )
    .sep()
    .push(
        "Vai a… (file, riga, simbolo)",
        Action::GotoAnything,
        "Ctrl+Shift+G",
        None,
        true,
        Some("Search\x1fGo to..."),
    )
    .push(
        "Vai alla riga…",
        Action::GotoLine,
        "Ctrl+G",
        None,
        doc,
        Some("Search\x1fGo to Line..."),
    )
    .sep()
    .when(
        doc,
        "Vai a parentesi/ambiente corrispondente",
        Action::GotoMatch,
        "Ctrl+]",
    )
    .sep()
    .when(
        doc,
        "Attiva/disattiva segnalibro",
        Action::ToggleBookmark,
        "Ctrl+F2",
    )
    .when(doc, "Segnalibro successivo", Action::NextBookmark, "F2")
    .when(
        doc,
        "Segnalibro precedente",
        Action::PreviousBookmark,
        "Shift+F2",
    )
    .when(
        doc,
        "Rimuovi tutti i segnalibri",
        Action::ClearBookmarks,
        "",
    )
    .when(
        doc,
        "Segna con colore 1",
        Action::MarkWithColor(1),
        "Ctrl+1",
    )
    .when(
        doc,
        "Segna con colore 2",
        Action::MarkWithColor(2),
        "Ctrl+2",
    )
    .when(
        doc,
        "Segna con colore 3",
        Action::MarkWithColor(3),
        "Ctrl+3",
    )
    .when(
        doc,
        "Segna con colore 4",
        Action::MarkWithColor(4),
        "Ctrl+4",
    )
    .when(
        doc,
        "Segna con colore 5",
        Action::MarkWithColor(5),
        "Ctrl+5",
    )
    // Ctrl+0 resta Zoom predefinito nel menu (collisione già in
    // NotePadPQ): la pulizia marchi da tastiera passa dal dispatcher
    // solo con l'editor focalizzato e marchi presenti.
    .when(doc, "Rimuovi tutti i mark", Action::ClearMarks, "")
    .sep()
    .icon(
        "Palette comandi…",
        Action::Palette,
        "Ctrl+Shift+P",
        "Search\x1fCommand list...",
    );
    b.build()
}

const LEFT_TABS: [&str; 5] = ["File", "Struttura", "Plugin", "Cerca nei file", "Progetto"];
/// Scheda inferiore: `(indice, nome)`. L'indice 2 resta libero (era Anteprima,
/// ora nel pannello a destra) per non rinumerare le schede salvate.
const BOTTOM_TABS: [(usize, &str); 4] = [
    (0, "Build"),
    (1, "Terminale"),
    (3, "Appunti"),
    (4, "Dati (CSV)"),
];

fn view_menu(ctx: &Context) -> Vec<Entry> {
    let mut left = Builder::new();
    left.check(
        "Mostra pannello laterale",
        Action::ToggleLeftPanel,
        "",
        ctx.left_open,
    )
    .sep();
    for (index, name) in LEFT_TABS.iter().enumerate() {
        let shortcut = if index == 0 { "Ctrl+Shift+E" } else { "" };
        left.radio(
            name,
            Action::LeftPanel(index),
            shortcut,
            ctx.left_open && ctx.left_tab == index,
            true,
        );
    }
    let mut bottom = Builder::new();
    bottom
        .check(
            "Mostra pannello inferiore",
            Action::ToggleBottomPanel,
            "Ctrl+`",
            ctx.bottom_open,
        )
        .sep();
    for (index, name) in BOTTOM_TABS {
        let shortcut = match index {
            1 => "Ctrl+Shift+`",
            _ => "",
        };
        bottom.radio(
            name,
            Action::BottomPanel(index),
            shortcut,
            ctx.bottom_open && ctx.bottom_tab == index,
            true,
        );
    }

    let mut b = Builder::new();
    b.check(
        "Barra degli strumenti",
        Action::ToggleToolbar,
        "",
        ctx.toolbar,
    )
    .icon(
        "Personalizza barra degli strumenti…",
        Action::CustomizeToolbar,
        "",
        "View\x1fCustomize Toolbar…",
    )
    .check(
        "Barra di ricerca rapida",
        Action::ToggleQuickSearch,
        "",
        ctx.quick_search,
    )
    .check(
        "Barra LaTeX/Markdown",
        Action::ToggleLangToolbar,
        "Ctrl+Shift+L",
        ctx.lang_toolbar,
    )
    .check("Barra di stato", Action::ToggleStatusbar, "", ctx.statusbar)
    .sep()
    .check(
        "Numeri di riga",
        Action::ToggleLineNumbers,
        "",
        ctx.line_numbers,
    )
    .check(
        "Margine di piegatura",
        Action::ToggleFoldMargin,
        "",
        ctx.fold_margin,
    )
    .check(
        "Mostra spazi e tabulazioni",
        Action::ToggleShowWhitespace,
        "",
        ctx.show_whitespace,
    )
    .check("Mostra fine riga", Action::ToggleShowEol, "", ctx.show_eol)
    .check(
        "A capo automatico",
        Action::ToggleWordWrap,
        "Alt+Z",
        ctx.word_wrap,
    )
    .check("Minimappa", Action::ToggleMinimap, "", ctx.minimap)
    .check(
        "Anteprima minimappa al passaggio del mouse",
        Action::ToggleMinimapHover,
        "",
        ctx.minimap_hover,
    )
    .check("Tema scuro", Action::ToggleTheme, "", ctx.dark)
    .sep()
    .sub("Pannello laterale", left.build())
    .sub("Pannello inferiore", bottom.build())
    .check(
        "Pannello anteprima (a destra)",
        Action::ToggleRightPanel,
        "",
        ctx.right_open,
    )
    .check(
        "Project Manager",
        Action::ToggleProjectManager,
        "",
        ctx.left_open && ctx.left_tab == 4,
    )
    .sep()
    .check(
        "Modalità senza distrazioni",
        Action::ToggleFocusMode,
        "F11",
        ctx.focus_mode,
    )
    .check(
        "Modalità macchina da scrivere",
        Action::ToggleTypewriterMode,
        "",
        ctx.typewriter_mode,
    )
    .sep()
    .check(
        "Variazioni Git nel margine",
        Action::ToggleGitGutter,
        "",
        ctx.git_gutter,
    )
    .check(
        "Git Blame per riga",
        Action::ToggleGitBlame,
        "",
        ctx.git_blame,
    )
    .sep()
    .check(
        "Testo semplice (senza sintassi)",
        Action::TogglePlainTextMode,
        "",
        ctx.mode == HighlightMode::Plain,
    )
    .when(
        ctx.has_doc,
        "Pannello caratteri",
        Action::CharacterPanel,
        "",
    )
    .when(
        ctx.has_doc && ctx.mode == HighlightMode::Latex,
        "Riferimenti LaTeX globali",
        Action::GlobalLatexReferences,
        "",
    )
    .sep()
    .item("Aumenta zoom", Action::ZoomIn, "Ctrl++")
    .item("Riduci zoom", Action::ZoomOut, "Ctrl+-")
    .item("Zoom predefinito", Action::ZoomReset, "Ctrl+0");
    let mut split = Builder::new();
    split
        .item(
            "Dividi vista (sinistra/destra)",
            Action::SplitSideBySide,
            "Ctrl+Alt+2",
        )
        .item(
            "Dividi vista (sopra/sotto)",
            Action::SplitTopBottom,
            "Ctrl+Alt+3",
        )
        // Ctrl+Alt+R è anche "Inserisci riferimento all'etichetta
        // successiva" in LaTeX upstream: collisione già presente in
        // NotePadPQ, qui la scorciatoia resta alla rotazione split.
        .item("Ruota vista divisa", Action::RotateSplit, "Ctrl+Alt+R")
        .sep()
        .when(
            ctx.split_open,
            "Sposta tab nell'altro pannello",
            Action::MoveTabToOtherPanel,
            "Ctrl+Alt+M",
        )
        .check(
            "Sincronizza cursore tra pannelli",
            Action::ToggleSyncCursor,
            "",
            ctx.split_sync_cursor,
        )
        .check(
            "Sincronizza zoom tra pannelli",
            Action::ToggleSyncZoom,
            "",
            ctx.split_sync_zoom,
        )
        .sep()
        .when(
            ctx.split_open,
            "Chiudi vista divisa",
            Action::CloseSplitView,
            "Ctrl+Alt+1",
        )
        .when(
            ctx.split_open,
            "Chiudi pannello",
            Action::ClosePanel,
            "Ctrl+Alt+W",
        );
    b.sep().sub("Vista divisa", split.build());
    b.build()
}

/// Modalità di evidenziazione selezionabili, nell'ordine del ciclo.
#[must_use]
pub fn languages() -> Vec<HighlightMode> {
    let mut modes = vec![
        HighlightMode::Plain,
        HighlightMode::Latex,
        HighlightMode::Markdown,
        HighlightMode::Typst,
    ];
    modes.extend(
        oxi_editor::languages::LANGUAGES
            .iter()
            .map(HighlightMode::Code),
    );
    modes
}

#[must_use]
pub fn language_label(mode: HighlightMode) -> &'static str {
    match mode {
        HighlightMode::Plain => "Testo semplice",
        HighlightMode::Latex => "LaTeX",
        HighlightMode::Markdown => "Markdown",
        HighlightMode::Typst => "Typst",
        HighlightMode::Code(language) => language.display,
    }
}

fn markup_available(mode: HighlightMode, style: Markup) -> bool {
    style.delimiters(mode).is_some()
}

/// Prefisso di commento di riga per la modalità; `None` se non esiste.
#[must_use]
pub fn comment_prefix(mode: HighlightMode) -> Option<&'static str> {
    match mode {
        HighlightMode::Latex => Some("%"),
        HighlightMode::Typst => Some("//"),
        HighlightMode::Plain | HighlightMode::Markdown => None,
        HighlightMode::Code(language) => {
            Some(language.line_comment).filter(|prefix| !prefix.is_empty())
        }
    }
}

fn document_menu(ctx: &Context) -> Vec<Entry> {
    let doc = ctx.has_doc;
    let mut languages_menu = Builder::new();
    languages_menu
        .when(doc, "Automatico", Action::SetLanguageAuto, "")
        .when(doc, "Successivo", Action::NextLanguage, "Ctrl+Alt+L")
        .sep();
    for (index, mode) in languages().into_iter().enumerate() {
        if index == 4 {
            languages_menu.sep();
        }
        languages_menu.radio(
            language_label(mode),
            Action::SetLanguage(mode),
            "",
            doc && ctx.mode == mode,
            doc,
        );
    }
    let mut b = Builder::new();
    b.check(
        "Rientro automatico",
        Action::ToggleAutoIndent,
        "",
        ctx.auto_indent,
    )
    .check(
        "Auto-indenta su incolla",
        Action::ToggleAutoIndentPaste,
        "",
        ctx.auto_indent_paste,
    )
    .check(
        "Chiusura automatica parentesi/virgolette",
        Action::ToggleAutoClose,
        "",
        ctx.auto_close,
    )
    .check(
        "Tipografia intelligente",
        Action::ToggleSmartTypography,
        "",
        ctx.smart_typography,
    )
    .check(
        "Focus paragrafo",
        Action::ToggleParagraphFocus,
        "",
        ctx.paragraph_focus,
    )
    .push(
        "Segui file (tail -f)",
        Action::ToggleFollowFile,
        "",
        Some(ctx.follow_file),
        ctx.has_path,
        None,
    )
    .when(doc, "Piega tutto", Action::FoldAll, "")
    .when(doc, "Espandi tutto", Action::UnfoldAll, "")
    .sep();
    let mut endings = Builder::new();
    for choice in [
        LineEndingChoice::Lf,
        LineEndingChoice::Crlf,
        LineEndingChoice::Cr,
    ] {
        let selected = match choice {
            LineEndingChoice::Lf => ctx.eol == "LF",
            LineEndingChoice::Crlf => ctx.eol == "CRLF",
            LineEndingChoice::Cr => ctx.eol == "CR",
        };
        endings.radio(
            choice.label(),
            Action::SetLineEnding(choice),
            "",
            selected,
            true,
        );
    }
    b.sub("Fine riga", endings.build())
        .check("Scrivi BOM Unicode", Action::ToggleBom, "", ctx.bom)
        .sep();
    let mut encodings = Builder::new();
    for (index, choice) in [
        EncodingChoice::Utf8,
        EncodingChoice::Utf8Bom,
        EncodingChoice::Utf16Le,
        EncodingChoice::Utf16Be,
        EncodingChoice::Latin1,
        EncodingChoice::Latin15,
        EncodingChoice::Windows1252,
        EncodingChoice::Gb2312,
        EncodingChoice::Gbk,
        EncodingChoice::Big5,
        EncodingChoice::Koi8R,
        EncodingChoice::Ascii,
    ]
    .into_iter()
    .enumerate()
    {
        if matches!(index, 4 | 8 | 11) {
            encodings.sep();
        }
        encodings.radio(
            choice.label(),
            Action::SetEncoding(choice),
            "",
            ctx.encoding == choice.label(),
            true,
        );
    }
    b.sub("Codifica", encodings.build()).sep();
    let mut indent = Builder::new();
    indent
        .radio(
            "Tab size (Tab)",
            Action::SetIndentTabs(true),
            "",
            ctx.use_tabs,
            true,
        )
        .radio(
            "Usa spazi invece di tab",
            Action::SetIndentTabs(false),
            "",
            !ctx.use_tabs,
            true,
        )
        .sep()
        .item("Larghezza rientro…", Action::IndentWidth, "");
    b.sub("Tipo di rientro", indent.build())
        .sep()
        .check(
            "Controllo ortografico",
            Action::ToggleSpellCheck,
            "F4",
            ctx.spell_check,
        )
        .when(
            ctx.has_doc,
            "Revisione ortografica…",
            Action::SpellReview,
            "Shift+F4",
        )
        .sep();
    let mut dictionary = Builder::new();
    for (code, label) in [
        ("it", "Italiano"),
        ("en", "English"),
        ("de", "Deutsch"),
        ("fr", "Français"),
        ("es", "Español"),
        ("pl", "Polski"),
    ] {
        dictionary.radio(
            label,
            Action::SetDictionary(code),
            "",
            ctx.dictionary == code,
            true,
        );
    }
    b.sub("Lingua dizionario", dictionary.build())
        .sep()
        .sub(
            &format!("Linguaggio: {}", language_label(ctx.mode)),
            languages_menu.build(),
        )
        .push(
            "Sola lettura",
            Action::ToggleReadOnly,
            "",
            Some(ctx.read_only),
            doc,
            None,
        )
        .sep()
        .when(doc, "Conteggio parole", Action::WordCount, "")
        .when(doc, "Frequenza parole…", Action::WordFrequency, "")
        .when(doc, "Obiettivo di scrittura…", Action::WritingGoal, "")
        .sep()
        .when(doc, "Clona documento", Action::CloneDocument, "")
        .when(doc, "Attività (Markdown)", Action::ToggleTask, "")
        .sep()
        .when(
            doc,
            "Inserisci/aggiorna indice Markdown",
            Action::MarkdownToc,
            "",
        )
        .when(
            doc,
            "Inserisci wikilink Markdown…",
            Action::MarkdownWikilink,
            "",
        )
        .when(
            doc,
            "Mostra backlink Markdown",
            Action::MarkdownBacklinks,
            "",
        )
        .sep()
        .when(doc, "Rimuovi marcatori", Action::RemoveMarkers, "")
        .when(
            doc,
            "Rimuovi indicatori di errore",
            Action::RemoveErrors,
            "",
        );
    b.build()
}

/// Menu Strumenti: utilità di NotePadPQ (`_build_menu_tools`).
fn tools_menu(ctx: &Context) -> Vec<Entry> {
    let doc = ctx.has_doc;
    let writable = doc && !ctx.read_only;
    let mut b = Builder::new();
    b.when(
        writable,
        "Inizia registrazione macro",
        Action::ToolsMacroRecord,
        "",
    )
    .when(
        writable,
        "Ferma registrazione macro",
        Action::ToolsMacroStop,
        "",
    )
    .when(doc, "Esegui macro", Action::ToolsMacroPlay, "")
    .when(doc, "Esegui macro N volte…", Action::ToolsMacroPlayN, "")
    .when(doc, "Salva macro…", Action::ToolsMacroSave, "")
    .when(doc, "Carica macro…", Action::ToolsMacroLoad, "")
    .sep()
    .when(doc, "Sessioni nominate…", Action::ToolsSessionManager, "")
    .when(doc, "Confronta file…", Action::ToolsCompareFiles, "")
    .when(writable, "Selettore colore…", Action::ToolsColorPicker, "")
    .when(
        doc,
        "Tester espressioni regolari…",
        Action::ToolsRegexTester,
        "",
    )
    .when(
        doc,
        "Convertitore numerico…",
        Action::ToolsNumberConverter,
        "",
    )
    .when(
        writable,
        "Statistiche colonna",
        Action::ToolsColumnStats,
        "Ctrl+Alt+S",
    )
    .when(
        writable,
        "Genera testo segnaposto (Lorem Ipsum)…",
        Action::ToolsLoremIpsum,
        "",
    )
    .when(writable, "Converti testo…", Action::ToolsTextConverter, "")
    .when(doc, "Editor scorciatoie…", Action::ToolsShortcutEditor, "")
    .sep()
    .item("Ricarica configurazione", Action::ToolsReloadConfig, "")
    .sep()
    .item("Preferenze…", Action::Preferences, "Ctrl+Alt+P")
    .sep()
    .when(doc, "Apri terminale qui", Action::ToolsOpenTerminal, "");
    b.build()
}

/// Menu LaTeX: stessa struttura, voci e testi di NotePadPQ
/// (`ui/latex_menu.py`, `_build_menu`).
#[allow(clippy::too_many_lines)]
fn latex_menu(ctx: &Context) -> Vec<Entry> {
    let item = |label: &str, action: Action, shortcut: &'static str| Entry::Item {
        label: label.to_string(),
        action,
        shortcut: shortcut.into(),
        check: None,
        enabled: true,
        icon: None,
        radio: false,
    };
    // _insert_cmd("\\x") == \x{selezione} con il cursore tra le graffe.
    let cmd = |label: &str, open: &'static str| item(label, Action::Wrap(open, "}"), "");
    let ins = |label: &str, text: &'static str| item(label, Action::Insert(text), "");
    let caret =
        |label: &str, text: &'static str, at: usize| item(label, Action::InsertCaret(text, at), "");
    let env = |label: &str, name: &'static str, options: &'static str| {
        item(label, Action::Env(name, options), "")
    };
    let sub = |label: &str, items: Vec<Entry>| Entry::Sub {
        label: label.to_string(),
        items,
    };
    let list = |label: &str, text: &'static str, at: usize| caret(label, text, at);
    let tabular = |label: &str, text: &'static str, at: usize| caret(label, text, at);
    const TABLE: &str = "\\begin{table}[htbp]\n    \\centering\n    \\caption{}\n    \\label{tab:}\n    \\begin{tabular}{cc}\n        A & B \\\\\n    \\end{tabular}\n\\end{table}";
    const TABLE_CARET: usize = "\\begin{table}[htbp]\n    \\centering\n    \\caption{".len();
    const FIGURE: &str = "\\begin{figure}[htbp]\n    \\centering\n    \\includegraphics[width=0.8\\linewidth]{}\n    \\caption{}\n    \\label{fig:}\n\\end{figure}";
    const FIGURE_CARET: usize =
        "\\begin{figure}[htbp]\n    \\centering\n    \\includegraphics[width=0.8\\linewidth]{"
            .len();
    vec![
        caret(
            "\\documentclass",
            "\\documentclass[]{article}",
            "\\documentclass[".len(),
        ),
        cmd("\\usepackage{}", "\\usepackage{"),
        ins(
            "Pacchetti AMS",
            "\\usepackage{amsmath}\n\\usepackage{amsthm}\n\\usepackage{amssymb}\n",
        ),
        caret(
            "\\begin{document}",
            "\\begin{document}\n\n\\end{document}",
            "\\begin{document}\n".len(),
        ),
        Entry::Sep,
        cmd("\\title{}", "\\title{"),
        cmd("\\author{}", "\\author{"),
        cmd("\\date{}", "\\date{"),
        ins("\\maketitle", "\\maketitle\n"),
        ins("\\tableofcontents", "\\tableofcontents\n"),
        Entry::Sep,
        item("Inserisci immagine…", Action::InsertImage, ""),
        caret("Tabella rapida…", TABLE, TABLE_CARET),
        sub(
            "Avvolgi selezione",
            [
                "itemize",
                "enumerate",
                "center",
                "quote",
                "equation",
                "align",
                "figure",
                "table",
                "verbatim",
            ]
            .into_iter()
            .map(|name| item(name, Action::SurroundEnv(name), ""))
            .collect(),
        ),
        item("Alterna delimitatori matematica", Action::ToggleMath, ""),
        Entry::Sep,
        sub(
            "Sezionamento",
            vec![
                cmd("\\part{}", "\\part{"),
                cmd("\\chapter{}", "\\chapter{"),
                cmd("\\section{}", "\\section{"),
                cmd("\\subsection{}", "\\subsection{"),
                cmd("\\subsubsection{}", "\\subsubsection{"),
                cmd("\\paragraph{}", "\\paragraph{"),
                cmd("\\subparagraph{}", "\\subparagraph{"),
                Entry::Sep,
                cmd("\\part*{}", "\\part*{"),
                cmd("\\chapter*{}", "\\chapter*{"),
                cmd("\\section*{}", "\\section*{"),
                cmd("\\subsection*{}", "\\subsection*{"),
                cmd("\\subsubsection*{}", "\\subsubsection*{"),
                Entry::Sep,
                item("Promuovi sezione", Action::PromoteSection, ""),
                item("Declassa sezione", Action::DemoteSection, ""),
            ],
        ),
        sub(
            "Ambienti",
            vec![
                env("\\begin{abstract}", "abstract", ""),
                env("\\begin{center}", "center", ""),
                env("\\begin{flushleft}", "flushleft", ""),
                env("\\begin{flushright}", "flushright", ""),
                env("\\begin{verbatim}", "verbatim", ""),
                env("\\begin{verbatim*}", "verbatim*", ""),
                env("\\begin{quote}", "quote", ""),
                env("\\begin{quotation}", "quotation", ""),
                env("\\begin{verse}", "verse", ""),
                Entry::Sep,
                env("\\begin{minipage}", "minipage", "{\\linewidth}"),
                caret("\\begin{figure}", FIGURE, FIGURE_CARET),
                env("\\begin{equation}", "equation", ""),
                env("\\begin{align}", "align", ""),
                env("\\begin{align*}", "align*", ""),
            ],
        ),
        sub(
            "Ambienti lista",
            vec![
                list(
                    "\\begin{itemize}",
                    "\\begin{itemize}\n    \\item \n\\end{itemize}",
                    "\\begin{itemize}\n    \\item ".len(),
                ),
                list(
                    "\\begin{enumerate}",
                    "\\begin{enumerate}\n    \\item \n\\end{enumerate}",
                    "\\begin{enumerate}\n    \\item ".len(),
                ),
                list(
                    "\\begin{description}",
                    "\\begin{description}\n    \\item[] \n\\end{description}",
                    "\\begin{description}\n    \\item[] ".len(),
                ),
                Entry::Sep,
                ins("\\item", "\\item "),
                ins("\\item[]", "\\item[] "),
            ],
        ),
        sub(
            "Scatole",
            vec![
                cmd("\\mbox{}", "\\mbox{"),
                cmd("\\fbox{}", "\\fbox{"),
                caret("\\makebox[]{}", "\\makebox[]{}", "\\makebox[".len()),
                caret("\\framebox[]{}", "\\framebox[]{}", "\\framebox[".len()),
                ins("\\parbox{}{}", "\\parbox{}{}"),
                ins("\\raisebox{}{}", "\\raisebox{}{}"),
                ins("\\rule{}{}", "\\rule{}{}"),
            ],
        ),
        sub(
            "Stili di carattere",
            vec![
                cmd("\\textbf{}", "\\textbf{"),
                cmd("\\textit{}", "\\textit{"),
                cmd("\\texttt{}", "\\texttt{"),
                cmd("\\textrm{}", "\\textrm{"),
                cmd("\\textsf{}", "\\textsf{"),
                cmd("\\textsc{}", "\\textsc{"),
                cmd("\\textsl{}", "\\textsl{"),
                cmd("\\emph{}", "\\emph{"),
                cmd("\\underline{}", "\\underline{"),
                cmd("\\textnormal{}", "\\textnormal{"),
            ],
        ),
        sub(
            "Dimensione font",
            vec![
                ins("\\tiny", "\\tiny "),
                ins("\\scriptsize", "\\scriptsize "),
                ins("\\footnotesize", "\\footnotesize "),
                ins("\\small", "\\small "),
                ins("\\normalsize", "\\normalsize "),
                ins("\\large", "\\large "),
                ins("\\Large", "\\Large "),
                ins("\\LARGE", "\\LARGE "),
                ins("\\huge", "\\huge "),
                ins("\\Huge", "\\Huge "),
            ],
        ),
        sub(
            "Ambienti tabella",
            vec![
                caret("\\begin{table}", TABLE, TABLE_CARET),
                tabular(
                    "\\begin{tabular}",
                    "\\begin{tabular}{}\n    \n\\end{tabular}",
                    "\\begin{tabular}{".len(),
                ),
                tabular(
                    "\\begin{tabularx}",
                    "\\begin{tabularx}{\\textwidth}{}\n    \n\\end{tabularx}",
                    "\\begin{tabularx}{\\textwidth}{".len(),
                ),
                tabular(
                    "\\begin{longtable}",
                    "\\begin{longtable}{}\n    \n\\end{longtable}",
                    "\\begin{longtable}{".len(),
                ),
                tabular(
                    "\\begin{xltabular}",
                    "\\begin{xltabular}{\\textwidth}{}\n    \n\\end{xltabular}",
                    "\\begin{xltabular}{\\textwidth}{".len(),
                ),
                tabular(
                    "\\begin{tblr}",
                    "\\begin{tblr}{colspec={}}\n    \n\\end{tblr}",
                    "\\begin{tblr}{colspec={".len(),
                ),
                tabular(
                    "\\begin{array}",
                    "\\begin{array}{}\n    \n\\end{array}",
                    "\\begin{array}{".len(),
                ),
            ],
        ),
        sub(
            "Spazio orizzontale",
            vec![
                cmd("\\hspace{}", "\\hspace{"),
                cmd("\\hspace*{}", "\\hspace*{"),
                ins("\\hfill", "\\hfill"),
                ins("\\hrulefill", "\\hrulefill"),
                ins("\\dotfill", "\\dotfill"),
                Entry::Sep,
                ins("\\quad", "\\quad"),
                ins("\\qquad", "\\qquad"),
                ins("\\enspace", "\\enspace"),
                ins("\\,  (spazio sottile)", "\\,"),
                ins("\\:  (spazio medio)", "\\:"),
                ins("\\;  (spazio spesso)", "\\;"),
                ins("\\ (spazio forzato)", "\\ "),
                Entry::Sep,
                ins("\\noindent", "\\noindent "),
                ins("\\indent", "\\indent "),
            ],
        ),
        sub(
            "Spaziatura verticale",
            vec![
                cmd("\\vspace{}", "\\vspace{"),
                cmd("\\vspace*{}", "\\vspace*{"),
                ins("\\vfill", "\\vfill"),
                Entry::Sep,
                ins("\\smallskip", "\\smallskip"),
                ins("\\medskip", "\\medskip"),
                ins("\\bigskip", "\\bigskip"),
                Entry::Sep,
                ins("\\\\ (a capo)", "\\\\"),
                ins("\\\\[] (a capo con spazio)", "\\\\[]"),
                ins("\\newline", "\\newline"),
                ins("\\newpage", "\\newpage"),
                ins("\\clearpage", "\\clearpage"),
                ins("\\cleardoublepage", "\\cleardoublepage"),
            ],
        ),
        sub(
            "Accenti internazionali",
            vec![
                cmd("\\'{} — acuto (á é)", "\\'{"),
                cmd("\\`{} — grave (à è)", "\\`{"),
                cmd("\\^{} — circonflesso (â ê)", "\\^{"),
                cmd("\\\"{}  — dieresi (ä ë)", "\\\"{"),
                cmd("\\~{} — tilde (ã ñ)", "\\~{"),
                cmd("\\={} — macron (ā ē)", "\\={"),
                cmd("\\.{} — punto (ḃ ċ)", "\\.{"),
                cmd("\\u{} — breve (ă ĕ)", "\\u{"),
                cmd("\\v{} — caron (č š)", "\\v{"),
                cmd("\\c{} — cediglia (ç)", "\\c{"),
                cmd("\\H{} — doppio acuto (ő)", "\\H{"),
                cmd("\\d{} — punto sotto (ạ)", "\\d{"),
                cmd("\\b{} — barra sotto (ḇ)", "\\b{"),
            ],
        ),
        sub(
            "Inserisci/includi file",
            vec![
                cmd("\\input{}", "\\input{"),
                cmd("\\include{}", "\\include{"),
                cmd("\\includeonly{}", "\\includeonly{"),
                Entry::Sep,
                item("Inserisci immagine…", Action::InsertImage, ""),
                Entry::Sep,
                cmd("\\bibliography{}", "\\bibliography{"),
                cmd("\\bibliographystyle{}", "\\bibliographystyle{"),
            ],
        ),
        Entry::Sep,
        sub(
            "Commenti di revisione (changes)",
            vec![
                cmd("\\added{}", "\\added{"),
                cmd("\\deleted{}", "\\deleted{"),
                ins("\\replaced{}{}", "\\replaced{}{}"),
                cmd("\\comment{}", "\\comment{"),
                Entry::Sep,
                ins(
                    "\\usepackage[final]{changes}",
                    "\\usepackage[final]{changes}\n",
                ),
            ],
        ),
        sub(
            "Riferimenti incrociati",
            vec![
                cmd("\\label{}", "\\label{"),
                cmd("\\ref{}", "\\ref{"),
                cmd("\\pageref{}", "\\pageref{"),
                cmd("\\eqref{}", "\\eqref{"),
                Entry::Sep,
                cmd("\\cite{}", "\\cite{"),
                caret("\\cite[]{}", "\\cite[]{}", "\\cite[".len()),
                item("Scegli citazione…", Action::ChooseCitation, ""),
                cmd("\\nocite{}", "\\nocite{"),
                Entry::Sep,
                cmd("\\footnote{}", "\\footnote{"),
                cmd("\\endnote{}", "\\endnote{"),
            ],
        ),
        sub(
            "Bibliografia",
            vec![
                ins(
                    "@article",
                    "@article{key,\n    author  = {},\n    title   = {},\n    journal = {},\n    year    = {},\n    volume  = {},\n    pages   = {}\n}",
                ),
                ins(
                    "@book",
                    "@book{key,\n    author    = {},\n    title     = {},\n    publisher = {},\n    year      = {},\n    address   = {}\n}",
                ),
                ins(
                    "@inproceedings",
                    "@inproceedings{key,\n    author    = {},\n    title     = {},\n    booktitle = {},\n    year      = {},\n    pages     = {}\n}",
                ),
                ins(
                    "@incollection",
                    "@incollection{key,\n    author    = {},\n    title     = {},\n    booktitle = {},\n    publisher = {},\n    year      = {},\n    pages     = {}\n}",
                ),
                ins(
                    "@misc",
                    "@misc{key,\n    author = {},\n    title  = {},\n    year   = {},\n    note   = {}\n}",
                ),
                ins(
                    "@phdthesis",
                    "@phdthesis{key,\n    author = {},\n    title  = {},\n    school = {},\n    year   = {}\n}",
                ),
                ins(
                    "@techreport",
                    "@techreport{key,\n    author      = {},\n    title       = {},\n    institution = {},\n    year        = {}\n}",
                ),
                ins(
                    "@unpublished",
                    "@unpublished{key,\n    author = {},\n    title  = {},\n    note   = {},\n    year   = {}\n}",
                ),
                Entry::Sep,
                item("BibTeX Wizard…", Action::BibWizard, ""),
                item("Importa file BibTeX…", Action::BibImport, ""),
                Entry::Sep,
                item("Formatta file .bib", Action::BibFormat, ""),
                item("Ordina per chiave", Action::BibSort("key"), ""),
                item(
                    "Ordina per anno (decrescente)",
                    Action::BibSort("year-desc"),
                    "",
                ),
                item("Controlla chiavi duplicate", Action::BibDuplicates, ""),
            ],
        ),
        sub(
            "Modifica tabelle",
            vec![
                item("Inserisci riga sopra", Action::Table(TableOp::RowAbove), ""),
                item("Inserisci riga sotto", Action::Table(TableOp::RowBelow), ""),
                item(
                    "Inserisci colonna sinistra",
                    Action::Table(TableOp::ColumnLeft),
                    "",
                ),
                item(
                    "Inserisci colonna destra",
                    Action::Table(TableOp::ColumnRight),
                    "",
                ),
                Entry::Sep,
                item("Elimina riga", Action::Table(TableOp::DeleteRow), ""),
                item("Elimina colonna", Action::Table(TableOp::DeleteColumn), ""),
            ],
        ),
        Entry::Sep,
        item(
            "Inserisci riferimento all'etichetta successiva",
            Action::RefLabel(true),
            "",
        ),
        item(
            "Inserisci riferimento all'etichetta precedente",
            Action::RefLabel(false),
            "",
        ),
        Entry::Sep,
        sub(
            "Aggiungi commenti magici…",
            [
                ("% !TEX root =", "% !TEX root = "),
                ("% !TEX program = pdflatex", "% !TEX program = pdflatex\n"),
                ("% !TEX program = lualatex", "% !TEX program = lualatex\n"),
                ("% !TEX program = xelatex", "% !TEX program = xelatex\n"),
                ("% !TEX program = tectonic", "% !TEX program = tectonic\n"),
                ("% !TEX encoding = UTF-8", "% !TEX encoding = UTF-8\n"),
                ("% !TEX spellcheck = it_IT", "% !TEX spellcheck = it_IT\n"),
                ("% !TEX spellcheck = en_US", "% !TEX spellcheck = en_US\n"),
                ("% !BIB program = bibtex", "% !BIB program = bibtex\n"),
                ("% !BIB program = biber", "% !BIB program = biber\n"),
                ("% !arara: pdflatex", "% !arara: pdflatex\n"),
                ("% !arara: xelatex", "% !arara: xelatex\n"),
                ("% !arara: lualatex", "% !arara: lualatex\n"),
            ]
            .into_iter()
            .map(|(label, text)| item(label, Action::MagicComment(text), ""))
            .collect(),
        ),
        sub(
            "Strumenti progetto",
            vec![
                item(
                    "Assistente tabelle/equazioni/ambienti…",
                    Action::LatexWizard,
                    "",
                ),
                item("Palette simboli LaTeX…", Action::SymbolPalette, ""),
                item("Dashboard progetto…", Action::ProjectDashboard, ""),
                item("Ricette di compilazione…", Action::BuildRecipes, ""),
                item("Verifica toolchain…", Action::Toolchain, ""),
                item("Riferimenti globali", Action::GlobalLatexReferences, ""),
                item(
                    "ChkTeX / lacheck / latexindent / tex-fmt…",
                    Action::ExternalTools,
                    "",
                ),
                Entry::Item {
                    label: "ChkTeX automatico al salvataggio".to_string(),
                    action: Action::ToggleChktexOnSave,
                    shortcut: "".into(),
                    check: Some(ctx.chktex_on_save),
                    enabled: true,
                    icon: None,
                    radio: false,
                },
                Entry::Sep,
                sub(
                    "Indici e glossari",
                    vec![
                        ins("\\makeindex", "\\makeindex\n"),
                        ins("\\makeglossaries", "\\makeglossaries\n"),
                        ins("\\makenomenclature", "\\makenomenclature\n"),
                        Entry::Sep,
                        item("Esegui makeindex", Action::RunAux(AuxTool::MakeIndex), ""),
                        item(
                            "Esegui makeglossaries",
                            Action::RunAux(AuxTool::MakeGlossaries),
                            "",
                        ),
                        item("Esegui nomencl", Action::RunAux(AuxTool::Nomencl), ""),
                    ],
                ),
            ],
        ),
    ]
}

fn markdown_menu() -> Vec<Entry> {
    let w = |label: &str, before: &'static str, after: &'static str, shortcut: &'static str| {
        Entry::Item {
            label: label.to_string(),
            action: Action::Wrap(before, after),
            shortcut: shortcut.into(),
            check: None,
            enabled: true,
            icon: None,
            radio: false,
        }
    };
    vec![
        w("Grassetto  **…**", "**", "**", "Ctrl+Shift+B"),
        w("Corsivo  *…*", "*", "*", "Ctrl+Shift+T"),
        w("Barrato  ~~…~~", "~~", "~~", ""),
        w("Codice in linea  `…`", "`", "`", ""),
        Entry::Sep,
        Entry::Sub {
            label: "Titoli".to_string(),
            items: vec![
                w("# Titolo 1", "# ", "", ""),
                w("## Titolo 2", "## ", "", ""),
                w("### Titolo 3", "### ", "", ""),
                w("#### Titolo 4", "#### ", "", ""),
            ],
        },
        w("Elenco puntato", "- ", "", ""),
        w("Elenco numerato", "1. ", "", ""),
        w("Attività  - [ ]", "- [ ] ", "", ""),
        w("Citazione  >", "> ", "", ""),
        Entry::Sep,
        w("Link  [testo](url)", "[", "](https://)", ""),
        w("Immagine  ![alt](url)", "![", "]()", ""),
        w("Blocco di codice", "```\n", "\n```", ""),
        w(
            "Tabella",
            "| Colonna | Colonna |\n| --- | --- |\n| ",
            " |  |",
            "",
        ),
        w("Linea orizzontale", "\n---\n", "", ""),
    ]
}

fn build_menu(ctx: &Context) -> Vec<Entry> {
    let doc = ctx.has_doc;
    let mut engines = Builder::new();
    engines.radio(
        "Automatico (per estensione)",
        Action::BuildProfileAuto,
        "",
        ctx.active_profile.is_empty(),
        true,
    );
    for profile in &ctx.build_profiles {
        engines.radio(
            profile,
            Action::BuildProfile(profile.clone()),
            "",
            ctx.active_profile == *profile,
            true,
        );
    }
    let latex = ctx.mode == HighlightMode::Latex;
    let mut b = Builder::new();
    b.when(doc, "Esegui", Action::Run, "F5")
        .when(doc, "Compila", Action::Build, "F7")
        .when(doc, "Compila e mostra", Action::BuildAndView, "")
        .when(ctx.build_running, "Interrompi build", Action::StopBuild, "")
        .when(doc, "Profili di compilazione…", Action::BuildProfiles, "F8")
        .when(doc, "Attività progetto…", Action::ProjectTasks, "")
        .sep()
        .when(
            doc && ctx.build_diagnostics > 0,
            "Errore successivo",
            Action::NextError,
            "",
        )
        .when(
            doc && ctx.build_diagnostics > 0,
            "Errore precedente",
            Action::PreviousError,
            "",
        )
        .sep()
        .check(
            "Pulisci ausiliari prima di compilare",
            Action::ToggleCleanAuxBefore,
            "",
            ctx.clean_aux_before,
        )
        .check(
            "Pulisci ausiliari dopo la compilazione",
            Action::ToggleCleanAuxAfter,
            "",
            ctx.clean_aux_after,
        )
        .check(
            "Conserva .synctex.gz",
            Action::ToggleKeepSynctex,
            "",
            ctx.keep_synctex,
        )
        .when(doc, "Pulisci ausiliari ora", Action::CleanAuxNow, "")
        .sep()
        .check(
            "Modalità bozza (senza PDF)",
            Action::ToggleDraftMode,
            "",
            ctx.draft_mode,
        )
        .check(
            "Esegui strumenti ausiliari automaticamente",
            Action::ToggleAuxiliaryAuto,
            "",
            ctx.auxiliary_auto,
        )
        .check(
            "Auto-pulisci ausiliari obsoleti e riprova",
            Action::ToggleAutoCleanRetry,
            "",
            ctx.auto_clean_retry,
        )
        .sep()
        .check(
            "Compila al salvataggio",
            Action::ToggleBuildOnSave,
            "",
            ctx.build_on_save,
        )
        .check(
            "Compila durante la modifica",
            Action::ToggleBuildOnEdit,
            "",
            ctx.build_on_edit,
        )
        .check(
            "Compila al cambio dei file di progetto",
            Action::ToggleBuildOnFileChange,
            "",
            ctx.build_on_file_change,
        )
        .check(
            "Errori unificati (LSP + Build)",
            Action::ToggleUnifiedErrors,
            "",
            ctx.unified_errors,
        )
        .sep()
        .sub(
            &format!(
                "Profilo attivo: {}",
                if ctx.active_profile.is_empty() {
                    "automatico"
                } else {
                    &ctx.active_profile
                }
            ),
            engines.build(),
        )
        .check(
            "Anteprima (PDF/Markdown)",
            Action::Preview,
            "F12",
            ctx.right_open,
        )
        .when(
            doc && latex,
            "SyncTeX: mostra nel PDF",
            Action::SyncTexForward,
            "",
        )
        .sep()
        .when(doc, "Diagnostica LSP", Action::LspDiagnostics, "")
        .when(doc, "Completamento LSP", Action::LspComplete, "Ctrl+Space")
        .when(doc, "Informazioni al cursore (LSP)", Action::LspHover, "F1")
        .when(doc, "Vai a definizione", Action::LspDefinition, "Ctrl+F12")
        .when(doc, "Trova riferimenti", Action::LspReferences, "Shift+F12")
        .when(doc, "Rinomina simbolo", Action::LspRename, "Shift+F6")
        .when(
            doc,
            "Formatta documento (LSP)",
            Action::LspFormat,
            "Ctrl+Alt+Shift+F",
        )
        .sep()
        .check(
            "Terminale",
            Action::BottomPanel(1),
            "Ctrl+Shift+`",
            ctx.bottom_open && ctx.bottom_tab == 1,
        );
    b.build()
}

fn plugin_menu(ctx: &Context) -> Vec<Entry> {
    let mut b = Builder::new();
    for plugin in &ctx.plugins {
        let items = plugin
            .commands
            .iter()
            .map(|(id, command, title)| Entry::Item {
                label: title.clone(),
                action: Action::Plugin(id.clone(), command.clone()),
                shortcut: "".into(),
                check: None,
                enabled: ctx.has_doc,
                icon: None,
                radio: false,
            })
            .collect();
        b.sub(&plugin.name, items);
    }
    if ctx.plugins.is_empty() {
        b.note("Nessun plugin");
    }
    b.sep().check(
        "Pannello plugin",
        Action::LeftPanel(2),
        "",
        ctx.left_open && ctx.left_tab == 2,
    );
    b.build()
}

fn window_menu(ctx: &Context) -> Vec<Entry> {
    let mut b = Builder::new();
    b.when(
        ctx.tabs.len() > 1,
        "Documento precedente (MRU)",
        Action::NextTab,
        "Ctrl+Tab",
    )
    .sep();
    if ctx.tabs.is_empty() {
        b.note("Nessun documento aperto");
    }
    for (index, (id, title, active, modified)) in ctx.tabs.iter().enumerate() {
        let star = if *modified { " •" } else { "" };
        let shortcut = match index {
            0 => "Alt+1",
            1 => "Alt+2",
            2 => "Alt+3",
            3 => "Alt+4",
            4 => "Alt+5",
            5 => "Alt+6",
            6 => "Alt+7",
            7 => "Alt+8",
            8 => "Alt+9",
            _ => "",
        };
        b.radio(
            &format!("{title}{star}"),
            Action::ActivateTab(*id),
            shortcut,
            *active,
            true,
        );
    }
    b.build()
}

fn help_menu() -> Vec<Entry> {
    let mut b = Builder::new();
    b.item("Scorciatoie da tastiera", Action::Shortcuts, "")
        .item("Palette comandi…", Action::Palette, "Ctrl+Shift+P")
        .item("Manuale", Action::Manual, "")
        .sep()
        .item("Controlla aggiornamenti…", Action::CheckUpdates, "")
        .item("Sostieni il progetto (PayPal)…", Action::SupportProject, "")
        .sep()
        .item("Informazioni su OxiPad", Action::About, "");
    b.build()
}

/// Voce che racchiude la selezione tra `before` e `after` (barra LaTeX/
/// Markdown e relativi menu a tendina).
#[must_use]
pub fn wrap_item(label: &str, before: &'static str, after: &'static str) -> Entry {
    Entry::Item {
        label: label.to_string(),
        action: Action::Wrap(before, after),
        shortcut: "".into(),
        check: None,
        enabled: true,
        icon: None,
        radio: false,
    }
}

/// Voci foglia con il loro percorso (`File › Salva`), per palette,
/// scorciatoie e test.
#[must_use]
pub fn leaves(menus: &[Menu]) -> Vec<(String, &Entry)> {
    fn walk<'a>(prefix: &str, items: &'a [Entry], out: &mut Vec<(String, &'a Entry)>) {
        for entry in items {
            match entry {
                Entry::Item { label, .. } => out.push((format!("{prefix} › {label}"), entry)),
                Entry::Sub { label, items } => walk(&format!("{prefix} › {label}"), items, out),
                Entry::Note(_) | Entry::Sep => {}
            }
        }
    }
    let mut out = Vec::new();
    for menu in menus {
        walk(&menu.title, &menu.items, &mut out);
    }
    out
}

/// Scorciatoia normalizzata: modificatori e nome del tasto in minuscolo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chord {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: String,
}

impl Chord {
    /// `"Ctrl+Shift+S"` → chord. `Ctrl++` è il tasto `+`.
    #[must_use]
    pub fn parse(spec: &str) -> Option<Self> {
        if spec.is_empty() {
            return None;
        }
        let (mods, key) = match spec.strip_suffix("++") {
            Some(mods) => (mods, "+"),
            None => match spec.rsplit_once('+') {
                Some((mods, key)) => (mods, key),
                None => ("", spec),
            },
        };
        let mut chord = Self {
            ctrl: false,
            shift: false,
            alt: false,
            key: key.to_lowercase(),
        };
        for part in mods.split('+').filter(|p| !p.is_empty()) {
            match part {
                "Ctrl" => chord.ctrl = true,
                "Shift" => chord.shift = true,
                "Alt" => chord.alt = true,
                _ => return None,
            }
        }
        Some(chord)
    }

    /// Confronta con un tasto premuto. Per i caratteri stampabili lo Shift
    /// può cambiare il simbolo (Shift+` = ~ su alcune tastiere), quindi
    /// si confronta il carattere *e* il flag.
    #[must_use]
    pub fn matches(&self, pressed: &Chord) -> bool {
        if self.key == "+" {
            // Ctrl++ e Ctrl+= (con o senza Shift, dipende dal layout).
            return self.ctrl == pressed.ctrl
                && self.alt == pressed.alt
                && (pressed.key == "+" || pressed.key == "=");
        }
        // "Del" (come mostrano i menu Qt) e il nome del tasto premuto
        // ("delete") indicano lo stesso tasto.
        let self_key = if self.key == "del" {
            "delete"
        } else {
            &self.key
        };
        let pressed_key = if pressed.key == "del" {
            "delete"
        } else {
            &pressed.key
        };
        (self.ctrl == pressed.ctrl
            && self.shift == pressed.shift
            && self.alt == pressed.alt
            && self_key == pressed_key)
            || (self.key == "`" && pressed.key == "~" && self.ctrl == pressed.ctrl && self.shift)
    }
}

/// Azione associata alla scorciatoia premuta, se esiste.
#[must_use]
pub fn action_for(menus: &[Menu], pressed: &Chord) -> Option<Action> {
    leaves(menus)
        .into_iter()
        .find_map(|(_, entry)| match entry {
            Entry::Item {
                action,
                shortcut,
                enabled,
                ..
            } if *enabled
                && Chord::parse(shortcut.as_ref()).is_some_and(|chord| chord.matches(pressed)) =>
            {
                Some(action.clone())
            }
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn context() -> Context {
        Context {
            has_doc: true,
            has_path: true,
            has_selection: false,
            read_only: false,
            mode: HighlightMode::Latex,
            toolbar: true,
            quick_search: false,
            lang_toolbar: true,
            statusbar: true,
            line_numbers: true,
            fold_margin: true,
            word_wrap: false,
            minimap: false,
            minimap_hover: false,
            show_whitespace: false,
            show_eol: false,
            focus_mode: false,
            typewriter_mode: false,
            git_gutter: true,
            git_blame: false,
            dark: true,
            left_open: false,
            left_tab: 0,
            bottom_open: false,
            bottom_tab: 0,
            right_open: false,
            split_open: false,
            split_sync_cursor: false,
            split_sync_zoom: false,
            auto_indent: true,
            auto_indent_paste: false,
            auto_close: true,
            smart_typography: false,
            paragraph_focus: false,
            follow_file: false,
            eol: "LF",
            bom: false,
            encoding: "UTF-8",
            use_tabs: false,
            spell_check: false,
            chktex_on_save: false,
            dictionary: "it".to_string(),
            build_profiles: vec!["LaTeX (pdflatex)".to_string()],
            active_profile: "LaTeX (pdflatex)".to_string(),
            build_running: false,
            build_diagnostics: 0,
            clean_aux_before: false,
            clean_aux_after: false,
            keep_synctex: true,
            draft_mode: false,
            auxiliary_auto: false,
            auto_clean_retry: true,
            build_on_save: false,
            build_on_edit: false,
            build_on_file_change: false,
            unified_errors: true,
            recent: vec![PathBuf::from("/tmp/a.tex")],
            shortcut_overrides: BTreeMap::new(),
            tabs: Vec::new(),
            plugins: vec![PluginMenu {
                name: "Testo".to_string(),
                commands: vec![("p".into(), "c".into(), "Comando".into())],
            }],
        }
    }

    #[test]
    fn shortcuts_are_unique_and_parse() {
        let menus = build(&context());
        let mut seen: HashMap<String, (String, Action)> = HashMap::new();
        for (path, entry) in leaves(&menus) {
            let Entry::Item {
                shortcut, action, ..
            } = entry
            else {
                continue;
            };
            if shortcut.is_empty() {
                continue;
            }
            assert!(
                Chord::parse(shortcut.as_ref()).is_some(),
                "{path}: {shortcut}"
            );
            if let Some((other, other_action)) = seen.get(shortcut.as_ref()) {
                // La stessa azione può comparire in due menu (es. Palette).
                assert_eq!(other_action, action, "{shortcut}: {path} e {other}");
            }
            seen.insert(shortcut.to_string(), (path, action.clone()));
        }
    }

    #[test]
    fn no_leftover_placeholders_from_the_qt_export() {
        let menus = build(&context());
        for (path, _) in leaves(&menus) {
            for bad in ["PayPal", "About Qt", "Python", "No results", "  Replace"] {
                if bad == "Python"
                    && (path.contains("Nuovo da modello") || path.contains("Linguaggio"))
                {
                    continue;
                }
                if path.contains("Sostieni il progetto") && bad == "PayPal" {
                    continue;
                }
                assert!(!path.contains(bad), "{path}");
            }
        }
    }

    #[test]
    fn context_menu_follows_the_language() {
        let mut ctx = context();
        let titles = |ctx: &Context| {
            build(ctx)
                .iter()
                .map(|m| m.title.clone())
                .collect::<Vec<_>>()
        };
        assert!(titles(&ctx).contains(&"LaTeX".to_string()));
        ctx.mode = HighlightMode::Markdown;
        assert!(titles(&ctx).contains(&"Markdown".to_string()));
        assert!(!titles(&ctx).contains(&"LaTeX".to_string()));
        ctx.mode = HighlightMode::Plain;
        assert!(!titles(&ctx).contains(&"Markdown".to_string()));
    }

    #[test]
    fn checks_reflect_state() {
        let mut ctx = context();
        ctx.word_wrap = true;
        let menus = build(&ctx);
        let wrap = leaves(&menus)
            .into_iter()
            .find(|(path, _)| path.ends_with("A capo automatico"))
            .unwrap();
        assert!(matches!(
            wrap.1,
            Entry::Item {
                check: Some(true),
                ..
            }
        ));
    }

    #[test]
    fn disabled_without_document() {
        let mut ctx = context();
        ctx.has_doc = false;
        ctx.has_path = false;
        let menus = build(&ctx);
        let pressed = Chord::parse("Ctrl+S").unwrap();
        assert_eq!(action_for(&menus, &pressed), None);
        let pressed = Chord::parse("Ctrl+N").unwrap();
        assert_eq!(action_for(&menus, &pressed), Some(Action::New));
    }

    #[test]
    fn chord_parsing_and_matching() {
        let zoom = Chord::parse("Ctrl++").unwrap();
        assert_eq!(zoom.key, "+");
        let mut pressed = Chord::parse("Ctrl+=").unwrap();
        assert!(zoom.matches(&pressed));
        pressed.shift = true;
        assert!(zoom.matches(&pressed));
        let f3 = Chord::parse("Shift+F3").unwrap();
        assert!(f3.shift && f3.key == "f3");
        assert!(Chord::parse("Hyper+X").is_none());
        let menus = build(&context());
        assert_eq!(
            action_for(&menus, &Chord::parse("Ctrl+Shift+S").unwrap()),
            Some(Action::SaveAll)
        );
    }

    #[test]
    fn every_language_has_a_label_and_only_one_is_checked() {
        let menus = build(&context());
        let checked = leaves(&menus)
            .into_iter()
            .filter(|(path, entry)| {
                path.contains("Linguaggio")
                    && matches!(
                        entry,
                        Entry::Item {
                            check: Some(true),
                            ..
                        }
                    )
            })
            .count();
        assert_eq!(checked, 1);
    }
}
