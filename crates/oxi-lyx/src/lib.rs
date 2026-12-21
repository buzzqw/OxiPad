//! Minimal LyX (`.lyx`) reader and LaTeX exporter.
//!
//! LyX files are a whitespace-insensitive, line-oriented format: a document
//! header (textclass + preamble) followed by a body of `\begin_layout ...`
//! blocks containing nested `\begin_inset ...` blocks.  This crate converts
//! the common constructs used by ordinary documents (sections, lists,
//! emphasis, formulas, labels/references/citations, includes, graphics, ERT,
//! footnotes, quotes, URLs) to a compilable LaTeX document while preserving
//! the user preamble.  Unknown insets degrade to their textual content
//! instead of dropping text.

#![forbid(unsafe_code)]

/// True if the text looks like a LyX document.
#[must_use]
pub fn looks_like_lyx(text: &str) -> bool {
    text.contains("\\lyxformat") || text.contains("\\begin_layout") || text.contains("\\begin_body")
}

/// Convert a LyX document to LaTeX.
pub fn to_latex(input: &str) -> Result<String, String> {
    if !looks_like_lyx(input) {
        return Err(
            "il documento non sembra un file LyX (manca \\lyxformat/\\begin_layout)".into(),
        );
    }
    let lines: Vec<&str> = input.lines().collect();
    let mut class = String::from("article");
    let mut preamble = String::new();
    let mut body_start = None;
    let mut body_end = lines.len();
    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        if let Some(rest) = trimmed.strip_prefix("\\textclass ") {
            class = rest
                .split_whitespace()
                .next()
                .unwrap_or("article")
                .to_string();
        } else if trimmed == "\\begin_preamble" {
            i += 1;
            let mut pre = String::new();
            while i < lines.len() && lines[i].trim() != "\\end_preamble" {
                pre.push_str(lines[i]);
                pre.push('\n');
                i += 1;
            }
            preamble.push_str(&pre);
        } else if trimmed == "\\begin_body" {
            body_start = Some(i + 1);
        } else if trimmed == "\\end_body" {
            body_end = i;
            break;
        }
        i += 1;
    }
    let body = match body_start {
        Some(start) => &lines[start..body_end.min(lines.len())],
        None => &lines[..],
    };
    let mut conv = BodyConvert::default();
    conv.convert(body);
    let mut out = String::new();
    out.push_str(&format!("\\documentclass{{{class}}}\n"));
    if !preamble.contains("\\usepackage[") && !preamble.contains("inputenc") {
        out.push_str("\\usepackage[utf8]{inputenc}\n");
    }
    if !preamble.contains("fontenc") {
        out.push_str("\\usepackage[T1]{fontenc}\n");
    }
    if !preamble.contains("graphicx") {
        out.push_str("\\usepackage{graphicx}\n");
    }
    if !preamble.contains("hyperref") {
        out.push_str("\\usepackage{hyperref}\n");
    }
    if !preamble.trim().is_empty() {
        out.push_str(preamble.trim_end());
        out.push('\n');
    }
    if !conv.title.is_empty() {
        out.push_str(&format!("\\title{{{}}}\n", conv.title));
    }
    if !conv.author.is_empty() {
        out.push_str(&format!("\\author{{{}}}\n", conv.author));
    }
    if !conv.date.is_empty() {
        out.push_str(&format!("\\date{{{}}}\n", conv.date));
    }
    out.push_str("\\begin{document}\n");
    if !conv.title.is_empty() {
        out.push_str("\\maketitle\n\n");
    }
    out.push_str(&conv.out);
    out.push_str("\n\\end{document}\n");
    Ok(out)
}

#[derive(Default)]
struct BodyConvert {
    out: String,
    title: String,
    author: String,
    date: String,
    list: Option<&'static str>,
    bibliography_open: bool,
}

#[derive(Debug, Clone)]
struct Layout {
    name: String,
    lines: Vec<String>,
}

impl BodyConvert {
    fn convert(&mut self, lines: &[&str]) {
        let layouts = split_layouts(lines);
        for layout in layouts {
            self.layout(&layout);
        }
        self.close_list();
        self.close_bibliography();
    }

    fn close_list(&mut self) {
        if let Some(env) = self.list.take() {
            self.out.push_str(&format!("\\end{{{env}}}\n"));
        }
    }

