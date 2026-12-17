//! On-disk text search kernel.
//!
//! First unit: the per-file matcher of Find in Files.  `ui/find_replace.py`
//! walks the tree and decodes files (the probabilistic encoding detector stays
//! in Python, see D-15), then hands the text to this crate.  Matching is the
//! expensive part and keeps Python's semantics: the pattern is compiled with
//! [`oxi_regex::python_compat`] and evaluated line by line on `text.split('\n')`.
//!
//! Offsets are **byte** offsets inside the line; the PyO3 layer converts them
//! to the character offsets used by the Python caller.

#![forbid(unsafe_code)]

pub mod pq;

use oxi_regex::python_compat::{CompiledRegex, Engine, Flags, RegexError};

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
        dot_all: false,
        verbose: false,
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

// ─── Directory walk ─────────────────────────────────────────────────────────

use std::fs;
use std::path::PathBuf;

/// Directories skipped by Find in Files, same set as `_SKIP_SEARCH_DIRS`.
pub const SKIP_SEARCH_DIRS: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "__pycache__",
    ".venv",
    "venv",
    ".tox",
    ".mypy_cache",
    ".ruff_cache",
];

/// Options for [`Walker`].
#[derive(Debug, Clone, Default)]
pub struct WalkOptions {
    /// `fnmatch` patterns applied to the file name; empty accepts everything.
    pub filters: Vec<String>,
    /// `fnmatch` patterns that reject a file even when `filters` accepts it.
    pub exclude_filters: Vec<String>,
    /// Descend into subdirectories.
    pub recurse: bool,
    /// Skip files larger than this many bytes.
    pub max_size: Option<u64>,
    /// Windows' `fnmatch` lowercases both sides (`os.path.normcase`).
    pub case_insensitive: bool,
}

/// Lazy, top-down walker matching the file set of `os.walk` as used by
/// Find in Files: skipped directories, name filters, regular files only and a
/// size limit.  Errors on individual entries are ignored, like Python's
/// `os.walk` with the default `onerror=None`.
pub struct Walker {
    options: WalkOptions,
    filters: Vec<Vec<char>>,
    exclude_filters: Vec<Vec<char>>,
    stack: Vec<PathBuf>,
    pending: Vec<PathBuf>,
}

impl Walker {
    /// Start at `base`.  `base` itself is always visited; subdirectories only
    /// when [`WalkOptions::recurse`] is true.
    pub fn new(base: impl Into<PathBuf>, options: WalkOptions) -> Self {
        let filters = options
            .filters
            .iter()
            .map(|pattern| pattern.chars().collect())
            .collect();
        let exclude_filters = options
            .exclude_filters
            .iter()
            .map(|pattern| pattern.chars().collect())
            .collect();
        Self {
            options,
            filters,
            exclude_filters,
            stack: vec![base.into()],
            pending: Vec::new(),
        }
    }

    fn fill(&mut self) {
        while self.pending.is_empty() {
            let Some(directory) = self.stack.pop() else {
                return;
            };
            let Ok(entries) = fs::read_dir(&directory) else {
                continue;
            };
            let mut files = Vec::new();
            let mut subdirectories = Vec::new();
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                let path = entry.path();
                match entry.file_type() {
                    Ok(kind) if kind.is_dir() => {
                        if self.options.recurse && !SKIP_SEARCH_DIRS.contains(&name.as_ref()) {
                            subdirectories.push(path);
                        }
                    }
                    Ok(kind) => {
                        // Pattern già in Vec<char>, nome convertito una volta:
                        // prima ogni pattern ricreava entrambi i vettori.
                        let name_chars: Vec<char> = name.chars().collect();
                        if !self.filters.is_empty()
                            && !self.filters.iter().any(|pattern| {
                                fnmatch_chars(pattern, &name_chars, self.options.case_insensitive)
                            })
                        {
                            continue;
                        }
                        if self.exclude_filters.iter().any(|pattern| {
                            fnmatch_chars(pattern, &name_chars, self.options.case_insensitive)
                        }) {
                            continue;
                        }
                        // `metadata` follows symlinks, like Python's `stat()`.
                        // For a plain regular file with no size limit the
                        // `DirEntry::file_type` already answers everything, so
                        // the `stat` syscall is skipped (saves one per file
                        // in a workspace scan). Symlinks and size-limited
                        // scans still call `metadata` to preserve semantics.
                        let metadata = if kind.is_file() && self.options.max_size.is_none() {
                            None
                        } else {
                            let Ok(metadata) = fs::metadata(&path) else {
                                continue;
                            };
                            if !metadata.is_file() {
                                continue;
                            }
                            Some(metadata)
                        };
                        if let Some(metadata) = metadata
                            && self
                                .options
                                .max_size
                                .is_some_and(|limit| metadata.len() > limit)
                        {
                            continue;
                        }
                        files.push(path);
                    }
                    Err(_) => {}
                }
            }
            // Al contrario: `next_file` estrae dalla coda con `pop` (prima
            // `remove(0)`, O(n) per file e O(n²) su una cartella grande).
            files.reverse();
            self.pending = files;
            // Depth-first in read order: os.walk visits the first subdirectory
            // (and its whole subtree) before the second.
            for directory in subdirectories.into_iter().rev() {
                self.stack.push(directory);
            }
        }
    }

    /// The next matching file, or `None` when the tree is exhausted.
    pub fn next_file(&mut self) -> Option<PathBuf> {
        self.fill();
        self.pending.pop()
    }
}

