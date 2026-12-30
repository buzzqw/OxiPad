//! Compiler-log diagnostics, ported from
//! `core/latex_external_tools.py::parse_latex_diagnostics`.

use std::collections::HashSet;
use std::path::Path;
use std::sync::OnceLock;

use regex::Regex;

/// One parsed diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub file: Option<String>,
    pub line: Option<usize>,
    pub column: Option<usize>,
    pub message: String,
    pub severity: String,
    pub source: String,
    pub code: Option<String>,
}

fn chktex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"(?i)^\s*(?P<severity>Warning|Error|Info)\s+(?P<code>\d+)\s+in\s+(?P<file>.+?)\s+line\s+(?P<line>\d+)\s*(?:column\s+(?P<column>\d+)\s*)?(?:--\s*)?(?P<message>.*)$"#,
        )
        .expect("constant regex is valid")
    })
}

fn quoted() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"(?i)^\s*["']?(?P<file>.+?)["']?,\s*line\s+(?P<line>\d+)(?:,\s*column\s+(?P<column>\d+))?\s*:\s*(?P<message>.+?)\s*$"#,
        )
        .expect("constant regex is valid")
    })
}

fn file_line() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"(?m)^\s*(?P<file>(?:[A-Za-z]:[\\/])?[^:\n]+?):(?P<line>\d+)(?::(?P<column>\d+))?(?:\s*:\s*|\s+-\s*|\s+)(?P<message>.+?)\s*$"#,
        )
        .expect("constant regex is valid")
    })
}

fn severity_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)\b(error|warning|info|fatal)\b").expect("constant regex is valid")
    })
}

fn parse_number(value: Option<regex::Match<'_>>) -> Option<usize> {
    value.and_then(|found| found.as_str().parse().ok())
}

fn from_captures(captures: &regex::Captures<'_>, source: &str) -> Diagnostic {
    let file = captures.name("file").map(|found| {
        found
            .as_str()
            .trim()
            .trim_matches(|character| character == '"' || character == '\'')
            .to_string()
    });
    let message = captures
        .name("message")
        .map(|found| found.as_str().trim().to_string())
        .unwrap_or_default();
    let mut severity = captures
        .name("severity")
        .map(|found| found.as_str().to_lowercase())
        .unwrap_or_default();
    if severity.is_empty() {
        severity = severity_re()
            .captures(&message)
            .and_then(|found| found.get(1))
            .map(|found| found.as_str().to_lowercase())
            .unwrap_or_else(|| "warning".to_string());
    }
    if severity == "fatal" {
        severity = "error".to_string();
    }
    Diagnostic {
        file,
        line: parse_number(captures.name("line")),
        column: parse_number(captures.name("column")),
        message,
        severity,
        source: source.to_string(),
        code: captures
            .name("code")
            .map(|found| found.as_str().to_string()),
    }
}

/// Deduplication key for one diagnostic.
type DiagnosticKey = (Option<String>, Option<usize>, Option<usize>, String, String);

/// Parse ChkTeX/lacheck/LaTeX `file:line[:column]` diagnostics.
pub fn parse_latex_diagnostics(
    output: &str,
    source: &str,
    default_file: Option<&str>,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut seen: HashSet<DiagnosticKey> = HashSet::new();
    for raw_line in output.lines() {
        let captures = chktex()
            .captures(raw_line)
            .or_else(|| quoted().captures(raw_line))
            .or_else(|| file_line().captures(raw_line));
        let Some(captures) = captures else {
            continue;
        };
        let mut diagnostic = from_captures(&captures, source);
        if diagnostic.file.as_deref().is_none_or(str::is_empty) {
            diagnostic.file = default_file.map(str::to_string);
        }
        let key = (
            diagnostic.file.clone(),
            diagnostic.line,
            diagnostic.column,
            diagnostic.message.clone(),
            diagnostic.source.clone(),
        );
        if seen.insert(key) {
            diagnostics.push(diagnostic);
        }
    }
    diagnostics
}

fn latex_file_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\(([^\s()]+\.(?:tex|ltx|latex|sty|cls|def|cfg|fd|clo))\b")
            .expect("constant regex is valid")
    })
}

fn latex_modern_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"((?:[A-Za-z]:)?[^\s:]+\.(?:tex|ltx|latex|sty|cls|aux)):(\d+):\s*(.+)")
            .expect("constant regex is valid")
    })
}

