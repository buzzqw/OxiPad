//! Python `re` compatibility layer.
//!
//! upstream lets users type Python regular expressions.  The Rust `regex`
//! crate is linear-time and safe but does not support every Python construct;
//! `fancy-regex` covers lookaround and backreferences at the cost of
//! backtracking (which is why the ReDoS guard in this crate stays in front).
//!
//! This module:
//!
//! - [`classify`] inspects a Python pattern and says which engine can run it,
//!   translating the handful of constructs that have a direct equivalent
//!   (`\Z` -> `\z`);
//! - [`parse_replacement`] parses a Python replacement template (`\1`,
//!   `\g<name>`, `\n`, `\\`) into parts that can be expanded against any
//!   engine's captures;
//! - [`find_all`] and [`sub`] run a pattern against text.
//!
//! Offsets are **byte** offsets; Python callers convert them to characters.

use regex_automata::{Input, PatternID, meta};
use std::collections::HashMap;

/// Which matching engine a pattern needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    /// The pattern only uses constructs of the linear-time `regex` crate.
    Linear,
    /// Lookaround or backreferences: `fancy-regex` (backtracking).
    Fancy,
}

/// Why a pattern cannot be run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegexError {
    /// A Python construct with no equivalent in the Rust engines.
    Unsupported(&'static str),
    /// The pattern or template is malformed.
    Invalid(String),
    /// A replacement references a group that does not exist.
    MissingGroup(String),
}

impl std::fmt::Display for RegexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RegexError::Unsupported(construct) => {
                write!(f, "unsupported regex construct: {construct}")
            }
            RegexError::Invalid(message) => write!(f, "invalid regex: {message}"),
            RegexError::MissingGroup(group) => write!(f, "invalid group reference: {group}"),
        }
    }
}

impl std::error::Error for RegexError {}

/// Result of inspecting a pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classification {
    pub engine: Engine,
    /// Pattern after the compatible translations (`\Z` -> `\z`).
    pub translated: String,
}

fn unsupported(pattern: &'static str) -> RegexError {
    RegexError::Unsupported(pattern)
}

/// Inspect a Python pattern and decide which engine can run it.
///
/// Runs in `O(n)` over the pattern, respecting escapes and character classes.
pub fn classify(pattern: &str) -> Result<Classification, RegexError> {
    classify_with(pattern, true)
}

/// Like [`classify`], but `exact_boundaries == false` leaves `\b`/`\B` to
/// the linear engine.  On ASCII text the two definitions coincide; on other
/// text the exact version is required (Rust's `\w` includes combining marks).
fn classify_with(pattern: &str, exact_boundaries: bool) -> Result<Classification, RegexError> {
    let mut out = String::with_capacity(pattern.len());
    let mut engine = Engine::Linear;
    let mut in_class = false;
    let mut chars = pattern.chars().peekable();
    // First char inside a class (`]` and `^]`) is literal in Python but must
    // be escaped in Rust.
    let mut class_start = false;
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                let Some(next) = chars.next() else {
                    return Err(RegexError::Invalid("trailing backslash".into()));
                };
                if in_class {
                    if next == 'b' || next == 'B' {
                        return Err(unsupported("\\b inside a character class"));
                    }
                    match next {
                        // Python's `\w` is `str.isalnum()` plus `_`: combining
                        // marks are not alphanumeric, while the Rust `\w` also
                        // matches `\p{M}`.  Spell the Python set out.
                        'w' => out.push_str(r"\p{L}\p{N}_"),
                        's' => out.push_str(r"\t\n\x0b\f\r\x1c-\x1f \x85\p{Z}"),
                        // A negated set inside a class is a union: Rust's
                        // nested classes express it directly.
                        'W' => out.push_str(r"[^\p{L}\p{N}_]"),
                        'S' => out.push_str(r"[^\t\n\x0b\f\r\x1c-\x1f \x85\p{Z}]"),
                        _ => {
                            out.push('\\');
                            out.push(next);
                        }
                    }
                    class_start = false;
                    continue;
                }
                match next {
                    '1'..='9' => {
                        engine = Engine::Fancy;
                        out.push('\\');
                        out.push(next);
                    }
                    'Z' => out.push_str("\\z"),
                    'w' => out.push_str(r"[\p{L}\p{N}_]"),
                    'W' => out.push_str(r"[^\p{L}\p{N}_]"),
                    // Python's `\s` is `str.isspace()`: White_Space plus the
                    // four ASCII information separators U+001C..U+001F.
                    's' => out.push_str(r"[\t\n\x0b\f\r\x1c-\x1f \x85\p{Z}]"),
                    'S' => out.push_str(r"[^\t\n\x0b\f\r\x1c-\x1f \x85\p{Z}]"),
                    // Python's word boundaries use the same `\w` set as
                    // above (Rust's `\b` includes combining marks) and `\B`
                    // never matches the empty string.  Spell both out with
                    // lookaround; the engine becomes `fancy-regex`.
                    'b' if exact_boundaries => {
                        engine = Engine::Fancy;
                        out.push_str(
                            r"(?:(?<=[\p{L}\p{N}_])(?![\p{L}\p{N}_])|(?<![\p{L}\p{N}_])(?=[\p{L}\p{N}_]))",
                        );
                    }
                    'B' if exact_boundaries => {
                        engine = Engine::Fancy;
                        out.push_str(
                            r"(?:(?=[\s\S])|(?<=[\s\S]))(?:(?<=[\p{L}\p{N}_])(?=[\p{L}\p{N}_])|(?<![\p{L}\p{N}_])(?![\p{L}\p{N}_]))",
                        );
                    }
                    'b' | 'B' => {
                        out.push('\\');
                        out.push(next);
                    }
                    _ => {
                        out.push('\\');
                        out.push(next);
                    }
                }
                class_start = false;
            }
            '[' if !in_class => {
                in_class = true;
                class_start = true;
                out.push('[');
            }
            '{' if !in_class => {
                // Python treats `{n}` / `{}` / `x{` as literals; Rust rejects
                // them.  Escape the brace unless it is a real quantifier.
                let mut probe = chars.clone();
                let mut digits = false;
                while probe.peek().is_some_and(|c| c.is_ascii_digit()) {
                    digits = true;
                    probe.next();
                }
                let mut comma = false;
                if probe.peek() == Some(&',') {
                    comma = true;
                    probe.next();
                    while probe.peek().is_some_and(|c| c.is_ascii_digit()) {
                        probe.next();
                    }
                }
                if probe.peek() == Some(&'}') && (digits || comma) {
                    // Python accepts `{,n}` as `{0,n}`; Rust wants the
                    // explicit lower bound.
                    if comma && !digits {
                        // `{` is followed by the original `,n}` below.
                        out.push_str("{0");
                    } else {
                        out.push('{');
                    }
                } else {
                    out.push_str("\\{");
                }
            }
            '^' if in_class && class_start => {
                out.push('^');
                class_start = false;
            }
            ']' if in_class && !class_start => {
                in_class = false;
                out.push(']');
            }
            ']' if in_class && class_start => {
                // Python: `[]...]` has a literal `]` first; Rust needs `\]`.
                out.push_str("\\]");
                class_start = false;
            }
            '[' if in_class => {
                // Python treats `[` inside a class as a literal; Rust would
                // parse a nested class (and `[[:alpha:]]` as POSIX).
                out.push_str("\\[");
                class_start = false;
            }
            '&' | '~' | '-' if in_class && !class_start && chars.peek() == Some(&c) => {
                // Rust treats `&&`, `~~`, `--` as set operations.
                out.push('\\');
                out.push(c);
                class_start = false;
            }
            '(' if !in_class => {
                out.push('(');
                if chars.peek() == Some(&'?') {
                    chars.next();
                    out.push('?');
                    match chars.peek() {
                        Some('=') | Some('!') => engine = Engine::Fancy,
                        Some('<') => {
                            let mut probe = chars.clone();
                            probe.next();
                            if matches!(probe.peek(), Some('=') | Some('!')) {
                                engine = Engine::Fancy;
                            }
                        }
                        Some('P') => {
                            let mut probe = chars.clone();
                            probe.next();
                            if probe.peek() == Some(&'=') {
                                engine = Engine::Fancy;
                            }
                        }
                        Some('(') => {
                            return Err(unsupported("conditional group"));
                        }
                        Some('a') | Some('L') | Some('u') => {
                            return Err(unsupported("Python-only inline flag"));
                        }
                        _ => {}
                    }
                }
                class_start = false;
            }
            '*' | '+' | '?' | '}' if !in_class => {
                let mut probe = chars.clone();
                if probe.peek() == Some(&'+') {
                    return Err(unsupported("possessive quantifier"));
                }
                out.push(c);
                class_start = false;
            }
            _ => {
                out.push(c);
                class_start = false;
            }
        }
    }
    Ok(Classification {
        engine,
        translated: out,
    })
}

