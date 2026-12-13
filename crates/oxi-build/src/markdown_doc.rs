//! Conversione Markdown → DOCX, ODT e LaTeX in Rust puro.
//!
//! È il ripiego di «Esporta come…» quando `pandoc` non è installato:
//! NotePadPQ ricade su `markdown` + `htmldocx`, qui il documento viene
//! costruito direttamente dall'AST di `pulldown-cmark`. Copre titoli,
//! paragrafi, enfasi, codice, citazioni, elenchi annidati, tabelle e
//! righe orizzontali, cioè la struttura che l'esportazione deve
//! conservare.

use std::fs::File;
use std::io::Write;
use std::path::Path;

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

/// Porzione di testo con la formattazione inline.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
}

impl Run {
    fn flags(&self) -> (bool, bool, bool, bool) {
        (self.bold, self.italic, self.strike, self.code)
    }
}

/// Blocco del documento intermedio.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading {
        level: u8,
        runs: Vec<Run>,
    },
    Paragraph(Vec<Run>),
    Quote(Vec<Block>),
    Code {
        language: Option<String>,
        text: String,
    },
    List {
        ordered: bool,
        start: u64,
        items: Vec<Vec<Block>>,
    },
    Table {
        header: Vec<Vec<Run>>,
        rows: Vec<Vec<Vec<Run>>>,
    },
    Image {
        url: String,
        alt: String,
    },
    Rule,
}

#[derive(Debug, Default)]
struct Style {
    emphasis: usize,
    strong: usize,
    strike: usize,
}

impl Style {
    fn run(&self, text: impl Into<String>) -> Run {
        Run {
            text: text.into(),
            bold: self.strong > 0,
            italic: self.emphasis > 0,
            strike: self.strike > 0,
            code: false,
        }
    }
}

fn push_run(runs: &mut Vec<Run>, run: Run) {
    if run.text.is_empty() {
        return;
    }
    if let Some(last) = runs.last_mut()
        && last.flags() == run.flags()
    {
        last.text.push_str(&run.text);
    } else {
        runs.push(run);
    }
}

enum Container {
    Doc(Vec<Block>),
    Paragraph {
        runs: Vec<Run>,
        image: Option<(String, String)>,
    },
    Heading {
        level: u8,
        runs: Vec<Run>,
    },
    Quote(Vec<Block>),
    Code {
        language: Option<String>,
        text: String,
    },
    List {
        ordered: bool,
        start: u64,
        items: Vec<Vec<Block>>,
    },
    Item {
        blocks: Vec<Block>,
        pending: Vec<Run>,
    },
    Table {
        header: Vec<Vec<Run>>,
        rows: Vec<Vec<Vec<Run>>>,
        in_head: bool,
    },
    Row(Vec<Vec<Run>>),
    Cell(Vec<Run>),
}

fn push_block(stack: &mut [Container], block: Block) {
    match stack.last_mut() {
        Some(Container::Doc(blocks) | Container::Quote(blocks)) => blocks.push(block),
        Some(Container::Item { blocks, .. }) => blocks.push(block),
        _ => {}
    }
}

fn inline_runs(container: &mut Container) -> Option<&mut Vec<Run>> {
    match container {
        Container::Paragraph { runs, .. } | Container::Cell(runs) => Some(runs),
        Container::Heading { runs, .. } => Some(runs),
        _ => None,
    }
}

/// Aggiunge testo inline al contenitore più interno che lo accetta.
fn push_text(stack: &mut [Container], style: &Style, text: &str) {
    if text.is_empty() {
        return;
    }
    if let Some(Container::Code { text: code, .. }) = stack.last_mut() {
        code.push_str(text);
        return;
    }
    for container in stack.iter_mut().rev() {
        if let Some(runs) = inline_runs(container) {
            push_run(runs, style.run(text));
            return;
        }
        if let Container::Item { pending, .. } = container {
            push_run(pending, style.run(text));
            return;
        }
    }
}

fn option_len(runs: &[Run]) -> usize {
    runs.iter().map(|run| run.text.chars().count()).sum()
}

/// Rimuove da `runs` il testo dalla posizione (in caratteri) in poi e lo
/// restituisce. I run sono fusi per stile: la posizione va spezzata anche
/// dentro un run, non solo tra run.
fn take_tail(runs: &mut Vec<Run>, chars: usize) -> String {
    let mut remaining = chars;
    let mut index = 0;
    while index < runs.len() {
        let length = runs[index].text.chars().count();
        if remaining <= length {
            break;
        }
        remaining -= length;
        index += 1;
    }
    if index >= runs.len() {
        return String::new();
    }
    let first = &runs[index].text;
    let byte = first
        .char_indices()
        .nth(remaining)
        .map_or(first.len(), |(at, _)| at);
    let mut tail = String::new();
    tail.push_str(&first[byte..]);
    for run in &runs[index + 1..] {
        tail.push_str(&run.text);
    }
    runs[index].text.truncate(byte);
    if runs[index].text.is_empty() {
        runs.remove(index);
    } else {
        runs.truncate(index + 1);
    }
    tail
}

fn runs_text(runs: &[Run]) -> String {
    runs.iter().map(|run| run.text.as_str()).collect()
}

fn heading_level(level: pulldown_cmark::HeadingLevel) -> u8 {
    match level {
        pulldown_cmark::HeadingLevel::H1 => 1,
        pulldown_cmark::HeadingLevel::H2 => 2,
        pulldown_cmark::HeadingLevel::H3 => 3,
        pulldown_cmark::HeadingLevel::H4 => 4,
        pulldown_cmark::HeadingLevel::H5 => 5,
        pulldown_cmark::HeadingLevel::H6 => 6,
    }
}

fn parser_options() -> Options {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_FOOTNOTES);
    options
}