    fn close_bibliography(&mut self) {
        if self.bibliography_open {
            self.out.push_str("\\end{thebibliography}\n\n");
            self.bibliography_open = false;
        }
    }

    fn layout(&mut self, layout: &Layout) {
        let name = layout.name.as_str();
        // Formatting/header-only body lines (e.g. `\lang english`) are rare
        // outside layouts; the content scanner handles the rest.
        let content = convert_lines(&layout.lines);
        let trimmed = content.trim();
        let starred = name.ends_with('*');
        let base = if starred {
            &name[..name.len() - 1]
        } else {
            name
        };
        if base != "Bibliography" {
            self.close_bibliography();
        }
        let cmd = match base {
            "Part" => Some("part"),
            "Chapter" => Some("chapter"),
            "Section" => Some("section"),
            "Subsection" => Some("subsection"),
            "Subsubsection" => Some("subsubsection"),
            "Paragraph" => Some("paragraph"),
            "Subparagraph" => Some("subparagraph"),
            _ => None,
        };
        if let Some(command) = cmd {
            self.close_list();
            let star = if starred { "*" } else { "" };
            self.out
                .push_str(&format!("\\{command}{star}{{{trimmed}}}\n\n"));
            return;
        }
        match base {
            "Title" => self.title = trimmed.to_string(),
            "Author" => self.author = trimmed.to_string(),
            "Date" => self.date = trimmed.to_string(),
            "Itemize" | "Enumerate" | "Description" => {
                let env = match base {
                    "Itemize" => "itemize",
                    "Enumerate" => "enumerate",
                    _ => "description",
                };
                if self.list != Some(env) {
                    self.close_list();
                    self.out.push_str(&format!("\\begin{{{env}}}\n"));
                    self.list = Some(env);
                }
                let item = if matches!(base, "Itemize" | "Enumerate") {
                    format!("\\item {trimmed}\n")
                } else {
                    // Description: LyX usually puts the term on the first
                    // line and the description after; keep it readable.
                    match trimmed.split_once('\n') {
                        Some((term, desc)) if !term.trim().is_empty() => {
                            format!("\\item[{}] {}\n", term.trim(), desc.trim())
                        }
                        _ => format!("\\item {trimmed}\n"),
                    }
                };
                self.out.push_str(&item);
            }
            "Abstract" => {
                self.close_list();
                self.out.push_str(&format!(
                    "\\begin{{abstract}}\n{trimmed}\n\\end{{abstract}}\n\n"
                ));
            }
            "Quote" => {
                self.close_list();
                self.out
                    .push_str(&format!("\\begin{{quote}}\n{trimmed}\n\\end{{quote}}\n\n"));
            }
            "Quotation" => {
                self.close_list();
                self.out.push_str(&format!(
                    "\\begin{{quotation}}\n{trimmed}\n\\end{{quotation}}\n\n"
                ));
            }
            "Verse" => {
                self.close_list();
                self.out
                    .push_str(&format!("\\begin{{verse}}\n{trimmed}\n\\end{{verse}}\n\n"));
            }
            "Verbatim" | "LyX-Code" => {
                self.close_list();
                let raw = verbatim_content(&layout.lines);
                self.out.push_str(&format!(
                    "\\begin{{verbatim}}\n{raw}\n\\end{{verbatim}}\n\n"
                ));
            }
            "Bibliography" => {
                self.close_list();
                if !self.bibliography_open {
                    self.out.push_str("\\begin{thebibliography}{99}\n");
                    self.bibliography_open = true;
                }
                if !trimmed.is_empty() {
                    self.out.push_str(trimmed);
                    self.out.push('\n');
                }
            }
            "Caption" => {
                self.out.push_str(&format!("\\caption{{{trimmed}}}\n"));
            }
            "Item" => {
                // Inside Description/Itemize sometimes a nested Item layout.
                self.out.push_str(&format!("\\item {trimmed}\n"));
            }
            "Standard" | "" => {
                self.close_list();
                if !trimmed.is_empty() {
                    self.out.push_str(trimmed);
                    self.out.push_str("\n\n");
                }
            }
            _ => {
                self.close_list();
                if !trimmed.is_empty() {
                    self.out.push_str(trimmed);
                    self.out.push_str("\n\n");
                }
            }
        }
    }
}