/// A reference to a capture group in a replacement template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupRef {
    Number(usize),
    Name(String),
}

/// One piece of a parsed replacement template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplatePart {
    Literal(String),
    Group(GroupRef),
}

/// Parse a Python replacement template (`\1`, `\g<name>`, `\n`, `\\`, ...).
///
/// Mirrors `re._parser.parse_template`: unknown escapes are an error, up to
/// two digits are read for a numeric group, `\g<...>` accepts a number or a
/// name.
pub fn parse_replacement(template: &str) -> Result<Vec<TemplatePart>, RegexError> {
    let mut parts: Vec<TemplatePart> = Vec::new();
    let mut literal = String::new();
    let mut chars = template.chars().peekable();

    let flush = |literal: &mut String, parts: &mut Vec<TemplatePart>| {
        if !literal.is_empty() {
            parts.push(TemplatePart::Literal(std::mem::take(literal)));
        }
    };

    while let Some(c) = chars.next() {
        if c != '\\' {
            literal.push(c);
            continue;
        }
        let Some(next) = chars.next() else {
            return Err(RegexError::Invalid(
                "trailing backslash in replacement".into(),
            ));
        };
        match next {
            '\\' => literal.push('\\'),
            'n' => literal.push('\n'),
            't' => literal.push('\t'),
            'r' => literal.push('\r'),
            'f' => literal.push('\u{c}'),
            'v' => literal.push('\u{b}'),
            'a' => literal.push('\u{7}'),
            '0'..='9' => {
                let mut number = next.to_digit(10).unwrap_or(0) as usize;
                while let Some(digit) = chars.peek().and_then(|c| c.to_digit(10)) {
                    let candidate = number * 10 + digit as usize;
                    if candidate > 99 {
                        break;
                    }
                    number = candidate;
                    chars.next();
                }
                flush(&mut literal, &mut parts);
                parts.push(TemplatePart::Group(GroupRef::Number(number)));
            }
            'g' => {
                if chars.next() != Some('<') {
                    return Err(RegexError::Invalid("missing < after \\g".into()));
                }
                let mut name = String::new();
                let mut closed = false;
                for c in chars.by_ref() {
                    if c == '>' {
                        closed = true;
                        break;
                    }
                    name.push(c);
                }
                if !closed || name.is_empty() {
                    return Err(RegexError::Invalid("malformed \\g reference".into()));
                }
                flush(&mut literal, &mut parts);
                match name.parse::<usize>() {
                    Ok(number) => parts.push(TemplatePart::Group(GroupRef::Number(number))),
                    Err(_) => parts.push(TemplatePart::Group(GroupRef::Name(name))),
                }
            }
            other => {
                return Err(RegexError::Invalid(format!("bad escape \\{other}")));
            }
        }
    }
    flush(&mut literal, &mut parts);
    Ok(parts)
}