/// Analizza il Markdown in blocchi indipendenti dal formato di uscita.
#[must_use]
pub fn parse(markdown: &str) -> Vec<Block> {
    let mut stack = vec![Container::Doc(Vec::new())];
    let mut style = Style::default();
    let mut links: Vec<(String, usize)> = Vec::new();
    let mut images: Vec<(String, usize)> = Vec::new();

    for event in Parser::new_ext(markdown, parser_options()) {
        match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => stack.push(Container::Paragraph {
                    runs: Vec::new(),
                    image: None,
                }),
                Tag::Heading { level, .. } => stack.push(Container::Heading {
                    level: heading_level(level),
                    runs: Vec::new(),
                }),
                Tag::BlockQuote(_) => stack.push(Container::Quote(Vec::new())),
                Tag::CodeBlock(kind) => {
                    let language = match kind {
                        CodeBlockKind::Fenced(language) if !language.trim().is_empty() => {
                            Some(language.trim().to_string())
                        }
                        _ => None,
                    };
                    stack.push(Container::Code {
                        language,
                        text: String::new(),
                    });
                }
                Tag::List(start) => stack.push(Container::List {
                    ordered: start.is_some(),
                    start: start.unwrap_or(1),
                    items: Vec::new(),
                }),
                Tag::Item => stack.push(Container::Item {
                    blocks: Vec::new(),
                    pending: Vec::new(),
                }),
                Tag::Table(_) => stack.push(Container::Table {
                    header: Vec::new(),
                    rows: Vec::new(),
                    in_head: false,
                }),
                Tag::TableHead => {
                    // pulldown-cmark emette le celle di intestazione senza
                    // un TableRow intermedio: la testata è essa stessa riga.
                    if let Some(Container::Table { in_head, .. }) = stack.last_mut() {
                        *in_head = true;
                    }
                    stack.push(Container::Row(Vec::new()));
                }
                Tag::TableRow => stack.push(Container::Row(Vec::new())),
                Tag::TableCell => stack.push(Container::Cell(Vec::new())),
                Tag::Emphasis => style.emphasis += 1,
                Tag::Strong => style.strong += 1,
                Tag::Strikethrough => style.strike += 1,
                Tag::Link { dest_url, .. } => {
                    links.push((dest_url.to_string(), current_inline_len(&stack)));
                }
                Tag::Image { dest_url, .. } => {
                    images.push((dest_url.to_string(), current_inline_len(&stack)));
                }
                Tag::HtmlBlock | Tag::FootnoteDefinition(_) => {}
                Tag::DefinitionList
                | Tag::DefinitionListTitle
                | Tag::DefinitionListDefinition
                | Tag::MetadataBlock(_) => {}
                Tag::Superscript | Tag::Subscript => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Paragraph => {
                    if let Some(Container::Paragraph { runs, image }) = stack.pop() {
                        if let Some((url, alt)) = image {
                            push_block(&mut stack, Block::Image { url, alt });
                        } else if !runs_text(&runs).trim().is_empty() {
                            push_block(&mut stack, Block::Paragraph(runs));
                        }
                    }
                }
                TagEnd::Heading(_) => {
                    if let Some(Container::Heading { level, runs }) = stack.pop()
                        && !runs_text(&runs).trim().is_empty()
                    {
                        push_block(&mut stack, Block::Heading { level, runs });
                    }
                }
                TagEnd::BlockQuote(_) => {
                    if let Some(Container::Quote(blocks)) = stack.pop()
                        && !blocks.is_empty()
                    {
                        push_block(&mut stack, Block::Quote(blocks));
                    }
                }
                TagEnd::CodeBlock => {
                    if let Some(Container::Code { language, text }) = stack.pop() {
                        let text = text.trim_end_matches('\n').to_string();
                        push_block(&mut stack, Block::Code { language, text });
                    }
                }
                TagEnd::List(_) => {
                    if let Some(Container::List {
                        ordered,
                        start,
                        items,
                    }) = stack.pop()
                        && !items.is_empty()
                    {
                        push_block(
                            &mut stack,
                            Block::List {
                                ordered,
                                start,
                                items,
                            },
                        );
                    }
                }
                TagEnd::Item => {
                    if let Some(Container::Item {
                        mut blocks,
                        pending,
                    }) = stack.pop()
                    {
                        if !runs_text(&pending).trim().is_empty() {
                            blocks.insert(0, Block::Paragraph(pending));
                        }
                        if let Some(Container::List { items, .. }) = stack.last_mut() {
                            items.push(blocks);
                        }
                    }
                }
                TagEnd::Table => {
                    if let Some(Container::Table { header, rows, .. }) = stack.pop()
                        && (!header.is_empty() || !rows.is_empty())
                    {
                        push_block(&mut stack, Block::Table { header, rows });
                    }
                }
                TagEnd::TableHead => {
                    if let Some(Container::Row(cells)) = stack.pop()
                        && let Some(Container::Table {
                            header, in_head, ..
                        }) = stack.last_mut()
                    {
                        header.extend(cells);
                        *in_head = false;
                    }
                }
                TagEnd::TableRow => {
                    if let Some(Container::Row(cells)) = stack.pop()
                        && let Some(Container::Table {
                            header,
                            rows,
                            in_head,
                        }) = stack.last_mut()
                    {
                        if *in_head {
                            header.extend(cells);
                        } else {
                            rows.push(cells);
                        }
                    }
                }
                TagEnd::TableCell => {
                    if let Some(Container::Cell(runs)) = stack.pop()
                        && let Some(Container::Row(cells)) = stack.last_mut()
                    {
                        cells.push(runs);
                    }
                }
                TagEnd::Emphasis => style.emphasis = style.emphasis.saturating_sub(1),
                TagEnd::Strong => style.strong = style.strong.saturating_sub(1),
                TagEnd::Strikethrough => style.strike = style.strike.saturating_sub(1),
                TagEnd::Link => {
                    if let Some((url, start)) = links.pop() {
                        append_link(&mut stack, &style, &url, start);
                    }
                }
                TagEnd::Image => {
                    if let Some((url, start)) = images.pop() {
                        append_image(&mut stack, &url, start);
                    }
                }
                TagEnd::HtmlBlock | TagEnd::FootnoteDefinition => {}
                TagEnd::DefinitionList
                | TagEnd::DefinitionListTitle
                | TagEnd::DefinitionListDefinition => {}
                TagEnd::Superscript | TagEnd::Subscript | TagEnd::MetadataBlock(_) => {}
            },
            Event::Text(text) => push_text(&mut stack, &style, &text),
            Event::Code(code) => {
                let mut run = style.run(code.to_string());
                run.code = true;
                append_run(&mut stack, run);
            }
            Event::InlineMath(math) | Event::DisplayMath(math) => {
                append_run(&mut stack, style.run(format!("${math}$")));
            }
            Event::Html(html) | Event::InlineHtml(html) => {
                push_text(&mut stack, &style, &html);
            }
            Event::SoftBreak => push_text(&mut stack, &style, " "),
            Event::HardBreak => push_text(&mut stack, &style, "\n"),
            Event::Rule => push_block(&mut stack, Block::Rule),
            Event::TaskListMarker(checked) => {
                push_text(&mut stack, &style, if checked { "☑ " } else { "☐ " });
            }
            Event::FootnoteReference(label) => {
                push_text(&mut stack, &style, &format!("[^{label}]"));
            }
        }
    }
    match stack.pop() {
        Some(Container::Doc(blocks)) => blocks,
        _ => Vec::new(),
    }
}

