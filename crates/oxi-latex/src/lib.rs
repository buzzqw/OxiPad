//! Pure LaTeX scanning primitives, ported from `core/latex_parser.py`.
//!
//! These are the foundations shared by the editor and the project analysis:
//! comment masking (with literal `%` inside `\verb`, `\url`, verbatim
//! environments) and balanced-group reading.
//!
//! Indices at the public boundary are **character** indices, like Python
//! string indices.  Internally everything works on bytes: every delimiter is
//! ASCII, and UTF-8 continuation bytes are never equal to ASCII.

pub mod annotations;
pub mod checks;
pub mod env_rename;
pub mod index;
pub mod labels;
pub mod quickfix;
pub mod structure;
pub mod tabular;
pub mod text;
pub mod tikz;
pub mod tokenizer;

use oxi_latex_commands::CommandTables;

/// Whether the byte at `position` has an odd number of backslashes before it.
pub(crate) fn escaped_at_byte(bytes: &[u8], position: usize) -> bool {
    let mut slashes = 0usize;
    let mut pos = position;
    while pos > 0 && bytes[pos - 1] == b'\\' {
        slashes += 1;
        pos -= 1;
    }
    slashes % 2 == 1
}

/// Offsets of every `\n`, as `(character indices, byte offsets)`.
pub(crate) fn newline_offsets(text: &str) -> (Vec<usize>, Vec<usize>) {
    let mut chars = Vec::new();
    let mut bytes = Vec::new();
    let (mut start, mut counted) = (0usize, 0usize);
    for at in memchr::memchr_iter(b'\n', text.as_bytes()) {
        counted += text[start..at].chars().count();
        chars.push(counted);
        bytes.push(at);
        counted += 1;
        start = at + 1;
    }
    (chars, bytes)
}

/// Whether the character at `position` has an odd number of backslashes
/// before it.
pub fn is_latex_escaped(text: &str, position: usize) -> bool {
    escaped_at_byte(text.as_bytes(), byte_at(text, position))
}

/// Commands whose argument is literal: a `%` inside does not start a comment.
const LITERAL_ARG_COMMANDS: &[&str] = &["url", "path", "href"];

/// Byte offset for a character index (clamped to the end).
pub(crate) fn byte_at(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map_or(text.len(), |(byte, _)| byte)
}

/// Character index for a byte offset on a char boundary.
pub(crate) fn char_at(text: &str, byte: usize) -> usize {
    text[..byte].chars().count()
}

/// Scan `\name` at `pos` (a backslash). Returns `(end, name)`.
pub(crate) fn command_name(text: &str, pos: usize) -> Option<(usize, &str)> {
    let bytes = text.as_bytes();
    let mut i = pos + 1;
    if i >= bytes.len() || !(bytes[i].is_ascii_alphabetic() || bytes[i] == b'@') {
        return None;
    }
    let start = i;
    while i < bytes.len() && (bytes[i].is_ascii_alphabetic() || bytes[i] == b'@') {
        i += 1;
    }
    Some((i, &text[start..i]))
}

/// Matching `}` for a literal group, with `%` treated as text.
pub(crate) fn literal_group_end(text: &str, start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    if start >= bytes.len() || bytes[start] != b'{' {
        return None;
    }
    let mut depth = 0i32;
    let mut index = start;
    while index < bytes.len() {
        if bytes[index] == b'\\' && index + 1 < bytes.len() {
            index += 2;
            continue;
        }
        if bytes[index] == b'{' {
            depth += 1;
        } else if bytes[index] == b'}' {
            depth -= 1;
            if depth == 0 {
                return Some(index);
            }
        }
        index += 1;
    }
    None
}

/// `\begin{env}` / `\end{env}` at `start`: returns `(after, name, is_begin)`.
fn begin_end_at(text: &str, start: usize) -> Option<(usize, &str, bool)> {
    let rest = text.get(start..)?;
    let (is_begin, after_command) = match rest.strip_prefix("\\begin") {
        Some(r) => (true, r),
        None => (false, rest.strip_prefix("\\end")?),
    };
    let inner = after_command.strip_prefix('{')?;
    let close = inner.find('}')?;
    if close == 0 {
        return None; // `[^}]+` requires at least one character
    }
    let prefix_len = text[start..].len() - after_command.len();
    Some((start + prefix_len + close + 2, &inner[..close], is_begin))
}

