//! Pannello «Include» come `ui/include_list.py` dell'upstream: i comandi di
//! inclusione del documento (LaTeX e Markdown) con lo stato del file, il
//! confronto con una cartella di riferimento, il filtro e l'inserimento.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use iced::widget::{column, row};

use super::*;

const IMG_EXTS: [&str; 11] = [
    "png", "jpg", "jpeg", "pdf", "eps", "svg", "bmp", "gif", "tiff", "tif", "webp",
];
const PREVIEW_EXTS: [&str; 7] = ["png", "jpg", "jpeg", "bmp", "gif", "webp", "svg"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Latex,
    Markdown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub kind: &'static str,
    pub arg: String,
    /// 1-based.
    pub line: usize,
    /// File trovato su disco.
    pub resolved: Option<PathBuf>,
    /// `false` se il documento non ha una cartella in cui cercare.
    pub checked: bool,
}

impl Entry {
    fn missing(&self) -> bool {
        self.checked && self.resolved.is_none()
    }
}

/// Esito dell'ultima scansione.
#[derive(Debug)]
pub struct Scan {
    key: (TabId, u64, Option<PathBuf>),
    pub lang: Option<Lang>,
    pub entries: Vec<Entry>,
    /// File della cartella di confronto non inclusi.
    pub orphans: Vec<PathBuf>,
}

#[derive(Debug, Clone)]
pub enum Edit {
    Filter(String),
    Refresh,
    Goto(usize),
    PickFolder,
    FolderPicked(Option<PathBuf>),
    ClearFolder,
    Open(PathBuf),
    Insert(&'static str, PathBuf),
}

pub fn lang_of(path: Option<&Path>, mode: HighlightMode) -> Option<Lang> {
    let ext = path
        .and_then(Path::extension)
        .map(|ext| ext.to_string_lossy().to_lowercase());
    match ext.as_deref() {
        Some("tex" | "sty" | "cls" | "ltx") => Some(Lang::Latex),
        Some("md" | "markdown") => Some(Lang::Markdown),
        _ if mode == HighlightMode::Latex => Some(Lang::Latex),
        _ if mode == HighlightMode::Markdown => Some(Lang::Markdown),
        _ => None,
    }
}

fn resolve(arg: &str, base: &Path, exts: &[&str]) -> Option<PathBuf> {
    let direct = base.join(arg);
    if let Ok(found) = direct.canonicalize() {
        return Some(found);
    }
    exts.iter()
        .find_map(|ext| base.join(format!("{arg}.{ext}")).canonicalize().ok())
}

fn entry(kind: &'static str, arg: &str, line: usize, base: Option<&Path>, exts: &[&str]) -> Entry {
    Entry {
        kind,
        arg: arg.to_string(),
        line,
        resolved: base.and_then(|base| resolve(arg, base, exts)),
        checked: base.is_some(),
    }
}

fn compiled(pattern: &str) -> regex::Regex {
    regex::Regex::new(pattern).expect("pattern fisso")
}

pub fn parse_latex(text: &str, base: Option<&Path>) -> Vec<Entry> {
    static PATTERNS: std::sync::LazyLock<Vec<(regex::Regex, &str)>> =
        std::sync::LazyLock::new(|| {
            [
                (
                    r"\\includegraphics(?:\[[^\]]*\])?\{([^}]+)\}",
                    "includegraphics",
                ),
                (r"\\include\{([^}]+)\}", "include"),
                (r"\\input\{([^}]+)\}", "input"),
                (r"\\subfile\{([^}]+)\}", "subfile"),
                (r"\\bibliography\{([^}]+)\}", "bibliography"),
                (r"\\import\{([^}]*)\}\{([^}]+)\}", "import"),
            ]
            .into_iter()
            .map(|(pattern, kind)| (compiled(pattern), kind))
            .collect()
        });
    let mut entries = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim_start().starts_with('%') {
            continue;
        }
        let number = index + 1;
        for (regex, kind) in PATTERNS.iter() {
            for found in regex.captures_iter(line) {
                match *kind {
                    "bibliography" => {
                        for bib in found[1].split(',').map(str::trim) {
                            if !bib.is_empty() {
                                entries.push(entry(kind, bib, number, base, &["bib"]));
                            }
                        }
                    }
                    "import" => {
                        let prefix = found[1].trim().trim_end_matches('/');
                        let name = found[2].trim();
                        let arg = if prefix.is_empty() {
                            name.to_string()
                        } else {
                            format!("{prefix}/{name}")
                        };
                        entries.push(entry(kind, &arg, number, base, &["tex"]));
                    }
                    "includegraphics" => {
                        entries.push(entry(kind, found[1].trim(), number, base, &IMG_EXTS));
                    }
                    _ => entries.push(entry(kind, found[1].trim(), number, base, &["tex"])),
                }
            }
        }
    }
    entries
}