fn latex_warn_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?:LaTeX|Package|Class)[\w\s]*Warning:\s*(.+)")
            .expect("constant regex is valid")
    })
}

fn latex_box_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?:Overfull|Underfull)\s+\\[hv]box.*").expect("constant regex is valid")
    })
}

fn latex_lref_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"l\.(\d+)").expect("constant regex is valid"))
}

fn latex_warn_line_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)\b(?:on\s+input\s+line|at\s+lines?|on\s+line)\s+(\d+)")
            .expect("constant regex is valid")
    })
}

fn latex_lnum_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^l\.(\d+)").expect("constant regex is valid"))
}

fn has_tex_ext(file: &str) -> bool {
    let lower = file.to_lowercase();
    lower.ends_with(".tex") || lower.ends_with(".ltx") || lower.ends_with(".latex")
}

fn strip_dot_slash(file: &str) -> &str {
    file.strip_prefix("./").unwrap_or(file)
}

/// Sostituisce con spazi i testi dei messaggi (warning, bad box, errori)
/// mantenendo le stesse posizioni in byte: le parentesi dentro i messaggi
/// non devono alterare lo stack dei file aperti.
fn mask_latex_messages(line: &str) -> String {
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    let trimmed = line.trim_start();
    if let Some(rest) = trimmed.strip_prefix('!') {
        let start = line.len() - rest.len() - 1;
        ranges.push((start, line.len()));
    }
    if let Some(captures) = latex_modern_re().captures(line)
        && let Some(found) = captures.get(0)
    {
        ranges.push((found.start(), found.end()));
    }
    for captures in latex_warn_re().captures_iter(line) {
        if let Some(found) = captures.get(0) {
            ranges.push((found.start(), found.end()));
        }
    }
    for captures in latex_box_re().captures_iter(line) {
        if let Some(found) = captures.get(0) {
            ranges.push((found.start(), found.end()));
        }
    }
    if ranges.is_empty() {
        return line.to_string();
    }
    let mut masked = String::with_capacity(line.len());
    for (offset, character) in line.char_indices() {
        let end = offset + character.len_utf8();
        if ranges
            .iter()
            .any(|(start, stop)| offset < *stop && end > *start)
        {
            for _ in 0..character.len_utf8() {
                masked.push(' ');
            }
        } else {
            masked.push(character);
        }
    }
    masked
}