/// Byte ranges where `%` is literal: verbatim-like environments, inline
/// `\verb`/`\lstinline`/`\mintinline`, and `\url`/`\path`/`\href` arguments.
fn opaque_spans(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let length = bytes.len();
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut index = 0usize;
    while let Some(backslash) = memchr::memchr(b'\\', &bytes[index..]).map(|p| p + index) {
        let Some((mut cursor, name)) = command_name(text, backslash) else {
            index = backslash + 1;
            continue;
        };
        let start = backslash;
        if escaped_at_byte(bytes, start) {
            index = cursor;
            continue;
        }
        if cursor < length && bytes[cursor] == b'*' {
            cursor += 1;
        }

        if matches!(name, "verb" | "lstinline" | "mintinline") {
            if cursor < length {
                let delimiter = text[cursor..].chars().next().unwrap_or(' ');
                if !delimiter.is_whitespace() && !delimiter.is_alphabetic() && delimiter != '\\' {
                    let after = cursor + delimiter.len_utf8();
                    let close = text[after..].find(delimiter).map(|p| p + after);
                    let newline = text[after..].find('\n').map(|p| p + after);
                    if let Some(close) = close {
                        if newline.is_none_or(|nl| close < nl) {
                            spans.push((start, close + delimiter.len_utf8()));
                            index = close + delimiter.len_utf8();
                            continue;
                        }
                    }
                }
            }
            index = cursor;
            continue;
        }

        if name == "begin" || name == "end" {
            if let Some((after, env, is_begin)) = begin_end_at(text, start) {
                if is_begin {
                    let env = env.trim_end_matches('*');
                    if CommandTables::get().is_verbatim_env(env) {
                        let needle = format!("\\end{{{env}");
                        let mut search = after;
                        let end = loop {
                            let Some(found) = text[search..].find(&needle) else {
                                break length;
                            };
                            let close = search + found;
                            let rest = &text[close + needle.len()..];
                            let star = usize::from(rest.starts_with('*'));
                            if rest[star..].starts_with('}') {
                                break close + needle.len() + star + 1;
                            }
                            // Not a real end tag (e.g. \end{verbatimx}): keep
                            // searching, like the Python regex does.
                            search = close + 1;
                        };
                        spans.push((start, end));
                        index = (index + 1).max(end);
                        continue;
                    }
                }
            }
            index = cursor;
            continue;
        }

        if LITERAL_ARG_COMMANDS.contains(&name) {
            if let Some(group_end) = literal_group_end(text, cursor) {
                let mut end = group_end + 1;
                if name == "href" {
                    if let Some(second) = literal_group_end(text, end) {
                        end = second + 1;
                    }
                }
                spans.push((start, end));
                index = end;
                continue;
            }
        }
        index = cursor;
    }
    spans
}

/// Shared comment handling: `replacement` is `Some(' ')` for masking and
/// `None` for removal.
fn transform_comments(text: &str, replacement: Option<&str>) -> String {
    if !text.contains('%') {
        return text.to_string();
    }
    let opaque = opaque_spans(text);
    let opaque_starts: Vec<usize> = opaque.iter().map(|span| span.0).collect();
    let mut output = String::with_capacity(text.len());
    let mut index = 0usize;
    let length = text.len();
    while index < length {
        let Some(pct) = memchr::memchr(b'%', &text.as_bytes()[index..]).map(|p| p + index) else {
            output.push_str(&text[index..]);
            break;
        };
        let span_idx = opaque_starts.partition_point(|&start| start <= pct);
        if span_idx > 0 && pct < opaque[span_idx - 1].1 {
            // `%` inside \verb|...|, \url{...%20...} or a verbatim environment.
            output.push_str(&text[index..pct + 1]);
            index = pct + 1;
            continue;
        }
        if escaped_at_byte(text.as_bytes(), pct) {
            output.push_str(&text[index..pct + 1]);
            index = pct + 1;
            continue;
        }
        output.push_str(&text[index..pct]);
        match text[pct..].find('\n').map(|p| p + pct) {
            None => {
                if let Some(replacement) = replacement {
                    for _ in text[pct..].chars() {
                        output.push_str(replacement);
                    }
                }
                break;
            }
            Some(newline) => {
                if let Some(replacement) = replacement {
                    // One replacement per character, not per byte.
                    for _ in text[pct..newline].chars() {
                        output.push_str(replacement);
                    }
                }
                output.push('\n');
                index = newline + 1;
            }
        }
    }
    output
}