pub fn parse_markdown(text: &str, base: Option<&Path>) -> Vec<Entry> {
    static LINK: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| compiled(r"(!?)\[[^\]]*\]\(([^)]+)\)"));
    let mut entries = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let found: Vec<_> = LINK.captures_iter(line).collect();
        for (mark, kind) in [("!", "md_image"), ("", "md_link")] {
            for link in found.iter().filter(|link| &link[1] == mark) {
                let href = link[2].trim();
                if ["http://", "https://", "ftp://", "#", "mailto:"]
                    .iter()
                    .any(|prefix| href.starts_with(prefix))
                {
                    continue;
                }
                entries.push(entry(kind, href, index + 1, base, &[]));
            }
        }
    }
    entries
}

fn extension(path: &Path) -> String {
    path.extension()
        .map_or_else(String::new, |ext| ext.to_string_lossy().to_lowercase())
}

/// File della cartella, di tipo pertinente, che nessun include usa.
pub fn not_included(entries: &[Entry], folder: &Path, lang: Lang) -> Vec<PathBuf> {
    let relevant: &[&str] = match lang {
        Lang::Latex => &["tex", "bib", "cls", "sty"],
        Lang::Markdown => &["md", "markdown"],
    };
    let used: HashSet<&PathBuf> = entries.iter().filter_map(|e| e.resolved.as_ref()).collect();
    let Ok(listing) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut orphans: Vec<PathBuf> = listing
        .filter_map(Result::ok)
        .map(|item| item.path())
        .filter(|path| {
            let ext = extension(path);
            let image = IMG_EXTS.contains(&ext.as_str())
                && !(lang == Lang::Markdown && (ext == "pdf" || ext == "eps" || ext == "tif"));
            path.is_file()
                && (image || relevant.contains(&ext.as_str()))
                && !path.canonicalize().is_ok_and(|full| used.contains(&full))
        })
        .collect();
    orphans.sort();
    orphans
}

fn folders(state: &State) -> BTreeMap<PathBuf, PathBuf> {
    serde_json::from_str(&state.settings.include_ref_folders()).unwrap_or_default()
}

fn document(state: &State) -> PathBuf {
    active_path(state).unwrap_or_else(|| PathBuf::from("__global__"))
}

pub fn ref_folder(state: &State) -> Option<PathBuf> {
    folders(state)
        .remove(&document(state))
        .filter(|folder| folder.is_dir())
}

fn set_ref_folder(state: &mut State, folder: Option<PathBuf>) {
    let mut all = folders(state);
    match folder {
        Some(folder) => all.insert(document(state), folder),
        None => all.remove(&document(state)),
    };
    let json = serde_json::to_string(&all).unwrap_or_default();
    state.settings.set_include_ref_folders(&json);
}

/// Riesamina il documento attivo se è cambiato qualcosa (o `force`).
pub fn refresh(state: &mut State, force: bool) {
    let Some(tab) = state.active() else {
        state.include_scan = None;
        return;
    };
    let Some(editor) = state.documents.get(&tab) else {
        return;
    };
    let key = (tab, editor.revision(), ref_folder(state));
    if !force && state.include_scan.as_ref().is_some_and(|s| s.key == key) {
        return;
    }
    let path = active_path(state);
    let lang = lang_of(path.as_deref(), editor.highlight_mode());
    let base = path.as_deref().and_then(Path::parent);
    let entries = match lang {
        Some(Lang::Latex) => parse_latex(editor.text(), base),
        Some(Lang::Markdown) => parse_markdown(editor.text(), base),
        None => Vec::new(),
    };
    let orphans = match (lang, &key.2) {
        (Some(lang), Some(folder)) => not_included(&entries, folder, lang),
        _ => Vec::new(),
    };
    state.include_scan = Some(Scan {
        key,
        lang,
        entries,
        orphans,
    });
}