fn split_layouts(lines: &[&str]) -> Vec<Layout> {
    let mut layouts = Vec::new();
    let mut current: Option<Layout> = None;
    let mut inset_depth = 0usize;
    for &line in lines {
        let trimmed = line.trim();
        if trimmed.starts_with("\\begin_inset") {
            inset_depth += 1;
        } else if trimmed == "\\end_inset" {
            inset_depth = inset_depth.saturating_sub(1);
        }
        if inset_depth == 0
            && let Some(rest) = trimmed.strip_prefix("\\begin_layout")
        {
            if let Some(done) = current.take() {
                layouts.push(done);
            }
            let name = rest
                .split_whitespace()
                .next()
                .unwrap_or("Standard")
                .to_string();
            current = Some(Layout {
                name,
                lines: Vec::new(),
            });
        } else if inset_depth == 0 && trimmed == "\\end_layout" {
            if let Some(done) = current.take() {
                layouts.push(done);
            }
        } else if let Some(active) = current.as_mut() {
            active.lines.push(line.to_string());
        }
    }
    if let Some(done) = current {
        layouts.push(done);
    }
    layouts
}

/// Formatting directives that only change LyX presentation, not text.
fn is_body_command(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with("\\lang ")
        || trimmed.starts_with("\\size ")
        || trimmed.starts_with("\\family ")
        || trimmed.starts_with("\\series ")
        || trimmed.starts_with("\\shape ")
        || trimmed.starts_with("\\bar ")
        || trimmed.starts_with("\\emph ")
        || trimmed.starts_with("\\noun ")
        || trimmed.starts_with("\\color ")
        || trimmed.starts_with("\\align ")
        || trimmed.starts_with("\\leftindent ")
        || trimmed.starts_with("\\paragraph_spacing ")
}

fn convert_lines(lines: &[String]) -> String {
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let (text, _) = parse_stream(&refs, 0, false);
    text
}

fn parse_stream(lines: &[&str], mut i: usize, stop_end_inset: bool) -> (String, usize) {
    let mut out = String::new();
    let mut styles: Vec<&'static str> = Vec::new();
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();
        if trimmed == "\\end_inset" && stop_end_inset {
            close_styles(&mut out, &mut styles);
            return (out, i + 1);
        }
        if trimmed.starts_with("\\begin_layout") {
            i += 1;
            continue;
        }
        if trimmed == "\\end_layout" {
            close_styles(&mut out, &mut styles);
            if !out.is_empty() && !out.ends_with('\n') && !out.ends_with(' ') {
                out.push(' ');
            }
            i += 1;
            continue;
        }
        if trimmed.starts_with("status ") {
            i += 1;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("\\begin_inset") {
            let rest = rest.trim();
            let (kind, arg) = match rest.split_once(char::is_whitespace) {
                Some((kind, arg)) => (kind, arg.trim()),
                None => (rest, ""),
            };
            let (inner, next) = collect_inset(lines, i + 1);
            i = next;
            out.push_str(&render_inset(kind, arg, &inner));
            continue;
        }
        if trimmed == "\\end_inset" {
            i += 1;
            continue;
        }
        if let Some(action) = style_action(line) {
            match action {
                StyleAction::Open(style) => {
                    styles.push(style);
                    out.push('\\');
                    out.push_str(style);
                    out.push('{');
                }
                StyleAction::Close => {
                    if styles.pop().is_some() {
                        out.push('}');
                    }
                }
            }
            i += 1;
            continue;
        }
        if is_body_command(line) {
            i += 1;
            continue;
        }
        if trimmed == "\\backslash" {
            out.push_str("\\textbackslash{}");
            i += 1;
            continue;
        }
        if trimmed == "\\lyxline" {
            out.push_str("\\\\\n");
            i += 1;
            continue;
        }
        if trimmed.starts_with('\\')
            && !trimmed.starts_with("\\begin_")
            && !trimmed.starts_with("\\end_")
        {
            // Unknown LyX command in body: discard rather than emitting a
            // broken LaTeX command.
            i += 1;
            continue;
        }
        out.push_str(&escape_text(line));
        if i + 1 < lines.len() && !lines[i + 1].trim().is_empty() && !is_markup_line(lines[i + 1]) {
            out.push(' ');
        }
        i += 1;
    }
    close_styles(&mut out, &mut styles);
    (out, i)
}

