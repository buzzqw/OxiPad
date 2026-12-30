//! Annotation scanning: labels, references and citations.
//!
//! Port of `core/latex_parser.py::scan_annotations`.  Everything runs on byte
//! offsets; character indices and line/column are computed once at the end for
//! the (comparatively few) results, so the scan stays linear and the Python
//! boundary keeps Python's character semantics.

use std::collections::HashMap;

use crate::{escaped_at_byte, group_span_bytes};

// Mirrors of the frozensets in core/latex_parser.py.  `command_sets()` exposes
// them so a test can fail if they drift.
const LABEL_COMMANDS: &[&str] = &["label"];
const REFERENCE_COMMANDS: &[&str] = &[
    "ref",
    "eqref",
    "pageref",
    "cref",
    "Cref",
    "autoref",
    "nameref",
    "vref",
    "vpageref",
    "cpageref",
    "labelcref",
    "namecref",
    "nameCref",
    "namecrefs",
    "lcnamecref",
    "crefrange",
    "fullref",
    "hyperref",
];
const MULTI_REFERENCE_COMMANDS: &[&str] = &["crefrange"];
const OPAQUE_GROUP_COMMANDS: &[&str] = &["url", "path", "nolinkurl"];
const VERBATIM_COMMANDS: &[&str] = &["verb", "Verb", "lstinline", "mintinline"];
const OPAQUE_ENVIRONMENTS: &[&str] = &[
    "verbatim",
    "verbatim*",
    "Verbatim",
    "BVerbatim",
    "lstlisting",
    "minted",
    "comment",
];
const CITATION_COMMANDS: &[&str] = &[
    "parencite",
    "parencites",
    "textcite",
    "textcites",
    "footcite",
    "footcites",
    "autocite",
    "autocites",
    "smartcite",
    "smartcites",
    "supercite",
    "supercites",
    "nocite",
];

/// The command sets, for the drift test against the Python module.
pub fn command_sets() -> [(&'static str, &'static [&'static str]); 7] {
    [
        ("label", LABEL_COMMANDS),
        ("reference", REFERENCE_COMMANDS),
        ("multi_reference", MULTI_REFERENCE_COMMANDS),
        ("opaque_group", OPAQUE_GROUP_COMMANDS),
        ("verbatim", VERBATIM_COMMANDS),
        ("opaque_environments", OPAQUE_ENVIRONMENTS),
        ("citation", CITATION_COMMANDS),
    ]
}

/// A label or reference token; positions are character indices, the
/// `byte_*` fields are byte offsets in the scanned text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: &'static str,
    pub key: String,
    pub start: usize,
    pub end: usize,
    pub command_start: usize,
    pub byte_start: usize,
    pub byte_end: usize,
}

/// A citation occurrence, with zero-based line and column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Citation {
    pub key: String,
    pub start: usize,
    pub end: usize,
    pub command_start: usize,
    pub byte_start: usize,
    pub byte_end: usize,
    pub line: usize,
    pub column: usize,
}

/// Result of one scan.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AnnotationSpans {
    pub tokens: Vec<Token>,
    pub citations: Vec<Citation>,
}

struct RawToken {
    kind: &'static str,
    key_start: usize,
    key_end: usize,
    command_start: usize,
}

struct RawCitation {
    key_start: usize,
    key_end: usize,
    command_start: usize,
}

fn char_at_byte(text: &str, byte: usize) -> Option<(char, usize)> {
    text[byte..].chars().next().map(|c| (c, c.len_utf8()))
}

/// Skip whitespace and comments (byte offsets).
fn skip_space(text: &str, start: usize) -> usize {
    let bytes = text.as_bytes();
    let mut index = start;
    while index < text.len() {
        let Some((c, width)) = char_at_byte(text, index) else {
            break;
        };
        if c.is_whitespace() {
            index += width;
        } else if bytes[index] == b'%' && !escaped_at_byte(bytes, index) {
            index = match text[index..].find('\n') {
                Some(newline) => index + newline + 1,
                None => text.len(),
            };
        } else {
            break;
        }
    }
    index
}

