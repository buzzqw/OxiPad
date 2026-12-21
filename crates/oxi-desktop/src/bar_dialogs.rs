//! Dialoghi delle barre LaTeX/Markdown: tabella rapida e immagine di
//! `ui/table_grid_picker.py` e `ui/latex_insert_image_dialog.py`.
//! Qui stanno i modelli, la generazione del codice e l'interfaccia.

use iced::widget::{column, mouse_area, row};

use super::*;
use crate::langbar::{self, BarCmd, Snippet};

pub(crate) const MAX_TABLE: usize = 20;
pub(crate) const TABLE_ENVS: [(&str, &str); 5] = [
    ("tabular", "tabular  —  standard"),
    ("tabularx", "tabularx  —  larghezza fissa (colonna X)"),
    ("xltabular", "xltabular  —  multipagina + larghezza fissa"),
    ("longtable", "longtable  —  multipagina"),
    ("tabulary", "tabulary  —  colonne adattive (L/C/R)"),
];
pub(crate) const ALIGNS: [(&str, &str); 8] = [
    ("l", "l  —  sinistra"),
    ("c", "c  —  centro"),
    ("r", "r  —  destra"),
    ("X", "X  —  larghezza automatica  [tabularx]"),
    ("L", "L  —  adattiva a sinistra  [tabulary]"),
    ("C", "C  —  adattiva al centro  [tabulary]"),
    ("R", "R  —  adattiva a destra  [tabulary]"),
    ("p", "p{3cm}  —  paragrafo"),
];
pub(crate) const BORDERS: [(&str, &str); 3] = [
    ("", "nessuno"),
    ("|", "|  —  singolo"),
    ("||", "||  —  doppio"),
];
pub(crate) const WIDTH_UNITS: [&str; 7] = [
    "\\linewidth",
    "\\textwidth",
    "\\columnwidth",
    "cm",
    "mm",
    "in",
    "px",
];
pub(crate) const HEIGHT_UNITS: [&str; 6] = ["\\textheight", "\\lineheight", "cm", "mm", "in", "px"];
pub(crate) const POSITIONS: [&str; 9] = ["htbp", "h", "t", "b", "p", "H", "ht", "tb", "!htbp"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TableSpec {
    pub cols: usize,
    pub rows: usize,
    pub align: [&'static str; MAX_TABLE],
    pub left_border: [&'static str; MAX_TABLE],
    pub right_border: &'static str,
    pub hline: [bool; MAX_TABLE],
    /// Celle unite: (da, a, allineamento), colonne contate da 1.
    pub merge: [Option<(usize, usize, &'static str)>; MAX_TABLE],
    pub bottom_hline: bool,
    pub pad: bool,
    pub booktabs: bool,
    pub env: &'static str,
    pub width: String,
    pub caption: String,
    pub label: String,
}

impl Default for TableSpec {
    fn default() -> Self {
        let mut hline = [false; MAX_TABLE];
        hline[0] = true;
        Self {
            cols: 2,
            rows: 2,
            align: ["c"; MAX_TABLE],
            left_border: ["|"; MAX_TABLE],
            right_border: "|",
            hline,
            merge: [None; MAX_TABLE],
            bottom_hline: true,
            pad: false,
            booktabs: false,
            env: "tabular",
            width: "\\linewidth".into(),
            caption: String::new(),
            label: "tab:".into(),
        }
    }
}

impl TableSpec {
    /// Attivando booktabs upstream imposta toprule, midrule e toglie i
    /// filetti verticali.
    pub(crate) fn set_booktabs(&mut self, on: bool) {
        self.booktabs = on;
        if on {
            self.hline[0] = true;
            if self.rows > 1 {
                self.hline[1] = true;
            }
            self.bottom_hline = true;
            self.left_border = [""; MAX_TABLE];
            self.right_border = "";
        }
    }

    fn col_spec(&self) -> String {
        let mut spec = String::new();
        for c in 0..self.cols {
            spec.push_str(self.left_border[c]);
            spec.push_str(if self.align[c] == "p" {
                "p{3cm}"
            } else {
                self.align[c]
            });
        }
        spec + self.right_border
    }

    /// Le celle della riga `r`, separate da `&`.
    pub(crate) fn row_cells(&self, r: usize) -> String {
        let header = |c: usize| {
            if r == 0 {
                format!("Col {}", c + 1)
            } else {
                String::new()
            }
        };
        let Some((from, to, align)) = self.merge[r] else {
            return (0..self.cols).map(header).collect::<Vec<_>>().join(" & ");
        };
        let last = self.cols.saturating_sub(1);
        let from = from.saturating_sub(1).min(last);
        let to = to.saturating_sub(1).min(last).max(from + 1);
        let mut cells = Vec::new();
        let mut c = 0;
        while c < self.cols {
            if c == from {
                let span = to - from + 1;
                let left = if c == 0 { self.left_border[c] } else { "" };
                let right = if to == last { self.right_border } else { "" };
                cells.push(format!(
                    "\\multicolumn{{{span}}}{{{left}{align}{right}}}{{}}"
                ));
                c += span;
            } else {
                cells.push(header(c));
                c += 1;
            }
        }
        cells.join(" & ")
    }

    pub(crate) fn needs_width(&self) -> bool {
        matches!(self.env, "tabularx" | "xltabular" | "tabulary")
    }

    pub(crate) fn code(&self) -> String {
        let env = self.env;
        let spec = self.col_spec();
        let width = match self.width.trim() {
            "" => "\\linewidth",
            width => width,
        };
        let open = if self.needs_width() {
            format!("\\begin{{{env}}}{{{width}}}{{{spec}}}")
        } else {
            format!("\\begin{{{env}}}{{{spec}}}")
        };
        let close = format!("\\end{{{env}}}");
        let caption = self.caption.trim();
        let label = self.label.trim();
        let (i1, i2) = ("    ", "        ");
        let bottom = if self.booktabs {
            "\\bottomrule"
        } else {
            "\\hline"
        };
        let data_rows = |indent: &str| {
            let mut out = Vec::new();
            for r in 0..self.rows {
                if self.hline[r] {
                    let rule = match (self.booktabs, r) {
                        (false, _) => "\\hline",
                        (true, 0) => "\\toprule",
                        (true, _) => "\\midrule",
                    };
                    out.push(format!("{indent}{rule}"));
                }
                if self.pad && r > 0 {
                    let spacer = if self.booktabs {
                        "\\addlinespace"
                    } else {
                        "\\rule{0pt}{2.5ex}"
                    };
                    out.push(format!("{indent}{spacer}"));
                }
                out.push(format!("{indent}{} \\\\", self.row_cells(r)));
            }
            out
        };
        let mut lines = Vec::new();
        if self.booktabs {
            lines.push("% \\usepackage{booktabs}  % required".to_string());
        }
        if matches!(env, "tabular" | "tabularx" | "tabulary") {
            lines.push("\\begin{table}[htbp]".into());
            lines.push(format!("{i1}\\centering"));
            lines.push(format!("{i1}{open}"));
            lines.extend(data_rows(i2));
            if self.bottom_hline {
                lines.push(format!("{i2}{bottom}"));
            }
            lines.push(format!("{i1}{close}"));
            if !caption.is_empty() {
                lines.push(format!("{i1}\\caption{{{caption}}}"));
            }
            if !label.is_empty() {
                lines.push(format!("{i1}\\label{{{label}}}"));
            }
            lines.push("\\end{table}".into());
        } else {
            lines.push(open);
            if !caption.is_empty() || !label.is_empty() {
                let caption = if caption.is_empty() {
                    String::new()
                } else {
                    format!("\\caption{{{caption}}}")
                };
                let label = if label.is_empty() {
                    String::new()
                } else {
                    format!("\\label{{{label}}}")
                };
                lines.push(format!("{i1}{caption}{label} \\\\"));
            }
            let header = (1..=self.cols)
                .map(|c| format!("Col {c}"))
                .collect::<Vec<_>>()
                .join(" & ")
                + " \\\\";
            let (top, middle, foot) = if self.booktabs {
                ("\\toprule", "\\midrule", "\\bottomrule")
            } else {
                ("\\hline", "\\hline", "\\hline")
            };
            for line in [
                top,
                &header,
                middle,
                "\\endfirsthead",
                top,
                &header,
                middle,
                "\\endhead",
                foot,
                "\\endfoot",
                foot,
                "\\endlastfoot",
            ] {
                lines.push(format!("{i1}{line}"));
            }
            lines.extend(data_rows(i1));
            if self.bottom_hline {
                lines.push(format!("{i1}{bottom}"));
            }
            lines.push(close);
        }
        lines.join("\n")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImageSpec {
    pub file: String,
    pub use_width: bool,
    pub width: String,
    pub width_unit: &'static str,
    pub use_height: bool,
    pub height: String,
    pub height_unit: &'static str,
    pub center: bool,
    pub figure: bool,
    pub caption_above: bool,
    pub short: String,
    pub long: String,
    pub label: String,
    pub position: String,
    pub two_columns: bool,
}

impl Default for ImageSpec {
    fn default() -> Self {
        Self {
            file: String::new(),
            use_width: true,
            width: "0.8".into(),
            width_unit: WIDTH_UNITS[0],
            use_height: false,
            height: String::new(),
            height_unit: HEIGHT_UNITS[0],
            center: true,
            figure: false,
            caption_above: false,
            short: String::new(),
            long: String::new(),
            label: String::new(),
            position: "htbp".into(),
            two_columns: false,
        }
    }
}

impl ImageSpec {
    /// Codice LaTeX; vuoto se manca il file.
    pub(crate) fn code(&self) -> String {
        let file = self.file.trim();
        if file.is_empty() {
            return String::new();
        }
        let mut options = Vec::new();
        if self.use_width && !self.width.trim().is_empty() {
            options.push(format!("width={}{}", self.width.trim(), self.width_unit));
        }
        if self.use_height && !self.height.trim().is_empty() {
            options.push(format!("height={}{}", self.height.trim(), self.height_unit));
        }
        let options = if options.is_empty() {
            String::new()
        } else {
            format!("[{}]", options.join(","))
        };
        let include = format!("\\includegraphics{options}{{{file}}}");
        if !self.figure {
            return if self.center {
                format!("\\begin{{center}}\n{include}\n\\end{{center}}")
            } else {
                include
            };
        }
        let env = if self.two_columns {
            "figure*"
        } else {
            "figure"
        };
        let position = match self.position.trim() {
            "" => String::new(),
            position => format!("[{position}]"),
        };
        let short = self.short.trim();
        let long = self.long.trim();
        let caption = match (short, long) {
            ("", _) => String::new(),
            (short, "") => format!("\\caption{{{short}}}"),
            (short, long) => format!("\\caption[{short}]{{{long}}}"),
        };
        let label = match self.label.trim() {
            "" => String::new(),
            label => format!("\\label{{{label}}}"),
        };
        let caption_lines: Vec<String> = [caption, label]
            .into_iter()
            .filter(|line| !line.is_empty())
            .map(|line| format!("    {line}"))
            .collect();
        let mut lines = vec![format!("\\begin{{{env}}}{position}")];
        if self.center {
            lines.push("    \\centering".into());
        }
        if self.caption_above {
            // Sopra: l'etichetta segue la didascalia solo se c'è.
            if !caption_lines.is_empty() && !self.short.trim().is_empty() {
                lines.extend(caption_lines.iter().cloned());
            }
            lines.push(format!("    {include}"));
        } else {
            lines.push(format!("    {include}"));
            lines.extend(caption_lines);
        }
        lines.push(format!("\\end{{{env}}}"));
        lines.join("\n")
    }
}

/// Immagine Markdown: `![alt](path)`, o `<img>` se ha dimensioni.
pub(crate) fn markdown_image(path: &str, alt: &str, width: &str, height: &str) -> String {
    if width.is_empty() && height.is_empty() {
        return format!("![{alt}]({path})");
    }
    let attribute = |name: &str, value: &str| {
        if value.is_empty() {
            String::new()
        } else {
            format!(" {name}=\"{value}\"")
        }
    };
    format!(
        "<img src=\"{path}\" alt=\"{alt}\"{}{}>",
        attribute("width", width),
        attribute("height", height)
    )
}

// ── Stato e interfaccia ──────────────────────────────────────────────────

/// Argomento chiesto con la finestrella a un campo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ask {
    Label,
    Ref,
    Cite(&'static str),
    Bibliography,
    Env,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BarDialog {
    Link {
        url: String,
        label: String,
        ask_label: bool,
    },
    MarkdownImage {
        path: String,
        alt: String,
        width: String,
        proportional: bool,
        height: String,
    },
    LatexImage(Box<ImageSpec>),
    Table {
        spec: Box<TableSpec>,
        column: usize,
        row: usize,
    },
    /// Griglia rapida Markdown: celle sotto il puntatore.
    Grid {
        cols: usize,
        rows: usize,
    },
    Message {
        title: String,
        body: String,
    },
}

/// Campi di testo dei dialoghi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Field {
    Url,
    Label,
    Alt,
    Width,
    Height,
    File,
    Short,
    Long,
    FigureLabel,
    Position,
    TableWidth,
    Caption,
    TableLabel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flag {
    Proportional,
    UseWidth,
    UseHeight,
    Center,
    Figure,
    TwoColumns,
    RowRule,
    Merge,
    BottomRule,
    Pad,
    Booktabs,
}

/// Scelte da elenco e contatori (indice o nuovo valore).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pick {
    WidthUnit,
    HeightUnit,
    Position,
    CaptionPosition,
    Columns,
    Rows,
    Column,
    Row,
    Align,
    LeftBorder,
    RightBorder,
    MergeFrom,
    MergeTo,
    MergeAlign,
    Env,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BarMsg {
    Text(Field, String),
    Flag(Flag, bool),
    Pick(Pick, usize),
    AllColumns,
    AllRows,
    Browse,
    Picked(Option<PathBuf>),
    ImagePicked(Option<PathBuf>),
    GridHover(usize, usize),
    GridPick(usize, usize),
    Submit,
    Cancel,
}

const WRAP_ENVS: [&str; 9] = [
    "center",
    "flushleft",
    "flushright",
    "figure",
    "table",
    "minipage",
    "multicols",
    "framed",
    "verbatim",
];
pub(crate) const FIRST_FIELD: &str = "oxi-bar-first-field";

fn selection_text(state: &State) -> String {
    let Some(editor) = state.active_editor() else {
        return String::new();
    };
    let selection = editor.selection();
    let (a, b) = (selection.anchor.0 as usize, selection.head.0 as usize);
    editor
        .text()
        .get(a.min(b)..a.max(b))
        .unwrap_or_default()
        .to_string()
}

/// Applica uno snippet al documento attivo.
pub(super) fn insert(state: &mut State, snippet: &Snippet) {
    state.edit_with(|text, sel| langbar::edit(snippet, text, sel));
}

/// Percorso dell'immagine relativo alla cartella del documento, se dentro.
fn relative(state: &State, path: &std::path::Path) -> String {
    active_path(state)
        .and_then(|document| {
            path.strip_prefix(document.parent()?)
                .ok()
                .map(std::path::Path::to_path_buf)
        })
        .unwrap_or_else(|| path.to_path_buf())
        .display()
        .to_string()
}

/// Il dialogo «Inserisci immagine» con il file già scelto.
pub(crate) fn open_latex_image(state: &mut State, file: String) -> Task<Msg> {
    let spec = ImageSpec {
        file,
        ..Default::default()
    };
    open(state, BarDialog::LatexImage(Box::new(spec)))
}

fn open(state: &mut State, dialog: BarDialog) -> Task<Msg> {
    state.bar_dialog = Some(dialog);
    state.set_editor_keyboard(false);
    operation::focus(iced::widget::Id::new(FIRST_FIELD))
}

fn close(state: &mut State) {
    state.bar_dialog = None;
    state.set_editor_keyboard(true);
}

fn ask(state: &mut State, ask: Ask, title: &str, hint: &str) -> Task<Msg> {
    state.prompt = Some(Prompt {
        title: title.to_string(),
        hint: hint.to_string(),
        value: String::new(),
        kind: PromptKind::Bar(ask),
    });
    state.set_editor_keyboard(false);
    operation::focus(PROMPT_INPUT)
}

/// Risposta alla finestrella a un campo.
pub(super) fn answer(state: &mut State, ask: Ask, value: String) {
    state.set_editor_keyboard(true);
    let snippet = match ask {
        Ask::Label => Snippet::Label(value),
        Ask::Ref => Snippet::Ref(value),
        Ask::Cite(command) => Snippet::Cite(command, value),
        Ask::Bibliography => Snippet::Bibliography(value),
        Ask::Env => {
            let name = value.trim();
            if name.is_empty() {
                return;
            }
            Snippet::Env(name.to_string())
        }
    };
    insert(state, &snippet);
}

/// Un pulsante di una barra (o una voce del suo menu).
pub(super) fn run(state: &mut State, command: BarCmd) -> Task<Msg> {
    if state.active_editor().is_none() {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    }
    match command {
        BarCmd::Do(snippet) => {
            match &snippet {
                Snippet::Section(index) => state.bar_section = *index,
                Snippet::FontSize(index) => state.bar_size = *index,
                Snippet::Env(name) if WRAP_ENVS.contains(&name.as_str()) => {
                    state.bar_env.clone_from(name);
                }
                _ => {}
            }
            insert(state, &snippet);
        }
        BarCmd::Table(op) => {
            let mut found = true;
            state.edit_with(|text, sel| {
                let edit = langbar::table_edit(text, sel.1, op);
                found = edit.is_some();
                edit
            });
            if !found {
                state.status = "Posiziona il cursore all'interno di una tabella".to_string();
            }
        }
        BarCmd::AskLabel => return ask(state, Ask::Label, "\\label{}", "Chiave label"),
        BarCmd::AskRef => return ask(state, Ask::Ref, "\\ref{}", "Chiave di riferimento"),
        BarCmd::AskCite(command) => {
            return ask(
                state,
                Ask::Cite(command),
                "Cite / Bib",
                "Chiave di citazione",
            );
        }
        BarCmd::AskBibliography => {
            return ask(
                state,
                Ask::Bibliography,
                "Bibliografia",
                "Nome file .bib (senza estensione)",
            );
        }
        BarCmd::AskEnv => return ask(state, Ask::Env, "Inizio ambiente", "Nome ambiente"),
        BarCmd::AskBibStyle => {
            state.chooser = Some(Chooser {
                title: "Stile bibliografia".to_string(),
                items: langbar::BIB_STYLES.map(str::to_string).to_vec(),
                kind: ChooserKind::BibStyle,
                filter: String::new(),
                data: Vec::new(),
            });
            state.set_editor_keyboard(false);
        }
        BarCmd::AskLink => {
            let ask_label = selection_text(state).is_empty();
            return open(
                state,
                BarDialog::Link {
                    url: "https://".to_string(),
                    label: "link".to_string(),
                    ask_label,
                },
            );
        }
        BarCmd::AskMarkdownImage => {
            return Task::perform(open_file_dialog(), |path| {
                Msg::Bar(BarMsg::ImagePicked(path))
            });
        }
        BarCmd::AskLatexImage => {
            return open(state, BarDialog::LatexImage(Box::default()));
        }
        BarCmd::TableGrid => return open(state, BarDialog::Grid { cols: 0, rows: 0 }),
        BarCmd::TableRapid => {
            return open(
                state,
                BarDialog::Table {
                    spec: Box::default(),
                    column: 0,
                    row: 0,
                },
            );
        }
        BarCmd::MermaidValidate => {
            let text = state
                .active_editor()
                .map_or_else(String::new, |editor| editor.text().to_string());
            let (errors, count) = langbar::validate_mermaid(&text);
            let body = if errors.is_empty() {
                format!("Validazione completata: {count} blocchi Mermaid validi.")
            } else {
                errors.join("\n")
            };
            return open(
                state,
                BarDialog::Message {
                    title: "Validazione Mermaid".to_string(),
                    body,
                },
            );
        }
        BarCmd::ExportHtml | BarCmd::ExportPdf => {
            if command == BarCmd::ExportPdf && is_markdown_document(state) {
                ask_markdown_pdf_source(state);
                return Task::none();
            }
            let format = if command == BarCmd::ExportPdf {
                ExportFormat::Pdf
            } else {
                ExportFormat::Html
            };
            let name = export_name_for(state, format);
            return Task::perform(save_as_dialog(name), move |path| {
                Msg::ExportFormatPicked(format, path)
            });
        }
    }
    Task::none()
}

fn set_text(dialog: &mut BarDialog, field: Field, value: String) {
    match (dialog, field) {
        (BarDialog::Link { url, .. }, Field::Url) => *url = value,
        (BarDialog::Link { label, .. }, Field::Label) => *label = value,
        (BarDialog::MarkdownImage { alt, .. }, Field::Alt) => *alt = value,
        (BarDialog::MarkdownImage { width, .. }, Field::Width) => *width = value,
        (BarDialog::MarkdownImage { height, .. }, Field::Height) => *height = value,
        (BarDialog::LatexImage(image), field) => {
            let target = match field {
                Field::File => &mut image.file,
                Field::Width => &mut image.width,
                Field::Height => &mut image.height,
                Field::Short => &mut image.short,
                Field::Long => &mut image.long,
                Field::FigureLabel => &mut image.label,
                Field::Position => &mut image.position,
                _ => return,
            };
            *target = value;
        }
        (BarDialog::Table { spec, .. }, Field::TableWidth) => spec.width = value,
        (BarDialog::Table { spec, .. }, Field::Caption) => spec.caption = value,
        (BarDialog::Table { spec, .. }, Field::TableLabel) => spec.label = value,
        _ => {}
    }
}

fn set_flag(dialog: &mut BarDialog, flag: Flag, on: bool) {
    match dialog {
        BarDialog::MarkdownImage { proportional, .. } if flag == Flag::Proportional => {
            *proportional = on;
        }
        BarDialog::LatexImage(image) => match flag {
            Flag::UseWidth => image.use_width = on,
            Flag::UseHeight => image.use_height = on,
            Flag::Center => image.center = on,
            Flag::Figure => image.figure = on,
            Flag::TwoColumns => image.two_columns = on,
            _ => {}
        },
        BarDialog::Table { spec, row, .. } => match flag {
            Flag::RowRule => spec.hline[*row] = on,
            Flag::Merge => {
                spec.merge[*row] = on.then_some((1, 2, "c"));
            }
            Flag::BottomRule => spec.bottom_hline = on,
            Flag::Pad => spec.pad = on,
            Flag::Booktabs => spec.set_booktabs(on),
            _ => {}
        },
        _ => {}
    }
}

fn set_pick(dialog: &mut BarDialog, pick: Pick, index: usize) {
    match dialog {
        BarDialog::LatexImage(image) => match pick {
            Pick::WidthUnit => image.width_unit = WIDTH_UNITS[index.min(6)],
            Pick::HeightUnit => image.height_unit = HEIGHT_UNITS[index.min(5)],
            Pick::Position => image.position = POSITIONS[index.min(8)].to_string(),
            Pick::CaptionPosition => image.caption_above = index == 1,
            _ => {}
        },
        BarDialog::Table { spec, column, row } => match pick {
            Pick::Columns => {
                spec.cols = index.clamp(1, MAX_TABLE);
                *column = (*column).min(spec.cols - 1);
            }
            Pick::Rows => {
                spec.rows = index.clamp(1, MAX_TABLE);
                *row = (*row).min(spec.rows - 1);
            }
            Pick::Column => *column = index.min(spec.cols - 1),
            Pick::Row => *row = index.min(spec.rows - 1),
            Pick::Align => spec.align[*column] = ALIGNS[index.min(7)].0,
            Pick::LeftBorder => spec.left_border[*column] = BORDERS[index.min(2)].0,
            Pick::RightBorder => spec.right_border = BORDERS[index.min(2)].0,
            Pick::MergeFrom => {
                if let Some((from, to, _)) = &mut spec.merge[*row] {
                    *from = index.clamp(1, MAX_TABLE);
                    *to = (*to).max(*from + 1);
                }
            }
            Pick::MergeTo => {
                if let Some((from, to, _)) = &mut spec.merge[*row] {
                    *to = index.clamp(1, MAX_TABLE).max(*from + 1);
                }
            }
            Pick::MergeAlign => {
                if let Some((_, _, align)) = &mut spec.merge[*row] {
                    *align = ["l", "c", "r"][index.min(2)];
                }
            }
            Pick::Env => spec.env = TABLE_ENVS[index.min(4)].0,
            _ => {}
        },
        _ => {}
    }
}

pub(super) fn update(state: &mut State, message: BarMsg) -> Task<Msg> {
    match message {
        BarMsg::Cancel => close(state),
        BarMsg::Submit => submit(state),
        BarMsg::Browse => {
            return Task::perform(open_file_dialog(), |path| Msg::Bar(BarMsg::Picked(path)));
        }
        BarMsg::Picked(Some(path)) => {
            let file = relative(state, &path);
            if let Some(BarDialog::LatexImage(image)) = &mut state.bar_dialog {
                image.file = file;
            }
        }
        BarMsg::Picked(None) | BarMsg::ImagePicked(None) => {}
        BarMsg::ImagePicked(Some(path)) => {
            let selected = selection_text(state);
            let dialog = BarDialog::MarkdownImage {
                path: relative(state, &path),
                alt: if selected.is_empty() {
                    "immagine".to_string()
                } else {
                    selected
                },
                width: String::new(),
                proportional: true,
                height: String::new(),
            };
            return open(state, dialog);
        }
        BarMsg::GridHover(c, r) => {
            if let Some(BarDialog::Grid { cols, rows }) = &mut state.bar_dialog {
                (*cols, *rows) = (c, r);
            }
        }
        BarMsg::GridPick(cols, rows) => {
            close(state);
            insert(state, &Snippet::Block(langbar::markdown_table(rows, cols)));
        }
        BarMsg::Text(field, value) => {
            if let Some(dialog) = &mut state.bar_dialog {
                set_text(dialog, field, value);
            }
        }
        BarMsg::Flag(flag, on) => {
            if let Some(dialog) = &mut state.bar_dialog {
                set_flag(dialog, flag, on);
            }
        }
        BarMsg::Pick(pick, index) => {
            if let Some(dialog) = &mut state.bar_dialog {
                set_pick(dialog, pick, index);
            }
        }
        BarMsg::AllColumns => {
            if let Some(BarDialog::Table { spec, column, .. }) = &mut state.bar_dialog {
                spec.align = [spec.align[*column]; MAX_TABLE];
                spec.left_border = [spec.left_border[*column]; MAX_TABLE];
            }
        }
        BarMsg::AllRows => {
            if let Some(BarDialog::Table { spec, row, .. }) = &mut state.bar_dialog {
                spec.hline = [spec.hline[*row]; MAX_TABLE];
            }
        }
    }
    Task::none()
}

/// «OK» del dialogo aperto.
fn submit(state: &mut State) {
    let Some(dialog) = state.bar_dialog.clone() else {
        return;
    };
    close(state);
    match dialog {
        BarDialog::Link { url, label, .. } => insert(state, &Snippet::Link { url, label }),
        BarDialog::MarkdownImage {
            path,
            alt,
            width,
            proportional,
            height,
        } => {
            let height = if proportional { "" } else { height.trim() };
            let code = markdown_image(&path, alt.trim(), width.trim(), height);
            insert(state, &Snippet::Inline(code));
        }
        BarDialog::LatexImage(image) => {
            let code = image.code();
            if code.is_empty() {
                return;
            }
            state.edit_with(|text, sel| {
                let edit = langbar::edit(&Snippet::Inline(code), text, sel)?;
                Some(langbar::with_package(text, edit, "graphicx"))
            });
        }
        BarDialog::Table { spec, .. } => insert(state, &Snippet::Block(spec.code())),
        BarDialog::Grid { .. } | BarDialog::Message { .. } => {}
    }
}

fn field<'a>(
    c: Chrome,
    label: &'static str,
    value: &str,
    kind: Field,
    first: bool,
) -> Element<'a, Msg> {
    let mut input = text_input("", value)
        .style(qt_line_edit_style(c))
        .on_input(move |value| Msg::Bar(BarMsg::Text(kind, value)))
        .on_submit(Msg::Bar(BarMsg::Submit))
        .padding(Padding::from([4.0, 8.0]))
        .size(13);
    if first {
        input = input.id(iced::widget::Id::new(FIRST_FIELD));
    }
    labelled(c, label, input.into())
}

fn labelled<'a>(c: Chrome, label: &'static str, control: Element<'a, Msg>) -> Element<'a, Msg> {
    row![
        text(label)
            .size(13)
            .color(c.text)
            .width(Length::Fixed(180.0)),
        control
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center)
    .into()
}

fn flag<'a>(c: Chrome, label: &'static str, on: bool, which: Flag) -> Element<'a, Msg> {
    iced::widget::Checkbox::new(on)
        .label(crate::i18n::tr(label))
        .on_toggle(move |on| Msg::Bar(BarMsg::Flag(which, on)))
        .size(16.0)
        .text_size(13.0)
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

/// Tendina: `options` in ordine, il messaggio porta l'indice scelto.
fn choose<'a>(c: Chrome, options: &[&str], current: usize, which: Pick) -> Element<'a, Msg> {
    let labels: Vec<String> = options.iter().map(|o| o.to_string()).collect();
    let current = labels.get(current).cloned();
    let lookup = labels.clone();
    iced::widget::PickList::new(labels, current, move |chosen: String| {
        let index = lookup.iter().position(|o| *o == chosen).unwrap_or(0);
        Msg::Bar(BarMsg::Pick(which, index))
    })
    .padding(Padding::from([3.0, 8.0]))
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
    })
    .into()
}

fn stepper<'a>(c: Chrome, value: usize, which: Pick) -> Element<'a, Msg> {
    row![
        settings_button(
            c,
            "−",
            Msg::Bar(BarMsg::Pick(which, value.saturating_sub(1)))
        ),
        text(value.to_string())
            .size(14)
            .color(c.text)
            .width(Length::Fixed(28.0))
            .center(),
        settings_button(c, "+", Msg::Bar(BarMsg::Pick(which, value + 1))),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center)
    .into()
}

fn image_body<'a>(c: Chrome, image: &ImageSpec) -> Element<'a, Msg> {
    let unit = |list: &[&str], value: &str| list.iter().position(|u| *u == value).unwrap_or(0);
    let mut body = column![
        row![
            field(c, "File immagine:", &image.file, Field::File, true),
            settings_button(c, "Sfoglia…", Msg::Bar(BarMsg::Browse)),
        ]
        .spacing(8),
        flag(c, "Larghezza", image.use_width, Flag::UseWidth),
        row![
            field(c, "Valore", &image.width, Field::Width, false),
            choose(
                c,
                &WIDTH_UNITS,
                unit(&WIDTH_UNITS, image.width_unit),
                Pick::WidthUnit
            ),
        ]
        .spacing(8),
        flag(c, "Altezza", image.use_height, Flag::UseHeight),
    ]
    .spacing(6);
    if image.use_height {
        body = body.push(
            row![
                field(c, "Valore", &image.height, Field::Height, false),
                choose(
                    c,
                    &HEIGHT_UNITS,
                    unit(&HEIGHT_UNITS, image.height_unit),
                    Pick::HeightUnit
                ),
            ]
            .spacing(8),
        );
    }
    body = body
        .push(flag(
            c,
            "Centra orizzontalmente",
            image.center,
            Flag::Center,
        ))
        .push(flag(
            c,
            "Inserisci in un ambiente figure",
            image.figure,
            Flag::Figure,
        ));
    if image.figure {
        body = body
            .push(labelled(
                c,
                "Posizione didascalia:",
                choose(
                    c,
                    &["Sotto", "Sopra"],
                    usize::from(image.caption_above),
                    Pick::CaptionPosition,
                ),
            ))
            .push(field(c, "Didascalia:", &image.short, Field::Short, false))
            .push(field(c, "Testo esteso:", &image.long, Field::Long, false))
            .push(field(
                c,
                "Etichetta (\\label):",
                &image.label,
                Field::FigureLabel,
                false,
            ))
            .push(
                row![
                    field(c, "Posizione:", &image.position, Field::Position, false),
                    choose(
                        c,
                        &POSITIONS,
                        unit(&POSITIONS, &image.position),
                        Pick::Position
                    ),
                ]
                .spacing(8),
            )
            .push(flag(
                c,
                "Estendi a coprire due colonne (figure*)",
                image.two_columns,
                Flag::TwoColumns,
            ));
    }
    body.into()
}

fn as_str(list: &[String]) -> Vec<&str> {
    list.iter().map(String::as_str).collect()
}

fn table_body<'a>(c: Chrome, spec: &TableSpec, col: usize, row_index: usize) -> Element<'a, Msg> {
    let numbers = |n: usize| (1..=n).map(|i| i.to_string()).collect::<Vec<_>>();
    let columns = numbers(spec.cols);
    let rows = numbers(spec.rows);
    let align = |value: &str| ALIGNS.iter().position(|a| a.0 == value).unwrap_or(0);
    let border = |value: &str| BORDERS.iter().position(|b| b.0 == value).unwrap_or(0);
    let align_labels = ALIGNS.map(|a| a.1);
    let border_labels = BORDERS.map(|b| b.1);

    // Anteprima: specifica di colonna in testa, filetti davanti alle righe.
    let cell = |value: String| {
        container(text(value).size(11).color(c.text))
            .width(Length::Fixed(if spec.cols > 6 { 52.0 } else { 90.0 }))
            .padding(Padding::from([3.0, 4.0]))
            .style(move |_| container::Style {
                border: Border {
                    color: c.border,
                    width: 1.0,
                    radius: 0.0.into(),
                },
                ..Default::default()
            })
    };
    let mut head = row![cell(String::new())];
    for i in 0..spec.cols {
        let right = if i + 1 == spec.cols {
            spec.right_border
        } else {
            ""
        };
        head = head.push(cell(format!(
            "{}{}{right}",
            spec.left_border[i], spec.align[i]
        )));
    }
    let mut preview = column![head];
    for r in 0..spec.rows {
        let rule = match (spec.hline[r], spec.booktabs, r) {
            (false, ..) => "",
            (true, false, _) => "\\hline ",
            (true, true, 0) => "\\toprule ",
            (true, true, _) => "\\midrule ",
        };
        let mut line = row![cell(format!("{rule}{}", r + 1))];
        for value in spec.row_cells(r).split('&') {
            line = line.push(cell(value.trim().to_string()));
        }
        preview = preview.push(line);
    }

    let merge = spec.merge[row_index];
    let mut merge_row = row![flag(c, "Unisci colonne:", merge.is_some(), Flag::Merge)]
        .spacing(8)
        .align_y(iced::Alignment::Center);
    if let Some((from, to, value)) = merge {
        merge_row = merge_row
            .push(stepper(c, from, Pick::MergeFrom))
            .push(text("→").size(13).color(c.text))
            .push(stepper(c, to, Pick::MergeTo))
            .push(choose(
                c,
                &["l", "c", "r"],
                ["l", "c", "r"]
                    .iter()
                    .position(|a| *a == value)
                    .unwrap_or(1),
                Pick::MergeAlign,
            ));
    }
    let column_panel = column![
        labelled(
            c,
            "Colonna:",
            choose(c, &as_str(&columns), col, Pick::Column)
        ),
        labelled(
            c,
            "Allineamento:",
            choose(c, &align_labels, align(spec.align[col]), Pick::Align)
        ),
        labelled(
            c,
            "Bordo sinistro:",
            choose(
                c,
                &border_labels,
                border(spec.left_border[col]),
                Pick::LeftBorder
            )
        ),
        settings_button(
            c,
            "Applica a tutte le colonne",
            Msg::Bar(BarMsg::AllColumns)
        ),
        labelled(
            c,
            "Bordo destro (ultima):",
            choose(
                c,
                &border_labels,
                border(spec.right_border),
                Pick::RightBorder
            )
        ),
    ]
    .spacing(6);
    let row_panel = column![
        labelled(c, "Riga:", choose(c, &as_str(&rows), row_index, Pick::Row)),
        flag(c, "Bordo superiore", spec.hline[row_index], Flag::RowRule),
        merge_row,
        settings_button(c, "Applica a tutte le righe", Msg::Bar(BarMsg::AllRows)),
    ]
    .spacing(6);
    let mut body = column![
        iced::widget::scrollable(preview)
            .direction(iced::widget::scrollable::Direction::Horizontal(
                Default::default()
            ))
            .width(Length::Fill),
        row![
            labelled(c, "Numero di colonne", stepper(c, spec.cols, Pick::Columns)),
            labelled(c, "Numero di righe", stepper(c, spec.rows, Pick::Rows)),
        ]
        .spacing(24),
        row![column_panel, row_panel].spacing(24),
        row![
            flag(
                c,
                "Bordo inferiore (ultima riga)",
                spec.bottom_hline,
                Flag::BottomRule
            ),
            flag(c, "Margine verticale per riga", spec.pad, Flag::Pad),
            flag(c, "Usa booktabs", spec.booktabs, Flag::Booktabs),
        ]
        .spacing(16),
        labelled(
            c,
            "Ambiente:",
            choose(
                c,
                &TABLE_ENVS.map(|e| e.1),
                TABLE_ENVS.iter().position(|e| e.0 == spec.env).unwrap_or(0),
                Pick::Env
            )
        ),
    ]
    .spacing(8);
    if spec.needs_width() {
        body = body.push(field(
            c,
            "Larghezza:",
            &spec.width,
            Field::TableWidth,
            false,
        ));
    }
    body.push(field(c, "Didascalia:", &spec.caption, Field::Caption, true))
        .push(field(c, "Label:", &spec.label, Field::TableLabel, false))
        .into()
}

fn grid_body<'a>(c: Chrome, cols: usize, rows: usize) -> Element<'a, Msg> {
    let mut grid = column![].spacing(2);
    for r in 1..=10 {
        let mut line = row![].spacing(2);
        for col in 1..=10 {
            let inside = col <= cols && r <= rows;
            let face = container(Space::new())
                .width(Length::Fixed(22.0))
                .height(Length::Fixed(22.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(if inside {
                        Color::from_rgb8(0x26, 0x4f, 0x78)
                    } else {
                        c.panel
                    })),
                    border: Border {
                        color: if inside {
                            Color::from_rgb8(0x4f, 0xc1, 0xff)
                        } else {
                            c.border
                        },
                        width: 1.0,
                        radius: 0.0.into(),
                    },
                    ..Default::default()
                });
            line = line.push(
                mouse_area(face)
                    .on_enter(Msg::Bar(BarMsg::GridHover(col, r)))
                    .on_press(Msg::Bar(BarMsg::GridPick(col, r))),
            );
        }
        grid = grid.push(line);
    }
    let hint = if cols == 0 {
        "Scegli le dimensioni".to_string()
    } else {
        format!("{cols} colonne × {rows} righe")
    };
    column![
        grid,
        text(hint).size(12).color(c.text),
        text("Click per inserire  •  Esc per annullare")
            .size(10)
            .color(c.text_dim),
    ]
    .spacing(6)
    .align_x(iced::Alignment::Center)
    .into()
}

pub(super) fn overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(dialog) = &state.bar_dialog else {
        return Space::new().into();
    };
    let (title, body, width, ok): (&str, Element<'_, Msg>, f32, bool) = match dialog {
        BarDialog::Link {
            url,
            label,
            ask_label,
        } => {
            let mut body = column![field(c, "URL:", url, Field::Url, true)].spacing(6);
            if *ask_label {
                body = body.push(field(c, "Testo del link:", label, Field::Label, false));
            }
            ("Inserisci link", body.into(), 520.0, true)
        }
        BarDialog::MarkdownImage {
            path,
            alt,
            width,
            proportional,
            height,
        } => {
            let mut body = column![
                text(path.clone()).size(11).color(c.text_dim),
                field(c, "Testo alt:", alt, Field::Alt, true),
                field(c, "Larghezza (400 o 80%):", width, Field::Width, false),
                flag(
                    c,
                    "Mantieni proporzioni (altezza automatica)",
                    *proportional,
                    Flag::Proportional
                ),
            ]
            .spacing(6);
            if !proportional {
                body = body.push(field(c, "Altezza:", height, Field::Height, false));
            }
            body = body.push(
                text(
                    "⚠ Con dimensioni specificate viene inserito HTML (<img>): \
                     non tutti i renderer Markdown supportano questo formato.",
                )
                .size(11)
                .color(c.text_dim),
            );
            ("Inserisci immagine", body.into(), 520.0, true)
        }
        BarDialog::LatexImage(image) => ("Inserisci immagine", image_body(c, image), 620.0, true),
        BarDialog::Table { spec, column, row } => (
            "Tabella rapida",
            table_body(c, spec, *column, *row),
            760.0,
            true,
        ),
        BarDialog::Grid { cols, rows } => {
            ("Tabella Markdown", grid_body(c, *cols, *rows), 300.0, false)
        }
        BarDialog::Message { title, body } => (
            title.as_str(),
            text(body.clone()).size(13).color(c.text).into(),
            460.0,
            false,
        ),
    };
    let mut buttons = row![
        Space::new().width(Length::Fill),
        settings_button(
            c,
            if ok { "Annulla" } else { "Chiudi" },
            Msg::Bar(BarMsg::Cancel)
        ),
    ]
    .spacing(8);
    if ok {
        buttons = buttons.push(settings_button(c, "OK", Msg::Bar(BarMsg::Submit)));
    }
    let panel = container(
        column![
            text(title.to_string()).size(14).color(c.text),
            iced::widget::scrollable(body).height(Length::Shrink),
            buttons,
        ]
        .spacing(10),
    )
    .width(Length::Fixed(width))
    .max_height(760.0)
    .padding(Padding::from(16))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center),
    )
    .on_press(Msg::Bar(BarMsg::Cancel))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn oracle(key: &str) -> Vec<(Value, String)> {
        let data: Value =
            serde_json::from_str(include_str!("../../../fixtures/ui/npq_latex_dialogs.json"))
                .unwrap();
        data[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|case| {
                (
                    case["config"].clone(),
                    case["code"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    }

    fn pick<const N: usize>(table: &[&'static str; N], value: &str) -> &'static str {
        table.iter().find(|v| **v == value).copied().unwrap()
    }

    #[test]
    fn quick_table_matches_upstream() {
        let aligns = ALIGNS.map(|a| a.0);
        let borders = BORDERS.map(|a| a.0);
        let envs = TABLE_ENVS.map(|a| a.0);
        let cases = oracle("tables");
        assert_eq!(cases.len(), 9);
        for (config, expected) in cases {
            let mut t = TableSpec::default();
            let number = |k: &str, d: usize| config[k].as_u64().map_or(d, |v| v as usize);
            let text = |k: &str, d: &str| config[k].as_str().unwrap_or(d).to_string();
            let flag = |k: &str, d: bool| config[k].as_bool().unwrap_or(d);
            t.cols = number("cols", 2);
            t.rows = number("rows", 2);
            t.env = pick(&envs, &text("env", "tabular"));
            if flag("booktabs", false) {
                t.set_booktabs(true);
            }
            for (i, column) in config["columns"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
            {
                t.align[i] = pick(&aligns, column[0].as_str().unwrap());
                t.left_border[i] = pick(&borders, column[1].as_str().unwrap());
            }
            for (row, merge) in config["merges"].as_object().into_iter().flatten() {
                let at = |i: usize| merge[i].as_u64().unwrap() as usize;
                t.merge[row.parse::<usize>().unwrap()] =
                    Some((at(0), at(1), pick(&aligns, merge[2].as_str().unwrap())));
            }
            if let Some(right) = config["right"].as_str() {
                t.right_border = pick(&borders, right);
            }
            t.bottom_hline = flag("bottom", true);
            t.pad = flag("pad", false);
            t.caption = text("caption", "");
            t.label = text("label", "tab:");
            assert_eq!(t.code(), expected, "{config}");
        }
    }

    #[test]
    fn latex_image_matches_upstream() {
        let widths = WIDTH_UNITS;
        let heights = HEIGHT_UNITS;
        let cases = oracle("images");
        assert_eq!(cases.len(), 6);
        for (config, expected) in cases {
            let text = |k: &str, d: &str| config[k].as_str().unwrap_or(d).to_string();
            let flag = |k: &str, d: bool| config[k].as_bool().unwrap_or(d);
            let image = ImageSpec {
                file: text("file", "img/a.png"),
                use_width: flag("use_width", true),
                width: text("width", "0.8"),
                width_unit: pick(&widths, &text("width_unit", "\\linewidth")),
                use_height: flag("use_height", false),
                height: text("height", ""),
                height_unit: pick(&heights, &text("height_unit", "\\textheight")),
                center: flag("center", true),
                figure: flag("figure", false),
                caption_above: flag("above", false),
                short: text("short", ""),
                long: text("long", ""),
                label: text("label", ""),
                position: text("position", "htbp"),
                two_columns: flag("two", false),
            };
            assert_eq!(image.code(), expected, "{config}");
        }
        assert_eq!(ImageSpec::default().code(), "");
    }

    #[test]
    fn markdown_image_switches_to_html_when_sized() {
        assert_eq!(markdown_image("a.png", "A", "", ""), "![A](a.png)");
        assert_eq!(
            markdown_image("a.png", "A", "80%", ""),
            "<img src=\"a.png\" alt=\"A\" width=\"80%\">"
        );
        assert_eq!(
            markdown_image("a.png", "A", "", "40"),
            "<img src=\"a.png\" alt=\"A\" height=\"40\">"
        );
    }
}