impl Iterator for Walker {
    type Item = PathBuf;

    fn next(&mut self) -> Option<Self::Item> {
        self.next_file()
    }
}

/// Python's `fnmatch.fnmatch` for one file name: `*`, `?`, `[seq]`, `[!seq]`.
///
/// Backslashes and `{}` are literals (unlike `globset`); matching is anchored
/// and, on Windows, case-insensitive.  The loop backtracks to the last `*`
/// only, so it is O(pattern × name) and cannot blow up on `*a*a*a...`.
pub fn fnmatch(pattern: &str, name: &str, case_insensitive: bool) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let name: Vec<char> = name.chars().collect();
    fnmatch_chars(&pattern, &name, case_insensitive)
}

fn fnmatch_chars(pattern: &[char], name: &[char], case_insensitive: bool) -> bool {
    let (mut pattern_index, mut name_index) = (0usize, 0usize);
    // (index after the last `*`, name index when that `*` was tried)
    let mut star: Option<(usize, usize)> = None;

    while name_index < name.len() {
        if pattern_index < pattern.len() {
            match pattern[pattern_index] {
                '*' => {
                    while pattern.get(pattern_index) == Some(&'*') {
                        pattern_index += 1;
                    }
                    star = Some((pattern_index, name_index));
                    continue;
                }
                '?' => {
                    pattern_index += 1;
                    name_index += 1;
                    continue;
                }
                '[' => {
                    if let Some((class, consumed)) = parse_class(&pattern[pattern_index..]) {
                        if class_matches(&class, name[name_index], case_insensitive) {
                            pattern_index += consumed;
                            name_index += 1;
                            continue;
                        }
                    } else if same('[', name[name_index], case_insensitive) {
                        pattern_index += 1;
                        name_index += 1;
                        continue;
                    }
                }
                literal => {
                    if same(literal, name[name_index], case_insensitive) {
                        pattern_index += 1;
                        name_index += 1;
                        continue;
                    }
                }
            }
        }
        // Mismatch: let the last `*` consume one more character.
        if let Some((star_pattern, star_name)) = star {
            if star_name < name.len() {
                star = Some((star_pattern, star_name + 1));
                name_index = star_name + 1;
                pattern_index = star_pattern;
                continue;
            }
        }
        return false;
    }
    while pattern.get(pattern_index) == Some(&'*') {
        pattern_index += 1;
    }
    pattern_index == pattern.len()
}

fn same(left: char, right: char, case_insensitive: bool) -> bool {
    if left == right {
        return true;
    }
    if !case_insensitive {
        return false;
    }
    // ASCII fast path: file names are overwhelmingly ASCII and this avoids
    // building two `to_lowercase` iterators per mismatching character.
    if left.is_ascii() && right.is_ascii() {
        return left.eq_ignore_ascii_case(&right);
    }
    left.to_lowercase().eq(right.to_lowercase())
}

fn class_matches(class: &[char], candidate: char, case_insensitive: bool) -> bool {
    let (negated, body) = match class.first() {
        Some('!') => (true, &class[1..]),
        _ => (false, class),
    };
    let mut matched = false;
    let mut index = 0;
    while index < body.len() {
        if index + 2 < body.len() && body[index + 1] == '-' {
            let (start, end) = (body[index], body[index + 2]);
            if (start..=end).contains(&candidate)
                || (case_insensitive
                    && candidate
                        .to_lowercase()
                        .any(|folded| (start..=end).contains(&folded)))
            {
                matched = true;
            }
            index += 3;
        } else {
            if same(body[index], candidate, case_insensitive) {
                matched = true;
            }
            index += 1;
        }
    }
    matched != negated
}

/// Parse `[...]` at the start of `pattern`, returning the class body and the
/// number of characters consumed (including both brackets).
fn parse_class(pattern: &[char]) -> Option<(Vec<char>, usize)> {
    let mut index = 1;
    let mut body = Vec::new();
    if pattern.get(index) == Some(&'!') {
        body.push('!');
        index += 1;
    }
    // A `]` immediately after `[` or `[!` is a literal.
    if pattern.get(index) == Some(&']') {
        body.push(']');
        index += 1;
    }
    while index < pattern.len() {
        if pattern[index] == ']' {
            return Some((body, index + 1));
        }
        body.push(pattern[index]);
        index += 1;
    }
    None
}