/// Skip one optional `[...]` argument (byte offsets).
fn skip_bracket_group(text: &str, start: usize) -> usize {
    let bytes = text.as_bytes();
    if start >= bytes.len() || bytes[start] != b'[' {
        return start;
    }
    let mut depth = 1i32;
    let mut index = start + 1;
    while index < bytes.len() {
        if bytes[index] == b'\\' && index + 1 < bytes.len() {
            index += 2;
            continue;
        }
        if bytes[index] == b'[' {
            depth += 1;
        } else if bytes[index] == b']' {
            depth -= 1;
            if depth == 0 {
                return index + 1;
            }
        }
        index += 1;
    }
    bytes.len()
}

/// Skip verbatim/string-like command content (byte offsets).
fn skip_opaque_command(text: &str, name: &str, start: usize) -> usize {
    let length = text.len();
    let mut index = skip_space(text, start);
    if index < length && text.as_bytes()[index] == b'*' {
        index = skip_space(text, index + 1);
    }
    if name == "mintinline" {
        index = skip_bracket_group(text, index);
        index = skip_space(text, index);
        if let Some((content_start, content_end)) = group_span_bytes(text, index, b'{') {
            let _ = content_start;
            index = content_end + 1;
        }
        index = skip_space(text, index);
    } else if name == "lstinline" {
        index = skip_bracket_group(text, index);
        index = skip_space(text, index);
    }
    if index >= length {
        return index;
    }
    let Some((delimiter, width)) = char_at_byte(text, index) else {
        return length;
    };
    let after = index + width;
    let newline = text[after..]
        .find('\n')
        .map_or(length, |found| after + found);
    match text[after..newline].find(delimiter) {
        Some(found) => after + found + width,
        None => newline,
    }
}

/// Skip a verbatim-like environment including its end token (byte offsets).
fn skip_opaque_environment(text: &str, start: usize, name: &str) -> usize {
    let bytes = text.as_bytes();
    let length = bytes.len();
    let mut index = start;
    while index < length {
        // Dentro un ambiente verbatim `%` è testo, non un commento.
        if bytes[index] != b'\\' {
            index += 1;
            continue;
        }
        let command_start = index;
        index += 1;
        let starts_end = text[index..].starts_with("end");
        let next_is_name = index + 3 < length
            && char_at_byte(text, index + 3).is_some_and(|(c, _)| c.is_alphabetic() || c == '@');
        if !starts_end || next_is_name {
            continue;
        }
        if let Some((content_start, content_end)) =
            group_span_bytes(text, skip_space(text, index + 3), b'{')
            && text[content_start..content_end].trim() == name
        {
            return content_end + 1;
        }
        index = index.max(command_start + 1);
    }
    length
}

/// Strip whitespace from a byte span using Python's `str.strip()` semantics.
fn strip_span(text: &str, mut start: usize, mut end: usize) -> (usize, usize) {
    while start < end {
        let Some((c, width)) = char_at_byte(text, start) else {
            break;
        };
        if c.is_whitespace() {
            start += width;
        } else {
            break;
        }
    }
    while end > start {
        let Some(c) = text[start..end].chars().next_back() else {
            break;
        };
        if c.is_whitespace() {
            end -= c.len_utf8();
        } else {
            break;
        }
    }
    (start, end)
}

fn split_reference_argument(
    text: &str,
    start: usize,
    end: usize,
    command_start: usize,
    tokens: &mut Vec<RawToken>,
) {
    let mut part_start = start;
    for position in start..=end {
        if position != end && text.as_bytes()[position] != b',' {
            continue;
        }
        let (key_start, key_end) = strip_span(text, part_start, position);
        if key_start < key_end {
            tokens.push(RawToken {
                kind: "reference",
                key_start,
                key_end,
                command_start,
            });
        }
        part_start = position + 1;
    }
}

