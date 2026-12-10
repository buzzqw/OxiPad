//! Section-level LaTeX refactoring, ported from `core/latex_structure.py`.
//!
//! Promote/demote shifts a sectioning command and its whole subtree by one
//! level.  Edits are expressed per line so the UI can apply them through the
//! editor's undo stack without replacing the whole document.
//!
//! The Python module mixes character offsets (regex on `str`) with line and
//! column arithmetic.  Here everything is byte-based internally, with a single
//! byte -> character conversion at the end, so the returned columns keep
//! Python's meaning.

use std::sync::OnceLock;

use fancy_regex::Regex;

use crate::mask_latex_comments;

/// Sectioning levels, from the outermost to the innermost.
pub const SECTION_LEVELS: [&str; 7] = [
    "part",
    "chapter",
    "section",
    "subsection",
    "subsubsection",
    "paragraph",
    "subparagraph",
];

/// Replace `line[start_column:end_column]` with `replacement`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionEdit {
    pub line: usize,
    pub start_column: usize,
    pub end_column: usize,
    pub replacement: String,
}

/// Replace a possibly multi-line selection with `replacement`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionEdit {
    pub start_line: usize,
    pub start_column: usize,
    pub end_line: usize,
    pub end_column: usize,
    pub replacement: String,
}

/// Wrap `selected` in `\begin{environment}` / `\end`.
pub fn wrap_with_environment(selected: &str, environment: &str, options: &str) -> String {
    let mut opening = format!("\\begin{{{environment}}}");
    if !options.is_empty() {
        opening.push_str(&format!("[{options}]"));
    }
    let body = selected.trim_end_matches('\n');
    format!("{opening}\n{body}\n\\end{{{environment}}}")
}

/// Byte offset of every character boundary (for byte -> char conversion).
fn char_boundaries(text: &str) -> Vec<usize> {
    text.char_indices().map(|(byte, _)| byte).collect()
}

/// Character index for a byte offset on a char boundary.
fn to_char(boundaries: &[usize], byte: usize) -> usize {
    match boundaries.binary_search(&byte) {
        Ok(index) => index,
        Err(insert) => insert,
    }
}

/// Character positions of the newlines.
fn newline_chars(text: &str) -> Vec<usize> {
    text.char_indices()
        .enumerate()
        .filter(|&(_, (_, c))| c == '\n')
        .map(|(char_index, _)| char_index)
        .collect()
}

/// `(line, column)` for a character offset.
fn line_and_column(newlines: &[usize], offset: usize) -> (usize, usize) {
    let line = newlines.partition_point(|&newline| newline < offset);
    let line_start = if line > 0 { newlines[line - 1] + 1 } else { 0 };
    (line, offset - line_start)
}

struct MathPattern {
    regex: Regex,
    kind: &'static str,
}

fn math_patterns() -> &'static [MathPattern] {
    static PATTERNS: OnceLock<Vec<MathPattern>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        // Same expressions as _MATH_PATTERNS; `(?s)` is re.DOTALL.
        let sources = [
            (r"(?<!\\)\$\$(.+?)(?<!\\)\$\$", "dollar2"),
            (r"\\\[(.*?)\\\]", "bracket"),
            (r"\\\((.*?)\\\)", "paren"),
            (r"\\begin\{(equation|align)(\*?)\}(.*?)\\end\{\1\2\}", "env"),
            (r"(?<!\$)(?<!\\)\$([^$\n]+?)(?<!\\)\$(?!\$)", "inline"),
        ];
        sources
            .iter()
            .map(|(source, kind)| MathPattern {
                // INVARIANT: constant patterns, exercised by the tests.
                regex: Regex::new(&format!("(?s){source}")).expect("constant regex is valid"),
                kind,
            })
            .collect()
    })
}

