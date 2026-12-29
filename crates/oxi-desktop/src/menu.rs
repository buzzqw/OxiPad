//! Menubar di OxiPad: modello dichiarativo, costruito a ogni frame dallo
//! stato reale.
//!
//! Sostituisce il dump della `QMenuBar` 2.3.0 (`fixtures/ui/menubar.json`):
//! lì 494 voci, di cui una ventina collegate. Qui ogni voce corrisponde a
//! un'[`Action`] eseguibile, spunte e abilitazioni riflettono lo stato vero e
//! le scorciatoie mostrate sono le stesse usate dal dispatcher da tastiera
//! (unica fonte: [`Entry::Item::shortcut`]).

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
    /// Voce di un menu contestuale.
    Context(crate::context_menu::Cmd),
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
    OpenSettingsFile,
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
    /// «Format Document» del plugin formatter (intero documento).
    FormatExternal,
    /// «Format Selection» del plugin formatter.
    FormatSelection,
    /// «Preferenze Formatter…»: dialoghi dei comandi per linguaggio.
    FormatterPreferences,
    /// «Cifra testo selezionato…» (Ctrl+Shift+E).
    EncryptText,
    /// «Decifra testo selezionato…» (Ctrl+Shift+W).
    DecryptText,
    WrapEnvironment,
    InsertLineBreak,
    Wrap(&'static str, &'static str),
    /// Pulsante delle barre LaTeX/Markdown.
    Bar(crate::langbar::BarCmd),
    /// `_insert` dell'upstream: sostituisce la selezione, cursore in fondo.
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
    /// «Editor BibTeX…»: tabella delle voci di un `.bib`.
    BibEditor,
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
    QuickSearch,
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
    ToggleBreadcrumbs,
    ToggleStickyScroll,
    TogglePanelZoom,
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
    LocalHistory,
    ToggleShowWhitespace,
    ToggleShowEol,
    ToggleFocusMode,
    ToggleTypewriterMode,
    ToggleGitGutter,
    ToggleGitBlame,
    CharacterPanel,
    GlobalLatexReferences,
    LatexRefCheck,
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
    ToggleSmartHighlight,
    IncrementalSearch,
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
    /// «Markdown › Markdown → DOCX»: conversione nativa, senza pandoc.
    MarkdownExportDocx,
    /// «Markdown › Markdown → LaTeX»: conversione nativa, senza pandoc.
    MarkdownExportLatex,
    RemoveMarkers,
    RemoveErrors,
    // Compila
    Build,
    Run,
    BuildOnly,
    BuildAndView,
    StopBuild,
    BuildProfiles,
    ProjectTasks,
    RunTestAtCursor,
    RunAllTests,
    DebugStart,
    DebugContinue,
    DebugStop,
    DebugStepOver,
    DebugStepInto,
    DebugStepOut,
    DebugToggleBreakpoint,
    DebugClearBreakpoints,
    DebugConditionalBreakpoint,
    DebugLogpoint,
    ToggleLeftPanelSide,
    SetPreviewPosition(PreviewPosition),
    OpenContainingFolder,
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
    MathPreview,
    SyncTexForward,
    LspDiagnostics,
    LspComplete,
    LspHover,
    /// «Aiuto contestuale» (F1): ricerca nel manuale.
    ContextHelp,
    /// «Visualizzatore PDF › Apri PDF…».
    PdfViewerOpen,
    /// «Plugin › Gestione plugin...».
    PluginManager,
    /// «Plugin › Ricerca Web › Web Search»: dock Ricerca Web.
    WebSearch,
    /// «Plugin › AI Assistant» (Ctrl+Alt+A): dock della chat.
    AiAssistant,
    /// «Plugin › Navigatore FTP/SFTP/SMB»: dock dei file remoti.
    FtpBrowser,
    /// «Plugin › REST Client» (Ctrl+Alt+R): scheda REST del pannello in basso.
    RestClient,
    /// «Plugin › Ricerca avanzata» (Ctrl+Alt+F): scheda del pannello in basso.
    CercaPq,
    /// «Plugin › Confronta e unisci…» (F9).
    CompareMerge,
    /// «Plugin › Ricerca Web › Impostazioni Ricerca Web…».
    WebSearchSettings,
    /// LanguageTool: attiva/disattiva il controllo.
    LtToggle,
    /// LanguageTool: impostazioni.
    LtSettings,
    /// LanguageTool: «Controlla documento corrente».
    LtCheck,
    /// Foglio di calcolo: apri un file.
    SpreadsheetOpen,
    /// Foglio di calcolo: crea una griglia vuota.
    SpreadsheetNew,
    /// Database: nuova connessione, connessioni salvate, driver.
    DbNewConnection,
    DbSavedConnections,
    DbDrivers,
    LspDefinition,
    LspCodeActions,
    LspReferences,
    LspCallHierarchy,
    LspTypeDefinition,
    LspImplementation,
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
    /// Riesegue la macro finché il cursore avanza e non è a fine file.
    ToolsMacroPlayToEnd,
    /// Esegue uno script Rhai scelto dal disco.
    ToolsMacroScript,
    /// Documento › Linguaggio: crea un linguaggio dell'utente dal modello.
    UserLanguageNew,
    /// Documento › Linguaggio: rilegge `<config>/languages/`.
    UserLanguageReload,
    /// Macro (`.json`) o script (`.rhai`) salvato in `macros/`.
    ToolsMacroRun(PathBuf),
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
    OpenProjectGitHub,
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

    /// Chiave i18n del tooltip descrittivo di questa azione
    /// (`oxipad.tooltip.*` nei file `assets/i18n/*.yaml`).
    #[must_use]
    pub fn tooltip_key(&self) -> Option<&'static str> {
        match self {
            Self::New => Some("oxipad.tooltip.new"),
            Self::NewFromTemplate(..) => Some("oxipad.tooltip.new_from_template"),
            Self::Open => Some("oxipad.tooltip.open"),
            Self::OpenSelectedFile => Some("oxipad.tooltip.open_selected_file"),
            Self::OpenRecent(..) => Some("oxipad.tooltip.open_recent"),
            Self::ClearRecent => Some("oxipad.tooltip.clear_recent"),
            Self::Save => Some("oxipad.tooltip.save"),
            Self::SaveAs => Some("oxipad.tooltip.save_as"),
            Self::SaveAll => Some("oxipad.tooltip.save_all"),
            Self::Reload => Some("oxipad.tooltip.reload"),
            Self::DiffSaved => Some("oxipad.tooltip.diff_saved"),
            Self::FileProperties => Some("oxipad.tooltip.file_properties"),
            Self::CloneDocument => Some("oxipad.tooltip.clone_document"),
            Self::GeneratePdf => Some("oxipad.tooltip.generate_pdf"),
            Self::PrintPreview => Some("oxipad.tooltip.print_preview"),
            Self::Print => Some("oxipad.tooltip.print"),
            Self::PageSetup => Some("oxipad.tooltip.page_setup"),
            Self::RestoreRecentPick => Some("oxipad.tooltip.restore_recent_pick"),
            Self::ExportAs => Some("oxipad.tooltip.export_as"),
            Self::Close => Some("oxipad.tooltip.close"),
            Self::CloseOthers => Some("oxipad.tooltip.close_others"),
            Self::CloseAll => Some("oxipad.tooltip.close_all"),
            Self::Quit => Some("oxipad.tooltip.quit"),
            Self::Undo => Some("oxipad.tooltip.undo"),
            Self::Redo => Some("oxipad.tooltip.redo"),
            Self::Cut => Some("oxipad.tooltip.cut"),
            Self::Copy => Some("oxipad.tooltip.copy"),
            Self::Paste => Some("oxipad.tooltip.paste"),
            Self::SelectAll => Some("oxipad.tooltip.select_all"),
            Self::DeleteSelection => Some("oxipad.tooltip.delete_selection"),
            Self::SelectNextOccurrence => Some("oxipad.tooltip.select_next_occurrence"),
            Self::SelectAllOccurrences => Some("oxipad.tooltip.select_all_occurrences"),
            Self::AddCursorAbove => Some("oxipad.tooltip.add_cursor_above"),
            Self::AddCursorBelow => Some("oxipad.tooltip.add_cursor_below"),
            Self::InsertIncrementalNumbers => Some("oxipad.tooltip.insert_incremental_numbers"),
            Self::RemoveExtraCursors => Some("oxipad.tooltip.remove_extra_cursors"),
            Self::Lines(..) => Some("oxipad.tooltip.lines"),
            Self::SortLinesDialog => Some("oxipad.tooltip.sort_lines_dialog"),
            Self::RemoveEveryNthDialog => Some("oxipad.tooltip.remove_every_nth_dialog"),
            Self::Case(..) => Some("oxipad.tooltip.case"),
            Self::ToggleComment => Some("oxipad.tooltip.toggle_comment"),
            Self::InsertDateTime => Some("oxipad.tooltip.insert_date_time"),
            Self::CopyPath => Some("oxipad.tooltip.copy_path"),
            Self::CopyName => Some("oxipad.tooltip.copy_name"),
            Self::ClipboardHistory => Some("oxipad.tooltip.clipboard_history"),
            Self::Preferences => Some("oxipad.tooltip.preferences"),
            Self::OpenSettingsFile => Some("oxipad.tooltip.preferences"),
            Self::Markup(..) => Some("oxipad.tooltip.markup"),
            Self::CommentLines => Some("oxipad.tooltip.comment_lines"),
            Self::UncommentLines => Some("oxipad.tooltip.uncomment_lines"),
            Self::AlignTable => Some("oxipad.tooltip.align_table"),
            Self::ConvertTableMarkdown => Some("oxipad.tooltip.convert_table_markdown"),
            Self::ConvertTableLatex => Some("oxipad.tooltip.convert_table_latex"),
            Self::ColumnEditor => Some("oxipad.tooltip.column_editor"),
            Self::WrapLines => Some("oxipad.tooltip.wrap_lines"),
            Self::SmartIndent => Some("oxipad.tooltip.smart_indent"),
            Self::FormatDocument | Self::FormatExternal => Some("oxipad.tooltip.format_document"),
            Self::WrapEnvironment => Some("oxipad.tooltip.wrap_environment"),
            Self::InsertLineBreak => Some("oxipad.tooltip.insert_line_break"),
            Self::Insert(..) => Some("oxipad.tooltip.insert"),
            Self::Env(..) => Some("oxipad.tooltip.env"),
            Self::MagicComment(..) => Some("oxipad.tooltip.magic_comment"),
            Self::SurroundEnv(..) => Some("oxipad.tooltip.surround_env"),
            Self::ToggleMath => Some("oxipad.tooltip.toggle_math"),
            Self::PromoteSection => Some("oxipad.tooltip.promote_section"),
            Self::DemoteSection => Some("oxipad.tooltip.demote_section"),
            Self::RefLabel(..) => Some("oxipad.tooltip.ref_label"),
            Self::InsertImage => Some("oxipad.tooltip.insert_image"),
            Self::BibFormat => Some("oxipad.tooltip.bib_format"),
            Self::BibSort(..) => Some("oxipad.tooltip.bib_sort"),
            Self::BibDuplicates => Some("oxipad.tooltip.bib_duplicates"),
            Self::ChooseCitation => Some("oxipad.tooltip.choose_citation"),
            Self::BibWizard => Some("oxipad.tooltip.bib_wizard"),
            Self::BibImport => Some("oxipad.tooltip.bib_import"),
            Self::Table(..) => Some("oxipad.tooltip.table"),
            Self::LatexWizard => Some("oxipad.tooltip.latex_wizard"),
            Self::SymbolPalette => Some("oxipad.tooltip.symbol_palette"),
            Self::ProjectDashboard => Some("oxipad.tooltip.project_dashboard"),
            Self::BuildRecipes => Some("oxipad.tooltip.build_recipes"),
            Self::Toolchain => Some("oxipad.tooltip.toolchain"),
            Self::ExternalTools => Some("oxipad.tooltip.external_tools"),
            Self::ToggleChktexOnSave => Some("oxipad.tooltip.toggle_chktex_on_save"),
            Self::RunAux(..) => Some("oxipad.tooltip.run_aux"),
            Self::Find | Self::QuickSearch => Some("oxipad.tooltip.find"),
            Self::FindNext => Some("oxipad.tooltip.find_next"),
            Self::FindPrevious => Some("oxipad.tooltip.find_previous"),
            Self::Replace => Some("oxipad.tooltip.replace"),
            Self::FindInFiles => Some("oxipad.tooltip.find_in_files"),
            Self::ReplaceInFiles => Some("oxipad.tooltip.replace_in_files"),
            Self::GotoAnything => Some("oxipad.tooltip.goto_anything"),
            Self::GotoLine => Some("oxipad.tooltip.goto_line"),
            Self::ToggleBookmark => Some("oxipad.tooltip.toggle_bookmark"),
            Self::NextBookmark => Some("oxipad.tooltip.next_bookmark"),
            Self::PreviousBookmark => Some("oxipad.tooltip.previous_bookmark"),
            Self::ClearBookmarks => Some("oxipad.tooltip.clear_bookmarks"),
            Self::MarkWithColor(..) => Some("oxipad.tooltip.mark_with_color"),
            Self::ClearMarks => Some("oxipad.tooltip.clear_marks"),
            Self::FindOpenDocuments => Some("oxipad.tooltip.find_open_documents"),
            Self::GotoMatch => Some("oxipad.tooltip.goto_match"),
            Self::Palette => Some("oxipad.tooltip.palette"),
            Self::ToggleToolbar => Some("oxipad.tooltip.toggle_toolbar"),
            Self::CustomizeToolbar => Some("oxipad.tooltip.customize_toolbar"),
            Self::ToggleQuickSearch => Some("oxipad.tooltip.toggle_quick_search"),
            Self::ToggleLangToolbar => Some("oxipad.tooltip.toggle_lang_toolbar"),
            Self::ToggleStatusbar => Some("oxipad.tooltip.toggle_statusbar"),
            Self::ToggleLineNumbers => Some("oxipad.tooltip.toggle_line_numbers"),
            Self::ToggleBreadcrumbs => Some("oxipad.tooltip.toggle_breadcrumbs"),
            Self::ToggleStickyScroll => Some("oxipad.tooltip.toggle_sticky_scroll"),
            Self::TogglePanelZoom => Some("oxipad.tooltip.toggle_panel_zoom"),
            Self::ToggleFoldMargin => Some("oxipad.tooltip.toggle_fold_margin"),
            Self::ToggleWordWrap => Some("oxipad.tooltip.toggle_word_wrap"),
            Self::ToggleMinimap => Some("oxipad.tooltip.toggle_minimap"),
            Self::ToggleMinimapHover => Some("oxipad.tooltip.toggle_minimap_hover"),
            Self::ToggleTheme => Some("oxipad.tooltip.toggle_theme"),
            Self::ZoomIn => Some("oxipad.tooltip.zoom_in"),
            Self::ZoomOut => Some("oxipad.tooltip.zoom_out"),
            Self::ZoomReset => Some("oxipad.tooltip.zoom_reset"),
            Self::SplitSideBySide => Some("oxipad.tooltip.split_side_by_side"),
            Self::SplitTopBottom => Some("oxipad.tooltip.split_top_bottom"),
            Self::RotateSplit => Some("oxipad.tooltip.rotate_split"),
            Self::MoveTabToOtherPanel => Some("oxipad.tooltip.move_tab_to_other_panel"),
            Self::ToggleSyncCursor => Some("oxipad.tooltip.toggle_sync_cursor"),
            Self::ToggleSyncZoom => Some("oxipad.tooltip.toggle_sync_zoom"),
            Self::CloseSplitView => Some("oxipad.tooltip.close_split_view"),
            Self::ClosePanel => Some("oxipad.tooltip.close_panel"),
            Self::ToggleLeftPanel => Some("oxipad.tooltip.toggle_left_panel"),
            Self::ToggleBottomPanel => Some("oxipad.tooltip.toggle_bottom_panel"),
            Self::ToggleRightPanel => Some("oxipad.tooltip.toggle_right_panel"),
            Self::ToggleProjectManager => Some("oxipad.tooltip.toggle_project_manager"),
            Self::ToggleShowWhitespace => Some("oxipad.tooltip.toggle_show_whitespace"),
            Self::ToggleShowEol => Some("oxipad.tooltip.toggle_show_eol"),
            Self::ToggleFocusMode => Some("oxipad.tooltip.toggle_focus_mode"),
            Self::ToggleTypewriterMode => Some("oxipad.tooltip.toggle_typewriter_mode"),
            Self::ToggleGitGutter => Some("oxipad.tooltip.toggle_git_gutter"),
            Self::ToggleGitBlame => Some("oxipad.tooltip.toggle_git_blame"),
            Self::CharacterPanel => Some("oxipad.tooltip.character_panel"),
            Self::GlobalLatexReferences => Some("oxipad.tooltip.global_latex_references"),
            Self::LatexRefCheck => Some("oxipad.tooltip.latex_ref_check"),
            Self::TogglePlainTextMode => Some("oxipad.tooltip.toggle_plain_text_mode"),
            Self::SetLanguage(..) => Some("oxipad.tooltip.set_language"),
            Self::SetLanguageAuto => Some("oxipad.tooltip.set_language_auto"),
            Self::NextLanguage => Some("oxipad.tooltip.next_language"),
            Self::ToggleReadOnly => Some("oxipad.tooltip.toggle_read_only"),
            Self::ToggleAutoIndent => Some("oxipad.tooltip.toggle_auto_indent"),
            Self::ToggleAutoIndentPaste => Some("oxipad.tooltip.toggle_auto_indent_paste"),
            Self::ToggleAutoClose => Some("oxipad.tooltip.toggle_auto_close"),
            Self::ToggleSmartTypography => Some("oxipad.tooltip.toggle_smart_typography"),
            Self::ToggleParagraphFocus => Some("oxipad.tooltip.toggle_paragraph_focus"),
            Self::ToggleFollowFile => Some("oxipad.tooltip.toggle_follow_file"),
            Self::FoldAll => Some("oxipad.tooltip.fold_all"),
            Self::UnfoldAll => Some("oxipad.tooltip.unfold_all"),
            Self::SetLineEnding(..) => Some("oxipad.tooltip.set_line_ending"),
            Self::SetEncoding(..) => Some("oxipad.tooltip.set_encoding"),
            Self::SetIndentTabs(..) => Some("oxipad.tooltip.set_indent_tabs"),
            Self::IndentWidth => Some("oxipad.tooltip.indent_width"),
            Self::ToggleSpellCheck => Some("oxipad.tooltip.toggle_spell_check"),
            Self::SpellReview => Some("oxipad.tooltip.spell_review"),
            Self::SetDictionary(..) => Some("oxipad.tooltip.set_dictionary"),
            Self::ToggleBom => Some("oxipad.tooltip.toggle_bom"),
            Self::WordCount => Some("oxipad.tooltip.word_count"),
            Self::WordFrequency => Some("oxipad.tooltip.word_frequency"),
            Self::WritingGoal => Some("oxipad.tooltip.writing_goal"),
            Self::ToggleTask => Some("oxipad.tooltip.toggle_task"),
            Self::MarkdownToc => Some("oxipad.tooltip.markdown_toc"),
            Self::MarkdownWikilink => Some("oxipad.tooltip.markdown_wikilink"),
            Self::MarkdownBacklinks => Some("oxipad.tooltip.markdown_backlinks"),
            Self::RemoveMarkers => Some("oxipad.tooltip.remove_markers"),
            Self::RemoveErrors => Some("oxipad.tooltip.remove_errors"),
            Self::Build => Some("oxipad.tooltip.build"),
            Self::Run => Some("oxipad.tooltip.run"),
            Self::BuildOnly => Some("oxipad.tooltip.build"),
            Self::BuildAndView => Some("oxipad.tooltip.build_and_view"),
            Self::StopBuild => Some("oxipad.tooltip.stop_build"),
            Self::BuildProfiles => Some("oxipad.tooltip.build_profiles"),
            Self::ProjectTasks => Some("oxipad.tooltip.project_tasks"),
            Self::NextError => Some("oxipad.tooltip.next_error"),
            Self::PreviousError => Some("oxipad.tooltip.previous_error"),
            Self::CleanAuxNow => Some("oxipad.tooltip.clean_aux_now"),
            Self::ToggleCleanAuxBefore => Some("oxipad.tooltip.toggle_clean_aux_before"),
            Self::ToggleCleanAuxAfter => Some("oxipad.tooltip.toggle_clean_aux_after"),
            Self::ToggleKeepSynctex => Some("oxipad.tooltip.toggle_keep_synctex"),
            Self::ToggleDraftMode => Some("oxipad.tooltip.toggle_draft_mode"),
            Self::ToggleAuxiliaryAuto => Some("oxipad.tooltip.toggle_auxiliary_auto"),
            Self::ToggleAutoCleanRetry => Some("oxipad.tooltip.toggle_auto_clean_retry"),
            Self::ToggleBuildOnSave => Some("oxipad.tooltip.toggle_build_on_save"),
            Self::ToggleBuildOnEdit => Some("oxipad.tooltip.toggle_build_on_edit"),
            Self::ToggleBuildOnFileChange => Some("oxipad.tooltip.toggle_build_on_file_change"),
            Self::ToggleUnifiedErrors => Some("oxipad.tooltip.toggle_unified_errors"),
            Self::Preview => Some("oxipad.tooltip.preview"),
            Self::MathPreview => None,
            Self::SyncTexForward => Some("oxipad.tooltip.sync_tex_forward"),
            Self::LspDiagnostics => Some("oxipad.tooltip.lsp_diagnostics"),
            Self::LspComplete => Some("oxipad.tooltip.lsp_complete"),
            Self::LspHover => Some("oxipad.tooltip.lsp_hover"),
            Self::LspDefinition => Some("oxipad.tooltip.lsp_definition"),
            Self::LspCodeActions => Some("oxipad.tooltip.lsp_code_actions"),
            Self::LspReferences => Some("oxipad.tooltip.lsp_references"),
            Self::LspRename => Some("oxipad.tooltip.lsp_rename"),
            Self::LspFormat => Some("oxipad.tooltip.lsp_format"),
            Self::Plugin(..) => Some("oxipad.tooltip.plugin"),
            Self::ToolsMacroRecord => Some("oxipad.tooltip.tools_macro_record"),
            Self::ToolsMacroStop => Some("oxipad.tooltip.tools_macro_stop"),
            Self::ToolsMacroPlay => Some("oxipad.tooltip.tools_macro_play"),
            Self::ToolsMacroPlayN => Some("oxipad.tooltip.tools_macro_play_n"),
            Self::ToolsMacroSave => Some("oxipad.tooltip.tools_macro_save"),
            Self::ToolsMacroLoad => Some("oxipad.tooltip.tools_macro_load"),
            Self::ToolsMacroPlayToEnd => Some("oxipad.tooltip.tools_macro_play_to_end"),
            Self::ToolsMacroScript => Some("oxipad.tooltip.tools_macro_script"),
            Self::UserLanguageNew => Some("oxipad.tooltip.user_language_new"),
            Self::UserLanguageReload => Some("oxipad.tooltip.user_language_reload"),
            Self::ToolsMacroRun(..) => Some("oxipad.tooltip.tools_macro_run"),
            Self::ToolsSessionManager => Some("oxipad.tooltip.tools_session_manager"),
            Self::ToolsCompareFiles => Some("oxipad.tooltip.tools_compare_files"),
            Self::ToolsColorPicker => Some("oxipad.tooltip.tools_color_picker"),
            Self::ToolsRegexTester => Some("oxipad.tooltip.tools_regex_tester"),
            Self::ToolsNumberConverter => Some("oxipad.tooltip.tools_number_converter"),
            Self::ToolsColumnStats => Some("oxipad.tooltip.tools_column_stats"),
            Self::ToolsLoremIpsum => Some("oxipad.tooltip.tools_lorem_ipsum"),
            Self::ToolsTextConverter => Some("oxipad.tooltip.tools_text_converter"),
            Self::ToolsShortcutEditor => Some("oxipad.tooltip.tools_shortcut_editor"),
            Self::ToolsReloadConfig => Some("oxipad.tooltip.tools_reload_config"),
            Self::ToolsOpenTerminal => Some("oxipad.tooltip.tools_open_terminal"),
            Self::ActivateTab(..) => Some("oxipad.tooltip.activate_tab"),
            Self::NextTab => Some("oxipad.tooltip.next_tab"),
            Self::Shortcuts => Some("oxipad.tooltip.shortcuts"),
            Self::Manual => Some("oxipad.tooltip.manual"),
            Self::CheckUpdates => Some("oxipad.tooltip.check_updates"),
            Self::OpenProjectGitHub => Some("oxipad.tooltip.open_project_github"),
            Self::SupportProject => Some("oxipad.tooltip.support_project"),
            Self::About => Some("oxipad.tooltip.about"),
            Self::ToggleLeftPanelSide => Some("oxipad.tooltip.toggle_left_panel_side"),
            Self::SetPreviewPosition(..) => Some("oxipad.tooltip.set_preview_position"),
            _ => None,
        }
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
                | Self::Bar(..)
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
    /// UTF-16 senza BOM (file rilevati BOM-less): non compare nel menu.
    Utf16LeNoBom,
    Utf16BeNoBom,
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
            Self::Utf16LeNoBom => "UTF-16 LE (no BOM)",
            Self::Utf16BeNoBom => "UTF-16 BE (no BOM)",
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
    /// upstream (UTF-8, UTF-8-BOM, Latin-1, CP1252, GB2312, UTF-16)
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
            Self::Utf16Le | Self::Utf16Be | Self::Utf16LeNoBom | Self::Utf16BeNoBom => {
                let big = matches!(self, Self::Utf16Be | Self::Utf16BeNoBom);
                let mut out = match self {
                    Self::Utf16Le => vec![0xFF, 0xFE],
                    Self::Utf16Be => vec![0xFE, 0xFF],
                    _ => Vec::new(),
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
            Self::Utf8 | Self::Utf8Bom => "UTF-8",
            Self::Utf16Le | Self::Utf16LeNoBom => "UTF-16LE",
            Self::Utf16Be | Self::Utf16BeNoBom => "UTF-16BE",
            Self::Windows1252 => "windows-1252",
            Self::Latin1 => "ISO-8859-1",
            Self::Latin15 => "ISO-8859-15",
            Self::Gb2312 | Self::Gbk => "GBK",
            Self::Big5 => "Big5",
            Self::Koi8R => "KOI8-R",
            Self::Ascii => "ASCII",
        }
    }

    /// Deduce la codifica da un rilevamento (per le radio del menu).
    /// `None` se il codec rilevato non è tra le scelte del menu: in quel
    /// caso il salvataggio resta guidato dalla `Detection` originale.
    #[must_use]
    pub fn from_detection(label: &str, bom: bool) -> Option<Self> {
        match label {
            "UTF-8" => Some(if bom { Self::Utf8Bom } else { Self::Utf8 }),
            "UTF-16LE" => Some(if bom {
                Self::Utf16Le
            } else {
                Self::Utf16LeNoBom
            }),
            "UTF-16BE" => Some(if bom {
                Self::Utf16Be
            } else {
                Self::Utf16BeNoBom
            }),
            "windows-1252" => Some(Self::Windows1252),
            "ISO-8859-1" => Some(Self::Latin1),
            "ISO-8859-15" => Some(Self::Latin15),
            "GBK" | "gb18030" => Some(Self::Gbk),
            "Big5" => Some(Self::Big5),
            "KOI8-R" => Some(Self::Koi8R),
            "x-mac-cyrillic" | "ASCII" => Some(Self::Ascii),
            _ => None,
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
    /// Delimitatori per il linguaggio corrente (upstream `_apply_markup`).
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
#[derive(Debug, Clone, PartialEq)]
pub struct PluginMenu {
    pub name: String,
    pub commands: Vec<(String, String, String)>,
}

/// Posizione del pannello di anteprima (PDF/Markdown).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreviewPosition {
    #[default]
    Right,
    Bottom,
    Left,
}

impl PreviewPosition {
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Right => "right",
            Self::Bottom => "bottom",
            Self::Left => "left",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Right => "A destra",
            Self::Bottom => "In basso",
            Self::Left => "A sinistra",
        }
    }

    #[must_use]
    pub fn from_key(key: &str) -> Self {
        match key {
            "bottom" => Self::Bottom,
            "left" => Self::Left,
            _ => Self::Right,
        }
    }
}