fn current_inline_len(stack: &[Container]) -> usize {
    for container in stack.iter().rev() {
        if let Some(runs) = match container {
            Container::Paragraph { runs, .. } | Container::Cell(runs) => Some(runs),
            Container::Heading { runs, .. } => Some(runs),
            _ => None,
        } {
            return option_len(runs);
        }
        if let Container::Item { pending, .. } = container {
            return option_len(pending);
        }
    }
    0
}

fn append_run(stack: &mut [Container], run: Run) {
    for container in stack.iter_mut().rev() {
        if let Some(runs) = inline_runs(container) {
            push_run(runs, run);
            return;
        }
        if let Container::Item { pending, .. } = container {
            push_run(pending, run);
            return;
        }
    }
}

fn append_link(stack: &mut [Container], style: &Style, url: &str, start: usize) {
    if url.is_empty() || url.starts_with('#') {
        return;
    }
    for container in stack.iter_mut().rev() {
        if let Some(runs) = inline_runs(container) {
            let shown = take_tail(runs, start);
            if shown.trim() != url {
                push_run(runs, style.run(format!(" ({url})")));
            }
            return;
        }
        if let Container::Item { pending, .. } = container {
            let shown = take_tail(pending, start);
            if shown.trim() != url {
                push_run(pending, style.run(format!(" ({url})")));
            }
            return;
        }
    }
}

fn append_image(stack: &mut [Container], url: &str, start: usize) {
    for container in stack.iter_mut().rev() {
        match container {
            Container::Paragraph { runs, image } => {
                let alt = take_tail(runs, start).trim().to_string();
                let prefix_empty = runs_text(runs).trim().is_empty();
                if prefix_empty {
                    // Immagine da sola nel paragrafo: diventa un blocco,
                    // così il PDF può incorporarla invece dell'URL.
                    *image = Some((url.to_string(), alt));
                } else {
                    let label = if alt.is_empty() { url } else { &alt };
                    push_run(
                        runs,
                        Run {
                            text: format!("[immagine: {label}]"),
                            ..Run::default()
                        },
                    );
                }
                return;
            }
            Container::Cell(runs)
            | Container::Heading { runs, .. }
            | Container::Item { pending: runs, .. } => {
                let alt = take_tail(runs, start).trim().to_string();
                let label = if alt.is_empty() { url } else { &alt };
                push_run(
                    runs,
                    Run {
                        text: format!("[immagine: {label}]"),
                        ..Run::default()
                    },
                );
                return;
            }
            _ => {}
        }
    }
}

/// Titolo del documento ricavato dal primo heading (o "Documento").
fn document_title(blocks: &[Block]) -> String {
    for block in blocks {
        if let Block::Heading { runs, .. } = block {
            let title = runs_text(runs).trim().to_string();
            if !title.is_empty() {
                return title;
            }
        }
    }
    "Documento".to_string()
}

fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            ch if (ch as u32) < 0x20 && ch != '\n' && ch != '\t' => {}
            _ => out.push(ch),
        }
    }
    out
}

// ── DOCX ────────────────────────────────────────────────────────────────

struct DocxWriter {
    body: String,
    ordered_starts: Vec<u64>,
}

impl DocxWriter {
    fn new() -> Self {
        Self {
            body: String::new(),
            ordered_starts: Vec::new(),
        }
    }

    fn paragraph(&mut self, style: Option<&str>, runs: &[Run]) {
        self.body.push_str("<w:p>");
        if let Some(style) = style {
            self.body.push_str("<w:pPr><w:pStyle w:val=\"");
            self.body.push_str(style);
            self.body.push_str("\"/></w:pPr>");
        }
        self.runs(runs, false);
        self.body.push_str("</w:p>");
    }

    fn runs(&mut self, runs: &[Run], force_bold: bool) {
        for run in runs {
            self.run(run, force_bold);
        }
    }

    fn run(&mut self, run: &Run, force_bold: bool) {
        if run.text.is_empty() {
            return;
        }
        self.body.push_str("<w:r><w:rPr>");
        if run.bold || force_bold {
            self.body.push_str("<w:b/>");
        }
        if run.italic {
            self.body.push_str("<w:i/>");
        }
        if run.strike {
            self.body.push_str("<w:strike/>");
        }
        if run.code {
            self.body.push_str(
                "<w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\"/>\
                 <w:sz w:val=\"18\"/><w:szCs w:val=\"18\"/>",
            );
        }
        self.body.push_str("</w:rPr>");
        let mut first = true;
        for line in run.text.split('\n') {
            if !first {
                self.body.push_str("<w:br/>");
            }
            first = false;
            if !line.is_empty() {
                self.body.push_str("<w:t xml:space=\"preserve\">");
                self.body.push_str(&xml_escape(line));
                self.body.push_str("</w:t>");
            }
        }
        self.body.push_str("</w:r>");
    }

    fn code(&mut self, text: &str) {
        if text.is_empty() {
            self.paragraph(Some("Code"), &[]);
            return;
        }
        for line in text.split('\n') {
            self.paragraph(
                Some("Code"),
                &[Run {
                    text: line.to_string(),
                    ..Run::default()
                }],
            );
        }
    }

    fn list(&mut self, ordered: bool, start: u64, items: &[Vec<Block>], level: usize) {
        let num_id = if ordered {
            self.ordered_starts.push(start.max(1));
            self.ordered_starts.len() + 1
        } else {
            1
        };
        for item in items {
            let mut first = true;
            for block in item {
                match block {
                    Block::Paragraph(runs) => {
                        if first {
                            self.list_paragraph(num_id, level, runs);
                        } else {
                            self.paragraph(Some("ListParagraph"), runs);
                        }
                    }
                    Block::List {
                        ordered,
                        start,
                        items,
                    } => self.list(*ordered, *start, items, level + 1),
                    Block::Code { text, .. } => self.code(text),
                    other => self.block(other, level),
                }
                first = false;
            }
            if first {
                self.list_paragraph(num_id, level, &[]);
            }
        }
    }