/// Cycle the math delimiters around the cursor.
///
/// `$...$` <-> `\(...\)`, `$$...$$` -> `\[...\]`, `\[...\]` -> `equation*` ->
/// `align*` -> `\[...\]`.  Converting `align*` back to `\[...\]` is refused
/// when the body contains `&`.
pub fn toggle_math_delimiters(
    text: &str,
    line_index: usize,
    column: usize,
) -> Option<SelectionEdit> {
    if text.is_empty() {
        return None;
    }
    let newlines = newline_chars(text);
    if line_index > newlines.len() {
        return None;
    }
    let line_start = if line_index > 0 {
        newlines[line_index - 1] + 1
    } else {
        0
    };
    let offset = line_start + column;
    let masked = mask_latex_comments(text);
    let boundaries = char_boundaries(&masked);
    let chars: Vec<char> = text.chars().collect();

    let mut best: Option<(usize, usize, &'static str, fancy_regex::Captures<'_>)> = None;
    for pattern in math_patterns() {
        let Ok(mut matches) = pattern
            .regex
            .captures_iter(&masked)
            .collect::<Result<Vec<_>, _>>()
        else {
            continue;
        };
        for captures in matches.drain(..) {
            let Some(whole) = captures.get(0) else {
                continue;
            };
            let start = to_char(&boundaries, whole.start());
            let end = to_char(&boundaries, whole.end());
            if !(start <= offset && offset <= end) {
                continue;
            }
            if best
                .as_ref()
                .is_none_or(|(best_start, best_end, _, _)| (end - start) < (best_end - best_start))
            {
                best = Some((start, end, pattern.kind, captures));
            }
        }
    }
    let (_start, _end, kind, captures) = best?;

    let group = |index: usize| -> Option<String> {
        let m = captures.get(index)?;
        let start = to_char(&boundaries, m.start());
        let end = to_char(&boundaries, m.end());
        Some(chars[start..end].iter().collect())
    };

    let replacement: String = match kind {
        "inline" => format!("\\({}\\)", group(1)?),
        "paren" => format!("${}$", group(1)?),
        "dollar2" => format!("\\[{}\\]", group(1)?),
        "bracket" => format!("\\begin{{equation*}}{}\\end{{equation*}}", group(1)?),
        "env" => {
            let environment = group(1)?;
            let starred = group(2).is_some_and(|s| s == "*");
            let inner = group(3)?;
            if !starred {
                return None;
            }
            if environment == "equation" {
                format!("\\begin{{align*}}{inner}\\end{{align*}}")
            } else if inner.contains('&') {
                return None;
            } else {
                format!("\\[{inner}\\]")
            }
        }
        _ => return None,
    };

    let whole = captures.get(0)?;
    let start = to_char(&boundaries, whole.start());
    let end = to_char(&boundaries, whole.end());
    let (start_line, start_column) = line_and_column(&newlines, start);
    let (end_line, end_column) = line_and_column(&newlines, end);
    Some(SelectionEdit {
        start_line,
        start_column,
        end_line,
        end_column,
        replacement,
    })
}

/// `(start, end, level, starred)` for real section commands, in character offsets.
fn section_spans(text: &str) -> Vec<(usize, usize, usize, bool)> {
    let masked = mask_latex_comments(text);
    let boundaries = char_boundaries(&masked);
    let bytes = masked.as_bytes();
    let mut spans = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        let Some(backslash) = masked[index..].find('\\').map(|p| p + index) else {
            break;
        };
        index = backslash + 1;
        let Some((command_end, name)) = crate::command_name(&masked, backslash) else {
            continue;
        };
        let Some(level) = SECTION_LEVELS.iter().position(|&level| level == name) else {
            continue;
        };
        let starred = bytes.get(command_end) == Some(&b'*');
        let mut cursor = command_end + usize::from(starred);
        while cursor < bytes.len() && matches!(bytes[cursor], b' ' | b'\t') {
            cursor += 1;
        }
        // \sectioning{...} or \sectionfoo must not be treated as a section.
        if cursor >= bytes.len() || !matches!(bytes[cursor], b'[' | b'{') {
            continue;
        }
        spans.push((
            to_char(&boundaries, backslash),
            to_char(&boundaries, command_end + usize::from(starred)),
            level,
            starred,
        ));
    }
    spans
}