/// Stato dell'applicazione rilevante per il menu.
#[derive(Debug, Clone, PartialEq)]
pub struct Context {
    pub has_doc: bool,
    /// La scheda attiva è un foglio di calcolo (CSV/XLSX/ODS).
    pub sheet: bool,
    pub has_path: bool,
    pub has_selection: bool,
    pub read_only: bool,
    pub mode: HighlightMode,
    pub toolbar: bool,
    pub quick_search: bool,
    pub lang_toolbar: bool,
    pub statusbar: bool,
    pub line_numbers: bool,
    pub breadcrumbs: bool,
    pub sticky_scroll: bool,
    pub panel_zoom: bool,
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
    /// La scheda attiva è un file `.bib` (mostra anche il menu LaTeX).
    pub bibtex: bool,
    /// Pannello caratteri / riferimenti LaTeX globali aperti (checkable
    /// upstream): derivati dal riquadro informativo corrente in `main.rs`.
    pub character_panel: bool,
    pub global_refs: bool,
    /// Pannello «Frequenza» aperto nella scheda inferiore attiva.
    pub word_freq: bool,
    pub dark: bool,
    /// Dock aperti (un bit per voce di [`LEFT_TABS`]).
    pub docks: u16,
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
    pub smart_highlight: bool,
    pub incremental: bool,
    pub eol: &'static str,
    pub bom: bool,
    pub encoding: &'static str,
    pub use_tabs: bool,
    pub spell_check: bool,
    /// «Attiva controllo LanguageTool» spuntata.
    pub languagetool: bool,
    /// «ChkTeX automatico al salvataggio» (`latex/chktex_background`).
    pub chktex_on_save: bool,
    pub dictionary: String,
    /// «Auto» di Imposta tipo di file selezionato per il documento attivo.
    pub language_auto: bool,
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
    /// Macro e script salvati, per «Strumenti › Macro salvate».
    pub macros: Vec<PathBuf>,
    /// Scorciatoie personalizzate (`percorso › voce` → chord).
    pub shortcut_overrides: BTreeMap<String, String>,
    /// Profilo di scorciatoie (`keymaps::PROFILES`), prima delle personalizzate.
    pub shortcut_profile: String,
    /// Menu LaTeX compatto: vedi `LATEX_COMPACT`.
    pub latex_compact: bool,
    /// `(id, titolo, attivo, modificato)`.
    pub tabs: Vec<(TabId, String, bool, bool)>,
    pub plugins: Vec<PluginMenu>,
    /// Id dei plugin disabilitati nella Gestione plugin.
    pub disabled_plugins: Vec<String>,
    /// Il pannello laterale sta a destra invece che a sinistra.
    pub left_on_right: bool,
    pub preview_position: PreviewPosition,
}