    fn list_paragraph(&mut self, num_id: usize, level: usize, runs: &[Run]) {
        self.body
            .push_str("<w:p><w:pPr><w:pStyle w:val=\"ListParagraph\"/>");
        self.body.push_str(&format!(
            "<w:numPr><w:ilvl w:val=\"{}\"/><w:numId w:val=\"{num_id}\"/></w:numPr>",
            level.min(8)
        ));
        self.body.push_str("</w:pPr>");
        self.runs(runs, false);
        self.body.push_str("</w:p>");
    }

    fn table(&mut self, header: &[Vec<Run>], rows: &[Vec<Vec<Run>>]) {
        self.body.push_str(
            "<w:tbl><w:tblPr><w:tblStyle w:val=\"TableGrid\"/>\
             <w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblBorders>",
        );
        for edge in ["top", "left", "bottom", "right", "insideH", "insideV"] {
            self.body.push_str(&format!(
                "<w:{edge} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"808080\"/>"
            ));
        }
        self.body.push_str("</w:tblBorders></w:tblPr>");
        if !header.is_empty() {
            self.row(header, true);
        }
        for row in rows {
            self.row(row, false);
        }
        self.body.push_str("</w:tbl><w:p/>");
    }

    fn row(&mut self, cells: &[Vec<Run>], header: bool) {
        self.body.push_str("<w:tr>");
        for cell in cells {
            self.body
                .push_str("<w:tc><w:tcPr><w:tcW w:w=\"0\" w:type=\"auto\"/></w:tcPr><w:p>");
            self.runs(cell, header);
            self.body.push_str("</w:p></w:tc>");
        }
        self.body.push_str("</w:tr>");
    }

    fn block(&mut self, block: &Block, level: usize) {
        match block {
            Block::Heading { level, runs } => {
                self.paragraph(Some(&format!("Heading{}", (*level).clamp(1, 6))), runs);
            }
            Block::Paragraph(runs) => {
                if level == 0 {
                    self.paragraph(None, runs);
                } else {
                    self.paragraph(Some("ListParagraph"), runs);
                }
            }
            Block::Quote(blocks) => {
                for block in blocks {
                    match block {
                        Block::Paragraph(runs) => self.paragraph(Some("Quote"), runs),
                        other => self.block(other, level),
                    }
                }
            }
            Block::Code { text, .. } => self.code(text),
            Block::List {
                ordered,
                start,
                items,
            } => self.list(*ordered, *start, items, level),
            Block::Table { header, rows } => self.table(header, rows),
            Block::Image { url, alt } => {
                let label = if alt.is_empty() { url } else { alt };
                self.paragraph(
                    None,
                    &[Run {
                        text: format!("[immagine: {label}]"),
                        ..Run::default()
                    }],
                );
            }
            Block::Rule => self.paragraph(Some("Rule"), &[]),
        }
    }

    fn finish(&self) -> String {
        let mut out = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
             <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
             <w:body>",
        );
        out.push_str(&self.body);
        out.push_str(
            "<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/>\
             <w:pgMar w:top=\"1134\" w:right=\"1134\" w:bottom=\"1134\" w:left=\"1134\" \
             w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr>\
             </w:body></w:document>",
        );
        out
    }

    fn numbering(&self) -> String {
        let mut out = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
             <w:numbering xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">",
        );
        out.push_str(
            "<w:abstractNum w:abstractNumId=\"0\"><w:multiLevelType w:val=\"hybridMultilevel\"/>",
        );
        for level in 0..9 {
            let bullet = ["•", "◦", "▪"][level % 3];
            out.push_str(&format!(
                "<w:lvl w:ilvl=\"{level}\"><w:start w:val=\"1\"/>\
                 <w:numFmt w:val=\"bullet\"/><w:lvlText w:val=\"{bullet}\"/>\
                 <w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"{}\" w:hanging=\"360\"/></w:pPr>\
                 <w:rPr><w:rFonts w:ascii=\"Symbol\" w:hAnsi=\"Symbol\"/></w:rPr></w:lvl>",
                720 * (level + 1)
            ));
        }
        out.push_str("</w:abstractNum>");
        out.push_str(
            "<w:abstractNum w:abstractNumId=\"1\"><w:multiLevelType w:val=\"hybridMultilevel\"/>",
        );
        for level in 0..9 {
            out.push_str(&format!(
                "<w:lvl w:ilvl=\"{level}\"><w:start w:val=\"1\"/>\
                 <w:numFmt w:val=\"decimal\"/><w:lvlText w:val=\"%{}.\"/>\
                 <w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"{}\" w:hanging=\"360\"/></w:pPr></w:lvl>",
                level + 1,
                720 * (level + 1)
            ));
        }
        out.push_str("</w:abstractNum>");
        out.push_str("<w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>");
        for (index, start) in self.ordered_starts.iter().enumerate() {
            let number = index + 2;
            out.push_str(&format!(
                "<w:num w:numId=\"{number}\"><w:abstractNumId w:val=\"1\"/>\
                 <w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"{start}\"/></w:lvlOverride></w:num>"
            ));
        }
        out.push_str("</w:numbering>");
        out
    }
}