/// Parser completo del `.log` LaTeX (port di `_parse_latex_log`
/// upstream): mantiene lo stack dei file aperti tra parentesi,
/// attribuisce errori `!` (con `l.N` nelle 15 righe seguenti o
/// formato moderno `file:line:`) e warning/bad-box al file e alla
/// riga del punto esatto del log, con dedup.
#[must_use]
pub fn parse_latex_log(output: &str, source_file: Option<&Path>) -> Vec<Diagnostic> {
    let fallback_file = source_file
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let line_refs: Vec<(usize, usize)> = latex_lref_re()
        .captures_iter(output)
        .filter_map(|captures| {
            Some((
                captures.get(0)?.start(),
                captures.get(1)?.as_str().parse().ok()?,
            ))
        })
        .collect();
    let line_at = |offset: usize| -> usize {
        let index = line_refs.partition_point(|(start, _)| *start <= offset);
        if index == 0 {
            0
        } else {
            line_refs[index - 1].1
        }
    };

    let mut diagnostics = Vec::new();
    let mut seen: HashSet<(String, usize, String)> = HashSet::new();
    let mut push = |file: &str, line: usize, message: &str, severity: &str| {
        let key = (file.to_string(), line, message.to_string());
        if seen.insert(key) {
            diagnostics.push(Diagnostic {
                file: (!file.is_empty()).then(|| file.to_string()),
                line: (line > 0).then_some(line),
                column: None,
                message: message.to_string(),
                severity: severity.to_string(),
                source: "latex".to_string(),
                code: None,
            });
        }
    };

    let mut file_stack: Vec<Option<String>> = Vec::new();
    let mut current_file = String::new();
    let mut main_file = String::new();
    let lines: Vec<&str> = output.lines().collect();
    let mut offset = 0usize;
    for (index, raw) in lines.iter().enumerate() {
        // Stack a profondita': ogni `(` apre un livello e ogni `)` ne chiude
        // uno solo; i messaggi sono mascherati prima di scorrere le parentesi.
        let masked = mask_latex_messages(raw);
        let mut file_matches = latex_file_re().captures_iter(&masked).peekable();
        for (byte_index, character) in masked.char_indices() {
            match character {
                '(' => {
                    let matched = file_matches.peek().is_some_and(|captures| {
                        captures
                            .get(0)
                            .is_some_and(|found| found.start() == byte_index)
                    });
                    let file = if matched {
                        let captures = file_matches.next().expect("capture gia' osservata");
                        let file = strip_dot_slash(&captures[1]).to_string();
                        if main_file.is_empty() && has_tex_ext(&file) {
                            main_file = file.clone();
                        }
                        current_file = file.clone();
                        Some(file)
                    } else {
                        None
                    };
                    file_stack.push(file);
                }
                ')' => {
                    if let Some(closed) = file_stack.pop()
                        && closed.is_some()
                    {
                        current_file = file_stack
                            .iter()
                            .rev()
                            .find_map(Clone::clone)
                            .unwrap_or_default();
                    }
                }
                _ => {}
            }
        }

        // Errore `!` solo se il marcatore apre la riga (dopo spazi iniziali).
        let bang = raw.trim_start().strip_prefix('!').and_then(|rest| {
            let msg = rest.trim_start();
            (!msg.is_empty()).then_some(msg.to_string())
        });
        let modern = latex_modern_re().captures(raw);
        if let Some(message) = bang {
            let mut message = message.trim().to_string();
            let mut line_num = 0usize;
            if let Some(captures) = &modern {
                current_file = strip_dot_slash(&captures[1]).to_string();
                line_num = captures[2].parse().unwrap_or(0);
                message = captures[3].trim().to_string();
            } else {
                for next in lines.iter().skip(index + 1).take(14) {
                    if let Some(captures) = latex_lnum_re().captures(next) {
                        line_num = captures[1].parse().unwrap_or(0);
                        break;
                    }
                }
            }
            let effective = if current_file.is_empty() {
                if main_file.is_empty() {
                    fallback_file.clone()
                } else {
                    main_file.clone()
                }
            } else {
                current_file.clone()
            };
            push(&effective, line_num, &message, "error");
        } else if let Some(captures) = &modern {
            let file = strip_dot_slash(&captures[1]).to_string();
            let line_num: usize = captures[2].parse().unwrap_or(0);
            let message = captures[3].trim();
            if has_tex_ext(&file) {
                current_file = file.clone();
            }
            let effective = if file.is_empty() {
                current_file.clone()
            } else {
                file.clone()
            };
            push(&effective, line_num, message, "error");
        }

        let effective = if current_file.is_empty() {
            if main_file.is_empty() {
                fallback_file.clone()
            } else {
                main_file.clone()
            }
        } else {
            current_file.clone()
        };
        for captures in latex_warn_re().captures_iter(raw) {
            let message = captures[1].trim();
            let truncated: String = message.chars().take(120).collect();
            let matched = captures.get(0).map_or("", |found| found.as_str());
            let line_num = latex_warn_line_re()
                .captures(matched)
                .and_then(|found| found[1].parse().ok())
                .unwrap_or_else(|| line_at(offset + captures.get(0).map_or(0, |m| m.start())));
            push(
                &effective,
                line_num,
                &format!("Warning: {truncated}"),
                "warning",
            );
        }
        for captures in latex_box_re().captures_iter(raw) {
            let message = captures[0].trim();
            let truncated: String = message.chars().take(120).collect();
            let line_num = latex_warn_line_re()
                .captures(message)
                .and_then(|found| found[1].parse().ok())
                .unwrap_or_else(|| line_at(offset + captures.get(0).map_or(0, |m| m.start())));
            push(
                &effective,
                line_num,
                &format!("Warning: {truncated}"),
                "warning",
            );
        }
        offset += raw.len() + 1;
    }
    diagnostics
}