fn is_citation_command(name: &str) -> bool {
    // I nomi dei comandi sono ASCII: nessuna copia in minuscolo per
    // ciascuno (centomila su un manuale da 3 MB).
    name.get(..4)
        .is_some_and(|head| head.eq_ignore_ascii_case("cite"))
        || CITATION_COMMANDS.contains(&name)
}

/// Whether `name` is a citation command (`\cite`, `\parencite`, `\nocite`, …).
#[must_use]
pub fn is_citation_command_name(name: &str) -> bool {
    is_citation_command(name)
}

fn is_opaque_environment(name: &str) -> bool {
    OPAQUE_ENVIRONMENTS.contains(&name) || crate::is_verbatim_environment(name)
}

fn in_set(set: &[&str], name: &str) -> bool {
    set.contains(&name)
}

/// Scan label/reference tokens and citations in a single pass.
pub fn scan_annotations(text: &str, want_tokens: bool, want_citations: bool) -> AnnotationSpans {
    let bytes = text.as_bytes();
    let length = bytes.len();
    let mut raw_tokens: Vec<RawToken> = Vec::new();
    let mut raw_citations: Vec<RawCitation> = Vec::new();
    let mut skip_until = 0usize;
    let mut index = 0usize;

    while index < length {
        // Next '%' or '\', like the _SCAN_RE regex.
        let Some(special) = memchr::memchr2(b'%', b'\\', &bytes[index..]).map(|p| p + index) else {
            break;
        };
        index = special + 1;
        if special < skip_until {
            continue;
        }
        if bytes[special] == b'%' {
            if escaped_at_byte(bytes, special) {
                continue;
            }
            skip_until = match text[special..].find('\n') {
                Some(newline) => special + newline + 1,
                None => length,
            };
            continue;
        }

        let Some((name_end, name)) = crate::command_name(text, special) else {
            continue;
        };
        // An escaped backslash ("\\") closes the previous command.
        if escaped_at_byte(bytes, special) {
            continue;
        }
        let command_start = special;
        let index = name_end;

        if in_set(VERBATIM_COMMANDS, name) {
            skip_until = skip_opaque_command(text, name, index);
            continue;
        }
        if in_set(OPAQUE_GROUP_COMMANDS, name) {
            let group_start = skip_space(text, index);
            skip_until = match group_span_bytes(text, group_start, b'{') {
                Some((_, content_end)) => content_end + 1,
                None => length,
            };
            continue;
        }
        if name == "begin" {
            let group_start = skip_space(text, index);
            if let Some((content_start, content_end)) = group_span_bytes(text, group_start, b'{') {
                let environment = text[content_start..content_end].trim();
                if is_opaque_environment(environment) {
                    skip_until = skip_opaque_environment(text, content_end + 1, environment);
                }
            }
            continue;
        }

        if want_citations && is_citation_command(name) {
            // \cites / \parencites accept several optional+mandatory groups.
            let plural = name.ends_with('s') && is_citation_command(&name[..name.len() - 1]);
            let mut cursor = index;
            if cursor < length && bytes[cursor] == b'*' {
                cursor += 1;
            }
            loop {
                for _ in 0..2 {
                    cursor = skip_space(text, cursor);
                    if cursor >= length || bytes[cursor] != b'[' {
                        break;
                    }
                    match group_span_bytes(text, cursor, b'[') {
                        Some((_, content_end)) => cursor = content_end + 1,
                        None => {
                            cursor = length;
                            break;
                        }
                    }
                }
                cursor = skip_space(text, cursor);
                let Some((content_start, content_end)) = group_span_bytes(text, cursor, b'{')
                else {
                    break;
                };
                let mut part_start = content_start;
                for (position, &byte) in bytes[content_start..=content_end]
                    .iter()
                    .enumerate()
                    .map(|(offset, byte)| (content_start + offset, byte))
                {
                    if position != content_end && byte != b',' {
                        continue;
                    }
                    let (key_start, key_end) = strip_span(text, part_start, position);
                    if key_start < key_end {
                        raw_citations.push(RawCitation {
                            key_start,
                            key_end,
                            command_start,
                        });
                    }
                    part_start = position + 1;
                }
                if content_end + 1 > skip_until {
                    skip_until = content_end + 1;
                }
                if !plural {
                    break;
                }
                cursor = content_end + 1;
            }
            continue;
        }

        if !want_tokens {
            continue;
        }
        if !in_set(LABEL_COMMANDS, name) && !in_set(REFERENCE_COMMANDS, name) {
            continue;
        }

        let star = usize::from(text[index..].starts_with('*'));
        let mut argument_start = skip_space(text, index + star);
        let mut groups: Vec<(usize, usize)> = Vec::new();
        let group_limit = if in_set(MULTI_REFERENCE_COMMANDS, name) {
            2
        } else {
            1
        };
        while groups.len() < group_limit {
            let Some(group) = group_span_bytes(text, argument_start, b'{') else {
                break;
            };
            groups.push(group);
            argument_start = skip_space(text, group.1 + 1);
        }

        if name == "hyperref" {
            let bracket_start = skip_space(text, index);
            if bracket_start < length && bytes[bracket_start] == b'[' {
                let bracket_end = skip_bracket_group(text, bracket_start);
                let content_start = bracket_start + 1;
                let content_end = bracket_end.saturating_sub(1).max(content_start);
                if bracket_end > content_start {
                    split_reference_argument(
                        text,
                        content_start,
                        content_end,
                        command_start,
                        &mut raw_tokens,
                    );
                }
                skip_until = bracket_end;
            }
            continue;
        }

        if name == "label" && !groups.is_empty() {
            let (content_start, content_end) = groups[0];
            let (key_start, key_end) = strip_span(text, content_start, content_end);
            if key_start < key_end {
                raw_tokens.push(RawToken {
                    kind: "label",
                    key_start,
                    key_end,
                    command_start,
                });
            }
        } else if in_set(REFERENCE_COMMANDS, name) {
            for (content_start, content_end) in groups {
                split_reference_argument(
                    text,
                    content_start,
                    content_end,
                    command_start,
                    &mut raw_tokens,
                );
            }
        }
        if argument_start > skip_until {
            skip_until = argument_start;
        }
    }

    finish(text, raw_tokens, raw_citations)
}