/// Edits that promote/demote the section at `line_index`.
///
/// The whole subtree (until the next section at the same or a higher level)
/// is shifted.  An empty list means the operation is not possible.
pub fn section_shift_edits(text: &str, line_index: usize, delta: i32) -> Vec<SectionEdit> {
    if text.is_empty() || delta == 0 {
        return Vec::new();
    }
    let spans = section_spans(text);
    if spans.is_empty() {
        return Vec::new();
    }
    let newlines = newline_chars(text);

    let line_of = |offset: usize| newlines.partition_point(|&newline| newline < offset);

    let with_lines: Vec<((usize, usize, usize, bool), usize)> =
        spans.iter().map(|&span| (span, line_of(span.0))).collect();
    let mut current: Option<usize> = None;
    for (index, (_span, line)) in with_lines.iter().enumerate() {
        if *line <= line_index {
            current = Some(index);
        } else {
            break;
        }
    }
    let Some(current) = current else {
        return Vec::new();
    };

    let current_level = with_lines[current].0.2;
    let mut end = with_lines.len();
    for (index, (span, _line)) in with_lines.iter().enumerate().skip(current + 1) {
        if span.2 <= current_level {
            end = index;
            break;
        }
    }
    let subtree = &with_lines[current..end];
    for (span, _line) in subtree {
        let target = span.2 as i32 + delta;
        if target < 0 || target >= SECTION_LEVELS.len() as i32 {
            return Vec::new();
        }
    }

    let mut edits = Vec::with_capacity(subtree.len());
    for (span, line) in subtree.iter().rev() {
        let (start, stop, level, starred) = *span;
        let line_start = if *line > 0 {
            newlines[*line - 1] + 1
        } else {
            0
        };
        let target = (level as i32 + delta) as usize;
        edits.push(SectionEdit {
            line: *line,
            start_column: start - line_start,
            end_column: stop - line_start,
            replacement: format!(
                "\\{}{}",
                SECTION_LEVELS[target],
                if starred { "*" } else { "" }
            ),
        });
    }
    edits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_selection() {
        assert_eq!(
            wrap_with_environment("a\nb\n", "itemize", ""),
            "\\begin{itemize}\na\nb\n\\end{itemize}"
        );
        assert_eq!(
            wrap_with_environment("x", "equation", "split"),
            "\\begin{equation}[split]\nx\n\\end{equation}"
        );
    }

    #[test]
    fn shifts_a_subtree() {
        // Shifting the subsection moves only its own subtree, not its parent.
        let text = "\\section{A}\na\n\\subsection{B}\n\\subsubsection{C}\nb\n\\section{D}\n";
        let edits = section_shift_edits(text, 2, 1);
        assert_eq!(edits.len(), 2);
        // Applied bottom-up: the deepest section first.
        assert_eq!(edits[0].line, 3);
        assert_eq!(edits[0].replacement, "\\paragraph");
        assert_eq!(edits[1].line, 2);
        assert_eq!(edits[1].replacement, "\\subsubsection");
        // A single subsection with no children yields one edit.
        let edits = section_shift_edits("\\section{A}\na\n\\subsection{B}\nb\n", 2, 1);
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].replacement, "\\subsubsection");
    }

    #[test]
    fn refuses_shift_out_of_range() {
        let text = "\\part{A}\n";
        assert!(section_shift_edits(text, 0, -1).is_empty());
    }

    #[test]
    fn toggles_inline_math() {
        let text = "before $x + y$ after";
        let edit = toggle_math_delimiters(text, 0, 10).unwrap();
        assert_eq!(edit.replacement, "\\(x + y\\)");
        assert_eq!((edit.start_column, edit.end_column), (7, 14));
    }

    #[test]
    fn toggles_bracket_to_equation() {
        let text = "\\[a b\\]\n";
        let edit = toggle_math_delimiters(text, 0, 2).unwrap();
        assert_eq!(edit.replacement, "\\begin{equation*}a b\\end{equation*}");
    }

    #[test]
    fn ignores_escaped_dollar() {
        let text = "cost \\$5 and $x$";
        let edit = toggle_math_delimiters(text, 0, 14).unwrap();
        assert_eq!(edit.replacement, "\\(x\\)");
    }
}
