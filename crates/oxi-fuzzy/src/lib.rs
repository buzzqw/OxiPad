//! Fuzzy subsequence scoring for file names, paths and command labels.
//!
//! Clean-room implementation of the general ideas behind Zed-style fuzzy
//! matching (no Zed code): a query matches when its characters occur in the
//! candidate in order. Matching is case-insensitive unless the query itself
//! contains an uppercase character (smart case), in which case it is
//! case-sensitive. Among all possible alignments the highest-scoring one is
//! chosen by a small dynamic program, so boundary matches (start of string,
//! after `/`, separators, camelCase humps, digits) beat incidental ones even
//! when an earlier, plainer occurrence exists.
//!
//! Scores are plain `i32` values on an ad-hoc scale; only their ordering is
//! meaningful. Returned positions are byte offsets in the candidate.

#![forbid(unsafe_code)]

const MATCH_SCORE: i32 = 10;
const EXACT_CASE_BONUS: i32 = 1;
const START_BONUS: i32 = 20;
const SLASH_BONUS: i32 = 18;
const SEPARATOR_BONUS: i32 = 14;
const CAMEL_BONUS: i32 = 14;
const AFTER_DIGIT_BONUS: i32 = 10;
const CONSECUTIVE_BONUS: i32 = 12;
const GAP_FIRST_PENALTY: i32 = 6;
const GAP_EXTEND_PENALTY: i32 = 2;
const LEADING_PENALTY: i32 = 3;
const LENGTH_PENALTY: i32 = 1;
const NEG: i32 = i32::MIN / 4;

/// Score `query` against `candidate`.
///
/// Returns `Some((score, matched_byte_positions))` when the query characters
/// occur in the candidate in order (`""` always matches with score 0), and
/// `None` otherwise. Higher scores are better.
pub fn score(query: &str, candidate: &str) -> Option<(i32, Vec<usize>)> {
    Scorer::new(query).score(candidate)
}