#[cfg(test)]
mod walker_tests {
    use super::fnmatch;

    #[test]
    fn fnmatch_covers_python_syntax() {
        for (pattern, name, expected) in [
            ("*.tex", "main.tex", true),
            ("*.tex", "main.txt", false),
            ("*.tex", ".tex", true),
            ("a?c", "abc", true),
            ("a?c", "ac", false),
            ("[abc].py", "b.py", true),
            ("[!abc].py", "b.py", false),
            ("[a-c].py", "b.py", true),
            ("[]].py", "].py", true),
            ("[!]a]x", "]x", false),
            ("file{1}.txt", "file{1}.txt", true),
            ("file{1}.txt", "file1.txt", false),
            (r"a\b", r"a\b", true),
            (r"a\b", "ab", false),
            ("*a*a*a", "aaaaaaaaaaaaaaaaaaaaaaaaaaaa", true),
            ("*a*a*b", "aaaaaaaaaaaaaaaaaaaaaaaaaaaa", false),
        ] {
            assert_eq!(fnmatch(pattern, name, false), expected, "{pattern} {name}");
        }
    }

    #[test]
    fn fnmatch_is_case_insensitive_on_windows() {
        assert!(!fnmatch("*.TEX", "main.tex", false));
        assert!(fnmatch("*.TEX", "main.tex", true));
    }
}

#[cfg(test)]
mod walker_fs_tests {
    use super::{WalkOptions, Walker};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TempTree(PathBuf);

    impl TempTree {
        fn new() -> Self {
            let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("oxi-search-walk-{}-{unique}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn write(&self, relative: &str, contents: &str) {
            let path = self.0.join(relative);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).unwrap();
            }
            fs::write(path, contents).unwrap();
        }
    }

    impl Drop for TempTree {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn names(base: &Path, options: WalkOptions) -> Vec<String> {
        let mut found: Vec<String> = Walker::new(base, options)
            .map(|path| {
                path.strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        found.sort();
        found
    }

    #[test]
    fn walker_skips_directories_and_filters_names() {
        let tree = TempTree::new();
        tree.write("a.tex", "a");
        tree.write("b.txt", "b");
        tree.write(".git/ignored.tex", "c");
        tree.write("node_modules/pkg/x.tex", "d");
        tree.write("sub/d.tex", "e");
        tree.write("sub/deep/e.txt", "f");
        let options = WalkOptions {
            filters: vec!["*.tex".into()],
            recurse: true,
            ..WalkOptions::default()
        };
        assert_eq!(names(&tree.0, options), vec!["a.tex", "sub/d.tex"]);
    }

    #[test]
    fn walker_excludes_names_after_the_include_filter() {
        let tree = TempTree::new();
        tree.write("main.tex", "a");
        tree.write("draft.tex", "b");
        tree.write("main.log", "c");
        tree.write("sub/draft.tex", "d");
        let options = WalkOptions {
            filters: vec!["*.tex".into()],
            exclude_filters: vec!["draft*".into()],
            recurse: true,
            ..WalkOptions::default()
        };
        assert_eq!(names(&tree.0, options), vec!["main.tex"]);
    }

    #[test]
    fn walker_excludes_work_without_include_filters() {
        let tree = TempTree::new();
        tree.write("keep.txt", "a");
        tree.write("skip.tmp", "b");
        tree.write("sub/keep.txt", "c");
        let options = WalkOptions {
            exclude_filters: vec!["*.tmp".into()],
            recurse: true,
            ..WalkOptions::default()
        };
        assert_eq!(names(&tree.0, options), vec!["keep.txt", "sub/keep.txt"]);
    }

    #[test]
    fn walker_honours_depth_and_size() {
        let tree = TempTree::new();
        tree.write("a.tex", "12345");
        tree.write("sub/b.tex", "1");
        let no_recurse = WalkOptions {
            filters: vec!["*.tex".into()],
            recurse: false,
            ..WalkOptions::default()
        };
        assert_eq!(names(&tree.0, no_recurse.clone()), vec!["a.tex"]);
        let small = WalkOptions {
            max_size: Some(2),
            ..no_recurse
        };
        assert!(names(&tree.0, small).is_empty());
        let recurse = WalkOptions {
            filters: vec!["*.tex".into()],
            recurse: true,
            max_size: Some(2),
            ..WalkOptions::default()
        };
        assert_eq!(names(&tree.0, recurse), vec!["sub/b.tex"]);
    }
}
