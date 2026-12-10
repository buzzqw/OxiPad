//! Pure LaTeX text utilities, ported from `core/latex_text.py`.
//!
//! Open environments, word counts and math state.  Offsets and counts are in
//! **characters**, like Python.

use std::sync::OnceLock;

use oxi_latex_commands::CommandTables;
use regex::Regex;

use crate::strip_latex_comments;

fn begin_end() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\\(begin|end)\{([^}]+)\}").expect("constant regex is valid"))
}

fn begin_end_math() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\\(begin|end)\{([^}]+)\}").expect("constant regex is valid"))
}

fn word_runs() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[\p{L}\p{N}_]+").expect("constant regex is valid"))
}

fn command_with_group() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\\[a-zA-Z]+\*?\s*(\[[^\]]*\])?\s*\{([^}]*)\}")
            .expect("constant regex is valid")
    })
}

fn command_without_group() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\\[a-zA-Z]+\*?\s*(\[[^\]]*\])?").expect("constant regex is valid")
    })
}

fn document_begin() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\\begin\{document\}").expect("constant regex is valid"))
}

fn document_end() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\\end\{document\}").expect("constant regex is valid"))
}

fn braces() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[{}]").expect("constant regex is valid"))
}

fn whitespace() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"[\t\n\x0b\f\r\x1c-\x1f \x85\p{Z}]").expect("constant regex is valid")
    })
}

fn paragraph_break() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\n[\t\n\x0b\f\r\x1c-\x1f \x85\p{Z}]*\n").expect("constant regex is valid")
    })
}

fn prefix_chars(text: &str, limit: usize) -> &str {
    let byte = text
        .char_indices()
        .nth(limit)
        .map_or(text.len(), |(byte, _)| byte);
    &text[..byte]
}

/// True when the character at `index` is preceded by an odd number of
/// backslashes (same rule as `is_latex_escaped`, without rescanning the text).
fn escaped_at(chars: &[char], index: usize) -> bool {
    let mut count = 0usize;
    let mut cursor = index;
    while cursor > 0 && chars[cursor - 1] == '\\' {
        count += 1;
        cursor -= 1;
    }
    count % 2 == 1
}

/// Environments still open just before `(line, col)`, innermost first.
pub fn find_open_environments(text: &str, line: usize, col: usize) -> Vec<String> {
    let all_lines: Vec<&str> = text.split('\n').collect();
    let mut lines: Vec<String> = all_lines
        .iter()
        .take(line)
        .map(|l| (*l).to_string())
        .collect();
    if line < all_lines.len() {
        lines.push(prefix_chars(all_lines[line], col).to_string());
    } else {
        lines.push(String::new());
    }

    let mut stack: Vec<String> = Vec::new();
    for raw_line in lines {
        let code = strip_latex_comments(&raw_line);
        for found in begin_end().captures_iter(&code) {
            let Some(kind) = found.get(1) else { continue };
            let Some(environment) = found.get(2) else {
                continue;
            };
            if kind.as_str() == "begin" {
                stack.push(environment.as_str().to_string());
            } else if let Some(position) =
                stack.iter().rposition(|open| open == environment.as_str())
            {
                stack.remove(position);
            }
        }
    }
    stack.reverse();
    stack
}

/// Word/character/line/paragraph counts of a document body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordCount {
    pub words: usize,
    pub chars: usize,
    pub chars_nospace: usize,
    pub lines: usize,
    pub paragraphs: usize,
}

/// Count words/characters/lines/paragraphs, excluding the preamble and
/// LaTeX commands.
pub fn count_words(text: &str) -> WordCount {
    let text_nc = strip_latex_comments(text);
    let body_start = document_begin()
        .find(&text_nc)
        .map_or(0, |found| found.end());
    let body = &text_nc[body_start..];
    let body = match document_end().find(body) {
        Some(found) => &body[..found.start()],
        None => body,
    };

    let with_groups = command_with_group().replace_all(body, "$2");
    let without_commands = command_without_group().replace_all(&with_groups, " ");
    let body_clean = braces().replace_all(&without_commands, " ");

    WordCount {
        words: word_runs().find_iter(&body_clean).count(),
        chars: text.chars().count(),
        chars_nospace: whitespace().replace_all(text, "").chars().count(),
        lines: text.matches('\n').count() + 1,
        paragraphs: paragraph_break().find_iter(body).count() + 1,
    }
}