#[derive(Clone, Copy)]
enum StyleAction {
    Open(&'static str),
    Close,
}

/// Line-level LyX formatting directives (emphasis, shape, series, family).
fn style_action(line: &str) -> Option<StyleAction> {
    let mut parts = line.split_whitespace();
    let command = parts.next()?;
    let value = parts.next()?;
    match (command, value) {
        ("\\emph", "on") | ("\\shape", "italic") => Some(StyleAction::Open("emph")),
        ("\\shape", "slanted") => Some(StyleAction::Open("textsl")),
        ("\\shape", "smallcaps") => Some(StyleAction::Open("textsc")),
        ("\\series", "bold") => Some(StyleAction::Open("textbf")),
        ("\\family", "sans") => Some(StyleAction::Open("textsf")),
        ("\\family", "typewriter") | ("\\family", "tt") | ("\\family", "mono") => {
            Some(StyleAction::Open("texttt"))
        }
        ("\\emph", "default")
        | ("\\emph", "off")
        | ("\\shape", "default")
        | ("\\shape", "up")
        | ("\\series", "default")
        | ("\\series", "medium")
        | ("\\family", "default")
        | ("\\family", "roman") => Some(StyleAction::Close),
        _ => None,
    }
}

fn is_markup_line(line: &str) -> bool {
    let trimmed = line.trim();
    style_action(line).is_some()
        || is_body_command(line)
        || trimmed.starts_with("status ")
        || trimmed.starts_with("\\end_")
        || (trimmed.starts_with('\\') && !trimmed.starts_with("\\begin_inset"))
}

fn close_styles(out: &mut String, styles: &mut Vec<&'static str>) {
    while styles.pop().is_some() {
        out.push('}');
    }
}

fn verbatim_content(lines: &[String]) -> String {
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let (text, _) = parse_verbatim(&refs);
    text.trim_matches('\n').to_string()
}

fn parse_verbatim(lines: &[&str]) -> (String, usize) {
    let mut out = String::new();
    let mut last_plain = false;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("\\begin_inset") {
            let rest = rest.trim();
            let (kind, arg) = match rest.split_once(char::is_whitespace) {
                Some((kind, arg)) => (kind, arg.trim()),
                None => (rest, ""),
            };
            let (inner, next) = collect_inset(lines, i + 1);
            i = next;
            let refs: Vec<&str> = inner.iter().map(String::as_str).collect();
            let (inner_text, _) = parse_verbatim(&refs);
            match kind {
                "Quotes" => match arg.trim() {
                    "eld" | "erd" | "greek" | "German" => out.push('"'),
                    "els" | "ers" => out.push('\''),
                    _ => {}
                },
                "Newline" | "linebreak" => out.push('\n'),
                "Space" | "space" => out.push(' '),
                "Formula" => {
                    if arg.trim().is_empty() {
                        out.push_str(&inner_text);
                    } else {
                        out.push_str(arg.trim());
                    }
                }
                _ => out.push_str(&inner_text),
            }
            last_plain = false;
            continue;
        }
        if trimmed == "\\end_inset"
            || trimmed == "\\end_layout"
            || trimmed.starts_with("\\begin_layout")
            || trimmed.starts_with("status ")
        {
            i += 1;
            continue;
        }
        if trimmed == "\\backslash" {
            out.push('\\');
            last_plain = false;
            i += 1;
            continue;
        }
        if trimmed == "\\lyxline" {
            out.push('\n');
            last_plain = false;
            i += 1;
            continue;
        }
        if trimmed.is_empty()
            || (trimmed.starts_with('\\')
                && !trimmed.starts_with("\\begin_")
                && !trimmed.starts_with("\\end_"))
        {
            i += 1;
            continue;
        }
        if last_plain && !out.ends_with(' ') && !line.starts_with(' ') {
            out.push(' ');
        }
        out.push_str(line);
        last_plain = true;
        i += 1;
    }
    (out, i)
}

fn collect_inset(lines: &[&str], mut i: usize) -> (Vec<String>, usize) {
    let mut inner = Vec::new();
    let mut depth = 0usize;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.starts_with("\\begin_inset") {
            depth += 1;
        } else if trimmed == "\\end_inset" {
            if depth == 0 {
                return (inner, i + 1);
            }
            depth -= 1;
        }
        inner.push(lines[i].to_string());
        i += 1;
    }
    (inner, i)
}

