//! BibTeX entry scanning, ported from `core/bibtex_parser.py`.
//!
//! The parser is deliberately forgiving: malformed entries are skipped, never
//! raised.  Internally everything works on `char` slices, so indices have the
//! same meaning as Python string indices (codepoints); delimiters and escapes
//! are ASCII, but values may contain any Unicode text.

pub mod format;
pub mod table;

/// Metadata kept for each entry (the fields used by the citation popup).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub entry_type: String,
    pub author: String,
    pub year: String,
    pub title: String,
}

pub(crate) fn to_chars(text: &str) -> Vec<char> {
    text.chars().collect()
}

pub(crate) fn collect(chars: &[char]) -> String {
    chars.iter().collect()
}

/// Remove `%` comments outside braced fields and quoted strings.
pub fn strip_bib_comments(text: &str) -> String {
    // Sui byte: tutti i delimitatori sono ASCII e i tagli cadono solo su
    // `%` e `\n`, quindi sempre su confini di carattere. Prima due
    // `Vec<char>` grandi quanto il testo (4 byte per carattere).
    let bytes = text.as_bytes();
    let length = bytes.len();
    let mut out = String::with_capacity(length);
    let mut kept_from = 0usize;
    let mut depth = 0usize;
    let mut in_quote = false;
    let mut index = 0usize;
    while index < length {
        let c = bytes[index];
        if c == b'\\' && index + 1 < length {
            // Il carattere escapato resta com'è; se è multibyte, i suoi
            // byte di continuazione (>= 0x80) non sono delimitatori.
            index += 2;
            continue;
        }
        if c == b'"' {
            in_quote = !in_quote;
        } else if !in_quote {
            if c == b'{' {
                depth += 1;
            } else if c == b'}' && depth > 0 {
                depth -= 1;
            } else if c == b'%' && depth == 0 {
                out.push_str(&text[kept_from..index]);
                index = memchr_newline(&bytes[index..]).map_or(length, |p| p + index);
                kept_from = index;
                continue;
            }
        }
        index += 1;
    }
    out.push_str(&text[kept_from..]);
    out
}

fn memchr_newline(bytes: &[u8]) -> Option<usize> {
    bytes.iter().position(|&b| b == b'\n')
}

/// Prefiltro sui byte: `false` solo se `text` non può contenere
/// intestazioni `@tipo{` / `@tipo(` (né prima né dopo aver tolto i
/// commenti). Accetta sempre almeno tutto ciò che accettano
/// [`parse_bibtex_entries`] e gli scanner di chiavi: i byte non ASCII
/// contano come possibili lettere o spazi Unicode, e un `%` dopo il tipo
/// come commento che potrebbe precedere la parentesi.
pub fn may_contain_entries(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut from = 0usize;
    while let Some(offset) = memchr::memchr(b'@', &bytes[from..]) {
        let at = from + offset;
        from = at + 1;
        if !bytes.get(at + 1).is_some_and(u8::is_ascii_alphabetic) {
            continue;
        }
        let mut j = at + 2;
        while j < bytes.len()
            && (bytes[j].is_ascii_alphanumeric()
                || matches!(bytes[j], b'_' | b'-')
                || bytes[j] >= 0x80)
        {
            j += 1;
        }
        while j < bytes.len() && (bytes[j].is_ascii_whitespace() || bytes[j] >= 0x80) {
            j += 1;
        }
        if matches!(bytes.get(j), Some(b'{' | b'(' | b'%')) {
            return true;
        }
    }
    false
}

/// Split an entry body on top-level commas, respecting braces and quotes.
pub fn split_bibtex_items(text: &str) -> Vec<String> {
    split_items(&to_chars(text))
}

/// Matching closing delimiter for a BibTeX entry, as a char index.
pub fn find_bibtex_entry_end(text: &str, opening_index: usize, opening: char) -> Option<usize> {
    find_end(&to_chars(text), opening_index, opening)
}