/// Percorso relativo alla cartella del documento, se possibile.
pub(crate) fn relative(state: &State, target: &Path) -> String {
    let base = active_path(state)
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .and_then(|dir| dir.canonicalize().ok());
    let full = target.canonicalize().unwrap_or_else(|_| target.into());
    base.and_then(|base| full.strip_prefix(&base).ok().map(Path::to_path_buf))
        .unwrap_or(full)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Testo da inserire per un file non ancora incluso.
fn snippet(command: &str, relative: &str, file: &Path) -> String {
    let stem = file
        .file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let name = file
        .file_name()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    match command {
        "bibliography" => format!("\\bibliography{{{stem}}}\n"),
        "md_image" => format!("![{stem}]({relative})"),
        "md_link" => format!("[{name}]({relative})"),
        _ => format!(
            "\\{command}{{{}}}\n",
            relative.strip_suffix(".tex").unwrap_or(relative)
        ),
    }
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    state.popup_menu = None;
    match edit {
        Edit::Filter(filter) => {
            state.include_filter = filter;
            state.set_editor_keyboard(false);
            return Task::none();
        }
        Edit::Refresh => {
            refresh(state, true);
            state.status = "Elenco degli inclusi aggiornato".to_string();
        }
        Edit::Goto(line) => {
            if let Some(editor) = state.active_editor_mut() {
                let at = editor.offset_for(line.saturating_sub(1) as u64, 0);
                editor.set_selection(Selection::caret(at));
                editor.ensure_cursor_visible();
            }
        }
        Edit::PickFolder => {
            let start = ref_folder(state).or_else(|| {
                active_path(state).and_then(|path| path.parent().map(Path::to_path_buf))
            });
            return Task::perform(
                async move {
                    let mut dialog =
                        rfd::AsyncFileDialog::new().set_title("Scegli cartella di confronto");
                    if let Some(start) = start {
                        dialog = dialog.set_directory(start);
                    }
                    dialog
                        .pick_folder()
                        .await
                        .map(|folder| folder.path().to_path_buf())
                },
                |folder| Msg::Include(Edit::FolderPicked(folder)),
            );
        }
        Edit::FolderPicked(Some(folder)) => {
            set_ref_folder(state, Some(folder));
            refresh(state, true);
        }
        Edit::FolderPicked(None) => {}
        Edit::ClearFolder => {
            set_ref_folder(state, None);
            refresh(state, true);
        }
        Edit::Open(path) => {
            state.open_path_at(path, 1, 1);
        }
        Edit::Insert("latex_image", file) => {
            let file = relative(state, &file);
            return bar_dialogs::open_latex_image(state, file);
        }
        Edit::Insert(command, file) => {
            let text = snippet(command, &relative(state, &file), &file);
            state.edit_with(|source, sel| Some(textops::insert(source, sel, &text, None)));
        }
    }
    state.set_editor_keyboard(true);
    Task::none()
}

fn label(kind: &str) -> &'static str {
    match kind {
        "includegraphics" => "\\includegraphics",
        "include" => "\\include",
        "input" => "\\input",
        "subfile" => "\\subfile",
        "bibliography" => "\\bibliography",
        "import" => "\\import",
        "md_image" => "![image]",
        _ => "[link]",
    }
}

const GROUPS: [&str; 8] = [
    "includegraphics",
    "include",
    "input",
    "subfile",
    "import",
    "bibliography",
    "md_image",
    "md_link",
];

fn entry_menu(line: usize) -> Vec<PopupItem> {
    vec![
        PopupItem::Item("Vai alla riga".into(), Msg::Include(Edit::Goto(line))),
        PopupItem::Sep,
        PopupItem::Item("Aggiorna".into(), Msg::Include(Edit::Refresh)),
    ]
}

fn orphan_menu(file: &Path, lang: Lang) -> Vec<PopupItem> {
    let ext = extension(file);
    let image = IMG_EXTS.contains(&ext.as_str());
    let item = |label: &str, command: &'static str| {
        PopupItem::Item(
            label.into(),
            Msg::Include(Edit::Insert(command, file.to_path_buf())),
        )
    };
    let mut menu = match (lang, ext.as_str()) {
        (Lang::Latex, _) if image => vec![item("Inserisci immagine…", "latex_image")],
        (Lang::Latex, "tex") => vec![
            item("Inserisci file: \\include{…}", "include"),
            item("Inserisci file: \\input{…}", "input"),
        ],
        (Lang::Latex, "bib") => vec![item("Inserisci \\bibliography{…}", "bibliography")],
        (Lang::Latex, _) => vec![PopupItem::Item(
            "Apri file".into(),
            Msg::Include(Edit::Open(file.to_path_buf())),
        )],
        (Lang::Markdown, _) if image => vec![item("Inserisci immagine", "md_image")],
        (Lang::Markdown, _) => vec![item("Inserisci link", "md_link")],
    };
    menu.push(PopupItem::Sep);
    menu.push(PopupItem::Item(
        "Aggiorna".into(),
        Msg::Include(Edit::Refresh),
    ));
    menu
}

