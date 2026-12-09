//! Python `re` compatibility layer.
//!
//! NotePadPQ lets users type Python regular expressions.  The Rust `regex`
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

use regex::Regex;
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
                    out.push('\\');
                    out.push(next);
                    continue;
                }
                match next {
                    '1'..='9' => {
                        engine = Engine::Fancy;
                        out.push('\\');
                        out.push(next);
                    }
                    'Z' => out.push_str("\\z"),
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
                    out.push('{');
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
            ':' if in_class && class_start => {
                // `[[:alpha:]]` is a POSIX class in Rust but literal junk in
                // Python: not worth translating.
                return Err(unsupported("POSIX character class"));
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

enum Compiled {
    Linear(Regex),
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
            Compiled::Linear(re) => re.capture_names().collect(),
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
    inline
}

fn compile(pattern: &str, flags: Flags) -> Result<(Compiled, Classification), RegexError> {
    let classification = classify(pattern)?;
    let prefix = build_flags(flags);
    let source = if prefix.is_empty() {
        classification.translated.clone()
    } else {
        format!("(?{prefix}){}", classification.translated)
    };
    let compiled = match classification.engine {
        Engine::Linear => {
            Compiled::Linear(Regex::new(&source).map_err(|e| RegexError::Invalid(e.to_string()))?)
        }
        Engine::Fancy => Compiled::Fancy(
            fancy_regex::Regex::new(&source).map_err(|e| RegexError::Invalid(e.to_string()))?,
        ),
    };
    Ok((compiled, classification))
}

/// All non-overlapping matches, with their groups.
pub fn find_all(pattern: &str, text: &str, flags: Flags) -> Result<Vec<Match>, RegexError> {
    let (compiled, _) = compile(pattern, flags)?;
    let mut out = Vec::new();
    match &compiled {
        Compiled::Linear(re) => {
            for caps in re.captures_iter(text) {
                let mut groups = Vec::with_capacity(caps.len());
                for index in 0..caps.len() {
                    groups.push(caps.get(index).map(|m| m.as_str().to_string()));
                }
                let whole = caps.get(0).expect("group 0 always present");
                out.push(Match {
                    start: whole.start(),
                    end: whole.end(),
                    groups,
                });
            }
        }
        Compiled::Fancy(re) => {
            for caps in re.captures_iter(text) {
                let caps = caps.map_err(|e| RegexError::Invalid(e.to_string()))?;
                let mut groups = Vec::with_capacity(caps.len());
                for index in 0..caps.len() {
                    groups.push(caps.get(index).map(|m| m.as_str().to_string()));
                }
                let whole = caps.get(0).expect("group 0 always present");
                out.push(Match {
                    start: whole.start(),
                    end: whole.end(),
                    groups,
                });
            }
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

/// Replace every match, like Python `re.sub` with a template.
pub fn sub(
    pattern: &str,
    replacement: &str,
    text: &str,
    flags: Flags,
) -> Result<SubResult, RegexError> {
    let template = parse_replacement(replacement)?;
    let (compiled, _) = compile(pattern, flags)?;
    let names: HashMap<String, usize> = compiled
        .capture_names()
        .into_iter()
        .enumerate()
        .filter_map(|(index, name)| name.map(|n| (n.to_string(), index)))
        .collect();
    let captures_len = compiled.captures_len();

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
    let mut push_match = |groups: Vec<Option<String>>,
                          start: usize,
                          end: usize,
                          out: &mut String|
     -> Result<(), RegexError> {
        out.push_str(&text[last..start]);
        out.push_str(&expand(&template, &groups, &names)?);
        last = end;
        count += 1;
        Ok(())
    };
    match &compiled {
        Compiled::Linear(re) => {
            for caps in re.captures_iter(text) {
                let mut groups = Vec::with_capacity(caps.len());
                for index in 0..caps.len() {
                    groups.push(caps.get(index).map(|m| m.as_str().to_string()));
                }
                let whole = caps.get(0).expect("group 0 always present");
                push_match(groups, whole.start(), whole.end(), &mut out)?;
            }
        }
        Compiled::Fancy(re) => {
            for caps in re.captures_iter(text) {
                let caps = caps.map_err(|e| RegexError::Invalid(e.to_string()))?;
                let mut groups = Vec::with_capacity(caps.len());
                for index in 0..caps.len() {
                    groups.push(caps.get(index).map(|m| m.as_str().to_string()));
                }
                let whole = caps.get(0).expect("group 0 always present");
                push_match(groups, whole.start(), whole.end(), &mut out)?;
            }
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
    fn missing_group_is_an_error() {
        assert_eq!(
            sub(r"(a)", r"\2", "a", flags()),
            Err(RegexError::MissingGroup("2".into()))
        );
    }
}