/// Entry header: `@type` followed by `{` or `(`.
pub(crate) struct Header {
    pub(crate) entry_type: Vec<char>,
    pub(crate) opening: char,
    /// Char index of the `@` (Python `match.start()`).
    pub(crate) start: usize,
    /// Char index just after the opening delimiter (Python `match.end()`).
    pub(crate) end: usize,
}

pub(crate) fn find_header(chars: &[char], from: usize) -> Option<Header> {
    let mut i = from;
    while i < chars.len() {
        if chars[i] != '@' {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        let Some(&first) = chars.get(j) else { break };
        if !first.is_ascii_alphabetic() {
            i += 1;
            continue;
        }
        j += 1;
        while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_' || chars[j] == '-')
        {
            j += 1;
        }
        let type_end = j;
        while j < chars.len() && chars[j].is_whitespace() {
            j += 1;
        }
        if let Some(&opening) = chars.get(j)
            && (opening == '{' || opening == '(')
        {
            return Some(Header {
                entry_type: chars[i + 1..type_end].to_vec(),
                opening,
                start: i,
                end: j + 1,
            });
        }
        i += 1;
    }
    None
}

pub(crate) fn find_end(chars: &[char], opening_index: usize, opening: char) -> Option<usize> {
    let closing = if opening == '{' { '}' } else { ')' };
    let mut depth: i32 = 0;
    let mut brace_depth: i32 = 0;
    let quote_depth: i32 = if opening == '{' { 1 } else { 0 };
    let mut quoted = false;
    let mut escaped = false;
    for (index, &c) in chars.iter().enumerate().skip(opening_index) {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
        } else if c == '"' && brace_depth <= quote_depth {
            quoted = !quoted;
        } else if !quoted {
            if c == '{' {
                brace_depth += 1;
            } else if c == '}' {
                brace_depth = (brace_depth - 1).max(0);
            }
            if c == opening {
                depth += 1;
            } else if c == closing && (opening == '{' || brace_depth == 0) {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
        }
    }
    None
}

pub(crate) fn split_items(chars: &[char]) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    let mut start = 0usize;
    let mut brace_depth = 0usize;
    let mut paren_depth = 0usize;
    let mut quoted = false;
    let mut escaped = false;
    for (index, &c) in chars.iter().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if quoted {
            if c == '"' {
                quoted = false;
            }
            continue;
        }
        match c {
            '"' if brace_depth == 0 && paren_depth == 0 => quoted = true,
            '{' => brace_depth += 1,
            '}' => brace_depth = brace_depth.saturating_sub(1),
            '(' if brace_depth == 0 => paren_depth += 1,
            ')' if brace_depth == 0 => paren_depth = paren_depth.saturating_sub(1),
            ',' if brace_depth == 0 && paren_depth == 0 => {
                items.push(collect(&chars[start..index]));
                start = index + 1;
            }
            _ => {}
        }
    }
    items.push(collect(&chars[start..]));
    items
}

pub(crate) fn is_ignored(entry_type: &str) -> bool {
    matches!(entry_type, "comment" | "preamble" | "string")
}

/// Extract ordinary entry keys, excluding comments and metadata entries.
pub fn find_bibtex_keys(text: &str) -> Vec<String> {
    let uncommented = to_chars(&strip_bib_comments(text));
    let mut keys: Vec<String> = Vec::new();
    let mut pos = 0usize;
    while let Some(header) = find_header(&uncommented, pos) {
        let Some(end) = find_end(&uncommented, header.end - 1, header.opening) else {
            pos = header.end;
            continue;
        };
        let parts = split_items(&uncommented[header.end..end]);
        let entry_type = collect(&header.entry_type).to_lowercase();
        if !is_ignored(&entry_type) && !parts.is_empty() && !parts[0].trim().is_empty() {
            keys.push(parts[0].trim().to_string());
        }
        pos = end + 1;
    }
    keys
}