/// Parse compiler output with a profile-provided regex. Group numbers are
/// 1-based; `0` disables the optional column. When the regex does not match,
/// no diagnostics are produced (the LaTeX parser is used only for
/// `error_parser = latex`).
#[must_use]
pub fn parse_profile_diagnostics(
    output: &str,
    source: &str,
    default_file: Option<&str>,
    pattern: &str,
    file_group: usize,
    line_group: usize,
    column_group: usize,
) -> Vec<Diagnostic> {
    let Ok(regex) = Regex::new(pattern) else {
        return Vec::new();
    };
    let mut diagnostics = Vec::new();
    let mut seen: HashSet<DiagnosticKey> = HashSet::new();
    for raw_line in output.lines() {
        let Some(captures) = regex.captures(raw_line) else {
            continue;
        };
        let group = |index: usize| {
            (index > 0)
                .then(|| captures.get(index))
                .flatten()
                .map(|found| found.as_str().trim().to_string())
                .filter(|value| !value.is_empty())
        };
        let file = group(file_group).or_else(|| default_file.map(str::to_string));
        let line = group(line_group).and_then(|value| value.parse().ok());
        let column = group(column_group).and_then(|value| value.parse().ok());
        let message = captures
            .get(0)
            .map(|found| found.as_str().trim().to_string())
            .unwrap_or_default();
        let severity = severity_re()
            .captures(&message)
            .and_then(|found| found.get(1))
            .map(|found| found.as_str().to_lowercase())
            .unwrap_or_else(|| "error".to_string());
        let diagnostic = Diagnostic {
            file,
            line,
            column,
            message,
            severity,
            source: source.to_string(),
            code: None,
        };
        let key = (
            diagnostic.file.clone(),
            diagnostic.line,
            diagnostic.column,
            diagnostic.message.clone(),
            diagnostic.source.clone(),
        );
        if seen.insert(key) {
            diagnostics.push(diagnostic);
        }
    }
    diagnostics
}

/// Unisce diagnostiche di build e LSP senza duplicati (stesso file, riga e
/// messaggio). Le voci di build restano per prime, come nell'upstream.
#[must_use]
pub fn merge_diagnostics(build: &[Diagnostic], lsp: &[Diagnostic]) -> Vec<Diagnostic> {
    let mut seen: HashSet<DiagnosticKey> = HashSet::new();
    let mut merged = Vec::with_capacity(build.len() + lsp.len());
    for diagnostic in build.iter().chain(lsp) {
        let key = (
            diagnostic.file.clone(),
            diagnostic.line,
            diagnostic.column,
            diagnostic.message.clone(),
            diagnostic.source.clone(),
        );
        if seen.insert(key) {
            merged.push(diagnostic.clone());
        }
    }
    merged
}

