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

/// Lunghezza in byte del carattere UTF-8 che inizia a `byte` (1 se invalido).
fn char_len_at(text: &str, byte: usize) -> usize {
    text.get(byte..)
        .and_then(|rest| rest.chars().next())
        .map_or(1, char::len_utf8)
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

/// True when `position` (character index) sits inside a math delimiter or
/// math environment. Scans bytes without allocating `Vec<char>`.
pub fn is_in_math_mode(text: &str, position: usize) -> bool {
    let limit_byte = text
        .char_indices()
        .nth(position)
        .map_or(text.len(), |(byte, _)| byte);
    let bytes = text.as_bytes();
    let mut index = 0usize;
    let mut dollar_delimiter: Option<&'static [u8]> = None;
    let mut paired_delimiter: Option<u8> = None;
    let mut env_stack: Vec<&str> = Vec::new();

    while index < limit_byte {
        if bytes[index] == b'%' && !crate::escaped_at_byte(bytes, index) {
            index = memchr::memchr(b'\n', &bytes[index..limit_byte])
                .map_or(limit_byte, |offset| index + offset + 1);
            continue;
        }

        if !env_stack.is_empty() {
            if bytes[index] == b'\\'
                && let Some((after, env, is_begin)) = crate::begin_end_at(text, index)
                && after <= limit_byte
            {
                let name = env.trim_end_matches('*');
                if is_begin && CommandTables::get().is_math_env(name) {
                    env_stack.push(name);
                } else if !is_begin && env_stack.last() == Some(&name) {
                    env_stack.pop();
                }
                index = after;
                continue;
            }
            index += char_len_at(text, index);
            continue;
        }

        if let Some(delimiter) = dollar_delimiter {
            if bytes[index..limit_byte].starts_with(delimiter)
                && !crate::escaped_at_byte(bytes, index)
            {
                index += delimiter.len();
                dollar_delimiter = None;
            } else {
                index += char_len_at(text, index);
            }
            continue;
        }
        if let Some(close) = paired_delimiter {
            if index + 1 < limit_byte
                && bytes[index] == b'\\'
                && bytes[index + 1] == close
                && !crate::escaped_at_byte(bytes, index)
            {
                index += 2;
                paired_delimiter = None;
            } else {
                index += char_len_at(text, index);
            }
            continue;
        }

        let escaped = crate::escaped_at_byte(bytes, index);
        if bytes[index] == b'\\'
            && index + 1 < limit_byte
            && matches!(bytes[index + 1], b'(' | b'[')
        {
            paired_delimiter = Some(if bytes[index + 1] == b'(' { b')' } else { b']' });
            index += 2;
            continue;
        }
        if bytes[index] == b'$' && index + 1 < limit_byte && bytes[index + 1] == b'$' && !escaped {
            dollar_delimiter = Some(b"$$");
            index += 2;
            continue;
        }
        if bytes[index] == b'$' && !escaped {
            dollar_delimiter = Some(b"$");
            index += 1;
            continue;
        }

        if bytes[index] == b'\\'
            && let Some((after, env, is_begin)) = crate::begin_end_at(text, index)
            && after <= limit_byte
        {
            let name = env.trim_end_matches('*');
            if is_begin && CommandTables::get().is_math_env(name) {
                env_stack.push(name);
                index = after;
                continue;
            }
        }
        if bytes[index] == b'\\' && index + 1 < limit_byte {
            index += 1 + char_len_at(text, index + 1);
        } else {
            index += char_len_at(text, index);
        }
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