fn docx_styles() -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
         <w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\" w:eastAsia=\"Calibri\" w:cs=\"Calibri\"/>\
         <w:sz w:val=\"22\"/><w:szCs w:val=\"22\"/><w:lang w:val=\"it-IT\"/></w:rPr></w:rPrDefault>\
         <w:pPrDefault><w:pPr><w:spacing w:after=\"120\" w:line=\"276\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>\
         <w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style>",
    );
    let heading_sizes = [40u32, 32, 28, 24, 22, 22];
    for (index, size) in heading_sizes.iter().enumerate() {
        let level = index + 1;
        let italic = if level == 6 { "<w:i/>" } else { "" };
        out.push_str(&format!(
            "<w:style w:type=\"paragraph\" w:styleId=\"Heading{level}\">\
             <w:name w:val=\"heading {level}\"/><w:basedOn w:val=\"Normal\"/>\
             <w:next w:val=\"Normal\"/><w:qFormat/>\
             <w:pPr><w:keepNext/><w:spacing w:before=\"240\" w:after=\"120\"/>\
             <w:outlineLvl w:val=\"{}\"/></w:pPr>\
             <w:rPr><w:b/>{italic}<w:sz w:val=\"{size}\"/><w:szCs w:val=\"{size}\"/></w:rPr></w:style>",
            level - 1
        ));
    }
    out.push_str(
        "<w:style w:type=\"paragraph\" w:styleId=\"Code\"><w:name w:val=\"Code\"/>\
         <w:basedOn w:val=\"Normal\"/>\
         <w:pPr><w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F5F5F5\"/>\
         <w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr>\
         <w:rPr><w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\"/><w:sz w:val=\"18\"/></w:rPr></w:style>\
         <w:style w:type=\"paragraph\" w:styleId=\"Quote\"><w:name w:val=\"Quote\"/>\
         <w:basedOn w:val=\"Normal\"/>\
         <w:pPr><w:ind w:left=\"567\" w:right=\"567\"/><w:pBdr><w:left w:val=\"single\" w:sz=\"12\" w:space=\"8\" w:color=\"BFBFBF\"/></w:pBdr>\
         <w:rPr><w:i/><w:color w:val=\"595959\"/></w:rPr></w:pPr></w:style>\
         <w:style w:type=\"paragraph\" w:styleId=\"Rule\"><w:name w:val=\"Rule\"/>\
         <w:basedOn w:val=\"Normal\"/>\
         <w:pPr><w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"1\" w:color=\"808080\"/></w:pBdr></w:pPr></w:style>\
         <w:style w:type=\"paragraph\" w:styleId=\"ListParagraph\"><w:name w:val=\"List Paragraph\"/>\
         <w:basedOn w:val=\"Normal\"/><w:pPr><w:spacing w:after=\"0\"/></w:pPr></w:style>\
         <w:style w:type=\"table\" w:styleId=\"TableGrid\"><w:name w:val=\"Table Grid\"/></w:style>\
         </w:styles>",
    );
    out
}

fn write_zip(path: &Path, entries: &[(&str, &[u8], bool)]) -> Result<(), String> {
    let file = File::create(path).map_err(|error| error.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    for (name, contents, stored) in entries {
        let method = if *stored {
            zip::CompressionMethod::Stored
        } else {
            zip::CompressionMethod::Deflated
        };
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(method)
            .unix_permissions(0o644);
        zip.start_file(*name, options)
            .map_err(|error| error.to_string())?;
        zip.write_all(contents).map_err(|error| error.to_string())?;
    }
    zip.finish().map_err(|error| error.to_string())?;
    Ok(())
}

/// Scrive un documento Word (OOXML) dal Markdown.
pub fn write_docx(markdown: &str, path: &Path) -> Result<(), String> {
    let blocks = parse(markdown);
    let mut writer = DocxWriter::new();
    for block in &blocks {
        writer.block(block, 0);
    }
    let document = writer.finish();
    let numbering = writer.numbering();
    let styles = docx_styles();
    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
        <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
        <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
        <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
        <Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
        <Override PartName=\"/word/numbering.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml\"/>\
        </Types>";
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\
        </Relationships>";
    let document_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\
        <Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering\" Target=\"numbering.xml\"/>\
        </Relationships>";
    let entries: Vec<(&str, &[u8], bool)> = vec![
        ("[Content_Types].xml", content_types.as_bytes(), false),
        ("_rels/.rels", rels.as_bytes(), false),
        (
            "word/_rels/document.xml.rels",
            document_rels.as_bytes(),
            false,
        ),
        ("word/document.xml", document.as_bytes(), false),
        ("word/styles.xml", styles.as_bytes(), false),
        ("word/numbering.xml", numbering.as_bytes(), false),
    ];
    write_zip(path, &entries)
}

// ── ODT ─────────────────────────────────────────────────────────────────

fn odt_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut spaces = 0usize;
    let flush = |out: &mut String, spaces: &mut usize| {
        if *spaces == 1 {
            out.push(' ');
        } else if *spaces > 1 {
            out.push_str(&format!("<text:s text:c=\"{spaces}\"/>"));
        }
        *spaces = 0;
    };
    for ch in text.chars() {
        match ch {
            ' ' => spaces += 1,
            '\t' => {
                flush(&mut out, &mut spaces);
                out.push_str("<text:tab/>");
            }
            '\n' => {
                flush(&mut out, &mut spaces);
                out.push_str("<text:line-break/>");
            }
            _ => {
                flush(&mut out, &mut spaces);
                out.push_str(&xml_escape(ch.encode_utf8(&mut [0; 4])));
            }
        }
    }
    flush(&mut out, &mut spaces);
    out
}

fn odt_run(run: &Run) -> String {
    let style = if run.code {
        Some("CodeChar")
    } else if run.bold && run.italic {
        Some("BoldItalic")
    } else if run.bold {
        Some("Bold")
    } else if run.italic {
        Some("Italic")
    } else if run.strike {
        Some("Strike")
    } else {
        None
    };
    let text = odt_text(&run.text);
    match style {
        Some(style) => format!("<text:span text:style-name=\"{style}\">{text}</text:span>"),
        None => text,
    }
}

fn odt_runs(runs: &[Run]) -> String {
    runs.iter().map(odt_run).collect()
}

fn odt_paragraph(style: Option<&str>, runs: &[Run]) -> String {
    let body = odt_runs(runs);
    match style {
        Some(style) => format!("<text:p text:style-name=\"{style}\">{body}</text:p>"),
        None => format!("<text:p>{body}</text:p>"),
    }
}

