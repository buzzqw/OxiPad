//! Tabular column checks, ported from `core/latex_checks.py`.
//!
//! All offsets are **character** offsets, like the Python implementation: the
//! Qt editor reports them in characters, not bytes.

use std::collections::HashSet;
use std::sync::OnceLock;

use regex::Regex;

use crate::strip_latex_comments;

const COL_CHARS: &[char] = &[
    'l', 'c', 'r', 'p', 'm', 'b', 'L', 'C', 'R', 'X', 'J', 'Q', 'Y', 'S',
];
const TBLR_ENVS: &[&str] = &["tblr", "longtblr", "talltblr"];
const TABULAR_ENVS: &[&str] = &[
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

fn begin_env() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\\begin\{([^}]+)\}").expect("constant regex is valid"))
}

fn begin_end() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\\(begin|end)\{([^}]+)\}").expect("constant regex is valid"))
}

fn leading_rule() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"^\s*\\(?:hline|toprule|midrule|bottomrule|addlinespace(?:\s*\[[^\]]*\])?|cline\s*\{[^}]*\}|cmidrule(?:\s*\([^)]*\))?(?:\s*\[[^\]]*\])?\s*\{[^}]*\})\s*",
        )
        .expect("constant regex is valid")
    })
}

fn colspec_key() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\bcolspec\s*=\s*").expect("constant regex is valid"))
}

fn multicolumn() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\\multicolumn\s*\{").expect("constant regex is valid"))
}

fn length_macro() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\\[A-Za-z]+$").expect("constant regex is valid"))
}

fn length_unit() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^[0-9]+(\.[0-9]+)?\s*(pt|mm|cm|in|em|ex|bp|sp|pc|dd|cc|mu|\\[A-Za-z]+)$")
            .expect("constant regex is valid")
    })
}

fn length_frac() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^[0-9.]+\\[A-Za-z]+$").expect("constant regex is valid"))
}

/// One warning produced by [`tabular_column_issues`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabularIssue {
    /// A row whose effective column count differs from the declaration.
    Row {
        line: usize,
        col_line: usize,
        col_start: usize,
        col_end: usize,
        msg: String,
        highlight_start: i64,
        highlight_end: i64,
    },
    /// The declaration itself has more columns than any row uses.
    Spec {
        line: usize,
        col_line: usize,
        col_start: usize,
        col_end: usize,
        msg: String,
        excess_positions: Vec<usize>,
    },
}

/// Content and end offset of the `{...}` group at `start`.
pub fn read_group(text: &[char], start: usize) -> Option<(String, usize)> {
    if start >= text.len() || text[start] != '{' {
        return None;
    }
    let mut depth = 1;
    let mut index = start + 1;
    while index < text.len() {
        let character = text[index];
        if character == '\\' && index + 1 < text.len() {
            index += 2;
            continue;
        }
        if character == '{' {
            depth += 1;
        } else if character == '}' {
            depth -= 1;
            if depth == 0 {
                return Some((text[start + 1..index].iter().collect(), index + 1));
            }
        }
        index += 1;
    }
    None
}

/// [`read_group`] for a `&str` input.
pub fn read_group_text(text: &str, start: usize) -> Option<(String, usize)> {
    let chars: Vec<char> = text.chars().collect();
    read_group(&chars, start)
}

/// True when `spec` is a width argument rather than a column spec.
pub fn looks_like_length(spec: &str) -> bool {
    let stripped = spec.trim();
    length_macro().is_match(stripped)
        || length_unit().is_match(stripped)
        || length_frac().is_match(stripped)
}

/// Unescaped, top-level `&` positions in a table row.
pub fn separator_positions(row: &str) -> Vec<usize> {
    let mut positions = Vec::new();
    let mut depth = 0usize;
    let mut skip_until = 0usize;
    for (index, character) in row.chars().enumerate() {
        if index < skip_until {
            continue;
        }
        match character {
            '\\' => skip_until = index + 2,
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            '&' if depth == 0 => positions.push(index),
            _ => {}
        }
    }
    positions
}

/// `\multicolumn{n}` counts in a row.
pub fn multicolumn_counts(row: &str) -> Vec<usize> {
    if !row.contains("\\multicolumn") {
        return Vec::new();
    }
    let chars: Vec<char> = row.chars().collect();
    let mut counts = Vec::new();
    for found in multicolumn().find_iter(row) {
        let start = row[..found.end()].chars().count() - 1;
        let Some((count, _)) = read_group(&chars, start) else {
            continue;
        };
        if let Ok(value) = count.trim().parse::<usize>() {
            counts.push(value);
        }
    }
    counts
}