struct Builder {
    items: Vec<Entry>,
}

impl Builder {
    fn new() -> Self {
        Self { items: Vec::new() }
    }

    fn item(&mut self, label: &str, action: Action, shortcut: &'static str) -> &mut Self {
        self.push(label, action, shortcut, None, true)
    }

    fn when(
        &mut self,
        enabled: bool,
        label: &str,
        action: Action,
        shortcut: &'static str,
    ) -> &mut Self {
        self.push(label, action, shortcut, None, enabled)
    }

    fn check(
        &mut self,
        label: &str,
        action: Action,
        shortcut: &'static str,
        checked: bool,
    ) -> &mut Self {
        self.push(label, action, shortcut, Some(checked), true)
    }

    fn push(
        &mut self,
        label: &str,
        action: Action,
        shortcut: &'static str,
        check: Option<bool>,
        enabled: bool,
    ) -> &mut Self {
        self.items.push(Entry::Item {
            label: label.to_string(),
            action,
            shortcut: Cow::Borrowed(shortcut),
            check,
            enabled,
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
        self.push(label, action, shortcut, Some(selected), enabled);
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

/// Chiave i18n del tooltip di un titolo di menu principale.
#[must_use]
pub fn menu_tooltip_key(title: &str) -> Option<&'static str> {
    match title {
        "File" | "Файл" | "फ़ाइल" | "文件" => Some("oxipad.tooltip.menu_file"),
        "Bearbeiten"
        | "Edit"
        | "Editar"
        | "Edytuj"
        | "Modifica"
        | "Modifier"
        | "Правка"
        | "संपादित करें"
        | "编辑" => Some("oxipad.tooltip.menu_edit"),
        "Tekst" | "Testo" | "Text" | "Текст" | "पाठ" | "文本" => {
            Some("oxipad.tooltip.menu_text")
        }
        "Lignes"
        | "Lines"
        | "Líneas"
        | "Righe"
        | "Wiersze"
        | "Zeilen"
        | "Строки"
        | "पंक्तियाँ"
        | "行" => Some("oxipad.tooltip.menu_lines"),
        "Buscar" | "Cerca" | "Chercher" | "Search" | "Suchen" | "Szukaj" | "Поиск" | "खोजें"
        | "搜索" => Some("oxipad.tooltip.menu_search"),
        "Affichage" | "Ansicht" | "Ver" | "View" | "Visualizza" | "Widok" | "Вид" | "दृश्य"
        | "视图" => Some("oxipad.tooltip.menu_view"),
        "Document" | "Documento" | "Dokument" | "Документ" | "दस्तावेज़" | "文档" => {
            Some("oxipad.tooltip.menu_document")
        }
        "Herramientas"
        | "Narzędzia"
        | "Outils"
        | "Strumenti"
        | "Tools"
        | "Werkzeuge"
        | "Инструменты"
        | "उपकरण"
        | "工具" => Some("oxipad.tooltip.menu_tools"),
        "Build" | "Compila" | "Compila/Esegui" | "Compilar" | "Compiler" | "Kompilieren"
        | "Kompiluj" | "Сборка" | "बिल्ड" | "编译" => {
            Some("oxipad.tooltip.menu_build")
        }
        "Erweiterung" | "Extension" | "Plugin" | "Plugins" | "Wtyczka" => {
            Some("oxipad.tooltip.menu_plugins")
        }
        "Fenster" | "Fenêtres" | "Finestre" | "Okna" | "Ventanas" | "Windows" | "Окна" | "窗口" => {
            Some("oxipad.tooltip.menu_windows")
        }
        "Aide" | "Aiuto" | "Ayuda" | "Help" | "Hilfe" | "Pomoc" | "Справка" | "सहायता" | "帮助" => {
            Some("oxipad.tooltip.menu_help")
        }
        "LaTeX" => Some("oxipad.tooltip.menu_latex"),
        "Markdown" => Some("oxipad.tooltip.menu_markdown"),
        _ => None,
    }
}

/// Chiave i18n del tooltip di un sottomenu, dal prefisso
/// dell'etichetta (qualunque lingua: i menu sono già tradotti).
#[must_use]
pub fn submenu_tooltip_key(label: &str) -> Option<&'static str> {
    const PREFIXES: &[(&str, &str)] = &[
        ("Nuovo da modello", "oxipad.tooltip.new_from_template"),
        ("New from template", "oxipad.tooltip.new_from_template"),
        ("Neu aus Vorlage", "oxipad.tooltip.new_from_template"),
        ("Nuevo desde plantilla", "oxipad.tooltip.new_from_template"),
        (
            "Nouveau depuis un modèle",
            "oxipad.tooltip.new_from_template",
        ),
        ("Nowy z szablonu", "oxipad.tooltip.new_from_template"),
        ("Linguaggio", "oxipad.tooltip.set_language"),
        ("Language", "oxipad.tooltip.set_language"),
        ("Sprache", "oxipad.tooltip.set_language"),
        ("Idioma", "oxipad.tooltip.set_language"),
        ("Langue", "oxipad.tooltip.set_language"),
        ("Język", "oxipad.tooltip.set_language"),
        ("Codifica", "oxipad.tooltip.set_encoding"),
        ("Encoding", "oxipad.tooltip.set_encoding"),
        ("Codificación", "oxipad.tooltip.set_encoding"),
        ("Codage", "oxipad.tooltip.set_encoding"),
        ("Kodowanie", "oxipad.tooltip.set_encoding"),
        ("Codierung", "oxipad.tooltip.set_encoding"),
        ("Fine riga", "oxipad.tooltip.set_line_ending"),
        ("Line ending", "oxipad.tooltip.set_line_ending"),
        ("Fin de línea", "oxipad.tooltip.set_line_ending"),
        ("Fin de ligne", "oxipad.tooltip.set_line_ending"),
        ("Koniec linii", "oxipad.tooltip.set_line_ending"),
        ("Tipo di rientro", "oxipad.tooltip.set_indent_tabs"),
        ("Indent type", "oxipad.tooltip.set_indent_tabs"),
        ("Art der Einrückung", "oxipad.tooltip.set_indent_tabs"),
        ("Tipo de sangría", "oxipad.tooltip.set_indent_tabs"),
        ("Type de retrait", "oxipad.tooltip.set_indent_tabs"),
        ("Typ wcięcia", "oxipad.tooltip.set_indent_tabs"),
        ("Pannello laterale", "oxipad.tooltip.toggle_left_panel"),
        ("Side panel", "oxipad.tooltip.toggle_left_panel"),
        ("Seitenpanel", "oxipad.tooltip.toggle_left_panel"),
        ("Panel lateral", "oxipad.tooltip.toggle_left_panel"),
        ("Panneau latéral", "oxipad.tooltip.toggle_left_panel"),
        ("Panel boczny", "oxipad.tooltip.toggle_left_panel"),
        ("Pannello inferiore", "oxipad.tooltip.toggle_bottom_panel"),
        ("Bottom panel", "oxipad.tooltip.toggle_bottom_panel"),
        ("Unteres Panel", "oxipad.tooltip.toggle_bottom_panel"),
        ("Panel inferior", "oxipad.tooltip.toggle_bottom_panel"),
        ("Panneau inférieur", "oxipad.tooltip.toggle_bottom_panel"),
        ("Dolny panel", "oxipad.tooltip.toggle_bottom_panel"),
        ("Posizione anteprima", "oxipad.tooltip.preview"),
        ("Preview position", "oxipad.tooltip.preview"),
        ("Position der Vorschau", "oxipad.tooltip.preview"),
        ("Posición de la vista previa", "oxipad.tooltip.preview"),
        ("Position de l'aperçu", "oxipad.tooltip.preview"),
        ("Pozycja podglądu", "oxipad.tooltip.preview"),
        ("File recenti", "oxipad.tooltip.open_recent"),
        ("Recent files", "oxipad.tooltip.open_recent"),
        ("Zuletzt geöffnete", "oxipad.tooltip.open_recent"),
        ("Archivos recientes", "oxipad.tooltip.open_recent"),
        ("Fichiers récents", "oxipad.tooltip.open_recent"),
        ("Ostatnie pliki", "oxipad.tooltip.open_recent"),
        ("Ripristina come", "oxipad.tooltip.restore_recent_pick"),
        ("Restore as", "oxipad.tooltip.restore_recent_pick"),
        ("Strumenti progetto", "oxipad.tooltip.external_tools"),
        ("Project tools", "oxipad.tooltip.external_tools"),
        ("Motore", "oxipad.tooltip.build_profiles"),
        ("Engine", "oxipad.tooltip.build_profiles"),
    ];
    PREFIXES
        .iter()
        // Parola intera: «Language» non deve valere per «LanguageTool».
        .find(|(prefix, _)| {
            label
                .strip_prefix(prefix)
                .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
        })
        .map(|(_, key)| *key)
}

/// Costruisce l'intera menubar.
#[must_use]
pub fn build(ctx: &Context) -> Vec<Menu> {
    let mut menus = commands(ctx);
    let compact: &[&str] = if ctx.latex_compact {
        LATEX_COMPACT
    } else {
        &[]
    };
    for menu in &mut menus {
        hide_extras(&menu.title, &mut menu.items, compact);
    }
    menus
}

/// Menu LaTeX compatto (Preferenze): i sottomenu di snippet tipografici
/// escono dalla barra ma restano nella palette comandi, con percorsi e
/// scorciatoie invariati. Spento per impostazione predefinita: la barra
/// resta quella di riferimento.
pub(crate) const LATEX_COMPACT: &[&str] = &[
    "LaTeX › Scatole",
    "LaTeX › Stili di carattere",
    "LaTeX › Dimensione font",
    "LaTeX › Spazio orizzontale",
    "LaTeX › Spaziatura verticale",
    "LaTeX › Accenti internazionali",
    "LaTeX › Commenti di revisione (changes)",
    "LaTeX › Aggiungi commenti magici…",
];

/// Comandi solo di OxiPad: fuori dalla barra dei menu, che resta quella di
/// upstream, ma raggiungibili da palette e scorciatoie.
const HIDDEN: &[&str] = &[
    "Modifica › Duplica riga",
    "Modifica › Elimina riga",
    "Modifica › Sposta riga su",
    "Modifica › Sposta riga giù",
    "Cerca › Sostituisci nei file…",
    "Visualizza › Barra di navigazione",
    "Visualizza › Sezione corrente in alto",
    "Visualizza › Ingrandisci pannello",
    "Visualizza › Tema scuro",
    "Visualizza › Pannello laterale",
    "Visualizza › Pannello inferiore",
    "Visualizza › Pannello anteprima",
    "Visualizza › Posizione anteprima",
    "Documento › Imposta tipo di file › Successivo",
    "Strumenti › Apri impostazioni (file)…",
    "Compila/Esegui › Attività progetto…",
    "Compila/Esegui › SyncTeX: mostra nel PDF",
    "Compila/Esegui › Completamento LSP",
    "Compila/Esegui › Informazioni al cursore (LSP)",
    "Compila/Esegui › Azioni rapide (LSP)…",
    "Plugin › Text tools",
    "Finestre › Documento precedente (MRU)",
    "LaTeX › Anteprima formula",
    "LaTeX › Modifica tabelle › Modifica tabella (dialog)…",
    "LaTeX › Strumenti progetto › Controllo riferimenti LaTeX…",
    "Aiuto › Scorciatoie da tastiera",
    "Aiuto › Palette comandi…",
];

fn hide_extras(prefix: &str, items: &mut Vec<Entry>, extra: &[&str]) {
    let hidden = |path: &str| HIDDEN.contains(&path) || extra.contains(&path);
    items.retain_mut(|entry| match entry {
        Entry::Item { label, .. } => !hidden(&format!("{prefix} › {label}")),
        Entry::Sub { label, items } => {
            let path = format!("{prefix} › {label}");
            if hidden(&path) {
                return false;
            }
            hide_extras(&path, items, extra);
            true
        }
        Entry::Note(_) | Entry::Sep => true,
    });
    // Niente separatori doppi o in testa e in coda.
    let mut previous_sep = true;
    items.retain(|entry| {
        let sep = matches!(entry, Entry::Sep);
        let keep = !(sep && previous_sep);
        previous_sep = sep;
        keep
    });
    while matches!(items.last(), Some(Entry::Sep)) {
        items.pop();
    }
}

/// Tutti i comandi, compresi quelli che la barra dei menu non mostra.
pub fn commands(ctx: &Context) -> Vec<Menu> {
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
    menus.push(Menu {
        title: "Compila/Esegui".to_string(),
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
    // Come upstream: LaTeX è il penultimo menu, dopo Windows.
    if ctx.has_doc && (ctx.mode == HighlightMode::Latex || ctx.bibtex) {
        menus.push(Menu {
            title: "LaTeX".to_string(),
            items: latex_menu(ctx),
        });
    } else if ctx.has_doc && ctx.mode == HighlightMode::Markdown {
        menus.push(Menu {
            title: "Markdown".to_string(),
            items: markdown_menu(),
        });
    }
    menus.push(Menu {
        title: "Aiuto".to_string(),
        items: help_menu(),
    });
    apply_shortcut_profile(&mut menus, &ctx.shortcut_profile);
    apply_shortcut_overrides(&mut menus, &ctx.shortcut_overrides);
    menus
}

/// Applica un profilo di `keymaps`: ogni tasto del profilo va alla sua
/// voce e lascia le altre voci che lo usavano (altrimenti vincerebbe la
/// prima in ordine di menu).
fn apply_shortcut_profile(menus: &mut [Menu], id: &str) {
    let keys = crate::keymaps::profile(id).keys;
    if keys.is_empty() {
        return;
    }
    let taken: Vec<Chord> = keys.iter().filter_map(|(_, c)| Chord::parse(c)).collect();
    let mut cleared = BTreeMap::new();
    for (path, entry) in leaves(menus) {
        if let Entry::Item { shortcut, .. } = entry
            && Chord::parse(shortcut.as_ref()).is_some_and(|chord| taken.contains(&chord))
        {
            cleared.insert(path, String::new());
        }
    }
    apply_shortcut_overrides(menus, &cleared);
    let assigned: BTreeMap<String, String> = keys
        .iter()
        .map(|(path, chord)| ((*path).to_string(), (*chord).to_string()))
        .collect();
    apply_shortcut_overrides(menus, &assigned);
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
    let mut latex = Builder::new();
    latex
        .item(
            "article",
            Action::NewFromTemplate(Template::LatexArticle),
            "",
        )
        .item("beamer", Action::NewFromTemplate(Template::LatexBeamer), "")
        .item("report", Action::NewFromTemplate(Template::LatexReport), "");
    let mut templates = Builder::new();
    templates
        .item("Python", Action::NewFromTemplate(Template::Python), "")
        .item("HTML", Action::NewFromTemplate(Template::Html), "")
        .item("Markdown", Action::NewFromTemplate(Template::Markdown), "")
        .item("Bash", Action::NewFromTemplate(Template::Bash), "")
        .item("C/C++", Action::NewFromTemplate(Template::Cpp), "")
        .item(
            "JavaScript",
            Action::NewFromTemplate(Template::JavaScript),
            "",
        )
        .sub("LaTeX", latex.build())
        // Extra di OxiPad.
        .sep()
        .item("Typst", Action::NewFromTemplate(Template::Typst), "")
        .item("Rust", Action::NewFromTemplate(Template::Rust), "");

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
        // Duplicato di «Ricarica dal disco»: upstream senza scorciatoia qui.
        b.item("Ricarica dal disco", Action::Reload, "")
            .sub("File recenti", restore_recent.build());
        b.build()
    };

    let mut b = Builder::new();
    b.item("Nuovo", Action::New, "Ctrl+N")
        .sub("Nuovo da modello", templates.build())
        .sep()
        .item("Apri...", Action::Open, "Ctrl+O")
        .item(
            "Apri file selezionato",
            Action::OpenSelectedFile,
            "Shift+Ctrl+O",
        )
        .sub("File recenti", recent.build())
        .sep();
    b.push("Salva", Action::Save, "Ctrl+S", None, doc)
        .push("Salva come...", Action::SaveAs, "", None, doc)
        .push("Salva tutto", Action::SaveAll, "Ctrl+Shift+S", None, doc)
        .sep()
        .push(
            "Ricarica dal disco",
            Action::Reload,
            "Ctrl+Shift+R",
            None,
            ctx.has_path,
        )
        .push(
            "Cronologia locale…",
            Action::LocalHistory,
            "",
            None,
            ctx.has_path,
        )
        .when(
            ctx.has_path,
            "Confronta con file salvato",
            Action::DiffSaved,
            "",
        )
        .sub("Ripristina come", restore)
        .sep()
        .when(doc, "Proprietà", Action::FileProperties, "Ctrl+Shift+V")
        .when(doc, "Impostazioni pagina", Action::PageSetup, "")
        .sep()
        .when(doc, "Stampa...", Action::Print, "Ctrl+P")
        .when(doc, "Anteprima di stampa", Action::PrintPreview, "")
        .when(doc, "Genera PDF", Action::GeneratePdf, "")
        .when(doc || ctx.sheet, "Esporta come…", Action::ExportAs, "")
        .sep()
        .push("Chiudi", Action::Close, "Ctrl+W", None, doc)
        .push(
            "Chiudi gli altri",
            Action::CloseOthers,
            "",
            None,
            ctx.tabs.len() > 1,
        )
        .push("Chiudi tutto", Action::CloseAll, "Ctrl+Shift+W", None, doc)
        .sep()
        .item("Esci", Action::Quit, "Ctrl+Q");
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
    b.push("Annulla", Action::Undo, "Ctrl+Z", None, writable)
        .push("Ripeti", Action::Redo, "Ctrl+Y", None, writable)
        .sep()
        .when(writable && sel, "Taglia", Action::Cut, "Ctrl+X")
        .when(sel, "Copia", Action::Copy, "Ctrl+C")
        .when(writable, "Incolla", Action::Paste, "Ctrl+V")
        .when(writable, "Elimina", Action::DeleteSelection, "Del")
        .sep()
        .when(doc, "Seleziona tutto", Action::SelectAll, "Ctrl+A")
        .when(ctx.has_path, "Copia percorso file", Action::CopyPath, "")
        .when(ctx.has_path, "Copia nome file", Action::CopyName, "")
        .sep()
        // Upstream antepone l'emoji alla traduzione (`ui/main_window.py`).
        .sub("🖊  Multi-cursore", multicursor.build())
        // Extra di OxiPad.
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
            "",
        )
        .when(
            writable,
            "Sposta riga giù",
            Action::Lines(LineOp::MoveDown),
            "",
        );
    b.build()
}

fn text_menu(ctx: &Context) -> Vec<Entry> {
    let writable = ctx.has_doc && !ctx.read_only;
    let commentable = writable && comment_prefix(ctx.mode).is_some();
    let mut table = Builder::new();
    table
        .when(
            writable,
            "Markdown",
            Action::ConvertTableMarkdown,
            "Ctrl+Alt+T",
        )
        .when(writable, "LaTeX tabularx", Action::ConvertTableLatex, "");
    let markup = |style| writable && markup_available(ctx.mode, style);
    let mut b = Builder::new();
    b.when(
        markup(Markup::Bold),
        "Grassetto",
        Action::Markup(Markup::Bold),
        "Ctrl+B",
    )
    .when(
        markup(Markup::Italic),
        "Corsivo",
        Action::Markup(Markup::Italic),
        "Ctrl+I",
    )
    .when(
        markup(Markup::Strike),
        "Barrato",
        Action::Markup(Markup::Strike),
        "Ctrl+Shift+X",
    )
    .when(
        writable,
        "Avvolgi in Ambiente...",
        Action::WrapEnvironment,
        "Alt+E",
    )
    .sep()
    .when(
        commentable,
        "Commenta/Decommenta riga",
        Action::ToggleComment,
        "Ctrl+E",
    )
    .when(commentable, "Commenta riga(e)", Action::CommentLines, "")
    .when(
        commentable,
        "Decommenta riga(e)",
        Action::UncommentLines,
        "",
    )
    .sep()
    .when(writable, "Allinea Tabella", Action::AlignTable, "Alt+T")
    .sub("Converti in tabella", table.build())
    .sep()
    .when(
        writable,
        "Aumenta indentazione",
        Action::Lines(LineOp::Indent),
        "Ctrl+Shift+I",
    )
    .when(
        writable,
        "Diminuisci indentazione",
        Action::Lines(LineOp::Outdent),
        "Ctrl+U",
    )
    .when(
        writable,
        "Indentazione intelligente",
        Action::SmartIndent,
        "",
    )
    .sep()
    .when(
        writable,
        "Rimuovi spazi finali",
        Action::Lines(LineOp::TrimTrailing),
        "",
    )
    .when(
        writable,
        "Converti tab in spazi",
        Action::Lines(LineOp::TabsToSpaces),
        "",
    )
    .when(
        writable,
        "Converti spazi in tab",
        Action::Lines(LineOp::SpacesToTabs),
        "",
    )
    .sep()
    .when(writable, "Column editor…", Action::ColumnEditor, "Alt+C")
    .sep()
    .when(writable, "Unisci righe", Action::Lines(LineOp::Join), "")
    .when(writable, "Interruzione riga", Action::InsertLineBreak, "")
    .when(writable, "Riflusso righe/blocco", Action::WrapLines, "")
    .sep()
    .when(writable, "MAIUSCOLO", Action::Case(Case::Upper), "")
    .when(writable, "minuscolo", Action::Case(Case::Lower), "")
    .when(
        writable,
        "Prima Lettera Maiuscola",
        Action::Case(Case::Title),
        "",
    )
    .when(
        writable,
        "iNVERTI mAIUSCOLO/mINUSCOLO",
        Action::Case(Case::Invert),
        "Ctrl+Alt+U",
    )
    .sep()
    .when(writable, "Inserisci data/ora", Action::InsertDateTime, "")
    .when(
        writable,
        "Formatta documento",
        Action::FormatDocument,
        "Alt+Shift+F",
    );
    b.build()
}

/// Menu Righe: stessa sequenza di `_build_menu_line` dell'upstream.
fn line_menu(ctx: &Context) -> Vec<Entry> {
    let writable = ctx.has_doc && !ctx.read_only;
    let line = |label: &str, op: LineOp| Entry::Item {
        label: label.to_string(),
        action: Action::Lines(op),
        shortcut: "".into(),
        check: None,
        enabled: writable,
        radio: false,
    };
    vec![
        Entry::Item {
            label: "Ordina righe...".to_string(),
            action: Action::SortLinesDialog,
            shortcut: "".into(),
            check: None,
            enabled: writable,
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
        line("Rimuovi righe duplicate (in ordine)", LineOp::DedupOrdered),
        line("Rimuovi righe uniche", LineOp::RemoveUnique),
        line("Mantieni righe uniche", LineOp::KeepUnique),
        Entry::Sep,
        line("Rimuovi righe vuote", LineOp::RemoveEmpty),
        line("Rimuovi righe solo spazi", LineOp::RemoveWhitespace),
        Entry::Sep,
        Entry::Item {
            label: "Rimuovi ogni N-esima riga...".to_string(),
            action: Action::RemoveEveryNthDialog,
            shortcut: "".into(),
            check: None,
            enabled: writable,
            radio: false,
        },
    ]
}

fn search_menu(ctx: &Context) -> Vec<Entry> {
    let doc = ctx.has_doc;
    let mut b = Builder::new();
    b.check(
        "Ricerca incrementale",
        Action::IncrementalSearch,
        "Ctrl+Shift+F2",
        ctx.incremental,
    )
    .sep()
    .item("Elenco dei comandi...", Action::Palette, "Ctrl+Shift+P")
    .item(
        "Vai a... (file, riga, simbolo)",
        Action::GotoAnything,
        "Ctrl+Shift+G",
    )
    .sep()
    .when(doc, "Ricerca rapida...", Action::QuickSearch, "Ctrl+F")
    .when(doc, "Cerca...", Action::Find, "Ctrl+Shift+F")
    .when(doc, "Cerca successivo", Action::FindNext, "F3")
    .when(doc, "Cerca precedente", Action::FindPrevious, "Shift+F3")
    .when(
        doc && !ctx.read_only,
        "Sostituisci...",
        Action::Replace,
        "Ctrl+H",
    )
    .sep()
    .item(
        "Cerca e Sostituisci nella directory...",
        Action::FindInFiles,
        "Ctrl+Alt+F",
    )
    .when(
        doc,
        "Cerca e Sostituisci nei documenti aperti",
        Action::FindOpenDocuments,
        "Ctrl+Shift+H",
    )
    .sep()
    .when(doc, "Vai alla riga...", Action::GotoLine, "Ctrl+G")
    .when(
        doc,
        "Vai alla corrispondenza (parentesi/ambiente)",
        Action::GotoMatch,
        "Ctrl+]",
    )
    .sep()
    .when(
        doc,
        "Aggiungi/Rimuovi bookmark",
        Action::ToggleBookmark,
        "Ctrl+F2",
    )
    .when(doc, "Prossimo bookmark", Action::NextBookmark, "F2")
    .when(
        doc,
        "Bookmark precedente",
        Action::PreviousBookmark,
        "Shift+F2",
    )
    .when(doc, "Rimuovi tutti i bookmark", Action::ClearBookmarks, "")
    .sep()
    .check(
        "Evidenziazione automatica parola",
        Action::ToggleSmartHighlight,
        "",
        ctx.smart_highlight,
    )
    .when(
        doc,
        "Evidenzia in Rosso (Ctrl+1)",
        Action::MarkWithColor(1),
        "Ctrl+1",
    )
    .when(
        doc,
        "Evidenzia in Verde (Ctrl+2)",
        Action::MarkWithColor(2),
        "Ctrl+2",
    )
    .when(
        doc,
        "Evidenzia in Blu (Ctrl+3)",
        Action::MarkWithColor(3),
        "Ctrl+3",
    )
    .when(
        doc,
        "Evidenzia in Arancione (Ctrl+4)",
        Action::MarkWithColor(4),
        "Ctrl+4",
    )
    .when(
        doc,
        "Evidenzia in Viola (Ctrl+5)",
        Action::MarkWithColor(5),
        "Ctrl+5",
    )
    // Ctrl+0 è anche «Zoom predefinito» (doppia già nell'upstream, dove
    // Qt la rende ambigua e non fa nulla): il dispatcher pulisce i marchi
    // quando ce ne sono e l'editor ha il fuoco, altrimenti fa lo zoom.
    .when(doc, "Rimuovi tutti i mark", Action::ClearMarks, "Ctrl+0")
    // Extra di OxiPad.
    .sep()
    .item("Sostituisci nei file…", Action::ReplaceInFiles, "");
    b.build()
}

pub(crate) const LEFT_TABS: [&str; 12] = [
    "File",
    "Struttura",
    "Plugin",
    "Cerca nei file",
    "Progetto",
    "Include",
    "Git",
    "Struttura JSON/XML",
    "Visualizzatore Hex",
    "Ricerca Web",
    "AI Assistant",
    "Navigatore FTP/SFTP/SMB",
];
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
        ctx.docks != 0,
    )
    .sep();
    for (index, name) in LEFT_TABS.iter().enumerate() {
        let shortcut = if index == 0 { "Ctrl+Shift+E" } else { "" };
        left.check(
            name,
            Action::LeftPanel(index),
            shortcut,
            ctx.docks & (1 << index) != 0,
        );
    }
    left.sep().check(
        "Pannello laterale a destra",
        Action::ToggleLeftPanelSide,
        "",
        ctx.left_on_right,
    );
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
        // upstream, qui la scorciatoia resta alla rotazione split.
        .item("Ruota split view", Action::RotateSplit, "Ctrl+Alt+R")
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
            "Chiudi split view",
            Action::CloseSplitView,
            "Ctrl+Alt+1",
        )
        .when(
            ctx.split_open,
            "Chiudi pannello",
            Action::ClosePanel,
            "Ctrl+Alt+W",
        );
    let mut b = Builder::new();
    b.check(
        "Barra degli strumenti",
        Action::ToggleToolbar,
        "",
        ctx.toolbar,
    )
    .item(
        "Personalizza barra degli strumenti…",
        Action::CustomizeToolbar,
        "",
    )
    .check(
        "Barra di ricerca rapida",
        Action::ToggleQuickSearch,
        "",
        ctx.quick_search,
    )
    .check(
        "Toolbar linguaggio (LaTeX/Markdown)",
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
        "Margine piega",
        Action::ToggleFoldMargin,
        "",
        ctx.fold_margin,
    )
    .check(
        "Mostra spazi e tab",
        Action::ToggleShowWhitespace,
        "",
        ctx.show_whitespace,
    )
    .check("Mostra fine riga", Action::ToggleShowEol, "", ctx.show_eol)
    .sep()
    .check("Minimappa", Action::ToggleMinimap, "", ctx.minimap)
    .check(
        "Minimap: anteprima hover",
        Action::ToggleMinimapHover,
        "",
        ctx.minimap_hover,
    )
    .check(
        "Pannello compilazione e terminale",
        Action::ToggleBottomPanel,
        "Ctrl+`",
        ctx.bottom_open,
    )
    .check(
        "Terminale",
        Action::BottomPanel(1),
        "Ctrl+Shift+`",
        ctx.bottom_open && ctx.bottom_tab == 1,
    )
    .check(
        "File Browser",
        Action::LeftPanel(0),
        "Ctrl+Shift+E",
        ctx.docks & (1 << 0) != 0,
    )
    .check(
        "Gestione progetti",
        Action::ToggleProjectManager,
        "",
        ctx.docks & (1 << 4) != 0,
    )
    .push(
        "Pannello caratteri",
        Action::CharacterPanel,
        "",
        Some(ctx.character_panel),
        ctx.has_doc,
    )
    .push(
        "Riferimenti LaTeX globali",
        Action::GlobalLatexReferences,
        "",
        Some(ctx.global_refs),
        ctx.has_doc && ctx.mode == HighlightMode::Latex,
    )
    .check(
        "Mostra/Nascondi anteprima",
        Action::Preview,
        "F12",
        ctx.right_open,
    )
    .sep()
    .item("Ingrandisci", Action::ZoomIn, "Ctrl+=")
    .item("Rimpicciolisci", Action::ZoomOut, "Ctrl+-")
    .item("Zoom predefinito", Action::ZoomReset, "Ctrl+0")
    .sep()
    .sub("Vista divisa", split.build())
    .sep()
    .check(
        "Modalità scrittura (senza distrazioni)",
        Action::ToggleFocusMode,
        "F11",
        ctx.focus_mode,
    )
    .check(
        "Modalità dattilografo (riga centrata)",
        Action::ToggleTypewriterMode,
        "",
        ctx.typewriter_mode,
    )
    .check(
        "Modalità testo semplice",
        Action::TogglePlainTextMode,
        "Ctrl+Alt+N",
        ctx.mode == HighlightMode::Plain,
    )
    .sep()
    .check(
        "Modifiche Git a margine (gutter)",
        Action::ToggleGitGutter,
        "",
        ctx.git_gutter,
    )
    .check(
        "Git Blame inline (autore per riga)",
        Action::ToggleGitBlame,
        "",
        ctx.git_blame,
    )
    .check(
        "Lista delle funzioni",
        Action::LeftPanel(1),
        "Ctrl+Alt+G",
        ctx.docks & (1 << 1) != 0,
    )
    .check(
        "Lista degli include",
        Action::LeftPanel(5),
        "",
        ctx.docks & (1 << 5) != 0,
    )
    .check(
        "Struttura JSON/XML",
        Action::LeftPanel(7),
        "Ctrl+Shift+J",
        ctx.docks & (1 << 7) != 0,
    )
    // Extra di OxiPad.
    .sep()
    .check(
        "Barra di navigazione",
        Action::ToggleBreadcrumbs,
        "",
        ctx.breadcrumbs,
    )
    .check(
        "Sezione corrente in alto",
        Action::ToggleStickyScroll,
        "",
        ctx.sticky_scroll,
    )
    .check(
        "Ingrandisci pannello",
        Action::TogglePanelZoom,
        "",
        ctx.panel_zoom,
    )
    .check("Tema scuro", Action::ToggleTheme, "", ctx.dark)
    .sub("Pannello laterale", left.build())
    .sub("Pannello inferiore", bottom.build())
    .check(
        "Pannello anteprima",
        Action::ToggleRightPanel,
        "",
        ctx.right_open,
    )
    .sub("Posizione anteprima", {
        let mut pos = Builder::new();
        for position in [
            PreviewPosition::Right,
            PreviewPosition::Bottom,
            PreviewPosition::Left,
        ] {
            pos.radio(
                position.label(),
                Action::SetPreviewPosition(position),
                "",
                ctx.preview_position == position,
                true,
            );
        }
        pos.build()
    });
    b.build()
}