fn odt_blocks(blocks: &[Block], out: &mut String) {
    for block in blocks {
        match block {
            Block::Heading { level, runs } => {
                out.push_str(&format!(
                    "<text:h text:outline-level=\"{}\">{}</text:h>",
                    (*level).clamp(1, 6),
                    odt_runs(runs)
                ));
            }
            Block::Paragraph(runs) => out.push_str(&odt_paragraph(None, runs)),
            Block::Quote(blocks) => {
                for block in blocks {
                    match block {
                        Block::Paragraph(runs) => out.push_str(&odt_paragraph(Some("Quote"), runs)),
                        other => odt_blocks(std::slice::from_ref(other), out),
                    }
                }
            }
            Block::Code { text, .. } => {
                let runs = vec![Run {
                    text: text.clone(),
                    ..Run::default()
                }];
                out.push_str(&odt_paragraph(Some("Code"), &runs));
            }
            Block::List { ordered, items, .. } => {
                let style = if *ordered { "OL" } else { "UL" };
                out.push_str(&format!("<text:list text:style-name=\"{style}\">"));
                for item in items {
                    out.push_str("<text:list-item>");
                    odt_blocks(item, out);
                    out.push_str("</text:list-item>");
                }
                out.push_str("</text:list>");
            }
            Block::Table { header, rows } => {
                out.push_str("<table:table table:name=\"Tabella\" table:style-name=\"TableGrid\">");
                let columns = header
                    .len()
                    .max(rows.iter().map(Vec::len).max().unwrap_or(0));
                if columns > 0 {
                    out.push_str(&format!(
                        "<table:table-column table:number-columns-repeated=\"{columns}\"/>"
                    ));
                }
                if !header.is_empty() {
                    out.push_str("<table:table-row>");
                    for cell in header {
                        out.push_str(
                            "<table:table-cell table:style-name=\"Cell\" office:value-type=\"string\">",
                        );
                        out.push_str(&odt_paragraph(Some("Header"), cell));
                        out.push_str("</table:table-cell>");
                    }
                    out.push_str("</table:table-row>");
                }
                for row in rows {
                    out.push_str("<table:table-row>");
                    for cell in row {
                        out.push_str(
                            "<table:table-cell table:style-name=\"Cell\" office:value-type=\"string\">",
                        );
                        out.push_str(&odt_paragraph(None, cell));
                        out.push_str("</table:table-cell>");
                    }
                    out.push_str("</table:table-row>");
                }
                out.push_str("</table:table>");
            }
            Block::Image { url, alt } => {
                let label = if alt.is_empty() { url } else { alt };
                let runs = vec![Run {
                    text: format!("[immagine: {label}]"),
                    ..Run::default()
                }];
                out.push_str(&odt_paragraph(None, &runs));
            }
            Block::Rule => out.push_str("<text:p text:style-name=\"Rule\"/>"),
        }
    }
}

fn odt_styles() -> String {
    let mut lists = String::new();
    for style in ["UL", "OL"] {
        lists.push_str(&format!("<text:list-style style:name=\"{style}\">"));
        for level in 1..=9 {
            if style == "UL" {
                let bullet = ["•", "◦", "▪"][((level - 1) % 3) as usize];
                lists.push_str(&format!(
                    "<text:list-level-style-bullet text:level=\"{level}\" text:bullet-char=\"{bullet}\">\
                     <style:list-level-properties text:space-before=\"{}pt\" text:min-label-width=\"18pt\"/>\
                     </text:list-level-style-bullet>",
                    (level - 1) * 18
                ));
            } else {
                lists.push_str(&format!(
                    "<text:list-level-style-number text:level=\"{level}\" style:num-format=\"1\" style:num-suffix=\".\">\
                     <style:list-level-properties text:space-before=\"{}pt\" text:min-label-width=\"18pt\"/>\
                     </text:list-level-style-number>",
                    (level - 1) * 18
                ));
            }
        }
        lists.push_str("</text:list-style>");
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <office:document-styles xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" \
         xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" \
         xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" \
         xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" \
         xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" \
         office:version=\"1.2\"><office:styles>\
         <style:style style:name=\"Code\" style:family=\"paragraph\"><style:paragraph-properties fo:background-color=\"#f5f5f5\" fo:margin-bottom=\"0pt\"/>\
         <style:text-properties style:font-name=\"Liberation Mono\" fo:font-family=\"monospace\" fo:font-size=\"9pt\"/></style:style>\
         <style:style style:name=\"Quote\" style:family=\"paragraph\"><style:paragraph-properties fo:margin-left=\"0.6cm\" fo:border-left=\"0.1cm solid #bfbfbf\" fo:padding-left=\"0.3cm\"/>\
         <style:text-properties fo:font-style=\"italic\" fo:color=\"#595959\"/></style:style>\
         <style:style style:name=\"Rule\" style:family=\"paragraph\"><style:paragraph-properties fo:border-bottom=\"0.5pt solid #808080\"/></style:style>\
         <style:style style:name=\"Header\" style:family=\"paragraph\"><style:text-properties fo:font-weight=\"bold\"/></style:style>\
         <style:style style:name=\"Bold\" style:family=\"text\"><style:text-properties fo:font-weight=\"bold\"/></style:style>\
         <style:style style:name=\"Italic\" style:family=\"text\"><style:text-properties fo:font-style=\"italic\"/></style:style>\
         <style:style style:name=\"BoldItalic\" style:family=\"text\"><style:text-properties fo:font-weight=\"bold\" fo:font-style=\"italic\"/></style:style>\
         <style:style style:name=\"Strike\" style:family=\"text\"><style:text-properties style:text-line-through-style=\"solid\"/></style:style>\
         <style:style style:name=\"CodeChar\" style:family=\"text\"><style:text-properties style:font-name=\"Liberation Mono\" fo:font-family=\"monospace\" fo:background-color=\"#f0f0f0\"/></style:style>\
         {lists}</office:styles></office:document-styles>"
    )
}

/// Scrive un documento OpenDocument Text dal Markdown.
pub fn write_odt(markdown: &str, path: &Path) -> Result<(), String> {
    let blocks = parse(markdown);
    let mut body = String::new();
    odt_blocks(&blocks, &mut body);
    let content = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <office:document-content xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" \
         xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" \
         xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" \
         xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" \
         xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" \
         office:version=\"1.2\"><office:automatic-styles>\
         <style:style style:name=\"TableGrid\" style:family=\"table\"><style:table-properties table:border-model=\"collapsing\" style:width=\"16cm\"/></style:style>\
         <style:style style:name=\"Cell\" style:family=\"table-cell\"><style:table-cell-properties fo:border=\"0.5pt solid #808080\" fo:padding=\"0.1cm\"/></style:style>\
         </office:automatic-styles><office:body><office:text>{body}</office:text></office:body></office:document-content>"
    );
    let meta = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <office:document-meta xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" \
         xmlns:meta=\"urn:oasis:names:tc:opendocument:xmlns:meta:1.0\" office:version=\"1.2\">\
         <office:meta><meta:generator>OxiPad</meta:generator><dc:title xmlns:dc=\"http://purl.org/dc/elements/1.1/\">{}</dc:title></office:meta></office:document-meta>",
        xml_escape(&document_title(&blocks))
    );
    let manifest = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
        <manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.2\">\
        <manifest:file-entry manifest:full-path=\"/\" manifest:media-type=\"application/vnd.oasis.opendocument.text\"/>\
        <manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/>\
        <manifest:file-entry manifest:full-path=\"styles.xml\" manifest:media-type=\"text/xml\"/>\
        <manifest:file-entry manifest:full-path=\"meta.xml\" manifest:media-type=\"text/xml\"/>\
        </manifest:manifest>";
    let styles = odt_styles();
    let entries: Vec<(&str, &[u8], bool)> = vec![
        ("mimetype", b"application/vnd.oasis.opendocument.text", true),
        ("META-INF/manifest.xml", manifest.as_bytes(), false),
        ("content.xml", content.as_bytes(), false),
        ("styles.xml", styles.as_bytes(), false),
        ("meta.xml", meta.as_bytes(), false),
    ];
    write_zip(path, &entries)
}

