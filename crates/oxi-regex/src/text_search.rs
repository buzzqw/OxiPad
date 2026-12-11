//! Literal search helpers, ported from `core/text_search.py`.
//!
//! Two functions:
//!
//! - [`fold_typography`] maps typographic apostrophes, quotes, dashes and
//!   spaces to their ASCII form (one char to one char, length preserved);
//! - [`literal_search_source`] builds a regex source that matches a literal
//!   query while tolerating those typographic variants and NFC/NFD forms of
//!   accented letters.  Every alternative consumes the original characters, so
//!   the offsets returned by the matcher stay valid.

use unicode_normalization::UnicodeNormalization;

/// Groups of characters considered equivalent in a literal search, with the
/// canonical ASCII form used by [`fold_typography`].
const CHARACTER_GROUPS: &[(&str, char)] = &[
    ("'\u{2019}\u{2018}\u{201b}\u{2032}", '\''),
    ("\"\u{201c}\u{201d}\u{201e}\u{201f}\u{2033}", '"'),
    ("-\u{2013}\u{2014}\u{2212}", '-'),
    (" \u{a0}\u{2009}\u{202f}", ' '),
];

/// Port of Python 3.7+ `re.escape`: only these characters get a backslash.
fn is_escaped_by_re(c: char) -> bool {
    matches!(
        c,
        '(' | ')'
            | '['
            | ']'
            | '{'
            | '}'
            | '?'
            | '*'
            | '+'
            | '-'
            | '|'
            | '^'
            | '$'
            | '\\'
            | '.'
            | '&'
            | '~'
            | '#'
            | ' '
            | '\t'
            | '\n'
            | '\r'
            | '\u{b}'
            | '\u{c}'
    )
}

fn re_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if is_escaped_by_re(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn re_escape_char(c: char) -> String {
    re_escape(&c.to_string())
}

/// Character-class content for one group: every char escaped, concatenated.
fn character_class(group: &str) -> String {
    group.chars().map(re_escape_char).collect()
}

fn group_for(c: char) -> Option<&'static str> {
    CHARACTER_GROUPS
        .iter()
        .find(|(group, _)| group.contains(c))
        .map(|(group, _)| *group)
}

/// Bring apostrophes, quotes, dashes and spaces back to their ASCII form.
///
/// The replacement is one-to-one, so the string length does not change.
pub fn fold_typography(text: &str) -> String {
    text.chars()
        .map(|c| {
            CHARACTER_GROUPS
                .iter()
                .find(|(group, _)| group.contains(c))
                .map_or(c, |(_, canonical)| *canonical)
        })
        .collect()
}

fn nfd(c: char) -> String {
    c.to_string().nfd().collect()
}

