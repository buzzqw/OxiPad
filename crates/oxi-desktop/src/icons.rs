//! Icone lucide (le stesse dell'upstream), incorporate come SVG e colorate
//! col testo del tema. L'icona di una voce dipende dalla sua [`Action`]:
//! menu, barre e menu contestuali non possono divergere.

use std::collections::HashMap;
use std::sync::OnceLock;

use iced::widget::svg;
use iced::{Color, Element, Length};

use crate::menu::{Action, Entry, Markup};
use crate::textops::{Case, LineOp};

/// Segnaposto per le voci «Evidenzia in …»: un quadratino del colore.
pub(crate) const SWATCH: &str = "swatch";

const FILES: &[(&str, &[u8])] = &[
    (
        "alert-triangle",
        include_bytes!("../../../assets/icons/lucide/alert-triangle.svg"),
    ),
    (
        "align-center",
        include_bytes!("../../../assets/icons/lucide/align-center.svg"),
    ),
    (
        "align-left",
        include_bytes!("../../../assets/icons/lucide/align-left.svg"),
    ),
    (
        "align-right",
        include_bytes!("../../../assets/icons/lucide/align-right.svg"),
    ),
    (
        "arrow-left-right",
        include_bytes!("../../../assets/icons/lucide/arrow-left-right.svg"),
    ),
    (
        "arrow-up-down",
        include_bytes!("../../../assets/icons/lucide/arrow-up-down.svg"),
    ),
    (
        "asterisk",
        include_bytes!("../../../assets/icons/lucide/asterisk.svg"),
    ),
    (
        "bar-chart-2",
        include_bytes!("../../../assets/icons/lucide/bar-chart-2.svg"),
    ),
    (
        "bold",
        include_bytes!("../../../assets/icons/lucide/bold.svg"),
    ),
    (
        "book-open",
        include_bytes!("../../../assets/icons/lucide/book-open.svg"),
    ),
    (
        "bookmark",
        include_bytes!("../../../assets/icons/lucide/bookmark.svg"),
    ),
    (
        "bookmark-minus",
        include_bytes!("../../../assets/icons/lucide/bookmark-minus.svg"),
    ),
    (
        "bookmark-plus",
        include_bytes!("../../../assets/icons/lucide/bookmark-plus.svg"),
    ),
    (
        "bookmark-x",
        include_bytes!("../../../assets/icons/lucide/bookmark-x.svg"),
    ),
    (
        "braces",
        include_bytes!("../../../assets/icons/lucide/braces.svg"),
    ),
    (
        "calendar",
        include_bytes!("../../../assets/icons/lucide/calendar.svg"),
    ),
    (
        "check-square",
        include_bytes!("../../../assets/icons/lucide/check-square.svg"),
    ),
    (
        "chevron-down",
        include_bytes!("../../../assets/icons/lucide/chevron-down.svg"),
    ),
    (
        "chevron-left",
        include_bytes!("../../../assets/icons/lucide/chevron-left.svg"),
    ),
    (
        "chevron-right",
        include_bytes!("../../../assets/icons/lucide/chevron-right.svg"),
    ),
    (
        "chevron-up",
        include_bytes!("../../../assets/icons/lucide/chevron-up.svg"),
    ),
    (
        "chevrons-down",
        include_bytes!("../../../assets/icons/lucide/chevrons-down.svg"),
    ),
    (
        "chevrons-up",
        include_bytes!("../../../assets/icons/lucide/chevrons-up.svg"),
    ),
    (
        "circle",
        include_bytes!("../../../assets/icons/lucide/circle.svg"),
    ),
    (
        "clipboard",
        include_bytes!("../../../assets/icons/lucide/clipboard.svg"),
    ),
    (
        "code",
        include_bytes!("../../../assets/icons/lucide/code.svg"),
    ),
    (
        "code-2",
        include_bytes!("../../../assets/icons/lucide/code-2.svg"),
    ),
    (
        "columns-2",
        include_bytes!("../../../assets/icons/lucide/columns-2.svg"),
    ),
    (
        "command",
        include_bytes!("../../../assets/icons/lucide/command.svg"),
    ),
    (
        "copy",
        include_bytes!("../../../assets/icons/lucide/copy.svg"),
    ),
    (
        "corner-down-left",
        include_bytes!("../../../assets/icons/lucide/corner-down-left.svg"),
    ),
    (
        "database",
        include_bytes!("../../../assets/icons/lucide/database.svg"),
    ),
    (
        "eraser",
        include_bytes!("../../../assets/icons/lucide/eraser.svg"),
    ),
    (
        "external-link",
        include_bytes!("../../../assets/icons/lucide/external-link.svg"),
    ),
    (
        "eye",
        include_bytes!("../../../assets/icons/lucide/eye.svg"),
    ),
    (
        "fast-forward",
        include_bytes!("../../../assets/icons/lucide/fast-forward.svg"),
    ),
    (
        "file",
        include_bytes!("../../../assets/icons/lucide/file.svg"),
    ),
    (
        "file-check",
        include_bytes!("../../../assets/icons/lucide/file-check.svg"),
    ),
    (
        "file-code",
        include_bytes!("../../../assets/icons/lucide/file-code.svg"),
    ),
    (
        "file-pdf",
        include_bytes!("../../../assets/icons/lucide/file-pdf.svg"),
    ),
    (
        "file-plus",
        include_bytes!("../../../assets/icons/lucide/file-plus.svg"),
    ),
    (
        "file-search",
        include_bytes!("../../../assets/icons/lucide/file-search.svg"),
    ),
    (
        "file-text",
        include_bytes!("../../../assets/icons/lucide/file-text.svg"),
    ),
    (
        "focus",
        include_bytes!("../../../assets/icons/lucide/focus.svg"),
    ),
    (
        "folder-open",
        include_bytes!("../../../assets/icons/lucide/folder-open.svg"),
    ),
    (
        "folder-search",
        include_bytes!("../../../assets/icons/lucide/folder-search.svg"),
    ),
    (
        "folder-tree",
        include_bytes!("../../../assets/icons/lucide/folder-tree.svg"),
    ),
    (
        "git-branch",
        include_bytes!("../../../assets/icons/lucide/git-branch.svg"),
    ),
    (
        "git-compare",
        include_bytes!("../../../assets/icons/lucide/git-compare.svg"),
    ),
    (
        "git-merge",
        include_bytes!("../../../assets/icons/lucide/git-merge.svg"),
    ),
    (
        "hammer",
        include_bytes!("../../../assets/icons/lucide/hammer.svg"),
    ),
    (
        "hash",
        include_bytes!("../../../assets/icons/lucide/hash.svg"),
    ),
    (
        "heading-1",
        include_bytes!("../../../assets/icons/lucide/heading-1.svg"),
    ),
    (
        "heading-2",
        include_bytes!("../../../assets/icons/lucide/heading-2.svg"),
    ),
    (
        "heading-3",
        include_bytes!("../../../assets/icons/lucide/heading-3.svg"),
    ),
    (
        "heart",
        include_bytes!("../../../assets/icons/lucide/heart.svg"),
    ),
    (
        "help-circle",
        include_bytes!("../../../assets/icons/lucide/help-circle.svg"),
    ),
    (
        "image",
        include_bytes!("../../../assets/icons/lucide/image.svg"),
    ),
    (
        "indent",
        include_bytes!("../../../assets/icons/lucide/indent.svg"),
    ),
    (
        "info",
        include_bytes!("../../../assets/icons/lucide/info.svg"),
    ),
    (
        "italic",
        include_bytes!("../../../assets/icons/lucide/italic.svg"),
    ),
    (
        "keyboard",
        include_bytes!("../../../assets/icons/lucide/keyboard.svg"),
    ),
    (
        "layers",
        include_bytes!("../../../assets/icons/lucide/layers.svg"),
    ),
    (
        "layout-template",
        include_bytes!("../../../assets/icons/lucide/layout-template.svg"),
    ),
    (
        "link",
        include_bytes!("../../../assets/icons/lucide/link.svg"),
    ),
    (
        "list",
        include_bytes!("../../../assets/icons/lucide/list.svg"),
    ),
    (
        "list-checks",
        include_bytes!("../../../assets/icons/lucide/list-checks.svg"),
    ),
    (
        "list-ordered",
        include_bytes!("../../../assets/icons/lucide/list-ordered.svg"),
    ),
    (
        "list-tree",
        include_bytes!("../../../assets/icons/lucide/list-tree.svg"),
    ),
    (
        "lock",
        include_bytes!("../../../assets/icons/lucide/lock.svg"),
    ),
    (
        "log-out",
        include_bytes!("../../../assets/icons/lucide/log-out.svg"),
    ),
    (
        "map",
        include_bytes!("../../../assets/icons/lucide/map.svg"),
    ),
    (
        "maximize-2",
        include_bytes!("../../../assets/icons/lucide/maximize-2.svg"),
    ),
    (
        "navigation",
        include_bytes!("../../../assets/icons/lucide/navigation.svg"),
    ),
    (
        "outdent",
        include_bytes!("../../../assets/icons/lucide/outdent.svg"),
    ),
    (
        "palette",
        include_bytes!("../../../assets/icons/lucide/palette.svg"),
    ),
    (
        "panel-bottom",
        include_bytes!("../../../assets/icons/lucide/panel-bottom.svg"),
    ),
    (
        "pen",
        include_bytes!("../../../assets/icons/lucide/pen.svg"),
    ),
    (
        "pilcrow",
        include_bytes!("../../../assets/icons/lucide/pilcrow.svg"),
    ),
    (
        "play",
        include_bytes!("../../../assets/icons/lucide/play.svg"),
    ),
    (
        "play-circle",
        include_bytes!("../../../assets/icons/lucide/play-circle.svg"),
    ),
    (
        "printer",
        include_bytes!("../../../assets/icons/lucide/printer.svg"),
    ),
    (
        "puzzle",
        include_bytes!("../../../assets/icons/lucide/puzzle.svg"),
    ),
    (
        "quote",
        include_bytes!("../../../assets/icons/lucide/quote.svg"),
    ),
    (
        "redo",
        include_bytes!("../../../assets/icons/lucide/redo.svg"),
    ),
    (
        "refresh-cw",
        include_bytes!("../../../assets/icons/lucide/refresh-cw.svg"),
    ),
    (
        "rotate-cw",
        include_bytes!("../../../assets/icons/lucide/rotate-cw.svg"),
    ),
    (
        "rows-2",
        include_bytes!("../../../assets/icons/lucide/rows-2.svg"),
    ),
    (
        "save",
        include_bytes!("../../../assets/icons/lucide/save.svg"),
    ),
    (
        "scissors",
        include_bytes!("../../../assets/icons/lucide/scissors.svg"),
    ),
    (
        "search",
        include_bytes!("../../../assets/icons/lucide/search.svg"),
    ),
    (
        "send",
        include_bytes!("../../../assets/icons/lucide/send.svg"),
    ),
    (
        "separator-horizontal",
        include_bytes!("../../../assets/icons/lucide/separator-horizontal.svg"),
    ),
    (
        "server",
        include_bytes!("../../../assets/icons/lucide/server.svg"),
    ),
    (
        "settings",
        include_bytes!("../../../assets/icons/lucide/settings.svg"),
    ),
    (
        "sigma",
        include_bytes!("../../../assets/icons/lucide/sigma.svg"),
    ),
    (
        "sliders",
        include_bytes!("../../../assets/icons/lucide/sliders.svg"),
    ),
    (
        "sparkles",
        include_bytes!("../../../assets/icons/lucide/sparkles.svg"),
    ),
    (
        "spell-check",
        include_bytes!("../../../assets/icons/lucide/spell-check.svg"),
    ),
    (
        "square",
        include_bytes!("../../../assets/icons/lucide/square.svg"),
    ),
    (
        "strikethrough",
        include_bytes!("../../../assets/icons/lucide/strikethrough.svg"),
    ),
    (
        "table",
        include_bytes!("../../../assets/icons/lucide/table.svg"),
    ),
    (
        "table-2",
        include_bytes!("../../../assets/icons/lucide/table-2.svg"),
    ),
    (
        "terminal",
        include_bytes!("../../../assets/icons/lucide/terminal.svg"),
    ),
    (
        "trash-2",
        include_bytes!("../../../assets/icons/lucide/trash-2.svg"),
    ),
    (
        "type",
        include_bytes!("../../../assets/icons/lucide/type.svg"),
    ),
    (
        "underline",
        include_bytes!("../../../assets/icons/lucide/underline.svg"),
    ),
    (
        "undo",
        include_bytes!("../../../assets/icons/lucide/undo.svg"),
    ),
    (
        "wrap-text",
        include_bytes!("../../../assets/icons/lucide/wrap-text.svg"),
    ),
    (
        "x-circle",
        include_bytes!("../../../assets/icons/lucide/x-circle.svg"),
    ),
    (
        "x-square",
        include_bytes!("../../../assets/icons/lucide/x-square.svg"),
    ),
    (
        "zoom-in",
        include_bytes!("../../../assets/icons/lucide/zoom-in.svg"),
    ),
    (
        "zoom-out",
        include_bytes!("../../../assets/icons/lucide/zoom-out.svg"),
    ),
];