/// Search flags supported by the app.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Flags {
    pub case_insensitive: bool,
    pub multiline: bool,
    pub dot_all: bool,
    /// Python `re.VERBOSE` (`x`): whitespace outside classes is ignored and
    /// `#` starts a comment to the end of the line.  Both engines support the
    /// inline `(?x)` form, which is what [`build_flags`] emits.
    pub verbose: bool,
}

/// One match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    /// Byte offset of the start.
    pub start: usize,
    /// Byte offset of the end (exclusive).
    pub end: usize,
    /// Captured groups; index 0 is the whole match.
    pub groups: Vec<Option<String>>,
}

/// Motore lineare: `regex_automata::meta::Regex` configurato come
/// `regex::Regex::new` (stessi limiti e semantica), ma senza DFA one-pass.
/// Il lexer compila decine di regex ancorate con gruppi; per ognuna il
/// one-pass costruiva una tabella sull'alfabeto Unicode (~73 KB l'una,
/// 1,5 MB vivi per il solo lexer Rust, misurati con heaptrack). Senza, le
/// catture passano al backtracker limitato o al PikeVM.
struct Linear(meta::Regex);

impl Linear {
    fn new(source: &str) -> Result<Self, RegexError> {
        let config = meta::Config::new()
            .nfa_size_limit(Some(10 * (1 << 20)))
            .hybrid_cache_capacity(2 * (1 << 20))
            .match_kind(regex_automata::MatchKind::LeftmostFirst)
            .utf8_empty(true)
            .onepass(false);
        meta::Builder::new()
            .configure(config)
            .syntax(regex_automata::util::syntax::Config::new().utf8(true))
            .build(source)
            .map(Linear)
            .map_err(|error| {
                // Stesso messaggio di `regex::Regex::new`.
                RegexError::Invalid(
                    regex::Regex::new(source)
                        .err()
                        .map_or_else(|| error.to_string(), |e| e.to_string()),
                )
            })
    }

    fn find_at(&self, text: &str, pos: usize) -> Option<(usize, usize)> {
        self.0
            .search(&Input::new(text).span(pos..text.len()))
            .map(|m| (m.start(), m.end()))
    }

    fn captures_at(&self, text: &str, pos: usize) -> Option<CaptureSpans> {
        let mut caps = self.0.create_captures();
        self.0
            .search_captures(&Input::new(text).span(pos..text.len()), &mut caps);
        caps.is_match().then(|| {
            (0..caps.group_len())
                .map(|index| caps.get_group(index).map(|span| (span.start, span.end)))
                .collect()
        })
    }

    fn captures_len(&self) -> usize {
        self.0.group_info().group_len(PatternID::ZERO)
    }

    fn capture_names(&self) -> Vec<Option<&str>> {
        self.0.group_info().pattern_names(PatternID::ZERO).collect()
    }
}

enum Compiled {
    Linear(Linear),
    Fancy(fancy_regex::Regex),
}

impl Compiled {
    fn captures_len(&self) -> usize {
        match self {
            Compiled::Linear(re) => re.captures_len(),
            Compiled::Fancy(re) => re.captures_len(),
        }
    }

    fn capture_names(&self) -> Vec<Option<&str>> {
        match self {
            Compiled::Linear(re) => re.capture_names(),
            Compiled::Fancy(re) => re.capture_names().collect(),
        }
    }
}

fn build_flags(flags: Flags) -> String {
    let mut inline = String::new();
    if flags.case_insensitive {
        inline.push('i');
    }
    if flags.multiline {
        inline.push('m');
    }
    if flags.dot_all {
        inline.push('s');
    }
    if flags.verbose {
        inline.push('x');
    }
    inline
}