/// Regex source for a literal search tolerant to typographic variants.
///
/// Port of `text_search.literal_search_source`.  The source only uses
/// constructs supported both by Python `re` and by the C++11 engine of
/// QScintilla: character classes and non-capturing groups.
pub fn literal_search_source(query: &str) -> String {
    let normalized: Vec<char> = query.nfc().collect();
    let mut pieces: Vec<String> = Vec::new();
    let mut index = 0;
    while index < normalized.len() {
        // Sequences whose typographic form has a different length.
        if normalized[index..].starts_with(&['.', '.', '.']) {
            pieces.push(r"(?:\.\.\.|…)".to_string());
            index += 3;
            continue;
        }
        if normalized[index..].starts_with(&['-', '-']) {
            pieces.push(r"(?:--|—|–)".to_string());
            index += 2;
            continue;
        }

        let c = normalized[index];
        index += 1;
        if c == '…' {
            pieces.push(r"(?:…|\.\.\.)".to_string());
            continue;
        }
        if c == '—' || c == '–' {
            pieces.push(r"(?:[-–—−]|--)".to_string());
            continue;
        }
        if let Some(group) = group_for(c) {
            pieces.push(format!("[{}]", character_class(group)));
            continue;
        }
        let decomposed = nfd(c);
        if decomposed != c.to_string() {
            // Composed accent (à) or decomposed (a + combining mark).
            let mut variants = [c.to_string(), decomposed];
            // Stable sort by codepoint length, descending (like Python).
            variants.sort_by_key(|v| std::cmp::Reverse(v.chars().count()));
            let alternatives: Vec<String> = variants.iter().map(|v| re_escape(v)).collect();
            pieces.push(format!("(?:{})", alternatives.join("|")));
        } else {
            pieces.push(re_escape_char(c));
        }
    }
    pieces.concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_typographic_variants() {
        assert_eq!(fold_typography("d’Artagnan"), "d'Artagnan");
        assert_eq!(fold_typography("“ciao”"), "\"ciao\"");
        assert_eq!(fold_typography("a–b—c−d"), "a-b-c-d");
        assert_eq!(fold_typography("a\u{a0}b\u{2009}c"), "a b c");
        assert_eq!(fold_typography("città"), "città");
    }

    #[test]
    fn escapes_like_python() {
        assert_eq!(re_escape("a.b+c"), r"a\.b\+c");
        assert_eq!(re_escape("{x} [y]"), r"\{x\}\ \[y\]");
    }

    #[test]
    fn literal_source_handles_variants() {
        assert_eq!(literal_search_source("a.b"), r"a\.b");
        assert_eq!(literal_search_source("'"), r"['’‘‛′]");
        assert_eq!(literal_search_source("..."), r"(?:\.\.\.|…)");
        assert_eq!(literal_search_source("--"), r"(?:--|—|–)");
        assert_eq!(literal_search_source("…"), r"(?:…|\.\.\.)");
    }

    #[test]
    fn literal_source_handles_accents() {
        let composed = literal_search_source("à");
        assert!(composed.starts_with("(?:"), "{composed}");
        // Two variants: the composed char and the decomposed sequence.
        assert_eq!(composed.matches('|').count(), 1, "{composed}");
        // A decomposed query is normalized to NFC first: same source.
        assert_eq!(literal_search_source("a\u{300}"), composed);
    }

    mod prop_tests {
        use super::*;
        use crate::python_compat::{CompiledRegex, Flags};
        use proptest::prelude::*;

        fn arbitrary_text() -> impl Strategy<Value = String> {
            proptest::collection::vec(any::<char>(), 0..=128)
                .prop_map(|chars| chars.into_iter().collect())
        }

        fn biased_text() -> impl Strategy<Value = String> {
            let alphabet = prop_oneof![
                (0u8..26).prop_map(|i| char::from(b'a' + i)),
                Just(' '),
                Just('\''),
                Just('"'),
                Just('-'),
                Just('.'),
                Just('’'),
                Just('‘'),
                Just('“'),
                Just('”'),
                Just('–'),
                Just('—'),
                Just('−'),
                Just('\u{a0}'),
                Just('\u{2009}'),
                Just('\u{202f}'),
                Just('…'),
                Just('à'),
                Just('é'),
                Just('a'),
                Just('\u{300}'),
                any::<char>(),
            ];
            proptest::collection::vec(alphabet, 0..=48)
                .prop_map(|chars| chars.into_iter().collect())
        }

        fn canonical(c: char) -> char {
            match c {
                '\'' | '\u{2019}' | '\u{2018}' | '\u{201b}' | '\u{2032}' => '\'',
                '"' | '\u{201c}' | '\u{201d}' | '\u{201e}' | '\u{201f}' | '\u{2033}' => '"',
                '-' | '\u{2013}' | '\u{2014}' | '\u{2212}' => '-',
                ' ' | '\u{a0}' | '\u{2009}' | '\u{202f}' => ' ',
                other => other,
            }
        }

        proptest! {
            #[test]
            fn prop_fold_typography_preserves_characters(text in biased_text()) {
                let folded = fold_typography(&text);
                prop_assert_eq!(folded.chars().count(), text.chars().count());
                for (original, folded_char) in text.chars().zip(folded.chars()) {
                    prop_assert_eq!(folded_char, canonical(original));
                }
            }

            #[test]
            fn prop_literal_search_source_never_panics(query in arbitrary_text()) {
                let _ = literal_search_source(&query);
                let _ = fold_typography(&query);
            }

            #[test]
            fn prop_literal_search_source_matches_its_own_query(query in biased_text()) {
                let source = literal_search_source(&query);
                // The source is Python/C++ regex syntax; feeding it to this
                // crate's engines must never panic (Err is fine), and when
                // it compiles it must match the literal query itself.
                if let Ok(compiled) = CompiledRegex::new(&source, Flags::default()) {
                    prop_assert_eq!(compiled.is_match(&query), Ok(true));
                    if let Ok(Some((start, end))) = compiled.find(&query) {
                        prop_assert!(start <= end && end <= query.len());
                        prop_assert!(query.is_char_boundary(start));
                        prop_assert!(query.is_char_boundary(end));
                    }
                }
            }
        }
    }
}
