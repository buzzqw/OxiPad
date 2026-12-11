//! Regex helpers ported from NotePadPQ's Python modules.
//!
//! The first unit is the ReDoS guard from `core/safe_regex.py`: it rejects the
//! most common quadratic/exponential shapes (nested quantified groups such as
//! `(a+)+`, `(.*)*`, `(\d+){2,}`) before a pattern is compiled.  It is a
//! heuristic, not a sandbox.
//!
//! The detector itself must never backtrack: it uses the `regex` crate, which
//! guarantees linear time.

pub mod python_compat;
pub mod text_search;

use std::sync::OnceLock;

use regex::Regex;

/// Same expression as `_NESTED_QUANTIFIER` in `core/safe_regex.py`, except the
/// `(?<!\\)` lookbehind is checked by the caller (the `regex` crate has no
/// lookaround).  Matching from the `(` and rejecting it when preceded by a
/// backslash is equivalent.
const NESTED_QUANTIFIER: &str =
    r"\((?:[^()\\]|\\.)*(?:[*+]|\{\s*\d+\s*,\s*\})(?:[^()\\]|\\.)*\)\s*(?:[*+]|\{\s*\d+\s*,\s*\})";

fn nested_quantifier() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // INVARIANT: constant pattern, exercised by the unit tests.
    RE.get_or_init(|| Regex::new(NESTED_QUANTIFIER).expect("constant regex is valid"))
}

/// True for common nested-quantifier regex patterns.
///
/// Port of `safe_regex.has_catastrophic_backtracking`.
pub fn has_catastrophic_backtracking(pattern: &str) -> bool {
    let re = nested_quantifier();
    let bytes = pattern.as_bytes();
    let mut pos = 0;
    while pos <= pattern.len() {
        let Some(found) = re.find_at(pattern, pos) else {
            return false;
        };
        let start = found.start();
        if start == 0 || bytes[start - 1] != b'\\' {
            return true;
        }
        pos = start + 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_quantifiers_are_rejected() {
        for pattern in [r"(a+)+$", r"(.*)*", r"(\d+){2,}", r"(ab*)+"] {
            assert!(has_catastrophic_backtracking(pattern), "{pattern}");
        }
    }

    #[test]
    fn ordinary_patterns_are_allowed() {
        for pattern in [
            r"hello",
            r"(\w+)@(\w+)",
            r"(foo|bar)+",
            r"a+?",
            r"(\d{1,3}\.){3}\d{1,3}",
            r"\(a+\)",
        ] {
            assert!(!has_catastrophic_backtracking(pattern), "{pattern}");
        }
    }

    #[test]
    fn escaped_group_is_not_a_group() {
        assert!(!has_catastrophic_backtracking(r"\(a+\)"));
        // The lookbehind only looks at the immediately preceding character.
        assert!(!has_catastrophic_backtracking(r"\\(a+)+"));
    }

    mod prop_tests {
        use crate::has_catastrophic_backtracking;
        use proptest::prelude::*;

        fn biased_pattern() -> impl Strategy<Value = String> {
            let alphabet = prop_oneof![
                Just('a'),
                Just('('),
                Just(')'),
                Just('\\'),
                Just('+'),
                Just('*'),
                Just('{'),
                Just('}'),
                Just(','),
                Just('é'),
                Just('’'),
                any::<char>(),
            ];
            proptest::collection::vec(alphabet, 0..=64)
                .prop_map(|chars| chars.into_iter().collect())
        }

        proptest! {
            #[test]
            fn prop_catastrophic_guard_never_panics_and_is_deterministic(
                pattern in biased_pattern(),
            ) {
                prop_assert_eq!(
                    has_catastrophic_backtracking(&pattern),
                    has_catastrophic_backtracking(&pattern)
                );
            }

            #[test]
            fn prop_catastrophic_guard_never_panics_on_arbitrary_text(
                pattern in proptest::collection::vec(any::<char>(), 0..=128)
                    .prop_map(|chars| chars.into_iter().collect::<String>()),
            ) {
                let _ = has_catastrophic_backtracking(&pattern);
            }
        }
    }
}
