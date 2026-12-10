//! Compiler-log diagnostics, ported from
//! `core/latex_external_tools.py::parse_latex_diagnostics`.

use std::collections::HashSet;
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
/// messaggio). Le voci di build restano per prime, come in NotePadPQ.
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

/// Auxiliary index/glossary tools requested by LaTeX source.
pub fn detect_latex_auxiliary_tools(text: &str) -> Vec<&'static str> {
    let mut code = String::with_capacity(text.len());
    let mut in_comment = false;
    let mut previous = '\0';
    for character in text.chars() {
        if character == '\n' {
            in_comment = false;
        }
        if !in_comment {
            if character == '%' && previous != '\\' {
                in_comment = true;
            } else {
                code.push(character);
            }
        }
        previous = character;
    }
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
}
