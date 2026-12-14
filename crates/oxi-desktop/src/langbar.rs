//! Comandi delle barre LaTeX e Markdown, come `ui/language_toolbar.py`,
//! `ui/table_grid_picker.py` e `editor/table_editor.py` dell'upstream.
//! Funzioni pure sul testo: ogni comando è una sola modifica annullabile.

use crate::textops::Edit;

/// Comandi di sezione, nell'ordine del menu (il predefinito è `\section`).
pub(crate) const SECTIONS: &[(&str, &str)] = &[
    ("parte", "\\part"),
    ("capitolo", "\\chapter"),
    ("sezione", "\\section"),
    ("sottosezione", "\\subsection"),
    ("sottosottosezione", "\\subsubsection"),
    ("paragrafo", "\\paragraph"),
    ("sottoparagrafo", "\\subparagraph"),
    ("parte*", "\\part*"),
    ("capitolo*", "\\chapter*"),
    ("sezione*", "\\section*"),
    ("sottosezione*", "\\subsection*"),
    ("sottosottosezione*", "\\subsubsection*"),
    ("paragrafo*", "\\paragraph*"),
    ("sottoparagrafo*", "\\subparagraph*"),
];
pub(crate) const DEFAULT_SECTION: usize = 2;
/// Dimensioni del testo (predefinita `\normalsize`).
pub(crate) const FONT_SIZES: &[(&str, &str)] = &[
    ("tiny", "\\tiny"),
    ("scriptsize", "\\scriptsize"),
    ("footnotesize", "\\footnotesize"),
    ("piccola", "\\small"),
    ("normalsize", "\\normalsize"),
    ("large", "\\large"),
    ("Large", "\\Large"),
    ("LARGE", "\\LARGE"),
    ("huge", "\\huge"),
    ("Huge", "\\Huge"),
];
pub(crate) const DEFAULT_SIZE: usize = 4;
pub(crate) const BIB_STYLES: [&str; 8] = [
    "plain", "alpha", "abbrv", "unsrt", "apalike", "ieeetr", "acm", "siam",
];
pub(crate) const MERMAID: &[(&str, &str)] = &[
    (
        "Flowchart",
        "```mermaid\nflowchart TD\n    A[Start] --> B[End]\n```",
    ),
    (
        "Sequence",
        "```mermaid\nsequenceDiagram\n    Alice->>Bob: Hello Bob\n    Bob-->>Alice: Hello Alice\n```",
    ),
    (
        "Class diagram",
        "```mermaid\nclassDiagram\n    class OxiPad\n    OxiPad : +open_file()\n```",
    ),
    (
        "State diagram",
        "```mermaid\nstateDiagram-v2\n    [*] --> Draft\n    Draft --> Published\n```",
    ),
    (
        "Entity relationship",
        "```mermaid\nerDiagram\n    DOCUMENT ||--o{ LINK : contains\n```",
    ),
    (
        "Gantt",
        "```mermaid\ngantt\n    title Project\n    dateFormat YYYY-MM-DD\n    section Work\n    Task :done, task1, 2026-01-01, 3d\n```",
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TableOp {
    RowAbove,
    RowBelow,
    ColumnLeft,
    ColumnRight,
    DeleteRow,
    DeleteColumn,
}

/// Ciò che fa un pulsante delle barre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BarCmd {
    Do(Snippet),
    AskLabel,
    AskRef,
    AskCite(&'static str),
    AskBibliography,
    AskBibStyle,
    AskEnv,
    AskLink,
    AskMarkdownImage,
    AskLatexImage,
    TableGrid,
    TableRapid,
    Table(TableOp),
    MermaidValidate,
    ExportHtml,
    ExportPdf,
}

/// Comando di una barra di linguaggio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Snippet {
    Section(usize),
    FontSize(usize),
    InlineMath,
    DisplayMath,
    Env(String),
    Label(String),
    Ref(String),
    Footnote,
    Cite(&'static str, String),
    NociteAll,
    Bibliography(String),
    BibStyle(String),
    Heading(u8),
    Underline,
    Code,
    CodeBlock,
    Quote,
    BulletList,
    OrderedList,
    TaskList,
    Rule,
    Align(&'static str),
    Mermaid(usize),
    Link {
        url: String,
        label: String,
    },
    /// Blocco inserito com'è, su una riga nuova (tabelle).
    Block(String),
    /// Testo inserito al cursore, che va a fine prima riga (immagini).
    Inline(String),
}

fn replace(start: usize, end: usize, text: String, selection: (usize, usize)) -> Edit {
    Edit {
        start,
        end,
        text,
        selection,
    }
}

/// Sostituisce la selezione con `text`; il cursore va a `caret` byte
/// dall'inizio di `text`.
fn put(sel: (usize, usize), text: String, caret: usize) -> Edit {
    let (a, b) = sel;
    replace(a, b, text, (a + caret, a + caret))
}

/// Con selezione la avvolge (cursore in fondo); senza, cursore in mezzo.
fn around(text: &str, sel: (usize, usize), open: &str, close: &str) -> Edit {
    let inner = &text[sel.0..sel.1];
    let out = format!("{open}{inner}{close}");
    let caret = if inner.is_empty() {
        open.len()
    } else {
        out.len()
    };
    put(sel, out, caret)
}

/// Inserisce al cursore senza toccare la selezione (`_latex_insert_raw`).
fn raw(sel: (usize, usize), snippet: String) -> Edit {
    let at = sel.1;
    let end = at + snippet.len();
    replace(at, at, snippet, (end, end))
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |i| at + i)
}

/// Prefisso su ogni riga selezionata, o sulla riga del cursore.
fn prefix_lines(text: &str, sel: (usize, usize), prefix: impl Fn(usize) -> String) -> Edit {
    let (a, b) = sel;
    if a != b {
        let out = text[a..b]
            .split('\n')
            .enumerate()
            .map(|(i, line)| format!("{}{line}", prefix(i)))
            .collect::<Vec<_>>()
            .join("\n");
        let len = out.len();
        return put(sel, out, len);
    }
    let start = line_start(text, a);
    let end = line_end(text, a);
    let out = format!("{}{}", prefix(0), &text[start..end]);
    let caret = a + prefix(0).len();
    replace(start, end, out, (caret, caret))
}

fn heading(text: &str, caret: usize, level: usize) -> Edit {
    let start = line_start(text, caret);
    let end = line_end(text, caret);
    let line = &text[start..end];
    let hashes = line.len() - line.trim_start_matches('#').len();
    let rest = &line[hashes..];
    let existing = (1..=6).contains(&hashes) && rest.starts_with(char::is_whitespace);
    let prefix = format!("{} ", "#".repeat(level));
    let out = if existing {
        let content = rest.trim_start().trim_end();
        if hashes == level {
            content.to_string()
        } else {
            format!("{prefix}{content}")
        }
    } else {
        format!("{prefix}{}", line.trim_end_matches('\r'))
    };
    let mut column = (caret - start).min(out.len());
    while !out.is_char_boundary(column) {
        column -= 1;
    }
    replace(start, end, out, (start + column, start + column))
}

/// La modifica che `snippet` fa su `text` con la selezione `sel` (byte).
pub(crate) fn edit(snippet: &Snippet, text: &str, sel: (usize, usize)) -> Option<Edit> {
    let sel = (sel.0.min(sel.1), sel.0.max(sel.1));
    let (a, b) = sel;
    let selected = &text[a..b];
    Some(match snippet {
        Snippet::Section(index) => {
            let command = SECTIONS.get(*index)?.1;
            around(text, sel, &format!("{command}{{"), "}")
        }
        Snippet::FontSize(index) => {
            let command = FONT_SIZES.get(*index)?.1;
            around(text, sel, &format!("{{{command} "), "}")
        }
        Snippet::InlineMath => around(text, sel, "$", "$"),
        Snippet::Footnote => around(text, sel, "\\footnote{", "}"),
        Snippet::Underline => around(text, sel, "<u>", "</u>"),
        Snippet::Code => around(text, sel, "`", "`"),
        Snippet::Align(side) => around(text, sel, &format!("<div align=\"{side}\">"), "</div>"),
        Snippet::DisplayMath => {
            if selected.is_empty() {
                put(sel, "\\[\n    \n\\]".into(), 7)
            } else {
                let out = format!("\\[\n    {selected}\n\\]");
                let len = out.len();
                put(sel, out, len)
            }
        }
        Snippet::Env(name) => {
            let open = format!("\\begin{{{name}}}\n");
            let close = format!("\n\\end{{{name}}}");
            if selected.is_empty() {
                let caret = open.len() + 4;
                put(sel, format!("{open}    {close}"), caret)
            } else {
                let body = selected
                    .split('\n')
                    .map(|line| format!("    {line}"))
                    .collect::<Vec<_>>()
                    .join("\n");
                let out = format!("{open}{body}{close}");
                let len = out.len();
                put(sel, out, len)
            }
        }
        Snippet::CodeBlock => {
            if selected.is_empty() {
                put(sel, "```\n\n```".into(), 4)
            } else {
                let out = format!("```\n{selected}\n```");
                let len = out.len();
                put(sel, out, len)
            }
        }
        Snippet::Label(key) => raw(sel, format!("\\label{{{}}}", key.trim())),
        Snippet::Ref(key) => raw(sel, format!("\\ref{{{}}}", key.trim())),
        Snippet::NociteAll => raw(sel, "\\nocite{*}".into()),
        Snippet::Bibliography(name) => {
            let name = name.trim();
            if name.is_empty() {
                return None;
            }
            raw(sel, format!("\\bibliography{{{name}}}"))
        }
        Snippet::BibStyle(style) => {
            let style = style.trim();
            if style.is_empty() {
                return None;
            }
            raw(sel, format!("\\bibliographystyle{{{style}}}"))
        }
        Snippet::Cite(command, key) => {
            let key = key.trim();
            if key.is_empty() {
                return None;
            }
            let option = if selected.is_empty() {
                String::new()
            } else {
                format!("[{selected}]")
            };
            let out = format!("{command}{option}{{{key}}}");
            let len = out.len();
            put(sel, out, len)
        }
        Snippet::Heading(level) => heading(text, b, usize::from(*level)),
        Snippet::Quote => prefix_lines(text, sel, |_| "> ".into()),
        Snippet::BulletList => prefix_lines(text, sel, |_| "- ".into()),
        Snippet::TaskList => prefix_lines(text, sel, |_| "- [ ] ".into()),
        Snippet::OrderedList => prefix_lines(text, sel, |i| format!("{}. ", i + 1)),
        Snippet::Rule => {
            let start = line_start(text, b);
            let end = line_end(text, b);
            if text[start..end].trim().is_empty() {
                let caret = start + 5;
                replace(start, end, "\n---\n".into(), (caret, caret))
            } else {
                let caret = end + 6;
                replace(end, end, "\n\n---\n".into(), (caret, caret))
            }
        }
        Snippet::Link { url, label } => {
            let url = url.trim();
            if url.is_empty() {
                return None;
            }
            let label = if selected.is_empty() { label } else { selected };
            let out = format!("[{label}]({url})");
            let len = out.len();
            put(sel, out, len)
        }
        Snippet::Mermaid(index) => {
            let template = MERMAID.get(*index)?.1;
            put(sel, template.to_string(), 0)
        }
        Snippet::Block(code) => {
            if selected.is_empty() {
                let start = line_start(text, a);
                let filled = !text[start..line_end(text, a)].trim().is_empty();
                let newline = if filled { "\n" } else { "" };
                put(sel, format!("{newline}{code}"), 0)
            } else {
                let len = code.len();
                put(sel, code.clone(), len)
            }
        }
        Snippet::Inline(code) => {
            let first = code.split('\n').next().map_or(0, str::len);
            put(sel, code.clone(), first)
        }
    })
}

// ── Tabelle ──────────────────────────────────────────────────────────────

const TABULAR: &[&str] = &[
    "tabular",
    "tabular*",
    "tabularx",
    "tabulary",
    "array",
    "longtable",
    "supertabular",
    "xltabular",
    "tblr",
    "longtblr",
    "talltblr",
];

/// Le righe della tabella che cambiano: `[first, last]` sostituite da `lines`,
/// cursore alla riga (relativa a `first`) e colonna indicate.
struct Rows {
    first: usize,
    last: usize,
    lines: Vec<String>,
    caret: (usize, usize),
}

fn md_row(line: &str) -> bool {
    let line = line.trim();
    line.len() > 1 && line.starts_with('|') && line.ends_with('|')
}

fn md_separator(line: &str) -> bool {
    md_row(line) && line.trim().chars().all(|c| "-:| ".contains(c))
}

fn md_cells(line: &str) -> Vec<String> {
    let line = line.trim();
    line[1..line.len() - 1]
        .split('|')
        .map(str::to_string)
        .collect()
}

fn md_join(cells: &[String]) -> String {
    format!("|{}|", cells.join("|"))
}

fn md_table(lines: &[&str], row: usize, column: usize, op: TableOp) -> Option<Rows> {
    if !md_row(lines[row]) {
        return None;
    }
    let mut start = row;
    while start > 0 && md_row(lines[start - 1]) {
        start -= 1;
    }
    let mut end = row;
    while end + 1 < lines.len() && md_row(lines[end + 1]) {
        end += 1;
    }
    let columns = md_cells(lines[start]).len();
    let separator = (start..=end).find(|&r| md_separator(lines[r]));
    let cursor = lines[row][..column]
        .matches('|')
        .count()
        .saturating_sub(1)
        .min(columns - 1);
    let new_row = md_join(&vec!["   ".to_string(); columns]);
    let mut out: Vec<String> = lines[start..=end].iter().map(|l| l.to_string()).collect();
    let here = row - start;
    let caret = match op {
        TableOp::RowBelow => {
            out.insert(here + 1, new_row);
            (here + 1, 2)
        }
        TableOp::RowAbove => {
            // Mai sopra l'intestazione né tra questa e il separatore.
            let at = match separator {
                Some(separator) if row <= separator => separator - start + 1,
                _ => here,
            };
            out.insert(at, new_row);
            (at, 2)
        }
        TableOp::ColumnLeft | TableOp::ColumnRight => {
            let at = cursor + usize::from(op == TableOp::ColumnRight);
            for (i, line) in out.iter_mut().enumerate() {
                let mut cells = md_cells(line);
                let cell = if Some(start + i) == separator {
                    "---"
                } else {
                    "   "
                };
                cells.insert(at.min(cells.len()), cell.to_string());
                *line = md_join(&cells);
            }
            (here, column)
        }
        TableOp::DeleteRow => {
            if row == start || Some(row) == separator {
                return None;
            }
            out.remove(here);
            (here - 1, usize::MAX)
        }
        TableOp::DeleteColumn => {
            if columns <= 1 {
                return None;
            }
            for line in &mut out {
                let mut cells = md_cells(line);
                if cursor < cells.len() {
                    cells.remove(cursor);
                }
                *line = md_join(&cells);
            }
            (here, column)
        }
    };
    Some(Rows {
        first: start,
        last: end,
        lines: out,
        caret,
    })
}

/// Ambiente tabellare aperto (`begin`) o chiuso in `line`.
fn tabular<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
    let marker = format!("\\{keyword}{{");
    line.match_indices(&marker).find_map(|(at, _)| {
        let rest = &line[at + marker.len()..];
        let name = &rest[..rest.find('}')?];
        TABULAR.contains(&name).then_some(name)
    })
}

/// Indice dopo la `}` che chiude il gruppo aperto in `start`.
fn group_end(text: &str, start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    if bytes.get(start) != Some(&b'{') {
        return None;
    }
    let mut depth = 0usize;
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 1,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

const COLUMN_CHARS: &str = "lcrpLCRX";

/// Posizione della specifica delle colonne nella riga `\begin`.
fn column_spec(line: &str, env: &str) -> Option<(usize, usize)> {
    if matches!(env, "tblr" | "longtblr" | "talltblr") {
        let mut start = line.find("colspec")? + "colspec".len();
        start += line[start..].find('=')? + 1;
        start += line[start..].len() - line[start..].trim_start().len();
        return Some((start + 1, group_end(line, start)? - 1));
    }
    let mut found = None;
    let mut i = 0;
    while let Some(offset) = line[i..].find('{') {
        let open = i + offset;
        let Some(end) = group_end(line, open) else {
            break;
        };
        if line[open + 1..end - 1]
            .chars()
            .any(|c| COLUMN_CHARS.contains(c))
        {
            found = Some((open + 1, end - 1));
        }
        i = end;
    }
    found
}

/// Indici (byte) delle lettere di colonna, saltando gli argomenti.
fn column_positions(spec: &str) -> Vec<usize> {
    spec.char_indices()
        .filter(|&(_, c)| COLUMN_CHARS.contains(c))
        .map(|(i, _)| i)
        .collect()
}

/// Fine del token di colonna, `p{…}` e `X[…]` compresi.
fn column_token_end(spec: &str, index: usize) -> usize {
    let bytes = spec.as_bytes();
    let mut end = index + 1;
    if matches!(bytes[index], b'p' | b'm' | b'b') && bytes.get(end) == Some(&b'{') {
        end = group_end(spec, end).unwrap_or(end);
    }
    if bytes.get(end) == Some(&b'[')
        && let Some(close) = spec[end..].find(']')
    {
        end += close + 1;
    }
    end
}

/// Primo `\\` fuori dalle graffe.
fn row_terminator(line: &str) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut depth = 0usize;
    let mut i = 0;
    while i + 1 < bytes.len() {
        match bytes[i] {
            b'\\' => {
                if bytes[i + 1] == b'\\' && depth == 0 {
                    return Some(i);
                }
                i += 2;
                continue;
            }
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        i += 1;
    }
    None
}

fn split_cells(content: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut previous = 0;
    for at in oxi_latex::tabular::separator_positions(content) {
        cells.push(content[previous..at].to_string());
        previous = at + 1;
    }
    cells.push(content[previous..].to_string());
    cells
}

fn is_rule(line: &str) -> bool {
    [
        "\\hline",
        "\\toprule",
        "\\midrule",
        "\\bottomrule",
        "\\cline",
    ]
    .iter()
    .any(|rule| line.starts_with(rule))
}

/// Applica `change` alle celle di ogni riga di dati tra `\begin` e `\end`.
fn each_data_row(lines: &mut [String], change: impl Fn(&mut Vec<String>)) {
    let inner = lines.len().saturating_sub(1);
    for line in lines.iter_mut().take(inner).skip(1) {
        let trimmed = line.trim();
        if trimmed.is_empty() || is_rule(trimmed) {
            continue;
        }
        let at = row_terminator(line).unwrap_or(line.len());
        let (content, suffix) = line.split_at(at);
        let mut cells = split_cells(content);
        change(&mut cells);
        *line = format!("{}{suffix}", cells.join("&"));
    }
}

fn latex_table(lines: &[&str], row: usize, column: usize, op: TableOp) -> Option<Rows> {
    let mut found = None;
    for r in (row.saturating_sub(300)..=row).rev() {
        if let Some(env) = tabular(lines[r], "begin") {
            found = Some((r, env));
            break;
        }
        if r < row && tabular(lines[r], "end").is_some() {
            return None;
        }
    }
    let (start, env) = found?;
    let end = (row..lines.len().min(row + 300)).find(|&r| tabular(lines[r], "end").is_some())?;
    let span = column_spec(lines[start], env);
    let spec = span.map_or("", |(a, b)| &lines[start][a..b]);
    let columns = if spec.is_empty() {
        let line = lines[row];
        let content = &line[..row_terminator(line).unwrap_or(line.len())];
        split_cells(content).len().max(1)
    } else {
        oxi_latex::tabular::count_tabular_cols(spec)
    };
    let cursor = oxi_latex::tabular::separator_positions(&lines[row][..column])
        .len()
        .min(columns.saturating_sub(1));
    let mut out: Vec<String> = lines[start..=end].iter().map(|l| l.to_string()).collect();
    let here = row - start;
    let caret = match op {
        TableOp::RowAbove | TableOp::RowBelow => {
            let new_row = format!("{} \\\\", vec![""; columns].join(" & "));
            let at = if op == TableOp::RowBelow {
                (row..end.min(row + 5))
                    .find(|&r| row_terminator(lines[r]).is_some())
                    .unwrap_or(row)
                    - start
                    + 1
            } else {
                here
            };
            out.insert(at, new_row);
            (at, 0)
        }
        TableOp::ColumnLeft | TableOp::ColumnRight => {
            let at = cursor + usize::from(op == TableOp::ColumnRight);
            if let Some((a, b)) = span {
                let spec = &lines[start][a..b];
                let index = column_positions(spec).get(at).copied();
                let mut spec = spec.to_string();
                spec.insert(index.unwrap_or(spec.len()), 'c');
                out[0] = format!("{}{spec}{}", &lines[start][..a], &lines[start][b..]);
            }
            each_data_row(&mut out, |cells| {
                cells.insert(at.min(cells.len()), " ".to_string());
            });
            (here, column)
        }
        TableOp::DeleteRow => {
            if row == start || row == end {
                return None;
            }
            out.remove(here);
            (here - 1, usize::MAX)
        }
        TableOp::DeleteColumn => {
            if columns <= 1 {
                return None;
            }
            if let Some((a, b)) = span {
                let spec = &lines[start][a..b];
                if let Some(&index) = column_positions(spec).get(cursor) {
                    let mut new = spec.to_string();
                    new.replace_range(index..column_token_end(spec, index), "");
                    // Via anche il filetto verticale adiacente.
                    if new[index..].starts_with('|') {
                        new.remove(index);
                    } else if new[..index].ends_with('|') {
                        new.remove(index - 1);
                    }
                    out[0] = format!("{}{new}{}", &lines[start][..a], &lines[start][b..]);
                }
            }
            each_data_row(&mut out, |cells| {
                if cursor < cells.len() {
                    cells.remove(cursor);
                }
            });
            (here, column)
        }
    };
    Some(Rows {
        first: start,
        last: end,
        lines: out,
        caret,
    })
}

/// Modifica strutturale della tabella (Markdown o LaTeX) sotto il cursore.
pub(crate) fn table_edit(text: &str, cursor: usize, op: TableOp) -> Option<Edit> {
    let lines: Vec<&str> = text.split('\n').collect();
    let row = text[..cursor].matches('\n').count();
    let column = cursor - line_start(text, cursor);
    let rows =
        md_table(&lines, row, column, op).or_else(|| latex_table(&lines, row, column, op))?;
    let offset = |line: usize| lines[..line].iter().map(|l| l.len() + 1).sum::<usize>();
    let start = offset(rows.first);
    let end = offset(rows.last) + lines[rows.last].len();
    let out = rows.lines.join("\n");
    let line = &rows.lines[rows.caret.0];
    let mut column = rows.caret.1.min(line.len());
    while !line.is_char_boundary(column) {
        column -= 1;
    }
    let at = start
        + rows.lines[..rows.caret.0]
            .iter()
            .map(|l| l.len() + 1)
            .sum::<usize>()
        + column;
    Some(replace(start, end, out, (at, at)))
}

/// Tabella Markdown `rows` × `cols` (intestazione compresa).
pub(crate) fn markdown_table(rows: usize, cols: usize) -> String {
    let headers: Vec<String> = (1..=cols).map(|c| format!("Col {c}")).collect();
    let fill = |f: &str| {
        let cells: Vec<String> = headers.iter().map(|h| f.repeat(h.len())).collect();
        format!("| {} |", cells.join(" | "))
    };
    let mut out = vec![format!("| {} |", headers.join(" | ")), fill("-")];
    out.extend(std::iter::repeat_n(fill(" "), rows.saturating_sub(1)));
    out.join("\n")
}

/// Aggiunge `\usepackage{package}` al preambolo, nella stessa modifica.
pub(crate) fn with_package(text: &str, edit: Edit, package: &str) -> Edit {
    static USE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"\\usepackage\s*(?:\[[^\]]*\]\s*)?\{([^}]+)\}").expect("regex")
    });
    static DOCUMENT: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\\begin\s*\{document\}").expect("regex"));
    if USE
        .captures_iter(text)
        .any(|c| c[1].split(',').any(|name| name.trim() == package))
    {
        return edit;
    }
    let (at, payload) = if let Some(last) = USE.find_iter(text).last() {
        (last.end(), format!("\n\\usepackage{{{package}}}"))
    } else if let Some(begin) = DOCUMENT.find(text) {
        (begin.start(), format!("\\usepackage{{{package}}}\n"))
    } else {
        return edit;
    };
    if at > edit.start {
        return edit;
    }
    let shift = payload.len();
    Edit {
        start: at,
        end: edit.end,
        text: format!("{payload}{}{}", &text[at..edit.start], edit.text),
        selection: (edit.selection.0 + shift, edit.selection.1 + shift),
    }
}