/// Suggerimento: percorso, con l'anteprima se è un'immagine.
fn tip<'a>(
    c: Chrome,
    content: impl Into<Element<'a, Msg>>,
    path: String,
    image: Option<&Path>,
) -> Element<'a, Msg> {
    let mut body = column![].spacing(4);
    if let Some(image) = image {
        let ext = extension(image);
        if ext == "svg" {
            body = body.push(iced::widget::svg(image.to_path_buf()).width(Length::Fixed(320.0)));
        } else if PREVIEW_EXTS.contains(&ext.as_str()) {
            body = body.push(iced::widget::image(image.to_path_buf()).width(Length::Fixed(320.0)));
        }
    }
    body = body.push(text(path).size(11).color(c.text));
    iced::widget::tooltip(
        content,
        container(body).padding(6).style(move |_| container::Style {
            background: Some(Background::Color(c.panel_alt)),
            border: iced::Border {
                color: c.border,
                width: 1.0,
                radius: 3.0.into(),
            },
            ..Default::default()
        }),
        iced::widget::tooltip::Position::Bottom,
    )
    .delay(std::time::Duration::from_millis(500))
    .into()
}

fn line_row<'a>(
    c: Chrome,
    content: String,
    color: Color,
    indent: f32,
    press: Option<Msg>,
    menu: Vec<PopupItem>,
) -> Element<'a, Msg> {
    let inner = container(text(content).size(12).color(color))
        .width(Length::Fill)
        .padding(Padding::from([2.0, 8.0 + indent]));
    let base: Element<'a, Msg> = match press {
        Some(press) => list_row_button(c, inner, false, None, press),
        None => inner.into(),
    };
    mouse_area(base).on_right_press(Msg::PopupOpen(menu)).into()
}