fn auxiliary_patterns() -> [(&'static str, Regex); 3] {
    [
        (
            "makeglossaries",
            Regex::new(r"\\makeglossaries\b").expect("constant regex is valid"),
        ),
        (
            "nomencl",
            Regex::new(r"\\makenomenclature\b").expect("constant regex is valid"),
        ),
        (
            "makeindex",
            Regex::new(r"\\makeindex\b|\\printindex\b").expect("constant regex is valid"),
        ),
    ]
}

fn find_verbatim_end(text: &str) -> Option<(usize, usize)> {
    ["\\end{verbatim}", "\\end{verbatim*}"]
        .iter()
        .filter_map(|marker| text.find(marker).map(|position| (position, marker.len())))
        .min_by_key(|(position, _)| *position)
}

/// Rimuove i commenti `%` rispettando la parita' dei backslash (`\%` e'
/// letterale, `\\%` apre un commento) e ignora il contenuto di
/// `verbatim`/`verbatim*` e `\verb`, mantenendo le righe.
pub(crate) fn strip_tex_comments(text: &str) -> String {
    let mut code = String::with_capacity(text.len());
    let mut in_verbatim = false;
    for raw_line in text.split_inclusive('\n') {
        let (line, newline) = match raw_line.strip_suffix('\n') {
            Some(line) => (line.strip_suffix('\r').unwrap_or(line), true),
            None => (raw_line, false),
        };
        let bytes = line.as_bytes();
        let mut index = 0usize;
        while index < bytes.len() {
            if in_verbatim {
                let rest = &line[index..];
                if let Some((position, marker_len)) = find_verbatim_end(rest) {
                    index += position + marker_len;
                    in_verbatim = false;
                } else {
                    break;
                }
                continue;
            }
            if bytes[index] == b'%' {
                let mut backslashes = 0usize;
                let mut cursor = index;
                while cursor > 0 && bytes[cursor - 1] == b'\\' {
                    backslashes += 1;
                    cursor -= 1;
                }
                if backslashes % 2 == 0 {
                    break;
                }
                code.push('%');
                index += 1;
                continue;
            }
            if line[index..].starts_with("\\begin{verbatim}") {
                in_verbatim = true;
                index += "\\begin{verbatim}".len();
                continue;
            }
            if line[index..].starts_with("\\begin{verbatim*}") {
                in_verbatim = true;
                index += "\\begin{verbatim*}".len();
                continue;
            }
            if line[index..].starts_with("\\verb") {
                let mut cursor = index + "\\verb".len();
                if bytes.get(cursor) == Some(&b'*') {
                    cursor += 1;
                }
                if let Some(delimiter) = line[cursor..].chars().next()
                    && !delimiter.is_ascii_alphabetic()
                    && !delimiter.is_whitespace()
                {
                    let search_start = cursor + delimiter.len_utf8();
                    if let Some(offset) = line[search_start..].find(delimiter) {
                        index = search_start + offset + delimiter.len_utf8();
                        code.push(' ');
                        continue;
                    }
                    break;
                }
            }
            let character = line[index..].chars().next().expect("indice su confine");
            code.push(character);
            index += character.len_utf8();
        }
        if newline {
            code.push('\n');
        }
    }
    code
}

/// Auxiliary index/glossary tools requested by LaTeX source.
pub fn detect_latex_auxiliary_tools(text: &str) -> Vec<&'static str> {
    let code = strip_tex_comments(text);
    auxiliary_patterns()
        .iter()
        .filter(|(_, pattern)| pattern.is_match(&code))
        .map(|(name, _)| *name)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latex_log_tracks_file_stack_and_line_refs() {
        let log = "\
This is pdfTeX, Version 3.14 (TeX Live 2025)
(main.tex
LaTeX Warning: Reference `sec:x' on page 1 undefined on input line 12.
(chapter.tex
! Undefined control sequence.
l.7 \\foo
Overfull \\hbox (10.0pt too wide) in paragraph at lines 3--5
)
)
";
        let diagnostics = parse_latex_log(log, Some(Path::new("main.tex")));
        assert_eq!(diagnostics.len(), 3, "{diagnostics:?}");
        assert_eq!(diagnostics[0].file.as_deref(), Some("main.tex"));
        // Warning con `on input line 12`: la riga viene dal riferimento nel
        // messaggio, non dall'ultimo `l.N` globale.
        assert_eq!(diagnostics[0].line, Some(12));
        assert_eq!(diagnostics[0].severity, "warning");
        assert!(diagnostics[0].message.starts_with("Warning: Reference"));
        assert_eq!(diagnostics[1].file.as_deref(), Some("chapter.tex"));
        assert_eq!(diagnostics[1].line, Some(7));
        assert_eq!(diagnostics[1].severity, "error");
        assert_eq!(diagnostics[1].message, "Undefined control sequence.");
        assert_eq!(diagnostics[2].file.as_deref(), Some("chapter.tex"));
        // `at lines 3--5`: vale la prima riga dell'intervallo.
        assert_eq!(diagnostics[2].line, Some(3));
        assert!(diagnostics[2].message.starts_with("Warning: Overfull"));
    }

    #[test]
    fn latex_log_warning_line_prefers_message_reference() {
        let log = "\
(main.tex
l.40
LaTeX Warning: Reference `sec:x' on page 1 undefined on input line 12.
Overfull \\hbox (10.0pt too wide) in paragraph at lines 3--5
)
";
        let diagnostics = parse_latex_log(log, Some(Path::new("main.tex")));
        assert_eq!(diagnostics.len(), 2, "{diagnostics:?}");
        assert_eq!(diagnostics[0].line, Some(12));
        assert_eq!(diagnostics[1].line, Some(3));
    }

    #[test]
    fn latex_log_bang_in_message_is_not_an_error() {
        let log = "\
(main.tex
LaTeX Warning: Attenzione! Non e' un errore.
Riga con ! dentro il testo.
)
";
        let diagnostics = parse_latex_log(log, Some(Path::new("main.tex")));
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert_eq!(diagnostics[0].severity, "warning");
        assert_eq!(diagnostics[0].file.as_deref(), Some("main.tex"));
        assert!(diagnostics[0].message.starts_with("Warning: Attenzione!"));
    }

    #[test]
    fn latex_log_parentheses_in_messages_keep_file_stack() {
        let log = "\
(main.tex
(chapter.tex
LaTeX Warning: Parentesi chiusa ) nel messaggio.
! Undefined control sequence ) here.
l.9 \\foo
)
)
";
        let diagnostics = parse_latex_log(log, Some(Path::new("main.tex")));
        assert_eq!(diagnostics.len(), 2, "{diagnostics:?}");
        assert_eq!(diagnostics[0].file.as_deref(), Some("chapter.tex"));
        assert_eq!(diagnostics[0].severity, "warning");
        assert_eq!(diagnostics[1].file.as_deref(), Some("chapter.tex"));
        assert_eq!(diagnostics[1].line, Some(9));
        assert_eq!(diagnostics[1].severity, "error");
    }

    #[test]
    fn chktex_quoted_and_file_line_forms_are_parsed() {
        let output = "Warning 1 in doc.tex line 4 -- Missing space after command.\n\"chapters/a.tex\", line 12: Bad spelling.\ndoc.tex:8:3: error: Undefined control sequence.\n";
        let diagnostics = parse_latex_diagnostics(output, "chktex", None);
        assert_eq!(diagnostics.len(), 3);
        assert_eq!(diagnostics[0].file.as_deref(), Some("doc.tex"));
        assert_eq!(diagnostics[0].line, Some(4));
        assert_eq!(diagnostics[0].code.as_deref(), Some("1"));
        assert_eq!(diagnostics[1].file.as_deref(), Some("chapters/a.tex"));
        assert_eq!(diagnostics[2].column, Some(3));
        assert_eq!(diagnostics[2].severity, "error");
    }

    #[test]
    fn profile_regex_groups_are_honoured() {
        let output = "src/app.rs:100:5: error: expected token\nFile \"main.py\", line 15\n";
        let diagnostics = parse_profile_diagnostics(
            output,
            "rust",
            None,
            r"([^:]+):(\d+):(\d+): .*error",
            1,
            2,
            3,
        );
        assert_eq!(diagnostics.len(), 1);
        let diagnostic = &diagnostics[0];
        assert_eq!(diagnostic.file.as_deref(), Some("src/app.rs"));
        assert_eq!(diagnostic.line, Some(100));
        assert_eq!(diagnostic.column, Some(5));
        assert_eq!(diagnostic.severity, "error");
        assert!(
            parse_profile_diagnostics(output, "x", None, "([", 1, 2, 0).is_empty(),
            "una regex non valida non deve produrre diagnosi"
        );
    }

    #[test]
    fn merge_keeps_build_first_and_deduplicates() {
        let build = vec![Diagnostic {
            file: Some("doc.tex".into()),
            line: Some(3),
            column: None,
            message: "Undefined control sequence".into(),
            severity: "error".into(),
            source: "latex".into(),
            code: None,
        }];
        let lsp = vec![
            build[0].clone(),
            Diagnostic {
                source: "texlab".into(),
                ..build[0].clone()
            },
        ];
        let merged = merge_diagnostics(&build, &lsp);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].source, "latex");
    }

    #[test]
    fn auxiliary_tools_ignore_comments() {
        let source = "\\makeindex\n\\makeglossaries\n% \\makenomenclature\n\\makenomenclature";
        assert_eq!(
            detect_latex_auxiliary_tools(source),
            vec!["makeglossaries", "nomencl", "makeindex"]
        );
    }

    #[test]
    fn auxiliary_tools_handle_escaped_percent_and_verbatim() {
        // `\%` e' un percento letterale: il comando resta codice.
        assert_eq!(
            detect_latex_auxiliary_tools("\\% \\makeindex"),
            vec!["makeindex"]
        );
        // `\\%` (parita' dei backslash) apre un commento.
        assert!(detect_latex_auxiliary_tools("\\\\% \\makeindex").is_empty());
        assert!(detect_latex_auxiliary_tools(
            "\\begin{verbatim}\n\\makeindex\n\\end{verbatim}\n\\begin{verbatim*}\n\\makeglossaries\n\\end{verbatim*}"
        )
        .is_empty());
        assert!(detect_latex_auxiliary_tools("\\verb|\\makenomenclature|").is_empty());
    }
}