/// Contenuto SVG dell'icona `name`, riusato tra un frame e l'altro.
pub(crate) fn handle(name: &str) -> Option<svg::Handle> {
    static HANDLES: OnceLock<HashMap<&'static str, svg::Handle>> = OnceLock::new();
    HANDLES
        .get_or_init(|| {
            FILES
                .iter()
                .map(|(name, bytes)| (*name, svg::Handle::from_memory(*bytes)))
                .collect()
        })
        .get(name)
        .cloned()
}

/// L'icona `name` a lato `size`, nel colore `color`.
pub(crate) fn view<'a, M: 'a>(name: &str, size: f32, color: Color) -> Option<Element<'a, M>> {
    Some(
        svg(handle(name)?)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .style(move |_, _| svg::Style { color: Some(color) })
            .into(),
    )
}

/// Quadratino del colore di marcatura `color` (voci «Evidenzia in …»).
pub(crate) fn swatch<'a, M: 'a>(color: u8, size: f32) -> Element<'a, M> {
    let paint = Color {
        a: 1.0,
        ..oxi_editor::mark_color(color)
    };
    iced::widget::container(iced::widget::Space::new())
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_| iced::widget::container::Style {
            background: Some(iced::Background::Color(paint)),
            border: iced::Border::default().rounded(2.0),
            ..Default::default()
        })
        .into()
}