pub fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let folder = ref_folder(state);
    let folder_name = folder
        .as_ref()
        .and_then(|folder| folder.file_name())
        .map_or_else(
            || "Nessuna cartella".to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
    let folder_color = if folder.is_some() { c.text } else { c.text_dim };
    let top = row![
        container(text(folder_name).size(11).color(folder_color)).width(Length::Fill),
        dynamic_button(c, "📁", Msg::Include(Edit::PickFolder)),
        dynamic_button(c, "✕", Msg::Include(Edit::ClearFolder)),
        dynamic_button(c, "↻", Msg::Include(Edit::Refresh)),
    ]
    .spacing(4)
    .padding(4)
    .align_y(iced::Alignment::Center);
    let filter = container(
        text_input("Filtra…", &state.include_filter)
            .on_input(|filter| Msg::Include(Edit::Filter(filter)))
            .style(qt_line_edit_style(c))
            .size(12)
            .padding(Padding::from([3.0, 8.0])),
    )
    .padding(Padding::from([0.0, 4.0]));

    let mut list = column![].spacing(0);
    let mut info = String::new();
    let needle = state.include_filter.to_lowercase();
    let note = |message: &'static str| {
        container(text(message).size(11).color(c.text_dim)).padding(Padding::from([6.0, 8.0]))
    };
    match &state.include_scan {
        None => list = list.push(note("Nessun editor aperto")),
        Some(Scan { lang: None, .. }) => list = list.push(note("(solo LaTeX e Markdown)")),
        Some(Scan {
            lang: Some(lang),
            entries,
            orphans,
            ..
        }) => {
            if entries.is_empty() && orphans.is_empty() {
                list = list.push(note("Nessun include trovato"));
            }
            for kind in GROUPS {
                let group: Vec<&Entry> = entries.iter().filter(|e| e.kind == kind).collect();
                let rows: Vec<(&Entry, String)> = group
                    .iter()
                    .map(|e| {
                        let icon = match (e.checked, &e.resolved) {
                            (false, _) => "?",
                            (true, Some(_)) => "✓",
                            (true, None) => "⚠",
                        };
                        (*e, format!("{icon}  {}  (riga {})", e.arg, e.line))
                    })
                    .filter(|(_, row)| row.to_lowercase().contains(&needle))
                    .collect();
                if rows.is_empty() {
                    continue;
                }
                let missing = group.iter().filter(|e| e.missing()).count();
                let mut title = format!("{}  ({})", label(kind), group.len());
                if missing > 0 {
                    title.push_str(&format!("  ⚠{missing}"));
                }
                list = list.push(
                    container(text(title).size(12).font(Font {
                        weight: iced::font::Weight::Bold,
                        ..Font::DEFAULT
                    }))
                    .padding(Padding::from([3.0, 8.0])),
                );
                for (e, row) in rows {
                    let color = match (e.checked, &e.resolved) {
                        (false, _) => c.text_dim,
                        (true, Some(_)) => Color::from_rgb8(0x4c, 0xaf, 0x50),
                        (true, None) => Color::from_rgb8(0xf4, 0x43, 0x36),
                    };
                    let path = e
                        .resolved
                        .as_ref()
                        .map_or_else(|| e.arg.clone(), |p| p.display().to_string());
                    let image = e
                        .resolved
                        .as_deref()
                        .filter(|_| matches!(e.kind, "includegraphics" | "md_image"));
                    list = list.push(tip(
                        c,
                        line_row(
                            c,
                            row,
                            color,
                            12.0,
                            Some(Msg::Include(Edit::Goto(e.line))),
                            entry_menu(e.line),
                        ),
                        path,
                        image,
                    ));
                }
            }
            let shown: Vec<&PathBuf> = orphans
                .iter()
                .filter(|p| {
                    p.file_name()
                        .is_some_and(|n| n.to_string_lossy().to_lowercase().contains(&needle))
                })
                .collect();
            if !shown.is_empty() {
                let orange = Color::from_rgb8(0xf0, 0xa0, 0x40);
                list = list.push(
                    container(
                        text(format!(
                            "━━ Non inclusi dalla cartella  ({})",
                            orphans.len()
                        ))
                        .size(12)
                        .color(orange),
                    )
                    .padding(Padding::from([3.0, 8.0])),
                );
                for file in shown {
                    let name = file
                        .file_name()
                        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                    list = list.push(tip(
                        c,
                        line_row(
                            c,
                            format!("📄  {name}"),
                            c.text,
                            12.0,
                            None,
                            orphan_menu(file, *lang),
                        ),
                        file.display().to_string(),
                        Some(file),
                    ));
                }
            }
            if !entries.is_empty() || !orphans.is_empty() {
                info = format!("{} include", entries.len());
                let missing = entries.iter().filter(|e| e.missing()).count();
                if missing > 0 {
                    info.push_str(&format!("  ⚠ {missing} mancanti"));
                }
                if !orphans.is_empty() {
                    info.push_str(&format!("  📄 {} non usati", orphans.len()));
                }
            }
        }
    }

    column![
        top,
        filter,
        scrollable(list).height(Length::Fill),
        container(text(info).size(11).color(c.text_dim)).padding(Padding::from([2.0, 8.0])),
    ]
    .height(Length::Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latex_includes_are_listed_with_their_state() {
        let dir = std::env::temp_dir().join(format!("oxipad-inc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["cap.tex", "a.bib", "foto.png", "avanzo.tex", "note.txt"] {
            std::fs::write(dir.join(name), "x").unwrap();
        }
        let text = "\\input{cap}\n% \\input{no}\n\\includegraphics[width=1cm]{foto}\n\
                    \\bibliography{a, b}\n\\include{manca}\n";
        let entries = parse_latex(text, Some(&dir));
        let seen: Vec<_> = entries
            .iter()
            .map(|e| (e.kind, e.arg.as_str(), e.line, e.missing()))
            .collect();
        assert_eq!(
            seen,
            [
                ("input", "cap", 1, false),
                ("includegraphics", "foto", 3, false),
                ("bibliography", "a", 4, false),
                ("bibliography", "b", 4, true),
                ("include", "manca", 5, true),
            ]
        );
        assert_eq!(
            not_included(&entries, &dir, Lang::Latex),
            [dir.join("avanzo.tex")]
        );
        assert_eq!(
            snippet("include", "avanzo.tex", &dir.join("avanzo.tex")),
            "\\include{avanzo}\n"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn markdown_lists_local_images_and_links_only() {
        let entries = parse_markdown(
            "![a](f.png) [b](c.md) [web](https://x.org) [ancora](#su)\n",
            None,
        );
        let seen: Vec<_> = entries
            .iter()
            .map(|e| (e.kind, e.arg.as_str(), e.missing()))
            .collect();
        assert_eq!(
            seen,
            [("md_image", "f.png", false), ("md_link", "c.md", false)]
        );
    }
}
