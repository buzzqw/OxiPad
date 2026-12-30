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
const LITERAL_ARG_COMMANDS: &[&str] = &["url", "path", "href", "nolinkurl"];

/// Whether `name` is a verbatim-like environment (including `comment` and
/// starred forms such as `verbatim*`). Single source of truth for parser,
/// completion and checks.
#[must_use]
pub fn is_verbatim_environment(name: &str) -> bool {
    let name = name.trim();
    let base = name.trim_end_matches('*');
    CommandTables::get().is_verbatim_env(base) || base == "comment"
}

/// True if the byte offset lies inside a comment or a literal construct
/// (verbatim, `\verb`, `\url`).
#[must_use]
pub fn is_latex_literal(text: &str, byte: usize) -> bool {
    literal_spans(text)
        .iter()
        .any(|&(start, end, _)| byte >= start && byte < end)
}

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

/// Fine di un comando verbatim inline (`\verb`, `\lstinline`, `\mintinline`)
/// a partire dalla fine del nome (byte), inclusi eventuali `*`/opzioni/
/// argomento della lingua. Non attraversa mai il newline di `\verb`.
fn inline_verbatim_end(text: &str, after_name: usize, name: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let length = bytes.len();
    let mut cursor = after_name;
    if bytes.get(cursor) == Some(&b'*') {
        cursor += 1;
    }
    let skip_horizontal = |mut at: usize| {
        while at < length && matches!(bytes[at], b' ' | b'\t') {
            at += 1;
        }
        at
    };
    if matches!(name, "lstinline" | "mintinline" | "mintinline*") {
        cursor = skip_horizontal(cursor);
        if bytes.get(cursor) == Some(&b'[')
            && let Some(close) = bracket_group_end(text, cursor)
        {
            cursor = skip_horizontal(close + 1);
        }
        if name.starts_with("mintinline") {
            if bytes.get(cursor) == Some(&b'{')
                && let Some(close) = literal_group_end(text, cursor)
            {
                cursor = skip_horizontal(close + 1);
            }
            if bytes.get(cursor) == Some(&b'{')
                && let Some(close) = literal_group_end(text, cursor)
            {
                return Some(close + 1);
            }
        } else if bytes.get(cursor) == Some(&b'{')
            && let Some(close) = literal_group_end(text, cursor)
        {
            return Some(close + 1);
        }
    }
    let delimiter = text.get(cursor..)?.chars().next()?;
    if delimiter.is_whitespace() || delimiter.is_alphabetic() || delimiter == '\\' {
        return None;
    }
    let after = cursor + delimiter.len_utf8();
    let newline = text[after..]
        .find('\n')
        .map_or(length, |offset| after + offset);
    match text[after..newline].find(delimiter) {
        Some(offset) => Some(after + offset + delimiter.len_utf8()),
        // `\verb` non può attraversare il newline: una chiusura mancante
        // nasconde solo il resto della riga, non tutto il documento.
        None => Some(newline),
    }
}

/// Fine di un gruppo `[...]` annidato (byte), `None` se non chiuso.
fn bracket_group_end(text: &str, start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    if bytes.get(start) != Some(&b'[') {
        return None;
    }
    let mut depth = 0i32;
    let mut index = start;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' if index + 1 < bytes.len() => index += 2,
            b'[' => {
                depth += 1;
                index += 1;
            }
            b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
                index += 1;
            }
            _ => index += 1,
        }
    }
    None
}

/// Fine dell'ambiente verbatim che chiude `env` a partire da `after`.
fn verbatim_end(text: &str, after: usize, env: &str) -> usize {
    let needle = format!("\\end{{{env}");
    let mut search = after;
    loop {
        let Some(found) = text[search..].find(&needle) else {
            return text.len();
        };
        let close = search + found;
        let rest = &text[close + needle.len()..];
        let star = usize::from(rest.starts_with('*'));
        if rest[star..].starts_with('}') {
            return close + needle.len() + star + 1;
        }
        search = close + 1;
    }
}

/// Una regione letterale o commentata, in byte: `(start, end, comment)`.
type LiteralSpan = (usize, usize, bool);