fn tabular_col_positions(spec: &[char], base_offset: usize) -> Vec<usize> {
    const MAX_COLS: usize = 4096;
    const MAX_DEPTH: usize = 16;
    fn inner(spec: &[char], base_offset: usize, depth: usize) -> Vec<usize> {
        if depth > MAX_DEPTH {
            return Vec::new();
        }
        let mut positions = Vec::new();
        let mut index = 0usize;
        while index < spec.len() {
            if positions.len() >= MAX_COLS {
                break;
            }
            let character = spec[index];
            if character == '\\' {
                index += 1;
                while index < spec.len() && (spec[index].is_alphabetic() || spec[index] == '@') {
                    index += 1;
                }
                continue;
            }
            if character == '*' {
                let mut cursor = index + 1;
                while cursor < spec.len() && spec[cursor].is_whitespace() {
                    cursor += 1;
                }
                if let Some((number, after_number)) = read_group(spec, cursor) {
                    let mut rep_cursor = after_number;
                    while rep_cursor < spec.len() && spec[rep_cursor].is_whitespace() {
                        rep_cursor += 1;
                    }
                    if let Some((repeated, after_repeated)) = read_group(spec, rep_cursor) {
                        if let Ok(repeat_count) = number.trim().parse::<usize>() {
                            let repeat_count = repeat_count.min(MAX_COLS);
                            if repeat_count > 0 {
                                let repeated_chars: Vec<char> = repeated.chars().collect();
                                let sub =
                                    inner(&repeated_chars, base_offset + rep_cursor + 1, depth + 1);
                                'repeat: for _ in 0..repeat_count {
                                    for position in &sub {
                                        if positions.len() >= MAX_COLS {
                                            break 'repeat;
                                        }
                                        positions.push(*position);
                                    }
                                }
                            }
                            index = after_repeated;
                            continue;
                        }
                    }
                }
            }
            if COL_CHARS.contains(&character) {
                positions.push(base_offset + index);
                index += 1;
                if matches!(character, 'p' | 'm' | 'b') && index < spec.len() && spec[index] == '{'
                {
                    if let Some((_, end)) = read_group(spec, index) {
                        index = end;
                    }
                } else if index < spec.len() && spec[index] == '[' {
                    if let Some(close) = spec[index..].iter().position(|&c| c == ']') {
                        index += close + 1;
                    }
                }
                continue;
            }
            if matches!(character, '>' | '<' | '!' | '@') && index + 1 < spec.len() {
                if let Some((_, end)) = read_group(spec, index + 1) {
                    index = end;
                    continue;
                }
            }
            index += 1;
        }
        positions
    }
    inner(spec, base_offset, 0)
}

/// Number of columns declared by a tabular column spec (`|l|c|r|` -> 3).
pub fn count_tabular_cols(col_spec: &str) -> usize {
    let chars: Vec<char> = col_spec.chars().collect();
    tabular_col_positions(&chars, 0).len().max(1)
}

/// Effective columns of a row, honouring `\multicolumn`.
pub fn count_row_cols(row: &str) -> usize {
    let extra: usize = multicolumn_counts(row)
        .into_iter()
        .map(|count| count.saturating_sub(1))
        .sum();
    (separator_positions(row).len() + 1 + extra).max(1)
}

/// Offset of the n-th (1-based) `&` in `row`, or -1.
pub fn nth_ampersand_pos(row: &str, n: usize) -> i64 {
    let positions = separator_positions(row);
    if n > 0 && n <= positions.len() {
        positions[n - 1] as i64
    } else {
        -1
    }
}

fn extract_tblr_col_spec(after_begin: &str, offset: usize) -> (Option<String>, i64, i64) {
    let Some(found) = colspec_key().find(after_begin) else {
        return (None, -1, -1);
    };
    let start_byte = found.end();
    let start = after_begin[..start_byte].chars().count();
    let chars: Vec<char> = after_begin.chars().collect();
    let mut cursor = start;
    while cursor < chars.len() && chars[cursor].is_whitespace() {
        cursor += 1;
    }
    match read_group(&chars, cursor) {
        Some((spec, end)) => (Some(spec), (offset + cursor) as i64, (offset + end) as i64),
        None => (None, -1, -1),
    }
}