/// Python `re.VERBOSE` lets `\ ` and `\#` escape whitespace/comments.
/// Rust's inline `x` mode would still drop an escaped space, so rewrite the
/// two escaped forms as character escapes before compiling.
fn expand_verbose_escapes(pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut chars = pattern.chars().peekable();
    // Rust's `x` mode strips whitespace inside classes too; Python keeps it.
    let mut in_class = false;
    let mut class_first = false;
    let mut comment = false;
    while let Some(c) = chars.next() {
        if comment {
            // `#` comment fino a fine riga (Python re.VERBOSE).
            if c == '\n' {
                comment = false;
            }
            continue;
        }
        if c == '\\' {
            match chars.peek().copied() {
                Some(' ') => {
                    chars.next();
                    out.push_str("\\x20");
                }
                Some('#') => {
                    chars.next();
                    out.push_str("\\x23");
                }
                Some(next) => {
                    chars.next();
                    out.push('\\');
                    out.push(next);
                }
                None => out.push('\\'),
            }
            if in_class {
                class_first = false;
            }
            continue;
        }
        if in_class {
            match c {
                ']' if !class_first => in_class = false,
                '^' if class_first => {}
                _ => class_first = false,
            }
            match c {
                ' ' => out.push_str("\\x20"),
                '\t' => out.push_str("\\t"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\u{b}' => out.push_str("\\x0b"),
                '\u{c}' => out.push_str("\\f"),
                // Python: `#` dentro una classe è letterale, mentre il
                // motore Rust lo tratterebbe come commento anche lì.
                '#' => out.push_str("\\x23"),
                _ => out.push(c),
            }
            continue;
        }
        if c == '[' {
            in_class = true;
            class_first = true;
        }
        if c == '#' {
            // Il commento va tolto prima di `classify`: il classificatore
            // non conosce la modalità verbose e vedrebbe costrutti falsi.
            comment = true;
            continue;
        }
        out.push(c);
    }
    out
}

/// Byte spans for every capture group; `None` when a group did not participate.
pub type CaptureSpans = Vec<Option<(usize, usize)>>;

/// A compiled Python-compatible pattern, reusable across many texts.
///
/// `find_all` compiles on every call, which is fine for one-shot use; Find in
/// Files runs the same pattern over every line of every file, so it needs a
/// handle that keeps the engine alive.
pub struct CompiledRegex {
    compiled: Compiled,
    classification: Classification,
}

impl CompiledRegex {
    /// Compile `pattern` for the engine selected by [`classify`].
    pub fn new(pattern: &str, flags: Flags) -> Result<Self, RegexError> {
        Self::new_with(pattern, flags, true)
    }

    /// Compile with linear (`exact_boundaries == false`) or Python-exact word
    /// boundaries.  Only the linear variant is useful for a fast path.
    pub fn new_with(
        pattern: &str,
        flags: Flags,
        exact_boundaries: bool,
    ) -> Result<Self, RegexError> {
        let expanded;
        let pattern = if flags.verbose {
            expanded = expand_verbose_escapes(pattern);
            expanded.as_str()
        } else {
            pattern
        };
        let classification = classify_with(pattern, exact_boundaries)?;
        let prefix = build_flags(flags);
        let source = if prefix.is_empty() {
            classification.translated.clone()
        } else {
            format!("(?{prefix}){}", classification.translated)
        };
        let compiled = match classification.engine {
            Engine::Linear => Compiled::Linear(Linear::new(&source)?),
            Engine::Fancy => Compiled::Fancy(
                fancy_regex::Regex::new(&source).map_err(|e| RegexError::Invalid(e.to_string()))?,
            ),
        };
        Ok(Self {
            compiled,
            classification,
        })
    }

    /// The translated source and the engine that runs it.
    pub fn classification(&self) -> &Classification {
        &self.classification
    }

    /// Call `on_match` for every non-overlapping match, in order.
    ///
    /// Returns the first backtracking error from `fancy-regex`.
    pub fn find_iter(
        &self,
        text: &str,
        mut on_match: impl FnMut(usize, usize),
    ) -> Result<(), RegexError> {
        // Python 3.7+ reports an empty match even when it immediately follows
        // a non-empty one (`re.finditer("a|", "a")` -> `(0, 1), (1, 1)`).
        // `regex::find_iter` skips those, so the loop is driven explicitly.
        let mut pos = 0usize;
        loop {
            let found = match &self.compiled {
                Compiled::Linear(re) => re.find_at(text, pos),
                Compiled::Fancy(re) => re
                    .find_from_pos(text, pos)
                    .map_err(|e| RegexError::Invalid(e.to_string()))?
                    .map(|m| (m.start(), m.end())),
            };
            let Some((start, end)) = found else {
                break;
            };
            on_match(start, end);
            if end > start {
                pos = end;
            } else if end >= text.len() {
                break;
            } else {
                pos = end + text[end..].chars().next().map_or(1, char::len_utf8);
            }
        }
        Ok(())
    }

    /// First match at or after `pos`, with byte spans.  Python's
    /// `re.match(text, pos)` sees the text before `pos` in lookarounds, which
    /// is why the lexer matches the whole prefix and rejects a later start.
    pub fn find_at(&self, text: &str, pos: usize) -> Result<Option<(usize, usize)>, RegexError> {
        match &self.compiled {
            Compiled::Linear(re) => Ok(re.find_at(text, pos)),
            Compiled::Fancy(re) => re
                .find_from_pos(text, pos)
                .map(|found| found.map(|m| (m.start(), m.end())))
                .map_err(|e| RegexError::Invalid(e.to_string())),
        }
    }

    /// Captures for the first match at or after `pos`, with byte spans.
    pub fn captures_at(&self, text: &str, pos: usize) -> Result<Option<CaptureSpans>, RegexError> {
        match &self.compiled {
            Compiled::Linear(re) => Ok(re.captures_at(text, pos)),
            Compiled::Fancy(re) => re
                .captures_from_pos(text, pos)
                .map(|found| {
                    found.map(|caps| {
                        (0..caps.len())
                            .map(|index| caps.get(index).map(|found| (found.start(), found.end())))
                            .collect::<Vec<_>>()
                    })
                })
                .map_err(|e| RegexError::Invalid(e.to_string())),
        }
    }

    /// Captures for the first match, with byte spans; `None` for groups that
    /// did not participate.
    pub fn captures(&self, text: &str) -> Result<Option<CaptureSpans>, RegexError> {
        match &self.compiled {
            Compiled::Linear(re) => Ok(re.captures_at(text, 0)),
            Compiled::Fancy(re) => re
                .captures(text)
                .map(|found| {
                    found.map(|caps| {
                        (0..caps.len())
                            .map(|index| caps.get(index).map(|found| (found.start(), found.end())))
                            .collect()
                    })
                })
                .map_err(|e| RegexError::Invalid(e.to_string())),
        }
    }

    /// Whether the pattern matches anywhere in `text`.  On the linear engine
    /// this stops at the first match state instead of computing the span.
    pub fn is_match(&self, text: &str) -> Result<bool, RegexError> {
        match &self.compiled {
            Compiled::Linear(re) => Ok(re.0.is_match(text)),
            Compiled::Fancy(re) => re
                .is_match(text)
                .map_err(|e| RegexError::Invalid(e.to_string())),
        }
    }

    /// The first match, if any.
    pub fn find(&self, text: &str) -> Result<Option<(usize, usize)>, RegexError> {
        match &self.compiled {
            Compiled::Linear(re) => Ok(re.find_at(text, 0)),
            Compiled::Fancy(re) => re
                .find(text)
                .map(|found| found.map(|m| (m.start(), m.end())))
                .map_err(|e| RegexError::Invalid(e.to_string())),
        }
    }
}

/// Regex compilate di recente per thread: `find_all`, `sub` ed
/// `expand_template` ricevono il pattern come testo e prima lo
/// ricompilavano a ogni chiamata (Sostituisci nei file: una
/// compilazione per file; sostituzioni singole: una per occorrenza).
const COMPILED_CACHE: usize = 8;

thread_local! {
    static COMPILED: std::cell::RefCell<Vec<(String, Flags, std::rc::Rc<CompiledRegex>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

fn cached(pattern: &str, flags: Flags) -> Result<std::rc::Rc<CompiledRegex>, RegexError> {
    if let Some(found) = COMPILED.with(|cache| {
        let mut cache = cache.borrow_mut();
        let index = cache
            .iter()
            .position(|(source, cached_flags, _)| source == pattern && *cached_flags == flags)?;
        // In testa: la voce usata più di recente esce per ultima.
        let entry = cache.remove(index);
        let compiled = std::rc::Rc::clone(&entry.2);
        cache.insert(0, entry);
        Some(compiled)
    }) {
        return Ok(found);
    }
    let compiled = std::rc::Rc::new(CompiledRegex::new(pattern, flags)?);
    COMPILED.with(|cache| {
        let mut cache = cache.borrow_mut();
        cache.insert(
            0,
            (pattern.to_string(), flags, std::rc::Rc::clone(&compiled)),
        );
        cache.truncate(COMPILED_CACHE);
    });
    Ok(compiled)
}

/// All non-overlapping matches, with their groups.
pub fn find_all(pattern: &str, text: &str, flags: Flags) -> Result<Vec<Match>, RegexError> {
    let compiled = cached(pattern, flags)?;
    let mut out = Vec::new();
    let mut pos = 0usize;
    // Come `re.finditer`: un match vuoto subito dopo uno pieno viene
    // riportato, al contrario di `regex::captures_iter`.
    while let Some(spans) = compiled.captures_at(text, pos)? {
        let (start, end) = spans[0].expect("group 0 always participates");
        let groups = spans
            .iter()
            .map(|span| {
                span.map(|(group_start, group_end)| text[group_start..group_end].to_string())
            })
            .collect();
        out.push(Match { start, end, groups });
        if end > start {
            pos = end;
        } else if end >= text.len() {
            break;
        } else {
            pos = end + text[end..].chars().next().map_or(1, char::len_utf8);
        }
    }
    Ok(out)
}

/// Result of [`sub`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubResult {
    pub text: String,
    pub count: usize,
}

fn expand(
    parts: &[TemplatePart],
    groups: &[Option<String>],
    names: &HashMap<String, usize>,
) -> Result<String, RegexError> {
    let mut out = String::new();
    for part in parts {
        match part {
            TemplatePart::Literal(text) => out.push_str(text),
            TemplatePart::Group(GroupRef::Number(index)) => {
                let Some(value) = groups.get(*index) else {
                    return Err(RegexError::MissingGroup(index.to_string()));
                };
                if let Some(value) = value {
                    out.push_str(value);
                }
            }
            TemplatePart::Group(GroupRef::Name(name)) => {
                let Some(index) = names.get(name) else {
                    return Err(RegexError::MissingGroup(name.clone()));
                };
                if let Some(Some(value)) = groups.get(*index) {
                    out.push_str(value);
                }
            }
        }
    }
    Ok(out)
}

/// Espande un template di sostituzione (`\1`, `\g<nome>`) con i gruppi
/// catturati di una occorrenza (`Match::groups`).
pub fn expand_template(
    pattern: &str,
    replacement: &str,
    groups: &[Option<String>],
    flags: Flags,
) -> Result<String, RegexError> {
    let template = parse_replacement(replacement)?;
    let compiled = cached(pattern, flags)?;
    let names: HashMap<String, usize> = compiled
        .compiled
        .capture_names()
        .into_iter()
        .enumerate()
        .filter_map(|(index, name)| name.map(|n| (n.to_string(), index)))
        .collect();
    let captures_len = compiled.compiled.captures_len();
    for part in &template {
        match part {
            TemplatePart::Group(GroupRef::Number(index)) if *index >= captures_len => {
                return Err(RegexError::MissingGroup(index.to_string()));
            }
            TemplatePart::Group(GroupRef::Name(name)) if !names.contains_key(name) => {
                return Err(RegexError::MissingGroup(name.clone()));
            }
            _ => {}
        }
    }
    expand(&template, groups, &names)
}

/// Replace every match, like Python `re.sub` with a template.
pub fn sub(
    pattern: &str,
    replacement: &str,
    text: &str,
    flags: Flags,
) -> Result<SubResult, RegexError> {
    let template = parse_replacement(replacement)?;
    let compiled = cached(pattern, flags)?;
    let names: HashMap<String, usize> = compiled
        .compiled
        .capture_names()
        .into_iter()
        .enumerate()
        .filter_map(|(index, name)| name.map(|n| (n.to_string(), index)))
        .collect();
    let captures_len = compiled.compiled.captures_len();

    for part in &template {
        match part {
            TemplatePart::Group(GroupRef::Number(index)) if *index >= captures_len => {
                return Err(RegexError::MissingGroup(index.to_string()));
            }
            TemplatePart::Group(GroupRef::Name(name)) if !names.contains_key(name) => {
                return Err(RegexError::MissingGroup(name.clone()));
            }
            _ => {}
        }
    }

    let mut out = String::with_capacity(text.len());
    let mut last = 0usize;
    let mut count = 0usize;
    let mut pos = 0usize;
    // Iterazione compatibile con Python: riporta anche il match vuoto
    // subito dopo uno non vuoto (`re.sub("a|", "-", "a")` -> "--").
    while let Some(spans) = compiled.captures_at(text, pos)? {
        let (start, end) = spans[0].expect("group 0 always participates");
        let groups: Vec<Option<String>> = spans
            .iter()
            .map(|span| {
                span.map(|(group_start, group_end)| text[group_start..group_end].to_string())
            })
            .collect();
        out.push_str(&text[last..start]);
        out.push_str(&expand(&template, &groups, &names)?);
        last = end;
        count += 1;
        if end > start {
            pos = end;
        } else if end >= text.len() {
            break;
        } else {
            pos = end + text[end..].chars().next().map_or(1, char::len_utf8);
        }
    }
    out.push_str(&text[last..]);
    Ok(SubResult { text: out, count })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flags() -> Flags {
        Flags::default()
    }

    /// La cache delle regex compilate distingue pattern e flag e resta
    /// corretta oltre la sua capienza (voci espulse e ricompilate).
    #[test]
    fn compiled_cache_keys_on_pattern_and_flags() {
        let insensitive = Flags {
            case_insensitive: true,
            ..Flags::default()
        };
        for round in 0..3 {
            assert_eq!(
                sub("a", "x", "aA", flags()).unwrap().text,
                "xA",
                "giro {round}"
            );
            assert_eq!(
                sub("a", "x", "aA", insensitive).unwrap().text,
                "xx",
                "giro {round}"
            );
            for index in 0..(COMPILED_CACHE + 2) {
                let pattern = format!("q{index}");
                assert_eq!(sub(&pattern, "-", &pattern, flags()).unwrap().count, 1);
            }
        }
        assert!(COMPILED.with(|cache| cache.borrow().len()) <= COMPILED_CACHE);
        assert!(sub("(", "", "x", flags()).is_err(), "errori non in cache");
    }

    #[test]
    fn classifies_linear_patterns() {
        for pattern in [
            r"\d+",
            r"(\w+)@(\w+)",
            r"(?i)alfa",
            r"\Aalfa",
            r"[a-z]{2,3}",
            r"(?P<w>x)",
        ] {
            assert_eq!(
                classify(pattern).unwrap().engine,
                Engine::Linear,
                "{pattern}"
            );
        }
    }

    #[test]
    fn classifies_fancy_patterns() {
        for pattern in [
            r"(?<=a)b",
            r"(?<!a)b",
            r"x(?=y)",
            r"(?P<w>alfa)(?P=w)",
            r"(a)\1",
        ] {
            assert_eq!(
                classify(pattern).unwrap().engine,
                Engine::Fancy,
                "{pattern}"
            );
        }
    }

    #[test]
    fn rejects_python_only_constructs() {
        for pattern in [r"(?(1)a|b)", r"a*+", r"(?a)x", r"[\b]"] {
            assert!(
                matches!(classify(pattern), Err(RegexError::Unsupported(_))),
                "{pattern}"
            );
        }
    }

    #[test]
    fn negated_sets_inside_a_class_are_unions() {
        // Ruby uses `[\W_]` as a delimiter set and YAML `[\S\t ]`; Python
        // allows negated shorthands inside a class, Rust needs a nested one.
        let word = CompiledRegex::new(r"[\W_]", flags()).unwrap();
        assert!(word.is_match("_").unwrap());
        assert!(word.is_match("-").unwrap());
        assert!(!word.is_match("a").unwrap());
        let space = CompiledRegex::new(r"[\S\t ]", flags()).unwrap();
        assert!(space.is_match("\t").unwrap());
        assert!(space.is_match(" ").unwrap());
        assert!(space.is_match("x").unwrap());
        assert!(!space.is_match("\n").unwrap());
    }

    #[test]
    fn translates_end_anchor() {
        assert_eq!(classify(r"alfa\Z").unwrap().translated, r"alfa\z");
        // An escaped backslash before Z is not an anchor.
        assert_eq!(classify(r"alfa\\Z").unwrap().translated, r"alfa\\Z");
    }

    #[test]
    fn escapes_leading_bracket_and_set_operators() {
        assert_eq!(classify(r"[]]").unwrap().translated, r"[\]]");
        assert_eq!(classify(r"[a&&b]").unwrap().translated, r"[a\&&b]");
    }

    #[test]
    fn python_open_lower_bound_gets_an_explicit_zero() {
        // Pygments 2.21 uses `{,16}` (Python allows it, Rust does not).
        assert_eq!(classify(r"a{,2}").unwrap().translated, r"a{0,2}");
        // Literal braces stay escaped.
        assert_eq!(classify(r"a{x}").unwrap().translated, r"a\{x}");
    }

    #[test]
    fn parses_replacements() {
        assert_eq!(
            parse_replacement(r"x\1y").unwrap(),
            vec![
                TemplatePart::Literal("x".into()),
                TemplatePart::Group(GroupRef::Number(1)),
                TemplatePart::Literal("y".into()),
            ]
        );
        assert_eq!(
            parse_replacement(r"\g<name>-\g<2>").unwrap(),
            vec![
                TemplatePart::Group(GroupRef::Name("name".into())),
                TemplatePart::Literal("-".into()),
                TemplatePart::Group(GroupRef::Number(2)),
            ]
        );
        assert!(parse_replacement(r"\d").is_err());
    }

    #[test]
    fn finds_and_replaces() {
        let matches = find_all(r"\d+", "a1 b22", flags()).unwrap();
        assert_eq!(
            matches.iter().map(|m| (m.start, m.end)).collect::<Vec<_>>(),
            vec![(1, 2), (4, 6)]
        );
        let result = sub(r"(\w+)@(\w+)", r"[\1 at \2]", "x@y z@w", flags()).unwrap();
        assert_eq!(result.text, "[x at y] [z at w]");
        assert_eq!(result.count, 2);
        // Python: `re.sub("a|", "-", "a")` -> "--" (match vuoto finale).
        let result = sub("a|", "-", "a", flags()).unwrap();
        assert_eq!(result.text, "--");
        assert_eq!(result.count, 2);
        let empties = find_all("a|", "a", flags()).unwrap();
        assert_eq!(
            empties.iter().map(|m| (m.start, m.end)).collect::<Vec<_>>(),
            vec![(0, 1), (1, 1)]
        );
    }

    #[test]
    fn fancy_patterns_work() {
        let matches = find_all(r"(?<=@)\w+", "a@b c@d", flags()).unwrap();
        assert_eq!(
            matches
                .iter()
                .map(|m| &"a@b c@d"[m.start..m.end])
                .collect::<Vec<_>>(),
            vec!["b", "d"]
        );
    }

    #[test]
    fn case_insensitive_flag() {
        let flags = Flags {
            case_insensitive: true,
            multiline: false,
            dot_all: false,
            verbose: false,
        };
        assert_eq!(find_all("ALFA", "alfa Alfa", flags).unwrap().len(), 2);
        assert_eq!(
            find_all("ALFA", "alfa Alfa", Flags::default())
                .unwrap()
                .len(),
            0
        );
    }

    #[test]
    fn verbose_flag_ignores_whitespace_and_comments() {
        let verbose = Flags {
            verbose: true,
            ..Flags::default()
        };
        // Spaces and `#` comments outside character classes are ignored.
        let found = find_all(" a  b # comment\n c ", "abc ab", verbose).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].start, found[0].end), (0, 3));
        // Inside a class whitespace is significant, as in Python.
        let found = find_all("[a b]+", "a b-c", verbose).unwrap();
        assert_eq!(&"a b-c"[found[0].start..found[0].end], "a b");
        // Escaped space stays literal.
        let found = find_all(r"a\ b", "a b ab", verbose).unwrap();
        assert_eq!((found[0].start, found[0].end), (0, 3));
        // `#` inside a class is literal, not a comment.
        let found = find_all("[#]+", "## x", verbose).unwrap();
        assert_eq!((found[0].start, found[0].end), (0, 2));
        // Il commento è tolto prima del classificatore: costrutti nel
        // commento non devono diventare errori.
        let found = find_all("a # (?: [x  # C++\n", "a", verbose).unwrap();
        assert_eq!(found.len(), 1);
        // Without the flag the same pattern does not match "abc".
        assert!(find_all("a b", "abc", Flags::default()).unwrap().is_empty());
    }

    #[test]
    fn missing_group_is_an_error() {
        assert_eq!(
            sub(r"(a)", r"\2", "a", flags()),
            Err(RegexError::MissingGroup("2".into()))
        );
    }
}