/// Unico scanner dei costrutti letterali: commenti, ambienti verbatim,
/// comandi verbatim inline e argomenti `\url`/`\path`/`\href`. I commenti
/// non vengono scanditi per comandi al loro interno: un
/// `% \begin{verbatim}` non apre nulla.
fn literal_spans(text: &str) -> Vec<LiteralSpan> {
    let bytes = text.as_bytes();
    let length = bytes.len();
    let mut spans: Vec<LiteralSpan> = Vec::new();
    let mut index = 0usize;
    while index < length {
        match bytes[index] {
            b'%' if !escaped_at_byte(bytes, index) => {
                let end =
                    memchr::memchr(b'\n', &bytes[index..]).map_or(length, |offset| index + offset);
                spans.push((index, end, true));
                index = end;
            }
            b'\\' => {
                if escaped_at_byte(bytes, index) {
                    index += 1;
                    continue;
                }
                let Some((mut cursor, name)) = command_name(text, index) else {
                    index += 1;
                    continue;
                };
                if name == "begin"
                    && let Some((after, env, true)) = begin_end_at(text, index)
                    && is_verbatim_environment(env)
                {
                    let end = verbatim_end(text, after, env.trim_end_matches('*'));
                    spans.push((index, end, false));
                    index = end;
                    continue;
                }
                if matches!(name, "verb" | "Verb" | "lstinline" | "mintinline")
                    && let Some(end) = inline_verbatim_end(text, cursor, name)
                {
                    spans.push((index, end, false));
                    index = end;
                    continue;
                }
                if LITERAL_ARG_COMMANDS.contains(&name) {
                    while cursor < length && matches!(bytes[cursor], b' ' | b'\t') {
                        cursor += 1;
                    }
                    if let Some(group_end) = literal_group_end(text, cursor) {
                        let mut end = group_end + 1;
                        if name == "href" {
                            let mut second = end;
                            while second < length && matches!(bytes[second], b' ' | b'\t') {
                                second += 1;
                            }
                            if let Some(second_end) = literal_group_end(text, second) {
                                end = second_end + 1;
                            }
                        }
                        spans.push((index, end, false));
                        index = end;
                        continue;
                    }
                }
                index = cursor.max(index + 1);
            }
            _ => index += 1,
        }
    }
    spans
}

fn push_masked(out: &mut String, segment: &str, keep_newlines: bool) {
    for c in segment.chars() {
        if keep_newlines && c == '\n' {
            out.push('\n');
        } else {
            out.push(' ');
        }
    }
}

/// `replacement` è `true` per mascheratura (stesso numero di caratteri),
/// `false` per rimozione dei commenti (i newline restano).
fn transform_comments(text: &str, mask: bool) -> String {
    let spans = literal_spans(text);
    if spans.is_empty() {
        return text.to_string();
    }
    let mut output = String::with_capacity(text.len());
    let mut last = 0usize;
    for (start, end, is_comment) in spans {
        if start < last {
            continue;
        }
        output.push_str(&text[last..start]);
        if mask || !is_comment {
            push_masked(&mut output, &text[start..end], true);
        } else {
            for c in text[start..end].chars() {
                if c == '\n' {
                    output.push('\n');
                }
            }
        }
        last = end;
    }
    output.push_str(&text[last..]);
    output
}

/// Maschera commenti e contenuti letterali (verbatim, `\verb`, `\url`)
/// con spazi senza cambiare il numero di caratteri: gli offset restano
/// validi e tutti i parser vedono solo il codice vero.
pub fn mask_latex_comments(text: &str) -> String {
    transform_comments(text, true)
}

/// Rimuove i commenti TeX e azzera i contenuti letterali, preservando i
/// fine riga.
pub fn strip_latex_comments(text: &str) -> String {
    transform_comments(text, false)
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
        let masked = mask_latex_comments(r"\url{http://x/%20y} % real");
        assert!(masked.trim().is_empty());
        assert_eq!(
            masked.chars().count(),
            r"\url{http://x/%20y} % real".chars().count()
        );
        let masked = mask_latex_comments(r"\verb|50%| % real");
        assert!(masked.trim().is_empty());
        assert_eq!(masked.chars().count(), r"\verb|50%| % real".chars().count());
        let masked = mask_latex_comments("\\begin{verbatim}\n% literal\n\\end{verbatim}\n% real");
        assert!(masked.replace('\n', "").trim().is_empty());
        assert_eq!(
            masked.chars().count(),
            "\\begin{verbatim}\n% literal\n\\end{verbatim}\n% real"
                .chars()
                .count()
        );
        // Un `\begin{verbatim}` dentro un commento non apre nulla.
        let masked = mask_latex_comments("% \\begin{verbatim}\n% \\section{x}\n\\section{y}");
        assert_eq!(masked.lines().last(), Some("\\section{y}"));
        assert!(masked.lines().take(2).all(|line| line.trim().is_empty()));
        // `\verb` non chiuso nasconde solo la riga, non il documento.
        assert_eq!(
            strip_latex_comments("\\verb|non chiuso\n\\section{ok}"),
            "                \n\\section{ok}"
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