/// True when `position` sits inside a math delimiter or math environment.
pub fn is_in_math_mode(text: &str, position: usize) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let limit = position.min(chars.len());
    let mut byte_offsets: Vec<usize> = text.char_indices().map(|(byte, _)| byte).collect();
    byte_offsets.push(text.len());
    let limit_byte = byte_offsets[limit];
    let mut index = 0usize;
    let mut dollar_delimiter: Option<&'static str> = None;
    let mut paired_delimiter: Option<&'static str> = None;
    let mut env_stack: Vec<String> = Vec::new();

    while index < limit {
        if chars[index] == '%' && !escaped_at(&chars, index) {
            index = match chars[index..limit].iter().position(|&c| c == '\n') {
                Some(offset) => index + offset + 1,
                None => limit,
            };
            continue;
        }

        if !env_stack.is_empty() {
            let rest = &text[byte_offsets[index]..limit_byte];
            if let Some(found) = begin_end_math().captures(rest) {
                let name = found
                    .get(2)
                    .map(|value| value.as_str().trim_end_matches('*'))
                    .unwrap_or("");
                if found.get(1).map(|value| value.as_str()) == Some("begin")
                    && CommandTables::get().is_math_env(name)
                {
                    env_stack.push(name.to_string());
                } else if found.get(1).map(|value| value.as_str()) == Some("end")
                    && env_stack.last().is_some_and(|open| open == name)
                {
                    env_stack.pop();
                }
                index += rest[..found.get(0).map_or(0, |value| value.end())]
                    .chars()
                    .count();
                continue;
            }
            index += 1;
            continue;
        }

        if let Some(delimiter) = dollar_delimiter {
            let starts = delimiter
                .chars()
                .enumerate()
                .all(|(offset, expected)| chars.get(index + offset) == Some(&expected));
            if starts && !escaped_at(&chars, index) {
                index += delimiter.chars().count();
                dollar_delimiter = None;
            } else {
                index += 1;
            }
            continue;
        }
        if let Some(delimiter) = paired_delimiter {
            let closer = if delimiter == "\\(" { "\\)" } else { "\\]" };
            let starts = closer
                .chars()
                .enumerate()
                .all(|(offset, expected)| chars.get(index + offset) == Some(&expected));
            if starts && !escaped_at(&chars, index) {
                index += 2;
                paired_delimiter = None;
            } else {
                index += 1;
            }
            continue;
        }

        let escaped = escaped_at(&chars, index);
        if chars.get(index) == Some(&'\\') && matches!(chars.get(index + 1), Some('(' | '[')) {
            paired_delimiter = Some(if chars[index + 1] == '(' {
                "\\("
            } else {
                "\\["
            });
            index += 2;
            continue;
        }
        if chars.get(index) == Some(&'$') && chars.get(index + 1) == Some(&'$') && !escaped {
            dollar_delimiter = Some("$$");
            index += 2;
            continue;
        }
        if chars.get(index) == Some(&'$') && !escaped {
            dollar_delimiter = Some("$");
            index += 1;
            continue;
        }

        let rest = &text[byte_offsets[index]..limit_byte];
        if let Some(found) = begin_end_math().captures(rest) {
            if found.get(1).map(|value| value.as_str()) == Some("begin") {
                let name = found
                    .get(2)
                    .map(|value| value.as_str().trim_end_matches('*'))
                    .unwrap_or("");
                if CommandTables::get().is_math_env(name) {
                    env_stack.push(name.to_string());
                    index += rest[..found.get(0).map_or(0, |value| value.end())]
                        .chars()
                        .count();
                    continue;
                }
            }
        }
        index += if chars[index] == '\\' && index + 1 < limit {
            2
        } else {
            1
        };
    }

    dollar_delimiter.is_some() || paired_delimiter.is_some() || !env_stack.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_environments_ignore_comments_and_close_in_order() {
        let text = "\\begin{a}\\begin{b}\n% \\begin{c}\n";
        assert_eq!(
            find_open_environments(text, 2, 0),
            vec!["b".to_string(), "a".to_string()]
        );
        assert_eq!(
            find_open_environments("\\begin{a}\\end{a}", 0, 16),
            Vec::<String>::new()
        );
    }

    #[test]
    fn word_counts_skip_preamble_and_commands() {
        let text = "\\documentclass{article}\n\\begin{document}\nHello \\textbf{world}!\n\nBye\n\\end{document}";
        let counts = count_words(text);
        assert_eq!(counts.words, 3);
        assert_eq!(counts.lines, text.matches('\n').count() + 1);
        assert_eq!(counts.paragraphs, 2);
    }

    #[test]
    fn math_state_tracks_delimiters_environments_and_comments() {
        assert!(is_in_math_mode("$x$", 1));
        assert!(!is_in_math_mode("$x$", 3));
        assert!(is_in_math_mode("\\begin{equation}x", 16));
        assert!(!is_in_math_mode("% $x$\nx", 6));
        assert!(is_in_math_mode("\\[x\\]", 2));
    }
}