// ── LaTeX ───────────────────────────────────────────────────────────────

fn tex_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\textbackslash{}"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '$' => out.push_str("\\$"),
            '&' => out.push_str("\\&"),
            '#' => out.push_str("\\#"),
            '_' => out.push_str("\\_"),
            '%' => out.push_str("\\%"),
            '~' => out.push_str("\\textasciitilde{}"),
            '^' => out.push_str("\\textasciicircum{}"),
            _ => out.push(ch),
        }
    }
    out
}

fn tex_runs(runs: &[Run]) -> String {
    let mut out = String::new();
    for run in runs {
        let text = tex_escape(&run.text);
        let text = if run.code {
            format!("\\texttt{{{text}}}")
        } else {
            text
        };
        let text = if run.italic {
            format!("\\textit{{{text}}}")
        } else {
            text
        };
        let text = if run.strike {
            format!("\\sout{{{text}}}")
        } else {
            text
        };
        if run.bold {
            out.push_str(&format!("\\textbf{{{text}}}"));
        } else {
            out.push_str(&text);
        }
    }
    out
}

fn tex_blocks(blocks: &[Block], out: &mut String, indent: usize) {
    let pad = " ".repeat(indent);
    for block in blocks {
        match block {
            Block::Heading { level, runs } => {
                let command = match level {
                    1 => "section",
                    2 => "subsection",
                    3 => "subsubsection",
                    4 => "paragraph",
                    _ => "subparagraph",
                };
                out.push_str(&format!("{pad}\\{command}{{{}}}\n\n", tex_runs(runs)));
            }
            Block::Paragraph(runs) => {
                out.push_str(&format!("{pad}{}\n\n", tex_runs(runs)));
            }
            Block::Quote(blocks) => {
                out.push_str(&format!("{pad}\\begin{{quote}}\n"));
                tex_blocks(blocks, out, indent + 2);
                out.push_str(&format!("{pad}\\end{{quote}}\n\n"));
            }
            Block::Code { text, .. } => {
                out.push_str(&format!(
                    "{pad}\\begin{{verbatim}}\n{text}\n{pad}\\end{{verbatim}}\n\n"
                ));
            }
            Block::List { ordered, items, .. } => {
                let environment = if *ordered { "enumerate" } else { "itemize" };
                out.push_str(&format!("{pad}\\begin{{{environment}}}\n"));
                for item in items {
                    let mut first = true;
                    for block in item {
                        match block {
                            Block::Paragraph(runs) if first => {
                                out.push_str(&format!("{pad}  \\item {}\n", tex_runs(runs)));
                            }
                            Block::List {
                                ordered,
                                start,
                                items,
                            } => {
                                tex_blocks(
                                    &[Block::List {
                                        ordered: *ordered,
                                        start: *start,
                                        items: items.clone(),
                                    }],
                                    out,
                                    indent + 2,
                                );
                            }
                            other => {
                                if first {
                                    out.push_str(&format!("{pad}  \\item\n"));
                                }
                                tex_blocks(std::slice::from_ref(other), out, indent + 4);
                            }
                        }
                        first = false;
                    }
                    if first {
                        out.push_str(&format!("{pad}  \\item\n"));
                    }
                }
                out.push_str(&format!("{pad}\\end{{{environment}}}\n\n"));
            }
            Block::Table { header, rows } => {
                let columns = header
                    .len()
                    .max(rows.iter().map(Vec::len).max().unwrap_or(0));
                if columns == 0 {
                    continue;
                }
                out.push_str(&format!(
                    "{pad}\\begin{{tabular}}{{{}}}\n",
                    "l".repeat(columns)
                ));
                out.push_str(&format!("{pad}  \\hline\n"));
                if !header.is_empty() {
                    out.push_str(&format!(
                        "{pad}  {} \\\\\n{pad}  \\hline\n",
                        header
                            .iter()
                            .map(|cell| tex_runs(cell))
                            .collect::<Vec<_>>()
                            .join(" & ")
                    ));
                }
                for row in rows {
                    out.push_str(&format!(
                        "{pad}  {} \\\\\n",
                        row.iter()
                            .map(|cell| tex_runs(cell))
                            .collect::<Vec<_>>()
                            .join(" & ")
                    ));
                }
                out.push_str(&format!("{pad}  \\hline\n{pad}\\end{{tabular}}\n\n"));
            }
            Block::Image { url, alt } => {
                out.push_str(&format!(
                    "{pad}\\begin{{figure}}[htbp]\n{pad}  \\centering\n\
                     {pad}  \\includegraphics[width=0.8\\linewidth]{{{}}}\n\
                     {pad}  \\caption{{{}}}\n{pad}\\end{{figure}}\n\n",
                    tex_escape(url),
                    tex_escape(alt)
                ));
            }
            Block::Rule => out.push_str(&format!("{pad}\\hrule\n\n")),
        }
    }
}

/// Converte il Markdown in un frammento LaTeX (come `pandoc -t latex`).
#[must_use]
pub fn markdown_to_latex(markdown: &str) -> String {
    let blocks = parse(markdown);
    let mut out = String::new();
    tex_blocks(&blocks, &mut out, 0);
    out.trim_end().to_string() + "\n"
}