/// Column spec following `\begin{env}`; `(spec, start, end)` or `(None,-1,-1)`.
pub fn extract_col_spec(
    after_begin: &str,
    offset: usize,
    env_name: &str,
) -> (Option<String>, i64, i64) {
    if TBLR_ENVS.contains(&env_name) {
        return extract_tblr_col_spec(after_begin, offset);
    }
    let two_arg = ["tabular*", "tabularx", "tabulary", "xltabular"];
    let chars: Vec<char> = after_begin.chars().collect();
    let mut brace_depth = 0usize;
    let mut groups_found = 0usize;
    let mut start = 0usize;
    let mut groups: Vec<(String, usize, usize)> = Vec::new();
    for (index, character) in chars.iter().enumerate() {
        if *character == '{' {
            if brace_depth == 0 {
                groups_found += 1;
                start = index;
            }
            brace_depth += 1;
        } else if *character == '}' {
            brace_depth = brace_depth.saturating_sub(1);
            if brace_depth == 0 {
                let spec: String = chars[start + 1..index].iter().collect();
                groups.push((spec, offset + start, offset + index + 1));
                if groups_found == 2 {
                    break;
                }
            }
        }
    }
    if groups.is_empty() {
        return (None, -1, -1);
    }
    if groups.len() == 1 {
        let (spec, start, end) = groups.remove(0);
        return (Some(spec), start as i64, end as i64);
    }
    let preferred = usize::from(two_arg.contains(&env_name));
    let other = 1 - preferred;
    let chosen = if looks_like_length(&groups[preferred].0) && !looks_like_length(&groups[other].0)
    {
        &groups[other]
    } else {
        &groups[preferred]
    };
    (Some(chosen.0.clone()), chosen.1 as i64, chosen.2 as i64)
}

fn strip_leading_rules(row: &str) -> &str {
    let mut rest = row;
    while let Some(found) = leading_rule().find(rest) {
        rest = &rest[found.end()..];
    }
    rest
}

/// Absolute offsets of column characters; with `excess_count > 0` only the
/// last ones, de-duplicated.
pub fn excess_col_positions(col_spec: &str, line_offset: usize, excess_count: usize) -> Vec<usize> {
    let chars: Vec<char> = col_spec.chars().collect();
    let mut positions = tabular_col_positions(&chars, line_offset);
    if excess_count > 0 && positions.len() > excess_count {
        positions = positions[positions.len() - excess_count..].to_vec();
    }
    let mut seen = HashSet::new();
    positions.retain(|position| seen.insert(*position));
    positions
}