/// Errori dei blocchi Mermaid; vuoto se sono tutti validi. Il secondo valore
/// è il numero di blocchi.
pub(crate) fn validate_mermaid(text: &str) -> (Vec<String>, usize) {
    static BLOCK: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?ims)^\s*```+\s*mermaid\s*$(.*?)^\s*```+\s*$").expect("regex")
    });
    let known: Vec<String> = MERMAID
        .iter()
        .filter_map(|(_, template)| template.lines().nth(1)?.split_whitespace().next())
        .map(str::to_lowercase)
        .collect();
    let mut errors = Vec::new();
    let mut count = 0;
    for block in BLOCK.captures_iter(text) {
        count += 1;
        let first = block[1]
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty() && !line.starts_with("%%"));
        let Some(first) = first else {
            errors.push(format!("Blocco Mermaid {count}: contenuto vuoto"));
            continue;
        };
        let lower = first.to_lowercase();
        let word = lower.split_whitespace().next().unwrap_or_default();
        let other = ["mindmap", "pie", "gitgraph", "timeline", "journey"];
        if !known.iter().any(|k| k == word) && !other.iter().any(|o| lower.starts_with(o)) {
            errors.push(format!(
                "Blocco Mermaid {count}: tipo di diagramma non riconosciuto ({word})"
            ));
        }
    }
    if text.to_lowercase().matches("```mermaid").count() != count {
        errors.push("È presente almeno un blocco Mermaid non chiuso".to_string());
    }
    (errors, count)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `‸` è il cursore, `«…»` la selezione.
    fn parse(marked: &str) -> (String, (usize, usize)) {
        if let Some(at) = marked.find('‸') {
            return (marked.replacen('‸', "", 1), (at, at));
        }
        let a = marked.find('«').expect("cursore o selezione");
        let rest = marked.replacen('«', "", 1);
        let b = rest.find('»').expect("fine selezione");
        (rest.replacen('»', "", 1), (a, b))
    }

    fn show(text: &str, edit: Edit) -> String {
        let mut out = format!("{}{}{}", &text[..edit.start], edit.text, &text[edit.end..]);
        let (a, b) = edit.selection;
        if a == b {
            out.insert(a, '‸');
        } else {
            out.insert(b, '»');
            out.insert(a, '«');
        }
        out
    }

    fn check(snippet: Snippet, before: &str, after: &str) {
        let (text, sel) = parse(before);
        let edit = edit(&snippet, &text, sel).unwrap_or_else(|| panic!("{snippet:?}: nessuna"));
        assert_eq!(show(&text, edit), after, "{snippet:?} su {before:?}");
    }

    #[test]
    fn latex_commands_wrap_the_selection_or_leave_the_caret_inside() {
        assert_eq!(SECTIONS.len(), 14);
        assert_eq!(SECTIONS[DEFAULT_SECTION].1, "\\section");
        assert_eq!(FONT_SIZES.len(), 10);
        assert_eq!(FONT_SIZES[DEFAULT_SIZE].1, "\\normalsize");
        check(Snippet::Section(2), "«Intro»", "\\section{Intro}‸");
        check(Snippet::Section(2), "a ‸", "a \\section{‸}");
        check(Snippet::Section(9), "‸", "\\section*{‸}");
        check(Snippet::FontSize(5), "«x»", "{\\large x}‸");
        check(Snippet::FontSize(5), "‸", "{\\large ‸}");
        check(Snippet::InlineMath, "«x»", "$x$‸");
        check(Snippet::InlineMath, "‸", "$‸$");
        check(Snippet::DisplayMath, "‸", "\\[\n    ‸\n\\]");
        check(Snippet::Footnote, "‸", "\\footnote{‸}");
        check(Snippet::Footnote, "«n»", "\\footnote{n}‸");
    }

    #[test]
    fn latex_environments_indent_the_selection() {
        check(
            Snippet::Env("center".into()),
            "«a\nb»",
            "\\begin{center}\n    a\n    b\n\\end{center}‸",
        );
        check(
            Snippet::Env("align".into()),
            "‸",
            "\\begin{align}\n    ‸\n\\end{align}",
        );
    }

    #[test]
    fn latex_references_use_the_asked_key() {
        check(Snippet::Label("a:b".into()), "‸", "\\label{a:b}‸");
        check(Snippet::Ref("x".into()), "‸", "\\ref{x}‸");
        check(Snippet::Cite("\\citep", "k".into()), "‸", "\\citep{k}‸");
        check(
            Snippet::Cite("\\cite", "k".into()),
            "«p. 3»",
            "\\cite[p. 3]{k}‸",
        );
        check(Snippet::NociteAll, "‸", "\\nocite{*}‸");
        check(
            Snippet::Bibliography("refs".into()),
            "‸",
            "\\bibliography{refs}‸",
        );
        check(
            Snippet::BibStyle("alpha".into()),
            "‸",
            "\\bibliographystyle{alpha}‸",
        );
    }

    #[test]
    fn markdown_heading_toggles_the_level_of_the_line() {
        // La colonna del cursore resta quella di prima, come upstream.
        check(Snippet::Heading(2), "Ti‸tolo\nx", "##‸ Titolo\nx");
        check(Snippet::Heading(2), "## Ti‸tolo", "Titol‸o");
        check(Snippet::Heading(1), "### Ti‸tolo", "# Tito‸lo");
    }

    #[test]
    fn markdown_lists_prefix_every_selected_line() {
        check(Snippet::BulletList, "«a\nb»", "- a\n- b‸");
        check(Snippet::OrderedList, "«a\nb»", "1. a\n2. b‸");
        check(Snippet::TaskList, "a‸", "- [ ] a‸");
        check(Snippet::Quote, "a‸b", "> a‸b");
        check(Snippet::OrderedList, "a‸", "1. a‸");
    }

    #[test]
    fn markdown_inline_and_blocks() {
        check(Snippet::Underline, "«a»", "<u>a</u>‸");
        check(Snippet::Code, "‸", "`‸`");
        check(Snippet::CodeBlock, "‸", "```\n‸\n```");
        check(Snippet::CodeBlock, "«x»", "```\nx\n```‸");
        check(
            Snippet::Align("center"),
            "‸",
            "<div align=\"center\">‸</div>",
        );
        check(
            Snippet::Align("left"),
            "«a»",
            "<div align=\"left\">a</div>‸",
        );
        // La linea orizzontale non cancella il testo della riga corrente
        // (upstream lo sostituisce: scostamento voluto).
        check(Snippet::Rule, "‸", "\n---\n‸");
        check(Snippet::Rule, "te‸sto\nx", "testo\n\n---\n‸\nx");
    }

    #[test]
    fn markdown_link_and_table() {
        let link = Snippet::Link {
            url: "https://a.it".into(),
            label: "qui".into(),
        };
        check(link.clone(), "‸", "[qui](https://a.it)‸");
        check(link, "«là»", "[là](https://a.it)‸");
        assert_eq!(
            markdown_table(3, 2),
            "| Col 1 | Col 2 |\n| ----- | ----- |\n|       |       |\n|       |       |"
        );
        // Come `_insert_code`: il cursore resta dov'era.
        check(Snippet::Block("T".into()), "abc‸", "abc‸\nT");
        check(Snippet::Block("T".into()), "‸", "‸T");
    }

    #[test]
    fn mermaid_templates_and_validation() {
        assert_eq!(MERMAID.len(), 6);
        assert!(MERMAID[0].1.starts_with("```mermaid\nflowchart TD"));
        check(Snippet::Mermaid(2), "‸", &format!("‸{}", MERMAID[2].1));
        let good = MERMAID.iter().map(|m| m.1).collect::<Vec<_>>().join("\n\n");
        assert_eq!(validate_mermaid(&good), (Vec::new(), 6));
        let (errors, _) = validate_mermaid("```mermaid\nbanana\n```");
        assert_eq!(errors.len(), 1, "{errors:?}");
        let (errors, _) = validate_mermaid("```mermaid\nflowchart TD");
        assert_eq!(errors.len(), 1, "{errors:?}");
    }

    fn table(before: &str, op: TableOp) -> Option<String> {
        let (text, sel) = parse(before);
        table_edit(&text, sel.0, op).map(|edit| show(&text, edit))
    }

    #[test]
    fn markdown_table_rows_and_columns() {
        let md = "| a | b |\n|---|---|\n| 1‸ | 2 |";
        assert_eq!(
            table(md, TableOp::RowBelow).unwrap(),
            "| a | b |\n|---|---|\n| 1 | 2 |\n| ‸  |   |"
        );
        assert_eq!(
            table(md, TableOp::ColumnRight).unwrap().replace('‸', ""),
            "| a |   | b |\n|---|---|---|\n| 1 |   | 2 |"
        );
        assert_eq!(
            table(md, TableOp::DeleteColumn).unwrap().replace('‸', ""),
            "| b |\n|---|\n| 2 |"
        );
        assert_eq!(
            table(md, TableOp::DeleteRow).unwrap().replace('‸', ""),
            "| a | b |\n|---|---|"
        );
        // Intestazione e separatore non si cancellano.
        assert_eq!(table("| a‸ |\n|---|", TableOp::DeleteRow), None);
        assert_eq!(table("testo‸", TableOp::RowBelow), None);
    }

    #[test]
    fn latex_table_rows_and_columns_update_the_spec() {
        let tex = "\\begin{tabular}{|l|c|}\n\\hline\na‸ & b \\\\\n\\hline\n\\end{tabular}";
        assert_eq!(
            table(tex, TableOp::RowBelow).unwrap().replace('‸', ""),
            "\\begin{tabular}{|l|c|}\n\\hline\na & b \\\\\n &  \\\\\n\\hline\n\\end{tabular}"
        );
        assert_eq!(
            table(tex, TableOp::ColumnRight).unwrap().replace('‸', ""),
            "\\begin{tabular}{|l|cc|}\n\\hline\na & & b \\\\\n\\hline\n\\end{tabular}"
        );
        assert_eq!(
            table(tex, TableOp::DeleteColumn).unwrap().replace('‸', ""),
            "\\begin{tabular}{|c|}\n\\hline\n b \\\\\n\\hline\n\\end{tabular}"
        );
    }

    #[test]
    fn a_missing_package_is_added_to_the_preamble_in_the_same_edit() {
        let (text, sel) = parse("\\documentclass{a}\n\\usepackage{b}\n\\begin{document}\n‸");
        let added = with_package(
            &text,
            edit(&Snippet::Inline("IMG".into()), &text, sel).unwrap(),
            "graphicx",
        );
        assert_eq!(
            show(&text, added),
            "\\documentclass{a}\n\\usepackage{b}\n\\usepackage{graphicx}\n\\begin{document}\nIMG‸"
        );
        let (text, sel) = parse("\\usepackage[x]{graphicx}\n‸");
        let plain = edit(&Snippet::Inline("IMG".into()), &text, sel).unwrap();
        assert_eq!(with_package(&text, plain.clone(), "graphicx"), plain);
    }
}