#[cfg(test)]
mod compiled_tests {
    use super::*;

    #[test]
    fn classes_starting_with_colon_are_literal_not_posix() {
        // Python treats `[` inside a class as a literal; Rust would parse
        // `[[:alpha:]]` as POSIX.  The translation must keep Python's set.
        assert!(classify(r"[:!#$%&*+.\\/<=>?@^|~-]+").is_ok());
        assert_eq!(
            classify(r"[[:alpha:]]").unwrap().translated,
            r"[\[:alpha:]]"
        );
        let found = find_all(r"[:!]+", "a:!b", Flags::default()).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].start, found[0].end), (1, 3));
    }

    #[test]
    fn compiled_iteration_matches_find_all() {
        let text = "alfa beta alfa\nbeta";
        for (pattern, flags) in [
            ("alfa", Flags::default()),
            ("(?i)ALFA", Flags::default()),
            (r"\w+", Flags::default()),
            (r"(?<!x)b", Flags::default()),
        ] {
            let expected: Vec<(usize, usize)> = find_all(pattern, text, flags)
                .unwrap()
                .into_iter()
                .map(|m| (m.start, m.end))
                .collect();
            let compiled = CompiledRegex::new(pattern, flags).unwrap();
            let mut actual = Vec::new();
            compiled
                .find_iter(text, |start, end| actual.push((start, end)))
                .unwrap();
            assert_eq!(expected, actual, "{pattern}");
            assert_eq!(
                compiled.find(text).unwrap(),
                expected.first().copied(),
                "{pattern}"
            );
        }
    }
}