fn environment_issues(text: &str, already_stripped: bool) -> Vec<TabularIssue> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut issues: Vec<TabularIssue> = Vec::new();
    let mut index = 0usize;
    while index < lines.len() {
        let stripped = if already_stripped {
            lines[index].to_string()
        } else {
            strip_latex_comments(lines[index])
        };
        if !stripped.contains("\\begin") {
            index += 1;
            continue;
        }
        let Some(begin) = begin_env().captures(&stripped) else {
            index += 1;
            continue;
        };
        let Some(environment) = begin.get(1).map(|found| found.as_str()) else {
            index += 1;
            continue;
        };
        if !TABULAR_ENVS.contains(&environment) {
            index += 1;
            continue;
        }
        let after_begin_byte = begin.get(0).map(|found| found.end()).unwrap_or(0);
        let after_begin: String = stripped[after_begin_byte..].to_string();
        let offset = stripped[..after_begin_byte].chars().count();
        let (col_spec, spec_start, spec_end) = extract_col_spec(&after_begin, offset, environment);
        let Some(col_spec) = col_spec else {
            index += 1;
            continue;
        };
        let declared = count_tabular_cols(&col_spec);

        let mut depth = 1i64;
        let mut end_line: Option<usize> = None;
        let mut end_col = -1i64;
        for (row_index, line) in lines.iter().enumerate().skip(index + 1) {
            let scan = if already_stripped {
                (*line).to_string()
            } else {
                strip_latex_comments(line)
            };
            if scan.contains("\\begin") || scan.contains("\\end") {
                for found in begin_end().captures_iter(&scan) {
                    depth += if found.get(1).map(|value| value.as_str()) == Some("begin") {
                        1
                    } else {
                        -1
                    };
                    if depth <= 0 {
                        end_line = Some(row_index);
                        end_col = found.get(0).map(|value| value.start()).unwrap_or(0) as i64;
                        break;
                    }
                }
            }
            if end_line == Some(row_index) {
                break;
            }
        }

        let row_limit = end_line.map_or(lines.len(), |line| line + 1);
        let mut any_mismatch = false;
        let mut max_actual = 0usize;
        let mut row_issues: Vec<TabularIssue> = Vec::new();
        let mut inner_depth = 0i64;
        for (row, line) in lines.iter().enumerate().take(row_limit).skip(index + 1) {
            let mut row_text = if already_stripped {
                (*line).to_string()
            } else {
                strip_latex_comments(line)
            };
            if end_line == Some(row) && end_col >= 0 {
                row_text = row_text.chars().take(end_col as usize).collect();
            }
            if row_text.trim().is_empty() {
                continue;
            }

            if row_text.contains("\\begin") || row_text.contains("\\end") {
                let mut delta = 0i64;
                for found in begin_end().captures_iter(&row_text) {
                    delta += if found.get(1).map(|value| value.as_str()) == Some("begin") {
                        1
                    } else {
                        -1
                    };
                }
                if inner_depth > 0 || delta != 0 || !row_text.contains('&') {
                    inner_depth = (inner_depth + delta).max(0);
                    continue;
                }
            } else if inner_depth > 0 {
                continue;
            }

            let stripped_rule = strip_leading_rules(&row_text);
            if stripped_rule.trim().is_empty() {
                continue;
            }
            if !TBLR_ENVS.contains(&environment) {
                let has_amp = stripped_rule.contains('&');
                let has_eol = stripped_rule.contains("\\\\")
                    && !stripped_rule.trim_start().starts_with("\\\\");
                if !has_amp && !has_eol {
                    continue;
                }
            }
            let actual = count_row_cols(&row_text);
            max_actual = max_actual.max(actual);
            if actual != declared {
                any_mismatch = true;
                let mut highlight_start = -1i64;
                if actual > declared {
                    highlight_start = nth_ampersand_pos(&row_text, declared);
                }
                let spec_label = if TBLR_ENVS.contains(&environment) {
                    format!("{{colspec={{{col_spec}}}}}")
                } else {
                    format!("{{{col_spec}}}")
                };
                let msg = format!(
                    "Colonne: {actual} nella riga, {declared} dichiarate in \\begin{{{environment}}}{spec_label}"
                );
                row_issues.push(TabularIssue::Row {
                    line: row,
                    col_line: index,
                    col_start: spec_start as usize,
                    col_end: spec_end as usize,
                    msg,
                    highlight_start,
                    highlight_end: if highlight_start >= 0 {
                        row_text.chars().count() as i64
                    } else {
                        -1
                    },
                });
            }
        }

        if any_mismatch {
            let (msg, excess_positions) = if declared > max_actual && max_actual > 0 {
                let excess =
                    excess_col_positions(&col_spec, spec_start as usize + 1, declared - max_actual);
                (
                    format!(
                        "Scheda colonne '{col_spec}' ({declared} col) ha {} colonna/e di troppo (le righe ne usano al massimo {max_actual})",
                        declared - max_actual
                    ),
                    excess,
                )
            } else {
                issues.extend(row_issues);
                (
                    format!(
                        "Scheda colonne '{col_spec}' ({declared} col) non corrisponde alle righe della tabella"
                    ),
                    Vec::new(),
                )
            };
            issues.push(TabularIssue::Spec {
                line: index,
                col_line: index,
                col_start: spec_start as usize,
                col_end: spec_end as usize,
                msg,
                excess_positions,
            });
        }

        index = end_line.map_or(lines.len(), |line| line + 1);
    }
    issues
}

/// Warn when table rows disagree with their declared column count.
pub fn tabular_column_issues(text: &str, already_stripped: bool) -> Vec<TabularIssue> {
    environment_issues(text, already_stripped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separators_ignore_escaped_and_nested_ampersands() {
        assert_eq!(separator_positions(r"a \& b & c"), vec![7]);
        assert_eq!(separator_positions(r"a {x & y} & c"), vec![10]);
    }

    #[test]
    fn column_specs_skip_modifiers_and_lengths() {
        assert_eq!(count_tabular_cols("|l|c|r|"), 3);
        assert_eq!(count_tabular_cols(r"*{2}{c}"), 2);
        assert_eq!(count_tabular_cols(r"l>{\centering}lp{2cm}"), 3);
        assert_eq!(count_tabular_cols("|l|X[c]|X[2,m]|"), 3);
        assert_eq!(
            excess_col_positions(r"l>{\centering}lp{2cm}", 0, 1),
            vec![15]
        );
    }

    #[test]
    fn rows_honour_multicolumn() {
        assert_eq!(count_row_cols(r"\multicolumn{2}{c}{x} & y"), 3);
    }

    #[test]
    fn tblr_colspec_is_extracted() {
        let text = "\\begin{longtblr}[caption={A {nested} caption}]{colspec={lcr}, hlines}\n";
        let after = &text[text.find("\\begin{longtblr}").unwrap() + "\\begin{longtblr}".len()..];
        let (spec, _, _) = extract_col_spec(after, 0, "longtblr");
        assert_eq!(spec.as_deref(), Some("lcr"));
    }
}