/// Icona di un sottomenu, dedotta dal contenuto (vale in ogni lingua).
#[must_use]
pub(crate) fn for_submenu(items: &[Entry]) -> Option<&'static str> {
    let first = items.iter().find_map(|entry| match entry {
        Entry::Item { action, .. } => Some(action),
        _ => None,
    })?;
    // Sottomenu che upstream lascia senza icona.
    if let Action::Plugin(id, _) = first
        && matches!(id.as_str(), "oxipad.languagetool" | "oxipad.websearch")
    {
        return None;
    }
    Some(match first {
        Action::EncryptText | Action::DecryptText => "lock",
        Action::PdfViewerOpen => "file-text",
        Action::SpreadsheetOpen | Action::SpreadsheetNew => "table",
        Action::DbNewConnection => "database",
        Action::SplitSideBySide => "columns-2",
        Action::SetIndentTabs(_) => "sliders",
        Action::Plugin(id, _) => match id.strip_prefix("oxipad.")? {
            "ai" => "sparkles",
            "compare" => "git-compare",
            "db" => "database",
            "encrypt" => "lock",
            "ftp" => "server",
            "git" => "git-branch",
            "hex" => "file-code",
            "rest" => "send",
            "richtext" => "pen",
            "search" => "search",
            "spreadsheet" => "table",
            _ => "puzzle",
        },
        _ => return None,
    })
}