#[cfg(test)]
mod prop_tests {
    use super::*;
    use crate::has_catastrophic_backtracking;
    use proptest::prelude::*;

    fn pattern_char() -> impl Strategy<Value = char> {
        prop_oneof![
            Just('a'),
            Just('a'),
            Just('b'),
            Just('('),
            Just(')'),
            Just('['),
            Just(']'),
            Just('{'),
            Just('}'),
            Just('*'),
            Just('+'),
            Just('?'),
            Just('\\'),
            Just('|'),
            Just('$'),
            Just('^'),
            Just('.'),
            Just('d'),
            Just('w'),
            Just('s'),
            Just('b'),
            Just('B'),
            Just('Z'),
            Just('1'),
            Just('<'),
            Just('>'),
            Just('='),
            Just(','),
            Just(':'),
            Just('P'),
            Just('-'),
            Just(' '),
            Just('\n'),
            Just('é'),
            Just('’'),
            any::<char>(),
        ]
    }

    fn pattern_text() -> impl Strategy<Value = String> {
        proptest::collection::vec(pattern_char(), 0..=40)
            .prop_map(|chars| chars.into_iter().collect())
    }

    fn text_char() -> impl Strategy<Value = char> {
        prop_oneof![
            (0u8..26).prop_map(|i| char::from(b'a' + i)),
            (0u8..10).prop_map(|i| char::from(b'0' + i)),
            Just(' '),
            Just('@'),
            Just('\n'),
            Just('é'),
            Just('’'),
            Just('\\'),
            Just('('),
            any::<char>(),
        ]
    }