/// Scrive un frammento LaTeX dal Markdown.
pub fn write_latex(markdown: &str, path: &Path) -> Result<(), String> {
    std::fs::write(path, markdown_to_latex(markdown)).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_structure_and_inline_styles() {
        let blocks = parse(
            "# Titolo\n\nTesto **grassetto** e *corsivo* con `codice`.\n\n \
             - uno\n- due\n  - annidato\n\n1. primo\n2. secondo\n\n \
             | A | B |\n|---|---|\n| 1 | 2 |\n\n```rust\nfn main() {}\n```\n",
        );
        assert!(matches!(&blocks[0], Block::Heading { level: 1, .. }));
        let Block::Paragraph(runs) = &blocks[1] else {
            panic!("paragrafo atteso");
        };
        assert!(
            runs.iter()
                .any(|run| run.bold && run.text.contains("grassetto"))
        );
        assert!(
            runs.iter()
                .any(|run| run.italic && run.text.contains("corsivo"))
        );
        assert!(
            runs.iter()
                .any(|run| run.code && run.text.contains("codice"))
        );
        let lists: Vec<_> = blocks
            .iter()
            .filter_map(|block| match block {
                Block::List { ordered, items, .. } => Some((*ordered, items.len())),
                _ => None,
            })
            .collect();
        assert_eq!(lists, vec![(false, 2), (true, 2)]);
        let nested = blocks.iter().find_map(|block| match block {
            Block::List { items, .. } => items
                .iter()
                .flatten()
                .find(|block| matches!(block, Block::List { .. })),
            _ => None,
        });
        assert!(nested.is_some(), "lista annidata mancante");
        assert!(blocks.iter().any(|block| matches!(
            block,
            Block::Table { header, rows } if header.len() == 2 && rows.len() == 1
        )));
        assert!(blocks.iter().any(|block| matches!(
            block,
            Block::Code { language: Some(language), text } if language == "rust" && text.contains("fn main")
        )));
    }

    fn temp(tag: &str, name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("oxipad-markdown-doc-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    #[test]
    fn docx_contains_structure_styles_and_tables() {
        let path = temp("docx", "prova.docx");
        write_docx(
            "# Titolo\n\nTesto **forte**.\n\n- voce\n\n| A | B |\n|---|---|\n| 1 | 2 |\n",
            &path,
        )
        .unwrap();
        let file = File::open(&path).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let mut document = String::new();
        std::io::Read::read_to_string(
            &mut archive.by_name("word/document.xml").unwrap(),
            &mut document,
        )
        .unwrap();
        assert!(document.contains("Heading1"), "{document}");
        assert!(document.contains("<w:b/>"));
        assert!(document.contains("<w:tbl>"));
        assert!(document.contains(">Titolo<"));
        let mut numbering = String::new();
        std::io::Read::read_to_string(
            &mut archive.by_name("word/numbering.xml").unwrap(),
            &mut numbering,
        )
        .unwrap();
        assert!(numbering.contains("w:val=\"bullet\""));
        let _ = std::fs::remove_file(path);
    }

    fn xml_parts_are_well_formed(path: &std::path::Path) -> Vec<(String, String)> {
        let file = File::open(path).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let mut parts = Vec::new();
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            let Ok(entry_name) = entry.name() else {
                continue;
            };
            if !entry_name.ends_with(".xml") && !entry_name.ends_with(".rels") {
                continue;
            }
            let name = entry_name.to_string();
            let mut text = String::new();
            std::io::Read::read_to_string(&mut entry, &mut text).unwrap();
            parts.push((name, text));
        }
        parts
    }

    #[test]
    fn standalone_images_become_blocks_inline_ones_stay_text() {
        let blocks = parse("![Figura](img/fig.png)\n\ntesto con ![icona](i.png) in linea\n");
        assert!(matches!(
            &blocks[0],
            Block::Image { url, alt } if url == "img/fig.png" && alt == "Figura"
        ));
        let Block::Paragraph(runs) = &blocks[1] else {
            panic!("paragrafo atteso: {blocks:?}");
        };
        assert!(
            runs_text(runs).contains("[immagine: icona]"),
            "testo: {:?}",
            runs_text(runs)
        );
    }

    #[test]
    fn docx_and_odt_writes_are_deterministic() {
        let first = temp("deterministic-a", "prova.docx");
        let second = temp("deterministic-b", "prova.docx");
        let markdown =
            "# Titolo\n\nTesto **forte**.\n\n- uno\n- due\n\n| A | B |\n|---|---|\n| 1 | 2 |\n";
        write_docx(markdown, &first).unwrap();
        write_docx(markdown, &second).unwrap();
        assert_eq!(
            std::fs::read(&first).unwrap(),
            std::fs::read(&second).unwrap()
        );
        let first = temp("deterministic-odt-a", "prova.odt");
        let second = temp("deterministic-odt-b", "prova.odt");
        write_odt(markdown, &first).unwrap();
        write_odt(markdown, &second).unwrap();
        assert_eq!(
            std::fs::read(&first).unwrap(),
            std::fs::read(&second).unwrap()
        );
    }

    #[test]
    fn docx_and_odt_are_well_formed_xml() {
        let docx = temp("docx-xml", "prova.docx");
        write_docx("# Titolo\n\nTesto **forte**.\n\n- uno\n", &docx).unwrap();
        let parts = xml_parts_are_well_formed(&docx);
        assert!(parts.len() >= 5, "parti DOCX: {parts:?}");
        for (name, text) in &parts {
            if let Err(error) = roxmltree::Document::parse(text) {
                panic!("XML non valido in {name}: {error}\n{text}");
            }
        }
        let _ = std::fs::remove_file(docx);

        let odt = temp("odt-xml", "prova.odt");
        write_odt("# Titolo\n\nTesto **forte**.\n\n- uno\n", &odt).unwrap();
        let parts = xml_parts_are_well_formed(&odt);
        assert!(parts.len() >= 4, "parti ODT: {parts:?}");
        for (name, text) in &parts {
            if let Err(error) = roxmltree::Document::parse(text) {
                panic!("XML non valido in {name}: {error}\n{text}");
            }
        }
        let _ = std::fs::remove_file(odt);
    }

    #[test]
    fn odt_round_trips_through_the_odf_reader() {
        let path = temp("odt", "prova.odt");
        write_odt(
            "# Titolo\n\nTesto **forte** e *corsivo*.\n\n- voce uno\n- voce due\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n```\ncodice\n```\n",
            &path,
        )
        .unwrap();
        let text = oxi_odf::read_odt(&path).unwrap();
        assert!(text.contains("# Titolo"), "{text}");
        assert!(text.contains("- voce uno"), "{text}");
        assert!(text.contains("| A | B |"), "{text}");
        assert!(text.contains("codice"), "{text}");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn latex_escapes_and_maps_structure() {
        let tex = markdown_to_latex(
            "# A & B\n\nTesto con 100% e [link](https://example.org).\n\n1. uno\n2. due\n\n \
             | X | Y |\n|---|---|\n| a_b | c |\n",
        );
        assert!(tex.contains("\\section{A \\& B}"), "{tex}");
        assert!(tex.contains("100\\%"), "{tex}");
        assert!(tex.contains("https://example.org"), "{tex}");
        assert!(tex.contains("\\begin{enumerate}"), "{tex}");
        assert!(tex.contains("a\\_b"), "{tex}");
    }
}