/// Keep the candidates that match `query`, best score first.
///
/// Ties keep the original input order (the sort is stable). An empty query
/// keeps every candidate with score 0 and no matched positions.
pub fn filter_and_rank<'a>(query: &str, candidates: &[&'a str]) -> Vec<(&'a str, i32, Vec<usize>)> {
    let prepared = PreparedQuery::new(query);
    let mut scratch = Scratch::default();
    let mut ranked: Vec<(&'a str, i32, Vec<usize>)> = candidates
        .iter()
        .filter_map(|&candidate| {
            let mut positions = Vec::new();
            score_prepared_into(&prepared, candidate, &mut scratch, Some(&mut positions))
                .map(|points| (candidate, points, positions))
        })
        .collect();
    ranked.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    ranked
}

/// Reusable scorer for filtering many candidates with the same query
/// (command palette, goto-anything): the DP rows and per-candidate buffers
/// are kept across calls instead of being allocated per candidate.
#[derive(Debug)]
pub struct Scorer {
    prepared: PreparedQuery,
    scratch: Scratch,
}

impl Scorer {
    pub fn new(query: &str) -> Self {
        Self {
            prepared: PreparedQuery::new(query),
            scratch: Scratch::default(),
        }
    }

    /// Score and return the matched byte positions (same as [`score`]).
    pub fn score(&mut self, candidate: &str) -> Option<(i32, Vec<usize>)> {
        let mut positions = Vec::new();
        let points = score_prepared_into(
            &self.prepared,
            candidate,
            &mut self.scratch,
            Some(&mut positions),
        )?;
        Some((points, positions))
    }

    /// Score without materialising the matched positions.
    pub fn score_value(&mut self, candidate: &str) -> Option<i32> {
        score_prepared_into(&self.prepared, candidate, &mut self.scratch, None)
    }
}

/// Fold a character for comparison: identity in case-sensitive mode, first
/// lowercase char otherwise. Using the same fold for the multiset pre-filter
/// and for matching means the filter can never reject a genuine match.
fn fold_char(character: char, case_sensitive: bool) -> char {
    if case_sensitive {
        character
    } else if character.is_ascii() {
        character.to_ascii_lowercase()
    } else {
        character.to_lowercase().next().unwrap_or(character)
    }
}

#[derive(Debug)]
struct PreparedQuery {
    chars: Vec<char>,
    folded: Vec<char>,
    case_sensitive: bool,
}

impl PreparedQuery {
    fn new(query: &str) -> Self {
        let chars: Vec<char> = query.chars().collect();
        let case_sensitive = chars.iter().any(|c| c.is_uppercase());
        let folded: Vec<char> = chars
            .iter()
            .map(|&c| fold_char(c, case_sensitive))
            .collect();
        Self {
            chars,
            folded,
            case_sensitive,
        }
    }

    /// Necessary and sufficient condition for a match: the folded query
    /// is a subsequence of the folded candidate. Checked on the `&str`
    /// without allocating, so the (many) non-matching candidates cost no
    /// vectors at all; it replaces the per-candidate clone of a multiset
    /// `HashMap` that only checked character counts.
    fn is_subsequence(&self, candidate: &str) -> bool {
        let mut wanted = self.folded.iter();
        let mut next = wanted.next();
        for character in candidate.chars() {
            let Some(&target) = next else {
                return true;
            };
            if fold_char(character, self.case_sensitive) == target {
                next = wanted.next();
            }
        }
        next.is_none()
    }
}

#[derive(Debug, Default)]
struct Scratch {
    candidate_chars: Vec<char>,
    byte_positions: Vec<usize>,
    folded_candidate: Vec<char>,
    parents: Vec<i32>,
    previous_dp: Vec<i32>,
    current_dp: Vec<i32>,
}

/// Boundary bonus for a match at candidate character index `index`.
fn boundary_bonus(candidate: &[char], index: usize) -> i32 {
    if index == 0 {
        return START_BONUS;
    }
    let previous = candidate[index - 1];
    let current = candidate[index];
    if previous == '/' || previous == '\\' {
        SLASH_BONUS
    } else if matches!(previous, '-' | '_' | '.' | ' ') {
        SEPARATOR_BONUS
    } else if previous.is_lowercase() && current.is_uppercase() {
        CAMEL_BONUS
    } else if previous.is_uppercase()
        && current.is_uppercase()
        && candidate
            .get(index + 1)
            .is_some_and(|next| next.is_lowercase())
    {
        // Last capital of an acronym run, e.g. the `P` in `XMLParser`.
        CAMEL_BONUS
    } else if previous.is_numeric() && current.is_alphabetic() {
        AFTER_DIGIT_BONUS
    } else {
        0
    }
}

fn score_prepared_into(
    query: &PreparedQuery,
    candidate: &str,
    scratch: &mut Scratch,
    positions: Option<&mut Vec<usize>>,
) -> Option<i32> {
    if query.chars.is_empty() {
        if let Some(out) = positions {
            out.clear();
        }
        return Some(0);
    }
    if !query.is_subsequence(candidate) {
        return None;
    }
    scratch.candidate_chars.clear();
    scratch.byte_positions.clear();
    scratch.folded_candidate.clear();
    for (byte, character) in candidate.char_indices() {
        scratch.candidate_chars.push(character);
        scratch.byte_positions.push(byte);
        scratch
            .folded_candidate
            .push(fold_char(character, query.case_sensitive));
    }
    let (match_count, candidate_len) = (query.chars.len(), scratch.candidate_chars.len());
    scratch.parents.resize(candidate_len * match_count, -1);
    scratch.parents.fill(-1);
    scratch.previous_dp.resize(candidate_len, NEG);
    scratch.previous_dp.fill(NEG);
    scratch.current_dp.resize(candidate_len, NEG);

    // dp[k][i]: best score matching the first k+1 query chars with query
    // char k matched at candidate char i. Transitions either extend the
    // immediately preceding character (consecutive bonus) or jump over a
    // gap. A gap costs GAP_FIRST_PENALTY for the first skipped character
    // and GAP_EXTEND_PENALTY for each further one (distance decay), i.e.
    // `GAP_FIRST_PENALTY + GAP_EXTEND_PENALTY * (gap - 1)`; that affine
    // form lets a running prefix maximum answer every gap transition in
    // O(1), keeping the whole scan O(match_count * candidate_len).
    // One flat matrix (row = query char) instead of one Vec per row.
    for (query_index, &query_char) in query.chars.iter().enumerate() {
        scratch.current_dp.fill(NEG);
        // Best (dp_prev[p] + GAP_EXTEND_PENALTY * p, p) over p <= i - 2.
        let mut best_gap: Option<(i32, usize)> = None;
        for index in 0..candidate_len {
            if query_index > 0 && index >= 2 {
                let gap_start = index - 2;
                if scratch.previous_dp[gap_start] != NEG {
                    let key =
                        scratch.previous_dp[gap_start] + GAP_EXTEND_PENALTY * gap_start as i32;
                    if best_gap.is_none_or(|(best, _)| key > best) {
                        best_gap = Some((key, gap_start));
                    }
                }
            }
            if scratch.folded_candidate[index] != query.folded[query_index] {
                continue;
            }
            let mut points = MATCH_SCORE + boundary_bonus(&scratch.candidate_chars, index);
            if !query.case_sensitive && scratch.candidate_chars[index] == query_char {
                points += EXACT_CASE_BONUS;
            }
            if query_index == 0 {
                scratch.current_dp[index] = points - LEADING_PENALTY * index as i32;
                continue;
            }
            let mut best: Option<(i32, i32)> = None;
            if index > 0 && scratch.previous_dp[index - 1] != NEG {
                best = Some((
                    scratch.previous_dp[index - 1] + CONSECUTIVE_BONUS + points,
                    (index - 1) as i32,
                ));
            }
            if let Some((key, gap_start)) = best_gap {
                // `-penalty(gap) = key - GAP_EXTEND_PENALTY * index
                //     - (GAP_FIRST_PENALTY - GAP_EXTEND_PENALTY)`.
                let total = key
                    - GAP_EXTEND_PENALTY * index as i32
                    - (GAP_FIRST_PENALTY - GAP_EXTEND_PENALTY)
                    + points;
                if best.is_none_or(|(best_points, _)| total > best_points) {
                    best = Some((total, gap_start as i32));
                }
            }
            if let Some((total, parent)) = best {
                scratch.current_dp[index] = total;
                scratch.parents[query_index * candidate_len + index] = parent;
            }
        }
        std::mem::swap(&mut scratch.previous_dp, &mut scratch.current_dp);
    }

    let mut best_index = 0usize;
    let mut best_points = NEG;
    for (index, &points) in scratch.previous_dp.iter().enumerate() {
        if points > best_points {
            best_points = points;
            best_index = index;
        }
    }
    if best_points == NEG {
        return None;
    }

    if let Some(out) = positions {
        out.clear();
        out.reserve(match_count);
        let mut current = best_index;
        for query_index in (0..match_count).rev() {
            out.push(scratch.byte_positions[current]);
            if query_index > 0 {
                current = scratch.parents[query_index * candidate_len + current] as usize;
            }
        }
        out.reverse();
    }
    Some(best_points - LENGTH_PENALTY * candidate_len as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(query: &str, candidate: &str) -> i32 {
        score(query, candidate).unwrap().0
    }

    fn matched(query: &str, candidate: &str) -> Vec<usize> {
        score(query, candidate).unwrap().1
    }

    #[test]
    fn subsequence_positions_are_reported() {
        assert_eq!(matched("mn", "main.rs"), vec![0, 3]);
        assert_eq!(matched("gta", "goto_anything"), vec![0, 2, 5]);
        assert_eq!(matched("aa", "aba"), vec![0, 2]);
        assert_eq!(matched("aa", "aabaa"), vec![0, 1]);
    }

    #[test]
    fn non_subsequences_return_none() {
        assert_eq!(score("xyz", "main.rs"), None);
        // Right bag, wrong order.
        assert_eq!(score("nm", "main.rs"), None);
        // Multiset pre-filter: only one `a` available.
        assert_eq!(score("aa", "ab"), None);
        assert_eq!(score("a", ""), None);
    }

    #[test]
    fn empty_query_matches_everything_with_zero() {
        assert_eq!(score("", "anything"), Some((0, Vec::new())));
        assert_eq!(score("", ""), Some((0, Vec::new())));
        let ranked = filter_and_rank("", &["b.txt", "a.txt"]);
        assert_eq!(
            ranked,
            vec![("b.txt", 0, Vec::new()), ("a.txt", 0, Vec::new())]
        );
    }

    #[test]
    fn smart_case_is_insensitive_unless_query_has_uppercase() {
        assert_eq!(matched("fb", "FooBar"), vec![0, 3]);
        assert_eq!(matched("FB", "FooBar"), vec![0, 3]);
        assert_eq!(score("FB", "foobar"), None);
        assert_eq!(score("fB", "foobar"), None);
        assert_eq!(matched("fB", "fooBar"), vec![0, 3]);
    }

    #[test]
    fn boundary_matches_rank_above_incidental_ones() {
        // The example from the spec: slash boundary beats scattered letters.
        assert!(points("fb", "foo/bar") > points("fb", "fxxbxx"));
        for candidate in ["foo-bar", "foo_bar", "foo.bar", "foo bar"] {
            assert!(
                points("fb", candidate) > points("fb", "fooxbar"),
                "{candidate} should beat fooxbar"
            );
        }
        // Slash boundary beats other separators, all else equal.
        assert!(points("fb", "foo/bar") > points("fb", "foo-bar"));
        // Start of string.
        assert!(points("b", "bar") > points("b", "xbar"));
    }

    #[test]
    fn camel_case_and_after_digit_boundaries_rank_higher() {
        assert!(points("fb", "fooBar") > points("fb", "foobar"));
        assert!(points("p", "XMLParser") > points("p", "xmlxparser"));
        // Same length and gap; only the preceding character differs.
        assert!(points("fb", "f1b") > points("fb", "fxb"));
    }

    #[test]
    fn closer_and_shorter_candidates_rank_higher() {
        assert!(points("ab", "ab") > points("ab", "axxb"));
        assert!(points("ab", "ab") > points("ab", "abxxxxxx"));
        assert!(points("ab", "axb") > points("ab", "axxxb"));
    }

    #[test]
    fn later_boundary_match_beats_earlier_plain_match() {
        // The DP picks the aligned `a` after `/`, not the earlier plain one.
        assert_eq!(matched("a", "ba/a"), vec![3]);
        assert!(points("a", "ba/a") > points("a", "ba"));
    }

    #[test]
    fn unicode_positions_are_byte_offsets() {
        let candidate = "café.rs";
        let positions = matched("cé", candidate);
        assert_eq!(positions, vec![0, candidate.find('é').unwrap()]);
        assert_eq!(positions[1], 3);
        // Case folding works beyond ASCII too.
        assert_eq!(matched("äp", "Äpfel"), vec![0, 2]);
    }

    #[test]
    fn filter_and_rank_sorts_descending_and_drops_non_matches() {
        let ranked = filter_and_rank("fb", &["fxxxxb", "foo/bar", "zzz", "foobar"]);
        let names: Vec<&str> = ranked.iter().map(|(name, _, _)| *name).collect();
        assert_eq!(names, vec!["foo/bar", "foobar", "fxxxxb"]);
        assert_eq!(ranked[0].2, vec![0, 4]);
        assert!(ranked.windows(2).all(|pair| pair[0].1 >= pair[1].1));
    }

    #[test]
    fn filter_and_rank_is_stable_for_ties() {
        let ranked = filter_and_rank("a", &["ba", "ca", "da"]);
        let names: Vec<&str> = ranked.iter().map(|(name, _, _)| *name).collect();
        assert_eq!(names, vec!["ba", "ca", "da"]);
        assert!(ranked.iter().all(|(_, points, _)| *points == ranked[0].1));
        assert!(ranked.iter().all(|(_, _, positions)| *positions == vec![1]));
    }
}