    fn search_text() -> impl Strategy<Value = String> {
        proptest::collection::vec(text_char(), 0..=48).prop_map(|chars| chars.into_iter().collect())
    }

    fn flags_strategy() -> impl Strategy<Value = Flags> {
        (any::<bool>(), any::<bool>(), any::<bool>(), any::<bool>()).prop_map(
            |(case_insensitive, multiline, dot_all, verbose)| Flags {
                case_insensitive,
                multiline,
                dot_all,
                verbose,
            },
        )
    }

    fn assert_span(text: &str, start: usize, end: usize) {
        assert!(start <= end, "start {start} > end {end}");
        assert!(end <= text.len(), "end {end} > len {}", text.len());
        assert!(text.is_char_boundary(start), "start {start} not a boundary");
        assert!(text.is_char_boundary(end), "end {end} not a boundary");
        let _ = &text[start..end];
    }

    fn boundary_at_or_after(text: &str, raw: usize) -> usize {
        text.char_indices()
            .map(|(index, _)| index)
            .chain(std::iter::once(text.len()))
            .find(|index| *index >= raw)
            .unwrap_or(text.len())
    }

    proptest! {
        #[test]
        fn prop_compiling_arbitrary_patterns_never_panics(
            pattern in pattern_text(),
            replacement in pattern_text(),
            flags in flags_strategy(),
            exact_boundaries in any::<bool>(),
        ) {
            let _ = classify(&pattern);
            let _ = has_catastrophic_backtracking(&pattern);
            // Err is fine; compiling must never panic.
            let compiled = CompiledRegex::new_with(&pattern, flags, exact_boundaries);
            if let Ok(compiled) = compiled {
                let _ = compiled.classification();
            }
            let _ = parse_replacement(&replacement);
        }

        #[test]
        fn prop_matching_arbitrary_inputs_never_panics_and_spans_are_valid(
            pattern in pattern_text(),
            text in search_text(),
            replacement in pattern_text(),
            flags in flags_strategy(),
            raw_pos in 0..128usize,
        ) {
            // The crate's ReDoS guard stays in front of the backtracking
            // engine, exactly as callers are expected to use it.
            prop_assume!(!has_catastrophic_backtracking(&pattern));

            let compiled = CompiledRegex::new(&pattern, flags);
            match &compiled {
                Err(_) => {
                    prop_assert!(find_all(&pattern, &text, flags).is_err());
                }
                Ok(compiled) => {
                    if let Ok(Some((start, end))) = compiled.find(&text) {
                        assert_span(&text, start, end);
                    }
                    if let Ok(Some((start, end))) = compiled.find_at(&text, 0) {
                        assert_span(&text, start, end);
                    }
                    let pos = boundary_at_or_after(&text, raw_pos);
                    if let Ok(Some((start, end))) = compiled.find_at(&text, pos) {
                        assert_span(&text, start, end);
                        prop_assert!(start >= pos);
                    }
                    if let Ok(Some(spans)) = compiled.captures(&text) {
                        prop_assert!(!spans.is_empty());
                        for span in spans.iter().flatten() {
                            assert_span(&text, span.0, span.1);
                        }
                        if let Ok(found) = compiled.find(&text) {
                            prop_assert_eq!(spans[0], found);
                        }
                    }
                    if let (Ok(found), Ok(is_match)) =
                        (compiled.find(&text), compiled.is_match(&text))
                    {
                        prop_assert_eq!(is_match, found.is_some());
                    }
                    if let Ok(Some(spans)) = compiled.captures_at(&text, pos) {
                        for span in spans.iter().flatten() {
                            assert_span(&text, span.0, span.1);
                            prop_assert!(span.0 >= pos);
                        }
                    }

                    let mut iterated = Vec::new();
                    if compiled.find_iter(&text, |start, end| iterated.push((start, end))).is_ok() {
                        let mut previous_end = 0usize;
                        for (start, end) in &iterated {
                            assert_span(&text, *start, *end);
                            prop_assert!(*start >= previous_end);
                            previous_end = *end;
                        }
                    }

                    if let Ok(matches) = find_all(&pattern, &text, flags) {
                        let mut previous_end = 0usize;
                        for found in &matches {
                            assert_span(&text, found.start, found.end);
                            prop_assert!(found.start >= previous_end);
                            previous_end = found.end;
                            let group_zero = found.groups.first().cloned().flatten();
                            prop_assert_eq!(
                                group_zero.as_deref(),
                                Some(&text[found.start..found.end])
                            );
                        }
                        if let Ok(result) = sub(&pattern, &replacement, &text, flags) {
                            prop_assert_eq!(result.count, matches.len());
                        }
                    }
                    // Err is fine (invalid template, missing group,
                    // backtrack limit); sub must simply not panic.
                    let _ = sub(&pattern, &replacement, &text, flags);
                }
            }
        }

        #[test]
        fn prop_parse_replacement_never_panics_and_parts_are_wellformed(
            template in pattern_text(),
        ) {
            if let Ok(parts) = parse_replacement(&template) {
                for part in &parts {
                    match part {
                        TemplatePart::Literal(text) => prop_assert!(!text.is_empty()),
                        TemplatePart::Group(GroupRef::Number(number)) => {
                            prop_assert!(*number <= 99);
                        }
                        TemplatePart::Group(GroupRef::Name(name)) => {
                            prop_assert!(!name.is_empty());
                        }
                    }
                }
            }
        }
    }
}