/// Icona lucide di un'azione, come `_ICON_MAP` di `ui/main_window.py`.
#[must_use]
pub(crate) fn for_action(action: &Action) -> Option<&'static str> {
    use Action as A;
    Some(match action {
        A::New => "file-plus",
        A::Open => "folder-open",
        A::OpenSelectedFile => "external-link",
        A::Save => "save",
        A::SaveAs => "file-check",
        A::SaveAll => "database",
        A::Reload => "rotate-cw",
        A::DiffSaved => "git-compare",
        A::FileProperties => "file-search",
        A::Print => "printer",
        A::PrintPreview => "layout-template",
        A::GeneratePdf => "file-text",
        A::Close => "x-square",
        A::CloseOthers => "x-circle",
        A::CloseAll => "layers",
        A::Quit => "log-out",
        A::Undo => "undo",
        A::Redo => "redo",
        A::Cut => "scissors",
        A::Copy => "copy",
        A::Paste => "clipboard",
        A::DeleteSelection => "trash-2",
        A::SelectAll => "check-square",
        A::CopyPath => "link",
        A::CopyName => "file",
        A::Markup(Markup::Bold) => "bold",
        A::Markup(Markup::Italic) => "italic",
        A::Markup(Markup::Strike) => "strikethrough",
        A::WrapEnvironment => "braces",
        A::ToggleComment | A::CommentLines => "hash",
        A::UncommentLines => "code-2",
        A::AlignTable => "table-2",
        A::SmartIndent => "sparkles",
        A::ColumnEditor => "table",
        A::InsertLineBreak => "corner-down-left",
        A::WrapLines => "wrap-text",
        A::InsertDateTime => "calendar",
        A::FormatDocument | A::FormatSelection => "file-check",
        A::FormatExternal => "sparkles",
        A::FormatterPreferences => "settings",
        A::EncryptText => "lock",
        A::DecryptText => "keyboard",
        A::Case(Case::Upper) => "type",
        A::Case(Case::Lower) => "pilcrow",
        A::Case(Case::Title) => "list-ordered",
        A::Case(Case::Invert) => "arrow-left-right",
        A::Lines(op) => match op {
            LineOp::Indent => "indent",
            LineOp::Outdent | LineOp::SpacesToTabs => "outdent",
            LineOp::TrimTrailing | LineOp::RemoveEmpty => "eraser",
            LineOp::TabsToSpaces => "arrow-left-right",
            LineOp::Join => "git-merge",
            LineOp::SortAsc => "chevrons-up",
            LineOp::SortDesc => "chevrons-down",
            LineOp::SortLengthAsc | LineOp::SortLengthDesc => "arrow-up-down",
            LineOp::SortRandom => "refresh-cw",
            LineOp::Dedup => "copy",
            LineOp::DedupOrdered => "layers",
            LineOp::RemoveUnique => "x-circle",
            LineOp::KeepUnique => "check-square",
            LineOp::RemoveWhitespace => "pilcrow",
            _ => return None,
        },
        A::SortLinesDialog => "arrow-up-down",
        A::RemoveEveryNthDialog => "list",
        A::Palette => "command",
        A::GotoAnything => "navigation",
        A::Find => "search",
        A::FindNext => "chevron-down",
        A::FindPrevious => "chevron-up",
        A::Replace => "refresh-cw",
        A::FindInFiles => "folder-search",
        A::GotoLine => "hash",
        A::GotoMatch => "braces",
        A::ToggleBookmark => "bookmark",
        A::NextBookmark => "bookmark-plus",
        A::PreviousBookmark => "bookmark-minus",
        A::ClearBookmarks => "bookmark-x",
        A::MarkWithColor(_) => SWATCH,
        A::ClearMarks => "eraser",
        A::ToggleToolbar => "layout-template",
        A::CustomizeToolbar => "sliders",
        A::ToggleLangToolbar => "code-2",
        A::ToggleStatusbar => "panel-bottom",
        A::ToggleLineNumbers => "list-ordered",
        A::ToggleFoldMargin => "list",
        A::ToggleShowWhitespace => "pilcrow",
        A::ToggleShowEol => "corner-down-left",
        A::ToggleMinimap => "map",
        A::ToggleMinimapHover => "eye",
        A::ToggleBottomPanel | A::BottomPanel(1) => "terminal",
        A::LeftPanel(0) | A::ToggleProjectManager => "folder-tree",
        A::LeftPanel(1) => "list-tree",
        A::LeftPanel(2) | A::PluginManager => "puzzle",
        A::LeftPanel(5) => "list-checks",
        A::LeftPanel(8) => "file-code",
        A::CompareMerge => "git-compare",
        A::AiAssistant => "sparkles",
        A::FtpBrowser => "server",
        A::RestClient => "send",
        A::CercaPq => "search",
        A::DbNewConnection | A::DbSavedConnections | A::DbDrivers => "database",
        A::CharacterPanel => "type",
        A::Preview => "eye",
        A::ZoomIn => "zoom-in",
        A::ZoomOut => "zoom-out",
        A::ZoomReset => "maximize-2",
        A::SplitSideBySide => "columns-2",
        A::SplitTopBottom => "rows-2",
        A::RotateSplit => "rotate-cw",
        A::MoveTabToOtherPanel => "arrow-left-right",
        A::ToggleSyncCursor => "link",
        A::ToggleSyncZoom => "zoom-in",
        A::CloseSplitView => "maximize-2",
        A::ToggleFocusMode => "focus",
        A::ToggleTypewriterMode => "type",
        A::TogglePlainTextMode => "file",
        A::ToggleGitGutter => "git-branch",
        A::ToggleGitBlame => "pen",
        A::ToggleWordWrap => "wrap-text",
        A::ToggleAutoIndent | A::ToggleAutoIndentPaste => "indent",
        A::ToggleAutoClose => "braces",
        A::ToggleSpellCheck => "spell-check",
        A::IndentWidth => "sliders",
        A::ToggleReadOnly => "lock",
        A::ToggleBom => "file-code",
        A::ToggleFollowFile => "refresh-cw",
        A::CloneDocument => "copy",
        A::FoldAll => "chevrons-up",
        A::UnfoldAll => "chevrons-down",
        A::RemoveMarkers => "eraser",
        A::RemoveErrors => "x-circle",
        A::MarkdownToc => "list-tree",
        A::MarkdownWikilink => "link",
        A::MarkdownBacklinks => "external-link",
        A::WordCount => "type",
        A::WordFrequency => "bar-chart-2",
        A::WritingGoal => "bookmark",
        A::ToolsMacroRecord => "circle",
        A::ToolsMacroStop => "square",
        A::ToolsMacroPlay | A::ToolsMacroPlayN => "play-circle",
        A::ToolsMacroSave => "save",
        A::ToolsMacroLoad => "folder-open",
        A::ToolsSessionManager => "layers",
        A::ToolsCompareFiles => "git-compare",
        A::ToolsColorPicker => "palette",
        A::ToolsRegexTester => "asterisk",
        A::ToolsNumberConverter => "hash",
        A::ToolsColumnStats => "bar-chart-2",
        A::ToolsLoremIpsum => "align-left",
        A::ToolsTextConverter => "arrow-left-right",
        A::ToolsShortcutEditor => "keyboard",
        A::Preferences => "settings",
        A::ClipboardHistory => "clipboard",
        A::ContextHelp => "help-circle",
        A::ToolsOpenTerminal => "terminal",
        A::Run => "fast-forward",
        A::Build => "play",
        A::BuildOnly => "hammer",
        A::StopBuild => "square",
        A::BuildProfiles => "sliders",
        A::NextError => "chevron-down",
        A::PreviousError => "chevron-up",
        A::LspDefinition => "code",
        A::LspReferences => "git-merge",
        A::LspRename => "pen",
        A::LspFormat => "sparkles",
        A::LspDiagnostics => "alert-triangle",
        A::Manual => "book-open",
        A::About => "info",
        A::CheckUpdates => "refresh-cw",
        A::OpenProjectGitHub => "external-link",
        A::SupportProject => "heart",
        _ => return None,
    })
}