fn render_inset(kind: &str, arg: &str, inner: &[String]) -> String {
    let refs: Vec<&str> = inner.iter().map(String::as_str).collect();
    let (content, _) = parse_stream(&refs, 0, false);
    match kind {
        "Formula" => {
            let direct = arg.trim();
            if !direct.is_empty() {
                direct.to_string()
            } else {
                content.trim().to_string()
            }
        }
        "ERT" => {
            let mut raw = String::new();
            if !arg.trim().is_empty() {
                raw.push_str(arg.trim());
                raw.push('\n');
            }
            for line in inner {
                let trimmed = line.trim();
                if trimmed.starts_with("\\begin_layout")
                    || trimmed == "\\end_layout"
                    || trimmed.starts_with("status ")
                {
                    continue;
                }
                raw.push_str(line);
                raw.push('\n');
            }
            raw.trim_end().to_string()
        }
        "CommandInset" => render_command_inset(inner),
        "Emphasis" => format!("\\emph{{{}}}", content.trim()),
        "Bold" => format!("\\textbf{{{}}}", content.trim()),
        "Typewriter" => format!("\\texttt{{{}}}", content.trim()),
        "Noun" => format!("\\textsc{{{}}}", content.trim()),
        "Foot" => format!("\\footnote{{{}}}", content.trim()),
        "Marginal" => format!("\\marginpar{{{}}}", content.trim()),
        "Hyperlink" | "href" => {
            let target = inset_value(inner, "target")
                .or_else(|| inset_value(inner, "url"))
                .unwrap_or_default();
            let name = inset_value(inner, "name").unwrap_or_else(|| target.clone());
            if target.is_empty() {
                content.trim().to_string()
            } else if name != target && !name.is_empty() {
                format!("\\href{{{target}}}{{{name}}}")
            } else {
                format!("\\url{{{target}}}")
            }
        }
        "Quotes" => match arg.trim() {
            "eld" => "``".into(),
            "erd" => "''".into(),
            "els" => "`".into(),
            "ers" => "'".into(),
            "greek" | "German" => "\"".into(),
            _ => String::new(),
        },
        "Newline" | "linebreak" => "\\\\\n".into(),
        "Space" | "space" => " ".into(),
        "Index" => {
            let name = inset_value(inner, "name").unwrap_or_default();
            if name.is_empty() {
                String::new()
            } else {
                format!("\\index{{{name}}}")
            }
        }
        "Script" => {
            let mut raw = String::new();
            for line in inner {
                raw.push_str(line);
                raw.push('\n');
            }
            raw.trim_end().to_string()
        }
        "Box" | "Boxed" | "Frameless" | "Shaded" | "LeftBar" | "RightBar" => content,
        "Float" => {
            let kind = arg.split_whitespace().next().unwrap_or("figure");
            let env = match kind {
                "table" => "table",
                _ => "figure",
            };
            format!("\\begin{{{env}}}[htbp]\n{}\n\\end{{{env}}}", content.trim())
        }
        "Wrap" => content,
        "Caption" => format!("\\caption{{{}}}", content.trim()),
        _ => {
            if !content.trim().is_empty() {
                content
            } else if !arg.trim().is_empty() {
                arg.trim().to_string()
            } else {
                String::new()
            }
        }
    }
}

fn unquote(value: &str) -> String {
    let trimmed = value.trim();
    trimmed
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .unwrap_or(trimmed)
        .replace("\\\"", "\"")
        .replace("\\\\", "\\")
}

fn inset_value(lines: &[String], key: &str) -> Option<String> {
    for line in lines {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix(key) {
            let rest = rest.trim();
            if rest.starts_with('"') || !rest.is_empty() {
                let value = unquote(rest);
                if !value.is_empty() {
                    return Some(value);
                }
            }
        }
    }
    None
}