/// Convert byte offsets to character indices and compute line/column.
fn finish(
    text: &str,
    raw_tokens: Vec<RawToken>,
    raw_citations: Vec<RawCitation>,
) -> AnnotationSpans {
    let mut positions: Vec<usize> =
        Vec::with_capacity(raw_tokens.len() * 3 + raw_citations.len() * 3);
    for token in &raw_tokens {
        positions.extend([token.key_start, token.key_end, token.command_start]);
    }
    for citation in &raw_citations {
        positions.extend([citation.key_start, citation.key_end, citation.command_start]);
    }
    positions.sort_unstable();
    positions.dedup();

    // Byte position -> character index, counting only the gaps between the
    // wanted positions (sorted, all on character boundaries).
    let mut mapping: HashMap<usize, usize> = HashMap::with_capacity(positions.len());
    let (mut counted_byte, mut counted_chars) = (0usize, 0usize);
    for &byte in &positions {
        counted_chars += text[counted_byte..byte].chars().count();
        counted_byte = byte;
        mapping.insert(byte, counted_chars);
    }
    let to_char = |byte: usize| *mapping.get(&byte).unwrap_or(&0);

    // Only citations need line and column.
    let newlines: Vec<usize> = if raw_citations.is_empty() {
        Vec::new()
    } else {
        crate::newline_offsets(text).0
    };

    let tokens = raw_tokens
        .into_iter()
        .map(|token| Token {
            kind: token.kind,
            key: text[token.key_start..token.key_end].to_string(),
            start: to_char(token.key_start),
            end: to_char(token.key_end),
            command_start: to_char(token.command_start),
            byte_start: token.key_start,
            byte_end: token.key_end,
        })
        .collect();
    let citations = raw_citations
        .into_iter()
        .map(|citation| {
            let start = to_char(citation.key_start);
            let end = to_char(citation.key_end);
            let line = newlines.partition_point(|&newline| newline < start);
            let previous = if line > 0 {
                newlines[line - 1]
            } else {
                usize::MAX
            };
            let column = if previous == usize::MAX {
                start
            } else {
                start - previous - 1
            };
            Citation {
                key: text[citation.key_start..citation.key_end].to_string(),
                start,
                end,
                command_start: to_char(citation.command_start),
                byte_start: citation.key_start,
                byte_end: citation.key_end,
                line,
                column,
            }
        })
        .collect();
    AnnotationSpans { tokens, citations }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_and_references() {
        let text = r"\section{A}\label{sec:a} see \ref{sec:b} and \cref{x,y}";
        let spans = scan_annotations(text, true, true);
        let summary: Vec<(&str, &str)> = spans
            .tokens
            .iter()
            .map(|t| (t.kind, t.key.as_str()))
            .collect();
        assert_eq!(
            summary,
            vec![
                ("label", "sec:a"),
                ("reference", "sec:b"),
                ("reference", "x"),
                ("reference", "y")
            ]
        );
        assert_eq!(&text[spans.tokens[0].start..spans.tokens[0].end], "sec:a");
    }

    #[test]
    fn citations_have_line_and_column() {
        let text = "line one\n\\cite{alpha, beta}\n";
        let spans = scan_annotations(text, false, true);
        assert_eq!(spans.citations.len(), 2);
        assert_eq!(spans.citations[0].key, "alpha");
        assert_eq!((spans.citations[0].line, spans.citations[0].column), (1, 6));
        assert_eq!(spans.citations[1].key, "beta");
    }

    #[test]
    fn ignores_comments_and_verbatim() {
        let text =
            "% \\label{commented}\n\\verb|\\label{verb}| \\url{http://x/\\ref{y}}\n\\label{real}";
        let spans = scan_annotations(text, true, true);
        assert_eq!(
            spans
                .tokens
                .iter()
                .map(|t| t.key.as_str())
                .collect::<Vec<_>>(),
            ["real"]
        );
    }

    fn char_indices(text: &str, byte: usize) -> usize {
        text[..byte].chars().count()
    }
    #[test]
    fn refs_inside_formatting_are_found() {
        let text = r"\textbf{vedi \ref{sec:a}} e \emph{\cite{key}}";
        let spans = scan_annotations(text, true, true);
        assert_eq!(
            spans
                .tokens
                .iter()
                .map(|t| t.key.as_str())
                .collect::<Vec<_>>(),
            ["sec:a"]
        );
        assert_eq!(
            spans
                .citations
                .iter()
                .map(|c| c.key.as_str())
                .collect::<Vec<_>>(),
            ["key"]
        );
    }

    #[test]
    fn unclosed_verb_stops_at_newline_and_verbatim_percent_is_literal() {
        let text = "\\verb|non chiuso\n\\label{vera}\n\\begin{verbatim}\n% nota\n\\label{finta}\n\\end{verbatim}\n\\label{vera2}";
        let spans = scan_annotations(text, true, true);
        assert_eq!(
            spans
                .tokens
                .iter()
                .map(|t| t.key.as_str())
                .collect::<Vec<_>>(),
            ["vera", "vera2"]
        );
        // Gli offset byte sono quelli del testo originale.
        let token = &spans.tokens[0];
        assert_eq!(&text[token.byte_start..token.byte_end], "vera");
    }

    #[test]
    fn offsets_are_characters() {
        let text = "àè\\label{città}";
        let spans = scan_annotations(text, true, true);
        let token = &spans.tokens[0];
        assert_eq!(token.key, "città");
        let byte_start = text.find("città").unwrap();
        assert_eq!(token.start, char_indices(text, byte_start));
    }
}