fn clean_value(value: &str) -> String {
    let mut value = value.trim().trim_end_matches(',').trim();
    while value.chars().count() >= 2
        && ((value.starts_with('{') && value.ends_with('}'))
            || (value.starts_with('"') && value.ends_with('"')))
    {
        value = value[1..value.len() - 1].trim();
    }
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn first_author_surname(author: &str) -> String {
    let first = author.split(" and ").next().unwrap_or("").trim();
    if first.is_empty() {
        return String::new();
    }
    if let Some((before, _)) = first.split_once(',') {
        return before.trim().to_string();
    }
    first.split_whitespace().last().unwrap_or("").to_string()
}

/// `{key: metadata}` for ordinary BibTeX entries, in insertion order.
///
/// A repeated key keeps its first position and takes the last value, like a
/// Python dict.
pub fn parse_bibtex_entries(text: &str) -> Vec<(String, Entry)> {
    // Un `.tex` senza voci (il caso comune: l'indice LaTeX passa qui ogni
    // sorgente) non paga la copia a `Vec<char>` di tutto il testo.
    if !may_contain_entries(text) {
        return Vec::new();
    }
    let uncommented = to_chars(&strip_bib_comments(text));
    let mut entries: Vec<(String, Entry)> = Vec::new();
    let mut index_of: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut pos = 0usize;
    while let Some(header) = find_header(&uncommented, pos) {
        let Some(end) = find_end(&uncommented, header.end - 1, header.opening) else {
            pos = header.end;
            continue;
        };
        let entry_type = collect(&header.entry_type).to_lowercase();
        let parts = split_items(&uncommented[header.end..end]);
        pos = end + 1;
        if is_ignored(&entry_type) || parts.is_empty() {
            continue;
        }
        let key = parts[0].trim().to_string();
        if key.is_empty() {
            continue;
        }
        let mut fields: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();
        for part in &parts[1..] {
            let Some((name, value)) = part.split_once('=') else {
                continue;
            };
            let name = name.trim().to_lowercase();
            if !name.is_empty() {
                fields.insert(name, clean_value(value));
            }
        }
        let author = fields.get("author").cloned().unwrap_or_default();
        let mut year = fields.get("year").cloned().unwrap_or_default();
        if year.is_empty()
            && let Some(date) = fields.get("date")
        {
            year = date.chars().take(4).collect();
        }
        let entry = Entry {
            entry_type,
            author: first_author_surname(&author),
            year,
            title: fields.get("title").cloned().unwrap_or_default(),
        };
        match index_of.get(&key) {
            Some(&i) => entries[i].1 = entry,
            None => {
                index_of.insert(key.clone(), entries.len());
                entries.push((key, entry));
            }
        }
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La versione a caratteri di prima, come riferimento.
    fn strip_reference(text: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut out: Vec<char> = Vec::new();
        let (mut depth, mut in_quote, mut index) = (0usize, false, 0usize);
        while index < chars.len() {
            let c = chars[index];
            if c == '\\' && index + 1 < chars.len() {
                out.push(c);
                out.push(chars[index + 1]);
                index += 2;
                continue;
            }
            if c == '"' {
                in_quote = !in_quote;
            } else if !in_quote {
                if c == '{' {
                    depth += 1;
                } else if c == '}' && depth > 0 {
                    depth -= 1;
                } else if c == '%' && depth == 0 {
                    index = chars[index..]
                        .iter()
                        .position(|&x| x == '\n')
                        .map_or(chars.len(), |p| p + index);
                    continue;
                }
            }
            out.push(c);
            index += 1;
        }
        out.into_iter().collect()
    }

    #[test]
    fn byte_strip_matches_the_char_version() {
        for text in [
            "",
            "%",
            "a % c\nb",
            "città % è\nperché",
            "\\% non è commento % sì\n",
            "\\é%x\ny",
            "\\",
            "x\\",
            "title={50% coverage} % via\n",
            "\"% dentro\" % fuori\nz",
            "}}% chiusa in più\n{%",
            "@article{k, note = {α % β}} % γ\n@book(x,)",
            "€%\n€\\€%€",
        ] {
            assert_eq!(strip_bib_comments(text), strip_reference(text), "{text:?}");
        }
    }

    #[test]
    fn entry_prefilter_never_rejects_a_header() {
        for (text, expected) in [
            ("", false),
            ("mail a@gmail.com e \\@ifnextchar", false),
            ("@article{k, title={T}}", true),
            ("@book (k,)", true),
            ("@misc%commento\n{k,}", true),
            ("@tipo\u{a0}{k,}", true),
            ("@@@", false),
            ("@1abc{", false),
        ] {
            assert_eq!(may_contain_entries(text), expected, "{text:?}");
            if !expected {
                assert!(parse_bibtex_entries(text).is_empty());
            }
        }
        // Mai un falso negativo rispetto al parser.
        for text in ["@misc%c\n{k, year = {2020}}", "@tipo\u{a0}{k, a = {b}}"] {
            assert!(may_contain_entries(text));
        }
    }

    #[test]
    fn comments_respect_braces_and_quotes() {
        assert_eq!(strip_bib_comments("a % c\nb"), "a \nb");
        assert_eq!(
            strip_bib_comments("title={50% coverage}"),
            "title={50% coverage}"
        );
        assert_eq!(strip_bib_comments("x \"% y\" z"), "x \"% y\" z");
    }

    #[test]
    fn splits_on_top_level_commas() {
        assert_eq!(
            split_bibtex_items("key, title={a, b}, year=1"),
            vec!["key", " title={a, b}", " year=1"]
        );
    }

    #[test]
    fn finds_matching_delimiter() {
        let text = "@article{k, title={x}, year=1}";
        let open = text.find('{').unwrap();
        assert_eq!(find_bibtex_entry_end(text, open, '{'), text.rfind('}'));
    }

    #[test]
    fn parses_entries() {
        let text = r#"
@article{doe2020,
  author = {Doe, John and Smith, Jane},
  title = {A {Great} Title},
  year = 2020,
}
@book{roe1999, author = "Roe", date = {1999-05}, title = "The 5\" disk"}
"#;
        let entries = parse_bibtex_entries(text);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].0, "doe2020");
        assert_eq!(entries[0].1.entry_type, "article");
        assert_eq!(entries[0].1.author, "Doe");
        assert_eq!(entries[0].1.year, "2020");
        assert_eq!(entries[0].1.title, "A {Great} Title");
        assert_eq!(entries[1].1.year, "1999");
        assert_eq!(entries[1].1.author, "Roe");
        assert_eq!(entries[1].1.title, r#"The 5\" disk"#);
    }

    fn lcg(state: &mut u64) -> u64 {
        *state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        *state >> 33
    }

    #[test]
    fn random_text_never_panics() {
        let mut state = 0x0bad_5eed_1234_5678_u64;
        let alphabet = [
            '@', '{', '}', '(', ')', ',', '=', '"', '%', '\\', '\n', '\t', ' ', 'a', 'Z', '0', 'à',
            '日',
        ];
        for _ in 0..800 {
            let len = (lcg(&mut state) as usize) % 120;
            let text: String = (0..len)
                .map(|_| alphabet[(lcg(&mut state) as usize) % alphabet.len()])
                .collect();
            let _ = strip_bib_comments(&text);
            assert!(!split_bibtex_items(&text).is_empty());
            for (index, _) in text.match_indices('@') {
                let _ = find_bibtex_entry_end(&text, index, '{');
                let _ = find_bibtex_entry_end(&text, index, '(');
            }
            for key in find_bibtex_keys(&text) {
                assert!(!key.is_empty());
            }
            for (key, _) in parse_bibtex_entries(&text) {
                assert!(!key.is_empty());
            }
        }
    }

    #[test]
    fn keys_skip_metadata_entries() {
        let text = "@string{x = {y}}\n@comment{c}\n@article{a1, title={t}}\n@preamble{p}";
        assert_eq!(find_bibtex_keys(text), vec!["a1"]);
    }
}