/// Modalità di evidenziazione selezionabili, nell'ordine del ciclo.
/// Tabella statica: niente `Vec` a ogni ricostruzione del menu.
#[must_use]
pub fn languages() -> &'static [HighlightMode] {
    static MODES: std::sync::OnceLock<Vec<HighlightMode>> = std::sync::OnceLock::new();
    MODES.get_or_init(|| {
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
    })
}

#[must_use]
pub fn language_label(mode: HighlightMode) -> &'static str {
    match mode {
        HighlightMode::Plain => "Testo normale",
        HighlightMode::Latex => "LaTeX",
        HighlightMode::Markdown => "Markdown",
        HighlightMode::Typst => "Typst",
        // Nomi di «Imposta tipo di file» dell'upstream.
        HighlightMode::Code(language) => match language.alias {
            "bash" => "Bash/Shell",
            "cpp" => "C/C++",
            "ini" => "INI/Config",
            _ => language.display,
        },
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

/// «Documento › Imposta tipo di file» dell'upstream 2.3.2, nell'ordine.
const UPSTREAM_FILE_TYPES: &[&str] = &[
    "Bash/Shell",
    "C#",
    "C/C++",
    "CMake",
    "CSS",
    "Dart",
    "Diff",
    "Elixir",
    "Go",
    "HTML",
    "Haskell",
    "INI/Config",
    "JSON",
    "Java",
    "JavaScript",
    "Julia",
    "Kotlin",
    "LaTeX",
    "Lua",
    "Makefile",
    "Markdown",
    "PHP",
    "Python",
    "R",
    "Ruby",
    "Rust",
    "SQL",
    "Scala",
    "Swift",
    "TOML",
    "Testo normale",
    "TypeScript",
    "XML",
    "YAML",
    "reStructuredText",
];

fn document_menu(ctx: &Context) -> Vec<Entry> {
    let doc = ctx.has_doc;
    let mut languages_menu = Builder::new();
    languages_menu.radio("Auto", Action::SetLanguageAuto, "", ctx.language_auto, doc);
    // In ordine di nome, come «Imposta tipo di file» dell'upstream; i
    // linguaggi solo di OxiPad (Typst…) seguono, sempre in ordine.
    let mut modes = languages().to_vec();
    // Linguaggi dell'utente (`<config>/languages/*.toml`), anch'essi in ordine.
    modes.extend(
        oxi_editor::user_languages::languages()
            .into_iter()
            .map(HighlightMode::Code),
    );
    modes.sort_by_key(|&mode| {
        let label = language_label(mode);
        (!UPSTREAM_FILE_TYPES.contains(&label), label)
    });
    for mode in modes {
        languages_menu.radio(
            language_label(mode),
            Action::SetLanguage(mode),
            "",
            doc && !ctx.language_auto && ctx.mode == mode,
            doc,
        );
    }
    languages_menu
        .sep()
        .when(doc, "Successivo", Action::NextLanguage, "")
        .sep()
        .item("Definisci linguaggio utente…", Action::UserLanguageNew, "")
        .item("Ricarica linguaggi utente", Action::UserLanguageReload, "");
    let mut dictionary = Builder::new();
    // Solo i dizionari hunspell davvero installati (scansione cachata);
    // senza nessuno, i sei codici storici come riserva.
    for (code, label) in crate::spell::installed_dictionaries() {
        dictionary.radio(
            label,
            Action::SetDictionary(code),
            "",
            ctx.dictionary == *code || crate::spell::dictionary(&ctx.dictionary) == *code,
            true,
        );
    }
    let mut indent = Builder::new();
    indent
        .radio(
            "Dimensione tab (Tab)",
            Action::SetIndentTabs(true),
            "",
            ctx.use_tabs,
            true,
        )
        .radio(
            "Usa spazi al posto di tab",
            Action::SetIndentTabs(false),
            "",
            !ctx.use_tabs,
            true,
        );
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
    let mut b = Builder::new();
    b.check(
        "A capo automatico",
        Action::ToggleWordWrap,
        "Alt+Z",
        ctx.word_wrap,
    )
    .check(
        "Indentazione automatica",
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
        "Auto-chiusura parentesi/virgolette",
        Action::ToggleAutoClose,
        "",
        ctx.auto_close,
    )
    .check(
        "Controllo Ortografico",
        Action::ToggleSpellCheck,
        "F4",
        ctx.spell_check,
    )
    .when(
        doc,
        "Revisione ortografica...",
        Action::SpellReview,
        "Shift+F4",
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
    .sub("Lingua dizionario", dictionary.build())
    .sep()
    .sub("Tipo di indentazione", indent.build())
    .item("Larghezza indentazione", Action::IndentWidth, "")
    .sep()
    .push(
        "Sola lettura",
        Action::ToggleReadOnly,
        "",
        Some(ctx.read_only),
        doc,
    )
    .check("Scrivi BOM Unicode", Action::ToggleBom, "", ctx.bom)
    .push(
        "Segui il file (tail -f)",
        Action::ToggleFollowFile,
        "",
        Some(ctx.follow_file),
        ctx.has_path,
    )
    .sep()
    .sub("Imposta tipo di file", languages_menu.build())
    .sub("Imposta codifica", encodings.build())
    .sub("Imposta fine riga", endings.build())
    .sep()
    .when(doc, "Clona documento", Action::CloneDocument, "")
    .sep()
    .when(doc, "Piega tutto", Action::FoldAll, "")
    .when(doc, "Espandi tutto", Action::UnfoldAll, "")
    .sep()
    .when(doc, "Rimuovi marcatori", Action::RemoveMarkers, "")
    .when(
        doc,
        "Rimuovi indicatori di errore",
        Action::RemoveErrors,
        "",
    )
    .sep()
    .when(
        doc,
        "Segna/desegna attività",
        Action::ToggleTask,
        "Ctrl+Alt+L",
    )
    .sep()
    .when(
        doc,
        "Inserisci/aggiorna indice Markdown",
        Action::MarkdownToc,
        "Ctrl+Shift+U",
    )
    .when(
        doc,
        "Inserisci wikilink Markdown",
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
    .when(doc, "Conteggio parole", Action::WordCount, "")
    .push(
        "Frequenza parole...",
        Action::WordFrequency,
        "",
        Some(ctx.word_freq),
        doc,
    )
    .sep()
    .when(doc, "Obiettivo di scrittura...", Action::WritingGoal, "");
    b.build()
}

/// Macro e script salvati: voci vere, quindi anche in palette e
/// assegnabili a una scorciatoia (il percorso è la chiave).
fn saved_macros(ctx: &Context) -> Vec<Entry> {
    let mut b = Builder::new();
    if ctx.macros.is_empty() {
        b.note("Nessuna macro salvata");
    }
    for path in &ctx.macros {
        b.when(
            ctx.has_doc,
            &crate::macros::library_label(path),
            Action::ToolsMacroRun(path.clone()),
            "",
        );
    }
    b.build()
}

/// Menu Strumenti: utilità dell'upstream (`_build_menu_tools`).
fn tools_menu(ctx: &Context) -> Vec<Entry> {
    let doc = ctx.has_doc;
    let writable = doc && !ctx.read_only;
    let mut b = Builder::new();
    b.when(writable, "Registra macro", Action::ToolsMacroRecord, "")
        .when(writable, "Ferma registrazione", Action::ToolsMacroStop, "")
        .when(doc, "Esegui macro", Action::ToolsMacroPlay, "")
        .when(doc, "Esegui macro N volte...", Action::ToolsMacroPlayN, "")
        .when(doc, "Salva macro...", Action::ToolsMacroSave, "")
        .when(doc, "Carica macro...", Action::ToolsMacroLoad, "")
        .sep()
        .when(doc, "Gestione sessioni...", Action::ToolsSessionManager, "")
        .sep()
        .when(doc, "Confronta file...", Action::ToolsCompareFiles, "")
        .when(
            writable,
            "Selettore colori...",
            Action::ToolsColorPicker,
            "",
        )
        .when(
            doc,
            "Tester espressioni regolari...",
            Action::ToolsRegexTester,
            "",
        )
        .when(
            doc,
            "Convertitore numeri...",
            Action::ToolsNumberConverter,
            "",
        )
        .when(
            doc,
            "Statistiche colonna…",
            Action::ToolsColumnStats,
            "Ctrl+Alt+S",
        )
        .when(
            writable,
            "Genera testo segnaposto (Lorem Ipsum)…",
            Action::ToolsLoremIpsum,
            "",
        )
        .when(doc, "Converti testo…", Action::ToolsTextConverter, "")
        .when(
            doc,
            "Editor scorciatoie...",
            Action::ToolsShortcutEditor,
            "",
        )
        .item("Ricarica configurazione", Action::ToolsReloadConfig, "")
        .sep()
        .item("Preferenze...", Action::Preferences, "Ctrl+Alt+P")
        .sep()
        .when(doc, "Apri terminale qui", Action::ToolsOpenTerminal, "")
        // Voci aggiunte dal plugin formatter dell'upstream.
        .when(
            doc,
            "Formatta documento",
            Action::FormatExternal,
            "Ctrl+Alt+Shift+D",
        )
        .when(
            doc,
            "Formatta selezione",
            Action::FormatSelection,
            "Ctrl+Alt+Shift+S",
        )
        .item("Preferenze Formatter…", Action::FormatterPreferences, "")
        .sub(
            "Cifra/Decifra",
            vec![
                Entry::Item {
                    label: "Cifra testo selezionato…".to_string(),
                    action: Action::EncryptText,
                    shortcut: "Ctrl+Shift+E".into(),
                    check: None,
                    enabled: doc,
                    radio: false,
                },
                Entry::Item {
                    label: "Decifra testo selezionato…".to_string(),
                    action: Action::DecryptText,
                    shortcut: "Ctrl+Shift+W".into(),
                    check: None,
                    enabled: doc,
                    radio: false,
                },
            ],
        )
        // Extra di OxiPad (dopo le voci dell'upstream, come vuole il
        // confronto con la barra di riferimento).
        .sep()
        .when(
            doc,
            "Esegui macro fino a fine file",
            Action::ToolsMacroPlayToEnd,
            "",
        )
        .when(
            writable,
            "Esegui script Rhai...",
            Action::ToolsMacroScript,
            "",
        )
        .sub("Macro salvate", saved_macros(ctx))
        .sep()
        .item("Apri impostazioni (file)…", Action::OpenSettingsFile, "")
        .sep()
        .item("Palette comandi…", Action::Palette, "Ctrl+Shift+P");
    b.build()
}

/// Menu LaTeX: stessa struttura, voci e testi dell'upstream
/// (`ui/latex_menu.py`, `_build_menu`).
#[allow(clippy::too_many_lines)]
fn latex_menu(ctx: &Context) -> Vec<Entry> {
    let item = |label: &str, action: Action, shortcut: &'static str| Entry::Item {
        label: label.to_string(),
        action,
        shortcut: shortcut.into(),
        check: None,
        enabled: true,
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
        item("Anteprima formula", Action::MathPreview, ""),
        action_item(
            "Tabella rapida…",
            Action::Bar(crate::langbar::BarCmd::TableRapid),
        ),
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
                item("Abbassa sezione", Action::DemoteSection, ""),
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
                item("Editor BibTeX…", Action::BibEditor, ""),
                Entry::Sep,
                item("Formatta file .bib", Action::BibFormat, ""),
                item("Ordina per chiave", Action::BibSort("key"), ""),
                item(
                    "Ordina per anno (discendente)",
                    Action::BibSort("year-desc"),
                    "",
                ),
                item("Controlla chiavi duplicate", Action::BibDuplicates, ""),
            ],
        ),
        Entry::Sep,
        // Ctrl+Alt+R è anche «Ruota split view» e «REST Client» in
        // upstream (ambigua, quindi inerte): qui in un documento LaTeX
        // vince il riferimento, altrimenti la rotazione della vista.
        item(
            "Inserisci riferimento all'etichetta successiva",
            Action::RefLabel(true),
            "Ctrl+Alt+R",
        ),
        item(
            "Inserisci riferimento all'etichetta precedente",
            Action::RefLabel(false),
            "",
        ),
        sub(
            "Modifica tabelle",
            vec![
                item("Inserisci riga sopra", Action::Table(TableOp::RowAbove), ""),
                item("Inserisci riga sotto", Action::Table(TableOp::RowBelow), ""),
                item(
                    "Inserisci colonna a sinistra",
                    Action::Table(TableOp::ColumnLeft),
                    "",
                ),
                item(
                    "Inserisci colonna a destra",
                    Action::Table(TableOp::ColumnRight),
                    "",
                ),
                Entry::Sep,
                item("Elimina riga", Action::Table(TableOp::DeleteRow), ""),
                item("Elimina colonna", Action::Table(TableOp::DeleteColumn), ""),
                item(
                    "Modifica tabella (dialog)…",
                    Action::Table(TableOp::Dialog),
                    "",
                ),
            ],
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
                item("Controllo riferimenti LaTeX…", Action::LatexRefCheck, ""),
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
            radio: false,
        }
    };
    vec![
        w("Grassetto  **…**", "**", "**", ""),
        w("Corsivo  *…*", "*", "*", ""),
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
        Entry::Sep,
        Entry::Item {
            label: "Markdown → HTML".to_string(),
            action: Action::Plugin("oxipad.richtext".to_string(), "to_html".to_string()),
            shortcut: "".into(),
            check: None,
            enabled: true,
            radio: false,
        },
        Entry::Item {
            label: "Markdown → testo".to_string(),
            action: Action::Plugin("oxipad.richtext".to_string(), "to_plain".to_string()),
            shortcut: "".into(),
            check: None,
            enabled: true,
            radio: false,
        },
        Entry::Item {
            label: "Markdown → DOCX".to_string(),
            action: Action::MarkdownExportDocx,
            shortcut: "".into(),
            check: None,
            enabled: true,
            radio: false,
        },
        Entry::Item {
            label: "Markdown → LaTeX".to_string(),
            action: Action::MarkdownExportLatex,
            shortcut: "".into(),
            check: None,
            enabled: true,
            radio: false,
        },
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
    let mut lsp_nav = Builder::new();
    lsp_nav
        .when(
            doc,
            "Gerarchia chiamate (LSP)",
            Action::LspCallHierarchy,
            "",
        )
        .when(
            doc,
            "Vai alla definizione del tipo (LSP)",
            Action::LspTypeDefinition,
            "",
        )
        .when(
            doc,
            "Vai all'implementazione (LSP)",
            Action::LspImplementation,
            "",
        );
    let mut tests = Builder::new();
    tests
        .when(doc, "Esegui test al cursore", Action::RunTestAtCursor, "")
        .when(doc, "Esegui tutti i test", Action::RunAllTests, "");
    let mut debug = Builder::new();
    debug
        .when(doc, "Avvia debug", Action::DebugStart, "Ctrl+F5")
        .when(doc, "Continua debug", Action::DebugContinue, "")
        .when(doc, "Stop debug", Action::DebugStop, "Shift+F5")
        .sep()
        .when(doc, "Passo (step over)", Action::DebugStepOver, "F10")
        .when(doc, "Entra (step into)", Action::DebugStepInto, "")
        .when(
            doc,
            "Esci dalla funzione (step out)",
            Action::DebugStepOut,
            "",
        )
        .sep()
        .when(
            doc,
            "Attiva/disattiva breakpoint",
            Action::DebugToggleBreakpoint,
            "Ctrl+F9",
        )
        .when(
            doc,
            "Breakpoint condizionale…",
            Action::DebugConditionalBreakpoint,
            "",
        )
        .when(doc, "Logpoint…", Action::DebugLogpoint, "")
        .when(
            doc,
            "Rimuovi tutti i breakpoint",
            Action::DebugClearBreakpoints,
            "",
        );
    let latex = ctx.mode == HighlightMode::Latex;
    let mut b = Builder::new();
    b.when(doc, "Esegui", Action::Run, "F5")
        .when(doc, "Compila", Action::Build, "F6")
        .when(doc, "Build", Action::BuildOnly, "F7")
        .when(doc, "Compila e mostra", Action::BuildAndView, "")
        .when(ctx.build_running, "Interrompi", Action::StopBuild, "")
        .when(
            doc,
            "Profili di compilazione...",
            Action::BuildProfiles,
            "F8",
        )
        .sep()
        .when(
            doc && ctx.build_diagnostics > 0,
            "Errore successivo",
            Action::NextError,
            "Alt+Down",
        )
        .when(
            doc && ctx.build_diagnostics > 0,
            "Errore precedente",
            Action::PreviousError,
            "Alt+Up",
        )
        .sep()
        .check(
            "Pulisci file ausiliari LaTeX prima della compilazione",
            Action::ToggleCleanAuxBefore,
            "",
            ctx.clean_aux_before,
        )
        .check(
            "Pulisci file ausiliari LaTeX dopo la compilazione",
            Action::ToggleCleanAuxAfter,
            "",
            ctx.clean_aux_after,
        )
        .check(
            "Mantieni il file .synctex.gz",
            Action::ToggleKeepSynctex,
            "",
            ctx.keep_synctex,
        )
        .when(doc, "Pulisci file ausiliari ora", Action::CleanAuxNow, "")
        .sep()
        .check(
            "⚡ Modalità Draft (nessun pdf prodotto)",
            Action::ToggleDraftMode,
            "",
            ctx.draft_mode,
        )
        .check(
            "Esegui automaticamente i tool ausiliari LaTeX",
            Action::ToggleAuxiliaryAuto,
            "",
            ctx.auxiliary_auto,
        )
        .check(
            "Pulisci e rilancia automaticamente se gli ausiliari LaTeX sono corrotti",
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
            "Compila quando cambiano file del progetto",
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
        .when(
            doc,
            "Vai alla definizione",
            Action::LspDefinition,
            "Ctrl+F12",
        )
        .when(
            doc,
            "Mostra riferimenti",
            Action::LspReferences,
            "Shift+F12",
        )
        .when(doc, "Rinomina simbolo", Action::LspRename, "Shift+F6")
        .when(
            doc,
            "Formatta documento (LSP)",
            Action::LspFormat,
            "Ctrl+Alt+Shift+F",
        )
        .when(doc, "Mostra diagnostici", Action::LspDiagnostics, "")
        // Extra di OxiPad, raggruppati in sottomenu.
        .sep()
        .sub("Navigazione LSP", lsp_nav.build())
        .sub("Test", tests.build())
        .sub("Debug", debug.build())
        .when(doc, "Attività progetto…", Action::ProjectTasks, "")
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
        .when(
            doc && latex,
            "SyncTeX: mostra nel PDF",
            Action::SyncTexForward,
            "",
        )
        .when(doc, "Completamento LSP", Action::LspComplete, "Ctrl+Space")
        .when(doc, "Informazioni al cursore (LSP)", Action::LspHover, "")
        .when(
            doc,
            "Azioni rapide (LSP)…",
            Action::LspCodeActions,
            "Ctrl+.",
        );
    b.build()
}

/// Ordine del menu Plugin dell'upstream 2.3.2 (riferimento vivo).
const UPSTREAM_PLUGIN_ORDER: &[&str] = &[
    "AI Assistant",
    "Cronologia appunti",
    "Confronta e unisci…",
    "Database",
    "Navigatore FTP/SFTP/SMB",
    "Git",
    "Visualizzatore Hex",
    "LanguageTool locale",
    "Visualizzatore PDF",
    "REST Client",
    "Editor Rich Text",
    "Ricerca avanzata",
    "Foglio di calcolo",
    "Ricerca Web",
];

fn plugin_menu(ctx: &Context) -> Vec<Entry> {
    let command = |id: &str, command: &str, title: &str| Entry::Item {
        label: title.to_string(),
        action: Action::Plugin(id.to_string(), command.to_string()),
        shortcut: "".into(),
        check: None,
        enabled: ctx.has_doc,
        radio: false,
    };
    let mut entries: Vec<(String, Entry)> = Vec::new();
    let enabled = |id: &str| !ctx.disabled_plugins.iter().any(|entry| entry == id);
    if enabled("oxipad.clipboard_history") {
        entries.push((
            "Cronologia appunti".to_string(),
            Entry::Item {
                label: "Cronologia appunti".to_string(),
                action: Action::ClipboardHistory,
                shortcut: "Ctrl+Alt+V".into(),
                check: None,
                enabled: true,
                radio: false,
            },
        ));
    }
    for plugin in &ctx.plugins {
        // Prima le voci di upstream, poi i comandi in più del plugin.
        let mut items: Vec<Entry> = Vec::new();
        match plugin.name.as_str() {
            "LanguageTool locale" => {
                // Voce a spunta, come la QAction checkable di upstream.
                items.push(Entry::Item {
                    label: "Attiva controllo LanguageTool".into(),
                    action: Action::LtToggle,
                    shortcut: "".into(),
                    check: Some(ctx.languagetool),
                    enabled: true,
                    radio: false,
                });
                items.push(action_item("Controlla documento corrente", Action::LtCheck));
                items.push(action_item("Impostazioni...", Action::LtSettings));
            }
            "Foglio di calcolo" => {
                items.push(action_item("Apri foglio…", Action::SpreadsheetOpen));
                items.push(action_item("Nuovo foglio…", Action::SpreadsheetNew));
            }
            // Upstream: le tre voci del plugin Database.
            "Database" => {
                entries.push((
                    plugin.name.clone(),
                    Entry::Sub {
                        label: plugin.name.clone(),
                        items: vec![
                            action_item("Nuova connessione…", Action::DbNewConnection),
                            action_item("Connessioni salvate…", Action::DbSavedConnections),
                            Entry::Sep,
                            action_item("Gestione driver…", Action::DbDrivers),
                        ],
                    },
                ));
                continue;
            }
            "Navigatore FTP/SFTP/SMB" => {
                entries.push((
                    plugin.name.clone(),
                    Entry::Item {
                        label: plugin.name.clone(),
                        action: Action::FtpBrowser,
                        shortcut: "".into(),
                        check: None,
                        enabled: true,
                        radio: false,
                    },
                ));
                continue;
            }
            "AI Assistant" => {
                entries.push((
                    plugin.name.clone(),
                    Entry::Item {
                        label: plugin.name.clone(),
                        action: Action::AiAssistant,
                        shortcut: "Ctrl+Alt+A".into(),
                        check: None,
                        enabled: true,
                        radio: false,
                    },
                ));
                continue;
            }
            // Upstream: una voce sola che mostra/nasconde il dock.
            "Ricerca avanzata" => {
                entries.push((
                    plugin.name.clone(),
                    Entry::Item {
                        label: plugin.name.clone(),
                        action: Action::CercaPq,
                        shortcut: "Ctrl+Alt+F".into(),
                        check: None,
                        enabled: true,
                        radio: false,
                    },
                ));
                continue;
            }
            // Upstream: una voce sola che mostra/nasconde il dock.
            "REST Client" => {
                entries.push((
                    plugin.name.clone(),
                    Entry::Item {
                        label: plugin.name.clone(),
                        action: Action::RestClient,
                        shortcut: "Ctrl+Alt+R".into(),
                        check: None,
                        enabled: true,
                        radio: false,
                    },
                ));
                continue;
            }
            // Upstream: una voce sola (F9) che apre la finestra.
            "Confronta e unisci…" => {
                entries.push((
                    plugin.name.clone(),
                    Entry::Item {
                        label: plugin.name.clone(),
                        action: Action::CompareMerge,
                        shortcut: "F9".into(),
                        check: None,
                        enabled: true,
                        radio: false,
                    },
                ));
                continue;
            }
            // Upstream: le due voci del plugin; la ricerca vera è nel dock.
            "Ricerca Web" => {
                entries.push((
                    plugin.name.clone(),
                    Entry::Sub {
                        label: plugin.name.clone(),
                        items: vec![
                            action_item("Web Search", Action::WebSearch),
                            action_item("Impostazioni Ricerca Web…", Action::WebSearchSettings),
                        ],
                    },
                ));
                continue;
            }
            // Upstream: una voce sola che mostra/nasconde il dock.
            "Visualizzatore Hex" => {
                entries.push((
                    plugin.name.clone(),
                    Entry::Item {
                        label: plugin.name.clone(),
                        action: Action::LeftPanel(8),
                        shortcut: "Ctrl+Alt+H".into(),
                        check: Some(ctx.docks & (1 << 8) != 0),
                        enabled: true,
                        radio: false,
                    },
                ));
                continue;
            }
            _ => {}
        }
        let upstream_items = items.len();
        items.extend(
            plugin
                .commands
                .iter()
                .filter(|(id, cmd, _)| !(id == "oxipad.languagetool" && cmd == "check"))
                .map(|(id, cmd, title)| command(id, cmd, title)),
        );
        if upstream_items > 0 && items.len() > upstream_items {
            items.insert(upstream_items, Entry::Sep);
        }
        // Il pannello Git si apre da qui: in Visualizza upstream non c'è.
        if plugin.name == "Git" {
            items.push(action_item("Pannello Git", Action::LeftPanel(6)));
        }
        entries.push((
            plugin.name.clone(),
            Entry::Sub {
                label: plugin.name.clone(),
                items,
            },
        ));
    }
    // Visualizzatore PDF: upstream lo fornisce come plugin; qui usa il
    // motore dell'anteprima e non richiede dipendenze Python.
    if enabled("oxipad.pdf_viewer") {
        entries.push((
            "Visualizzatore PDF".to_string(),
            Entry::Sub {
                label: "Visualizzatore PDF".to_string(),
                items: vec![Entry::Item {
                    label: "Apri PDF…".to_string(),
                    action: Action::PdfViewerOpen,
                    shortcut: "".into(),
                    check: None,
                    enabled: true,
                    radio: false,
                }],
            },
        ));
    }
    // Ordine di upstream; i plugin sconosciuti (di terzi) in coda, stabili.
    entries.sort_by_key(|(name, _)| {
        UPSTREAM_PLUGIN_ORDER
            .iter()
            .position(|known| known == name)
            .unwrap_or(UPSTREAM_PLUGIN_ORDER.len())
    });
    let mut b = Builder::new();
    b.item("Gestione plugin...", Action::PluginManager, "")
        .sep();
    let mut items = b.build();
    items.extend(entries.into_iter().map(|(_, entry)| entry));
    if ctx.plugins.is_empty() {
        items.push(Entry::Note("Nessun plugin".to_string()));
    }
    items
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
    b.item("Aiuto contestuale", Action::ContextHelp, "F1")
        .sep()
        .item("Manuale", Action::Manual, "")
        .sep()
        .item("Informazioni su OxiPad...", Action::About, "")
        .sep()
        .item("Controlla aggiornamenti...", Action::CheckUpdates, "")
        .sep()
        .item(
            "Supporta il progetto (PayPal)...",
            Action::SupportProject,
            "",
        )
        // Extra di OxiPad.
        .sep()
        .item(
            "Apri il progetto su GitHub...",
            Action::OpenProjectGitHub,
            "",
        )
        .item("Scorciatoie da tastiera", Action::Shortcuts, "")
        .item("Palette comandi…", Action::Palette, "");
    b.build()
}

/// Voce che racchiude la selezione tra `before` e `after` (barra LaTeX/
/// Markdown e relativi menu a tendina).
#[must_use]
pub fn action_item(label: &str, action: Action) -> Entry {
    Entry::Item {
        label: label.to_string(),
        action,
        shortcut: "".into(),
        check: None,
        enabled: true,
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
                && !contextual_duplicate(action, shortcut)
                && Chord::parse(shortcut.as_ref()).is_some_and(|chord| chord.matches(pressed)) =>
            {
                Some(action.clone())
            }
            _ => None,
        })
}

/// Scorciatoie doppie di upstream che solo il contesto attiva (le
/// scorciatoie personalizzate dell'utente restano normali).
fn contextual_duplicate(action: &Action, shortcut: &str) -> bool {
    matches!(
        (action, shortcut),
        (Action::ClearMarks, "Ctrl+0")
            | (Action::RefLabel(_) | Action::RestClient, "Ctrl+Alt+R")
            | (Action::CercaPq, "Ctrl+Alt+F")
    )
}

/// Contesto che decide le scorciatoie doppie dell'upstream (DEC-4).
#[derive(Debug, Clone, Copy, Default)]
pub struct KeyContext {
    /// Selezione attiva: Ctrl+Shift+E/W cifrano/decifrano.
    pub selection: bool,
    /// Documento LaTeX: Ctrl+Alt+R inserisce il riferimento successivo.
    pub latex: bool,
}

/// Come [`action_for`]; con `prefer_crypto` le scorciatoie doppie di
/// upstream (Ctrl+Shift+E/W) vanno a cifra/decifra invece che al file
/// browser o a «Chiudi tutto». La scelta dipende dal contesto: una
/// selezione attiva è la condizione in cui upstream cifra davvero.
#[must_use]
pub fn action_for_context(menus: &[Menu], pressed: &Chord, context: KeyContext) -> Option<Action> {
    let preferred = |wanted: fn(&Action) -> bool| {
        leaves(menus)
            .into_iter()
            .find_map(|(_, entry)| match entry {
                Entry::Item {
                    action,
                    shortcut,
                    enabled,
                    ..
                } if *enabled
                    && wanted(action)
                    && Chord::parse(shortcut.as_ref())
                        .is_some_and(|chord| chord.matches(pressed)) =>
                {
                    Some(action.clone())
                }
                _ => None,
            })
    };
    if context.selection
        && let Some(action) =
            preferred(|action| matches!(action, Action::EncryptText | Action::DecryptText))
    {
        return Some(action);
    }
    if context.latex
        && let Some(action) = preferred(|action| matches!(action, Action::RefLabel(_)))
    {
        return Some(action);
    }
    action_for(menus, pressed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn context() -> Context {
        Context {
            bibtex: false,
            has_doc: true,
            sheet: false,
            has_path: true,
            has_selection: false,
            read_only: false,
            mode: HighlightMode::Latex,
            toolbar: true,
            quick_search: false,
            lang_toolbar: false,
            statusbar: true,
            line_numbers: true,
            breadcrumbs: false,
            sticky_scroll: false,
            panel_zoom: false,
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
            character_panel: false,
            global_refs: false,
            word_freq: false,
            dark: true,
            docks: 0,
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
            smart_highlight: true,
            incremental: false,
            eol: "LF",
            bom: false,
            encoding: "UTF-8",
            use_tabs: false,
            spell_check: false,
            languagetool: false,
            chktex_on_save: false,
            dictionary: "it".to_string(),
            language_auto: false,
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
            macros: Vec::new(),
            shortcut_overrides: BTreeMap::new(),
            shortcut_profile: String::new(),
            latex_compact: false,
            tabs: Vec::new(),
            plugins: vec![PluginMenu {
                name: "Testo".to_string(),
                commands: vec![("p".into(), "c".into(), "Comando".into())],
            }],
            disabled_plugins: Vec::new(),
            left_on_right: false,
            preview_position: PreviewPosition::Right,
        }
    }

    /// Con l'interfaccia in italiano nessuna voce resta in inglese (es.
    /// «Column editor…»): etichette di più parole identiche nella
    /// tabella inglese e fatte di parole inglesi comuni. Termini d'uso
    /// corrente (File, Plugin, Build, Diff, Macro, Zoom, Bookmark…) e
    /// nomi propri sono ammessi.
    #[test]
    fn italian_menus_have_no_english_labels() {
        const ENGLISH: &[&str] = &[
            "editor",
            "column",
            "new",
            "open",
            "close",
            "save",
            "find",
            "replace",
            "toggle",
            "show",
            "hide",
            "run",
            "view",
            "settings",
            "options",
            "window",
            "help",
            "tools",
            "text",
            "select",
            "selection",
            "next",
            "previous",
            "insert",
            "delete",
            "copy",
            "paste",
            "sort",
            "remove",
            "duplicate",
            "join",
            "split",
            "comment",
            "export",
            "import",
            "print",
            "preview",
            "reset",
            "record",
            "play",
            "stop",
            "manager",
            "panel",
            "document",
            "search",
            "results",
            "full",
            "screen",
            "wrap",
            "whitespace",
            "indent",
            "trim",
            "trailing",
            "move",
            "current",
            "recent",
            "project",
            "session",
            "spell",
            "check",
            "language",
            "theme",
            "size",
            "table",
            "list",
            "image",
            "link",
            "clean",
            "clear",
            "count",
            "statistics",
            "about",
            "update",
            "side",
            "bottom",
            "type",
            "ending",
            "template",
            "web",
            "position",
            "rotate",
            "files",
            "lines",
        ];
        let mut menus = build(&context());
        crate::i18n::translate_menus(&mut menus, "it");
        let english = |label: &str| {
            let words: Vec<String> = label
                .split(|c: char| !c.is_alphabetic())
                .filter(|word| !word.is_empty())
                .map(str::to_lowercase)
                .collect();
            let hits = words
                .iter()
                .filter(|word| ENGLISH.contains(&word.as_str()))
                .count();
            hits >= 2
                && hits * 2 >= words.len()
                && !words.iter().any(|word| {
                    [
                        "di", "il", "la", "le", "per", "del", "della", "con", "da", "e", "in",
                    ]
                    .contains(&word.as_str())
                })
        };
        let found: Vec<String> = leaves(&menus)
            .into_iter()
            .filter(|(path, _)| path.split(" › ").any(english))
            .map(|(path, _)| path)
            .collect();
        assert!(
            found.is_empty(),
            "voci in inglese nel menu italiano: {found:#?}"
        );
    }

    /// La barra dei menu non aggiunge voci a quelle dell'upstream.
    #[test]
    fn the_bar_adds_nothing_to_upstream() {
        let upstream = include_str!("../../../fixtures/ui/npq_menu.tsv");
        let norm = |path: &str| {
            path.replace("...", "…")
                .replace('…', "")
                .replace("🖊  ", "")
                .to_lowercase()
        };
        let known: std::collections::HashSet<String> = upstream
            .lines()
            .filter_map(|line| line.split('\t').next())
            .map(norm)
            .collect();
        let extra: Vec<String> = leaves(&build(&context()))
            .into_iter()
            .map(|(path, _)| path)
            .filter(|path| {
                ["Modifica", "Cerca", "Visualizza"]
                    .iter()
                    .any(|menu| path.starts_with(&format!("{menu} › ")))
            })
            .filter(|path| !known.contains(&norm(path)))
            .collect();
        assert!(extra.is_empty(), "voci in più: {extra:#?}");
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
                // upstream ha anche scorciatoie doppie reali (DEC-4):
                // Ctrl+Shift+E/W per cifra/decifra e file browser/chiudi.
                let upstream_duplicate = matches!(
                    (shortcut.as_ref(), action, other_action),
                    ("Ctrl+Shift+E", Action::EncryptText, Action::LeftPanel(0))
                        | ("Ctrl+Shift+E", Action::LeftPanel(0), Action::EncryptText)
                        | ("Ctrl+Shift+W", Action::DecryptText, Action::CloseAll)
                        | ("Ctrl+Shift+W", Action::CloseAll, Action::DecryptText)
                        | ("Ctrl+0", Action::ClearMarks, Action::ZoomReset)
                        | ("Ctrl+0", Action::ZoomReset, Action::ClearMarks)
                        | ("Ctrl+Alt+R", Action::RefLabel(true), Action::RotateSplit)
                        | ("Ctrl+Alt+R", Action::RotateSplit, Action::RefLabel(true))
                        | (
                            "Ctrl+Alt+R",
                            Action::RestClient,
                            Action::RefLabel(true) | Action::RotateSplit
                        )
                        | (
                            "Ctrl+Alt+R",
                            Action::RefLabel(true) | Action::RotateSplit,
                            Action::RestClient
                        )
                        | ("Ctrl+Alt+F", Action::CercaPq, Action::FindInFiles)
                        | ("Ctrl+Alt+F", Action::FindInFiles, Action::CercaPq)
                );
                assert!(
                    upstream_duplicate || other_action == action,
                    "{shortcut}: {path} e {other}"
                );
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
                    && (path.contains("Nuovo da modello") || path.contains("Imposta tipo di file"))
                {
                    continue;
                }
                if path.contains("Supporta il progetto") && bad == "PayPal" {
                    continue;
                }
                assert!(!path.contains(bad), "{path}");
            }
        }
    }

    #[test]
    fn submenu_tooltips_match_whole_words() {
        assert_eq!(
            submenu_tooltip_key("Linguaggio"),
            Some("oxipad.tooltip.set_language")
        );
        assert_eq!(
            submenu_tooltip_key("Language"),
            Some("oxipad.tooltip.set_language")
        );
        assert_eq!(submenu_tooltip_key("LanguageTool"), None);
        assert_eq!(submenu_tooltip_key("LanguageTool locale"), None);
        assert_eq!(
            submenu_tooltip_key("File recenti"),
            Some("oxipad.tooltip.open_recent")
        );
    }

    #[test]
    fn markdown_menu_exports_are_at_the_bottom_after_a_separator() {
        let mut ctx = context();
        ctx.mode = HighlightMode::Markdown;
        let menus = build(&ctx);
        let markdown = menus
            .iter()
            .find(|menu| menu.title == "Markdown")
            .expect("menu Markdown");
        let tail = &markdown.items[markdown.items.len() - 5..];
        assert!(matches!(tail[0], Entry::Sep), "{tail:?}");
        let Entry::Item {
            label,
            action: Action::Plugin(plugin, command),
            ..
        } = &tail[1]
        else {
            panic!("primo export non è una voce: {:?}", tail[1]);
        };
        assert_eq!(
            (label.as_str(), plugin.as_str(), command.as_str()),
            ("Markdown → HTML", "oxipad.richtext", "to_html")
        );
        let Entry::Item {
            label,
            action: Action::Plugin(plugin, command),
            ..
        } = &tail[2]
        else {
            panic!("secondo export non è una voce: {:?}", tail[2]);
        };
        assert_eq!(
            (label.as_str(), plugin.as_str(), command.as_str()),
            ("Markdown → testo", "oxipad.richtext", "to_plain")
        );
        let Entry::Item { label, action, .. } = &tail[3] else {
            panic!("export DOCX non è una voce: {:?}", tail[3]);
        };
        assert_eq!(
            (label.as_str(), action),
            ("Markdown → DOCX", &Action::MarkdownExportDocx)
        );
        let Entry::Item { label, action, .. } = &tail[4] else {
            panic!("export LaTeX non è una voce: {:?}", tail[4]);
        };
        assert_eq!(
            (label.as_str(), action),
            ("Markdown → LaTeX", &Action::MarkdownExportLatex)
        );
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
                path.contains("Imposta tipo di file")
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