fn render_command_inset(inner: &[String]) -> String {
    let command = inner
        .iter()
        .find_map(|line| line.trim().strip_prefix("LatexCommand ").map(str::trim))
        .unwrap_or("");
    let name = inset_value(inner, "name");
    let reference = inset_value(inner, "reference");
    let key = inset_value(inner, "key");
    let filename = inset_value(inner, "filename");
    let target = inset_value(inner, "target");
    let bibfiles = inset_value(inner, "bibfiles").or_else(|| inset_value(inner, "bibfile"));
    match command {
        "label" => name.map_or_else(String::new, |n| format!("\\label{{{n}}}")),
        "ref" | "eqref" | "pageref" | "nameref" | "vref" | "vpageref" | "cref" | "Cref"
        | "autoref" | "vrefrange" | "crefrange" => {
            let r = reference.or(name).unwrap_or_default();
            if r.is_empty() {
                String::new()
            } else {
                format!("\\{command}{{{r}}}")
            }
        }
        "cite" | "citet" | "citep" | "citealt" | "citealp" | "citeauthor" | "citetitle"
        | "citeyear" | "citeyearpar" | "Citep" | "Citet" | "citealt*" | "citep*" | "citet*" => {
            let k = key.or(reference).unwrap_or_default();
            if k.is_empty() {
                String::new()
            } else {
                let cmd = command.trim_end_matches('*');
                format!("\\{cmd}{{{k}}}")
            }
        }
        "include" | "input" => filename.map_or_else(String::new, |f| {
            let f = f.trim_end_matches(".tex");
            format!("\\{command}{{{f}}}")
        }),
        "graphics" | "graphic" => {
            filename.map_or_else(String::new, |f| format!("\\includegraphics{{{f}}}"))
        }
        "bibliography" | "bibtex" => bibfiles
            .or(filename)
            .map_or_else(String::new, |f| format!("\\bibliography{{{f}}}")),
        "index" => name.map_or_else(String::new, |n| format!("\\index{{{n}}}")),
        "url" => target
            .or(name)
            .map_or_else(String::new, |u| format!("\\url{{{u}}}")),
        "href" => {
            let t = target.unwrap_or_default();
            let n = name.unwrap_or_else(|| t.clone());
            if t.is_empty() {
                String::new()
            } else {
                format!("\\href{{{t}}}{{{n}}}")
            }
        }
        "footnote" => name.map_or_else(String::new, |n| format!("\\footnote{{{n}}}")),
        "tableofcontents" => "\\tableofcontents".into(),
        "listoffigures" => "\\listoffigures".into(),
        "listoftables" => "\\listoftables".into(),
        "bibitem" => key
            .or(name)
            .or(reference)
            .map_or_else(String::new, |k| format!("\\bibitem{{{k}}}")),
        _ => name.or(reference).or(target).unwrap_or_default(),
    }
}

fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("\\&"),
            '%' => out.push_str("\\%"),
            '$' => out.push_str("\\$"),
            '#' => out.push_str("\\#"),
            '_' => out.push_str("\\_"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '~' => out.push_str("\\textasciitilde{}"),
            '^' => out.push_str("\\textasciicircum{}"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"#LyX 2.4 created this file. For more info see https://www.lyx.org/
\lyxformat 620
\begin_document
\begin_header
\textclass article
\begin_preamble
\usepackage{amsmath}
\end_preamble
\end_header
\begin_body
\begin_layout Title
My Paper
\end_layout
\begin_layout Author
Ada Lovelace
\end_layout
\begin_layout Section
Introduction
\end_layout
\begin_layout Standard
Hello & welcome with
\begin_inset Emphasis
important
\end_inset
 and a formula
\begin_inset Formula $a^2+b^2=c^2$
\end_inset
 plus a label
\begin_inset CommandInset label
LatexCommand label
name "sec:intro"
\end_inset
 and ref
\begin_inset CommandInset ref
LatexCommand ref
reference "sec:intro"
\end_inset
 and cite
\begin_inset CommandInset citation
LatexCommand cite
key "knuth84"
\end_inset
.
\end_layout
\begin_layout Itemize
\begin_inset space \hspace{0.5em}
\end_inset
first item
\end_layout
\begin_layout Itemize
second item
\end_layout
\begin_layout Standard
\backslash
command and
\begin_inset ERT
status collapsed
\begin_layout Plain Layout
\textbf{raw}
\end_layout
\end_inset
.
\end_layout
\end_body
\end_document
"#;

    #[test]
    fn converts_common_lyx_constructs_to_latex() {
        let tex = to_latex(SAMPLE).unwrap();
        assert!(tex.contains("\\documentclass{article}"), "{tex}");
        assert!(tex.contains("\\usepackage{amsmath}"), "{tex}");
        assert!(tex.contains("\\title{My Paper}"), "{tex}");
        assert!(tex.contains("\\author{Ada Lovelace}"), "{tex}");
        assert!(tex.contains("\\section{Introduction}"), "{tex}");
        assert!(tex.contains("Hello \\& welcome"), "{tex}");
        assert!(tex.contains("\\emph{important}"), "{tex}");
        assert!(tex.contains("$a^2+b^2=c^2$"), "{tex}");
        assert!(tex.contains("\\label{sec:intro}"), "{tex}");
        assert!(tex.contains("\\ref{sec:intro}"), "{tex}");
        assert!(tex.contains("\\cite{knuth84}"), "{tex}");
        assert!(tex.contains("\\begin{itemize}"), "{tex}");
        assert!(tex.contains("\\item first item"), "{tex}");
        assert!(tex.contains("\\item second item"), "{tex}");
        assert!(tex.contains("\\textbackslash{}"), "{tex}");
        assert!(tex.contains("\\textbf{raw}"), "{tex}");
    }

    #[test]
    fn rejects_non_lyx_text() {
        assert!(!looks_like_lyx("\\documentclass{article}"));
        assert!(to_latex("\\documentclass{article}").is_err());
    }

    #[test]
    fn handles_lists_quotes_and_nested_formatting() {
        let doc = r#"\lyxformat 620
\begin_body
\begin_layout Enumerate
one
\begin_inset Bold
two
\begin_inset Emphasis
three
\end_inset
\end_inset
\end_layout
\begin_layout Quote
quoted
\end_layout
\end_body"#;
        let tex = to_latex(doc).unwrap();
        assert!(tex.contains("\\begin{enumerate}"), "{tex}");
        assert!(
            tex.contains("\\item one \\textbf{two \\emph{three}}"),
            "{tex}"
        );
        assert!(tex.contains("\\end{enumerate}"), "{tex}");
        assert!(tex.contains("\\begin{quote}"), "{tex}");
        assert!(tex.contains("quoted"), "{tex}");
        assert!(tex.contains("\\end{quote}"), "{tex}");
    }

    #[test]
    fn converts_figures_graphics_and_captions() {
        let doc = r#"\lyxformat 620
\begin_body
\begin_layout Standard
Text.
\end_layout
\begin_layout Standard
\begin_inset Float figure
\begin_inset CommandInset graphics
LatexCommand graphics
filename "fig.png"
\end_inset
\begin_inset Caption Standard
A caption
\end_inset
\end_inset
\end_layout
\end_body"#;
        let tex = to_latex(doc).unwrap();
        assert!(tex.contains("\\begin{figure}[htbp]"), "{tex}");
        assert!(tex.contains("\\includegraphics{fig.png}"), "{tex}");
        assert!(tex.contains("A caption"), "{tex}");
        assert!(tex.contains("\\end{figure}"), "{tex}");
    }

    #[test]
    fn handles_footnote_layouts_verbatim_quotes_toc_formatting_and_bibliography() {
        let doc = r#"\lyxformat 620
\begin_body
\begin_layout Standard
\begin_inset CommandInset toc
LatexCommand tableofcontents
\end_inset
\end_layout
\begin_layout Standard
A note
\begin_inset Foot
status collapsed
\begin_layout Plain Layout
After all, why not?
\end_layout
\end_inset
 and
\shape italic
emphasized
\shape default
 text.
\end_layout
\begin_layout LyX-Code
10 PRINT 
\begin_inset Quotes eld
\end_inset
HELLO
\begin_inset Quotes erd
\end_inset
\end_layout
\begin_layout Bibliography
\labelwidthstring References
\begin_inset CommandInset bibitem
LatexCommand bibitem
key "lamport"
\end_inset
Lamport, Leslie.
\end_layout
\begin_layout Standard
Done.
\end_layout
\end_body"#;
        let tex = to_latex(doc).unwrap();
        assert!(tex.contains("\\tableofcontents"), "{tex}");
        assert!(tex.contains("\\footnote{After all, why not?}"), "{tex}");
        assert!(tex.contains("\\emph{emphasized}"), "{tex}");
        assert!(tex.contains("10 PRINT \"HELLO\""), "{tex}");
        assert!(!tex.contains("begin_inset"), "{tex}");
        assert!(!tex.contains("begin_layout"), "{tex}");
        assert!(tex.contains("\\begin{thebibliography}"), "{tex}");
        assert!(tex.contains("\\bibitem{lamport}Lamport"), "{tex}");
        assert!(tex.contains("\\end{thebibliography}"), "{tex}");
    }
}