/// Mask comments with spaces without changing any character offsets.
pub fn mask_latex_comments(text: &str) -> String {
    transform_comments(text, Some(" "))
}

/// Remove TeX comments while preserving line breaks.
pub fn strip_latex_comments(text: &str) -> String {
    transform_comments(text, None)
}

/// Content span of a balanced group starting at `start` (character indices).
///
/// The opening and closing delimiters are excluded; `end` is exclusive.
pub fn read_latex_group(text: &str, start: usize, opening: char) -> Option<(usize, usize)> {
    let (content_start_byte, content_end_byte) =
        group_span_bytes(text, byte_at(text, start), opening as u8)?;
    Some((
        char_at(text, content_start_byte),
        char_at(text, content_end_byte),
    ))
}

/// Byte-based balanced-group reader: content span (delimiters excluded).
pub(crate) fn group_span_bytes(
    text: &str,
    start_byte: usize,
    opening: u8,
) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    let closing = if opening == b'{' { b'}' } else { b']' };
    let length = bytes.len();
    if start_byte >= length || bytes[start_byte] != opening {
        return None;
    }
    // Fast path: the group up to the first closing delimiter has no nested
    // opener, backslash or comment.
    if let Some(end) = text[start_byte + 1..]
        .find(closing as char)
        .map(|p| p + start_byte + 1)
    {
        let inner = &bytes[start_byte + 1..end];
        if !inner.contains(&opening) && !inner.contains(&b'\\') && !inner.contains(&b'%') {
            return Some((start_byte + 1, end));
        }
    }
    let mut depth = 1i32;
    let mut index = start_byte + 1;
    while index < length {
        if bytes[index] == b'%' && !escaped_at_byte(bytes, index) {
            index = match text[index..].find('\n') {
                Some(newline) => index + newline + 1,
                None => length,
            };
            continue;
        }
        if bytes[index] == b'\\' && index + 1 < length {
            index += 2;
            continue;
        }
        if bytes[index] == opening {
            depth += 1;
        } else if bytes[index] == closing {
            depth -= 1;
            if depth == 0 {
                return Some((start_byte + 1, index));
            }
        }
        index += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaping_counts_slashes() {
        assert!(!is_latex_escaped("abc", 2));
        assert!(is_latex_escaped(r"\%", 1));
        assert!(!is_latex_escaped(r"\\%", 2));
    }

    #[test]
    fn comments_respect_literal_percent() {
        assert_eq!(mask_latex_comments("a % c\nb"), "a    \nb");
        assert_eq!(strip_latex_comments("a % c\nb"), "a \nb");
        assert_eq!(
            mask_latex_comments(r"\% not a comment"),
            r"\% not a comment"
        );
        assert_eq!(
            mask_latex_comments(r"\url{http://x/%20y} % real"),
            r"\url{http://x/%20y}       "
        );
        assert_eq!(
            mask_latex_comments(r"\verb|50%| % real"),
            r"\verb|50%|       "
        );
        assert_eq!(
            mask_latex_comments("\\begin{verbatim}\n% literal\n\\end{verbatim}\n% real"),
            "\\begin{verbatim}\n% literal\n\\end{verbatim}\n      "
        );
    }

    #[test]
    fn masks_without_changing_offsets() {
        for text in ["a % b\nc", "% solo", "no comment", "x\\%y % z"] {
            assert_eq!(
                mask_latex_comments(text).chars().count(),
                text.chars().count()
            );
        }
    }

    #[test]
    fn reads_balanced_groups() {
        assert_eq!(read_latex_group("{abc}", 0, '{'), Some((1, 4)));
        assert_eq!(read_latex_group("{a{b}c}", 0, '{'), Some((1, 6)));
        assert_eq!(read_latex_group("{a\\}b}", 0, '{'), Some((1, 5)));
        assert_eq!(read_latex_group("[a[b]c]", 0, '['), Some((1, 6)));
        assert_eq!(read_latex_group("{a % }\nb}", 0, '{'), Some((1, 8)));
        assert_eq!(read_latex_group("{unclosed", 0, '{'), None);
        assert_eq!(read_latex_group("abc", 0, '{'), None);
    }

    #[test]
    fn group_indices_are_characters() {
        let text = "é{àb}";
        assert_eq!(read_latex_group(text, 1, '{'), Some((2, 4)));
    }
}
