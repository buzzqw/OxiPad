//! On-disk text search kernel.
//!
//! First unit: the per-file matcher of Find in Files.  `ui/find_replace.py`
//! walks the tree and decodes files (the probabilistic encoding detector stays
//! in Python, see D-15), then hands the text to this crate.  Matching is the
//! expensive part and keeps Python's semantics: the pattern is compiled with
//! [`pq_regex::python_compat`] and evaluated line by line on `text.split('\n')`.
//!
//! Offsets are **byte** offsets inside the line; the PyO3 layer converts them
//! to the character offsets used by the Python caller.

#![forbid(unsafe_code)]

use pq_regex::python_compat::{CompiledRegex, Engine, Flags, RegexError};

/// Same cap as `_MAX_FIND_ENTRIES_PER_FILE` in `ui/find_replace.py`; every
/// match is still counted, only the reported lines are capped.
pub const MAX_ENTRIES_PER_FILE: usize = 5_000;

/// One reported line: the first match of that line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// Zero-based index of the line in `text.split('\n')`.
    pub line_index: usize,
    /// The full line, newline excluded (a CRLF file keeps its `\r`).
    pub line: String,
    /// Byte offset of the first match start inside `line`.
    pub start: usize,
    /// Byte offset of the first match end (exclusive) inside `line`.
    pub end: usize,
}

/// Result of [`search_text`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchOutcome {
    /// Total number of matches, including the lines beyond the cap.
    pub count: usize,
    /// At most `max_entries` lines, in file order.
    pub hits: Vec<Hit>,
}

/// Search `text` line by line, exactly like
/// `sum(len(re.findall(pattern, line)) for line in text.split("\n"))`.
pub fn search_text(
    text: &str,
    pattern: &str,
    case_insensitive: bool,
    max_entries: usize,
) -> Result<SearchOutcome, RegexError> {
    let flags = Flags {
        case_insensitive,
        // A line never contains a newline, so MULTILINE is a no-op here.
        multiline: false,
    };
    let compiled = CompiledRegex::new(pattern, flags)?;
    // Exact word boundaries need `fancy-regex`; on ASCII lines Rust's `\b` is
    // equivalent and much faster, so keep a linear variant for that case.
    let fast = if compiled.classification().engine == Engine::Fancy {
        CompiledRegex::new_with(pattern, flags, false)
            .ok()
            .filter(|candidate| candidate.classification().engine == Engine::Linear)
    } else {
        None
    };
    let mut count = 0usize;
    let mut hits: Vec<Hit> = Vec::new();

    for (line_index, line) in text.split('\n').enumerate() {
        let matcher = match &fast {
            Some(candidate) if line.is_ascii() && !line.is_empty() => candidate,
            _ => &compiled,
        };
        let mut line_count = 0usize;
        let mut first: Option<(usize, usize)> = None;
        matcher.find_iter(line, |start, end| {
            if first.is_none() {
                first = Some((start, end));
            }
            line_count += 1;
        })?;
        if line_count == 0 {
            continue;
        }
        count += line_count;
        if hits.len() < max_entries {
            if let Some((start, end)) = first {
                hits.push(Hit {
                    line_index,
                    line: line.to_string(),
                    start,
                    end,
                });
            }
        }
    }

    Ok(SearchOutcome { count, hits })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hits(text: &str, pattern: &str, case_insensitive: bool) -> SearchOutcome {
        search_text(text, pattern, case_insensitive, MAX_ENTRIES_PER_FILE).unwrap()
    }

    #[test]
    fn counts_every_match_and_reports_the_first_per_line() {
        let outcome = hits("alfa\nbeta alfa alfa\nniente", "alfa", false);
        assert_eq!(outcome.count, 3);
        assert_eq!(
            outcome.hits,
            vec![
                Hit {
                    line_index: 0,
                    line: "alfa".into(),
                    start: 0,
                    end: 4
                },
                Hit {
                    line_index: 1,
                    line: "beta alfa alfa".into(),
                    start: 5,
                    end: 9
                },
            ]
        );
    }

    #[test]
    fn crlf_is_kept_in_the_reported_line() {
        let outcome = hits("uno\r\ndue alfa\r\n", "alfa", false);
        assert_eq!(outcome.hits[0].line, "due alfa\r");
        assert_eq!((outcome.hits[0].start, outcome.hits[0].end), (4, 8));
    }

    #[test]
    fn trailing_newline_produces_an_empty_line() {
        // Python's split("\n") has a final empty element; it can only match
        // patterns that accept an empty string.
        let outcome = hits("alfa\n", r"^$", false);
        assert_eq!(outcome.count, 1);
        assert_eq!(outcome.hits[0].line_index, 1);
    }

    #[test]
    fn case_insensitive_uses_unicode_folding() {
        let outcome = hits("CITTÀ città", "città", true);
        assert_eq!(outcome.count, 2);
    }

    #[test]
    fn lookaround_and_backreferences_are_supported() {
        let outcome = hits("l'uomo l’uomo", r"(?<!x)l'uomo|l’uomo", false);
        assert_eq!(outcome.count, 2);
        let outcome = hits("alfa alfa", r"(alfa) \1", false);
        assert_eq!(outcome.count, 1);
    }

    #[test]
    fn entries_are_capped_but_all_matches_are_counted() {
        let text = "alfa\n".repeat(MAX_ENTRIES_PER_FILE + 50);
        let outcome = hits(&text, "alfa", false);
        assert_eq!(outcome.count, MAX_ENTRIES_PER_FILE + 50);
        assert_eq!(outcome.hits.len(), MAX_ENTRIES_PER_FILE);
    }

    #[test]
    fn word_boundaries_are_python_exact_on_unicode_lines() {
        // Python sees the combining acute as a non-word character, so there is
        // a boundary after "cafe"; the linear Rust `\b` would not match.
        let outcome = hits("cafe\u{301} alfa", r"\bcafe\b", false);
        assert_eq!(outcome.count, 1);
        assert_eq!((outcome.hits[0].start, outcome.hits[0].end), (0, 4));
    }

    #[test]
    fn word_boundaries_use_the_fast_path_on_ascii_lines() {
        let outcome = hits("cafe alfa", r"\bcafe\b", false);
        assert_eq!(outcome.count, 1);
    }

    #[test]
    fn unsupported_python_constructs_are_an_error_not_a_panic() {
        assert!(search_text("x", r"(?a)x", false, 10).is_err());
    }
}
