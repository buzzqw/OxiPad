//! Interpreter for the Pygments `RegexLexer` tables exported by U0.
//!
//! Only the subset used by the editor's 12 languages lives here: ordered
//! state rules, `include`, token/bygroups actions, push/pop/push_current and
//! the fallback `default` transition.  Patterns are compiled with
//! `oxi_regex::python_compat` so Python's classes and anchors are preserved.
//!
//! Offsets are **bytes**; the Python oracle reports character offsets.  The
//! differential corpus is ASCII for now; the binding can convert later.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use oxi_regex::python_compat::{CaptureSpans, CompiledRegex, Engine, Flags, RegexError};
use regex::Regex;
use serde::Deserialize;

use crate::Style;

/// U0 tables embedded so the wheel does not depend on the repository.
pub const TABLES_JSON: &str = include_str!("../../../fixtures/syntax/lexers.json");
/// Post-filter tables written by the same generator (Swift Cocoa names, ...).
pub const POST_FILTERS_JSON: &str = include_str!("../../../fixtures/syntax/post_filters.json");

/// One emitted token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub start: usize,
    pub end: usize,
    pub token_type: String,
}

/// A state transition attached to a rule.
#[derive(Debug, Clone, PartialEq, Eq)]
enum StateOp {
    Push(Vec<String>),
    PushCurrent,
    Pop(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum GroupAction {
    Token(String),
    /// `using(this)`: re-lex the captured span with the same lexer.
    UsingSelf(Vec<String>),
    /// `using(OtherLexer)`: re-lex the captured span with another alias.
    UsingOther(String, Vec<String>),
    Skip,
}

enum Action {
    None,
    Token(String),
    UsingSelf(Vec<String>),
    UsingOther(String, Vec<String>),
    ByGroups(Vec<GroupAction>),
    /// `RstLexer._handle_sourcecode`, which optionally highlights the body of
    /// a `.. code:: language` directive with another lexer.
    RstSourceCode,
}

struct Rule {
    regex: Option<CompiledRegex>,
    action: Action,
    transition: Option<StateOp>,
    default_transition: bool,
    /// Pattern started with `^`: only valid at the beginning of a line.
    line_start_only: bool,
    /// Literal prefix required before the first fancy construct.  Checking it
    /// avoids a full `fancy-regex` scan when the rule cannot match.
    prefix: String,
    /// Leading positive lookbehind with a simple body, checked against the
    /// text before the current position (Pygments' `re.match(text, pos)`).
    lookbehind: Option<Regex>,
    /// Linear necessary condition for a match, used to avoid a full
    /// `fancy-regex` scan when a lookaround is present.
    guard: Option<Guard>,
    fancy: bool,
    /// The pattern starts with a positive lookbehind.  The rule runs on the
    /// slice `text[pos..]`, where nothing precedes the match start, so it can
    /// never match (see `leading_lookbehind`).
    never: bool,
    /// The untouched pattern compiled as before the optimisations; the
    /// equivalence test compares every decision against it.
    #[cfg(test)]
    reference: Option<CompiledRegex>,
    #[cfg(test)]
    source: String,
}

impl Rule {
    /// `re.match` of this rule at the start of `slice`: guards first, then
    /// the regex.  Returns the end of the match.
    fn match_at_start(&self, slice: &str, before: &str) -> Option<usize> {
        if self.never {
            return None;
        }
        if let Some(lookbehind) = &self.lookbehind
            && !lookbehind.is_match(before)
        {
            return None;
        }
        let regex = self.regex.as_ref()?;
        if self.fancy {
            if !self.prefix.is_empty() && !slice.starts_with(&self.prefix) {
                return None;
            }
            if let Some(guard) = &self.guard
                && !guard.accepts(slice)
            {
                return None;
            }
        }
        match regex.find(slice) {
            Ok(Some((0, end))) => Some(end),
            _ => None,
        }
    }
}

/// A linear filter checked before a `fancy-regex` rule.  `fancy-regex` wraps
/// every pattern in `.*?(...)`, so even with `\A` a failing rule walks the
/// whole remaining slice; the guard rejects most of those calls in O(match).
enum Guard {
    /// The prefix before the first fancy construct (`fancy_guard`).
    Prefix(Regex),
    /// The whole pattern with lookarounds relaxed (`relaxed_guard`).
    Relaxed(CompiledRegex),
}

impl Guard {
    fn accepts(&self, slice: &str) -> bool {
        match self {
            Guard::Prefix(regex) => regex.is_match(slice),
            // An engine error must not drop a match: let the rule decide.
            Guard::Relaxed(regex) => regex.is_match(slice).unwrap_or(true),
        }
    }
}

/// Hand-written Pygments lexers that are not `RegexLexer` subclasses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ManualLexer {
    Json,
    Makefile,
}

/// A compiled lexer ready to tokenize.
pub struct Lexer {
    states: HashMap<String, Vec<Rule>>,
    initial_stack: Vec<String>,
    /// Swift's `get_tokens_unprocessed` post-filter.
    cocoa: Option<HashSet<String>>,
    /// Elixir's value-based token relabeling (`KEYWORD`, `BUILTIN`, ...).
    elixir: Option<HashMap<String, String>>,
    /// PHP builtin function names.
    php_functions: Option<HashSet<String>>,
    /// Lua builtin function names.
    lua_functions: Option<HashSet<String>>,
    /// `re.MULTILINE` from the Pygments lexer flags.
    multiline: bool,
    /// Lexers referenced by `using(OtherLexer)` / `using(this)`.
    nested: HashMap<String, Box<Lexer>>,
    /// `json` and `make` are not `RegexLexer` subclasses in Pygments.
    manual: Option<ManualLexer>,
    /// RST can name any lexer in a `.. code::` directive; keep the table
    /// sources so the requested lexer can be compiled on demand instead of
    /// compiling every lexer when RST itself is selected.
    tables_json: Option<String>,
    filters_json: Option<String>,
}

#[derive(Debug)]
pub struct EngineError(pub String);

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for EngineError {}

impl From<RegexError> for EngineError {
    fn from(error: RegexError) -> Self {
        Self(error.to_string())
    }
}

#[derive(Deserialize)]
struct Tables {
    lexers: Vec<LexerJson>,
}

#[derive(Deserialize)]
struct LexerJson {
    alias: String,
    #[serde(default)]
    flags_value: u32,
    #[serde(default)]
    initial_stack: Vec<String>,
    #[serde(default)]
    states: HashMap<String, Vec<RuleJson>>,
    #[serde(default)]
    manual: Option<String>,
}

#[derive(Deserialize)]
struct RuleJson {
    kind: String,
    #[serde(default)]
    pattern: Option<String>,
    #[serde(default)]
    action: Option<ActionJson>,
    #[serde(default)]
    new_state: Option<StateJson>,
    #[serde(default)]
    state: Option<String>,
}

#[derive(Deserialize)]
struct ActionJson {
    kind: String,
    #[serde(default)]
    token: Option<String>,
    #[serde(default)]
    groups: Vec<Option<GroupJson>>,
    #[serde(default)]
    lexer: Option<String>,
    #[serde(default)]
    stack: Vec<String>,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize)]
struct GroupJson {
    #[serde(default)]
    kind: String,
    #[serde(default)]
    token: String,
    #[serde(default)]
    lexer: Option<String>,
    #[serde(default)]
    stack: Vec<String>,
}

#[derive(Deserialize)]
struct StateJson {
    kind: String,
    #[serde(default)]
    states: Vec<String>,
    #[serde(default)]
    count: usize,
}

fn group_action_from(group: Option<&GroupJson>) -> GroupAction {
    let Some(group) = group else {
        return GroupAction::Skip;
    };
    match group.kind.as_str() {
        "token" => GroupAction::Token(group.token.clone()),
        "using" => match group.lexer.as_deref() {
            None | Some("this") => GroupAction::UsingSelf(group.stack.clone()),
            Some(alias) => GroupAction::UsingOther(alias.to_string(), group.stack.clone()),
        },
        _ => GroupAction::Skip,
    }
}

fn action_from(json: Option<&ActionJson>) -> Action {
    let Some(json) = json else {
        return Action::None;
    };
    match json.kind.as_str() {
        "token" => Action::Token(json.token.clone().unwrap_or_default()),
        "using" => match json.lexer.as_deref() {
            None | Some("this") => Action::UsingSelf(json.stack.clone()),
            Some(alias) => Action::UsingOther(alias.to_string(), json.stack.clone()),
        },
        "bygroups" => Action::ByGroups(
            json.groups
                .iter()
                .map(|group| group_action_from(group.as_ref()))
                .collect(),
        ),
        "callback" if json.name.as_deref() == Some("RstLexer._handle_sourcecode") => {
            Action::RstSourceCode
        }
        _ => Action::None,
    }
}

fn transition_from(json: Option<&StateJson>) -> Option<StateOp> {
    let json = json?;
    match json.kind.as_str() {
        "push" => Some(StateOp::Push(json.states.clone())),
        "push_current" => Some(StateOp::PushCurrent),
        "pop" => Some(StateOp::Pop(json.count.max(1))),
        _ => None,
    }
}

/// Drop the backslash before `\<` / `\>`: Python reads them as literal angle
/// brackets, while Rust's regex crate treats them as word boundaries.  An
/// escaped backslash (`\\<`) is left alone.
fn unescape_angle(pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut chars = pattern.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\'
            && let Some(next) = chars.peek().copied()
        {
            if matches!(next, '<' | '>') {
                out.push(next);
                chars.next();
            } else {
                out.push('\\');
                out.push(next);
                chars.next();
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Pygments' `[^\\W\\d]` = word characters minus decimal digits.  The generic
/// translator rejects `\\W` inside a class; this exact set is equivalent.
fn translate_pattern(pattern: &str) -> String {
    // Python allows escaping a quote inside a character class; Rust rejects
    // the unknown escape.  The escape is semantically a no-op.
    let pattern = unescape_angle(&pattern.replace("\\'", "'"));
    pattern
        .replace(r"[^\W\d]", r"[\p{L}\p{Nl}\p{No}_]")
        .replace(r"[^\S\n]", r"[\t\x0b\f\r\x1c-\x1f \x85\p{Z}]")
        // `[^<&\S]` (XML text) is whitespace: `<` and `&` are not spaces.
        .replace(r"[^<&\S]", r"[\t\n\x0b\f\r\x1c-\x1f \x85\p{Z}]")
        .replace(r"[\s\S]", r"(?s:.)")
        .replace(r"[\w\W]", r"(?s:.)")
}

/// Longest literal prefix that every match must start with.  Stops at the
/// first metacharacter, group, class or escape that is not a literal.
fn literal_prefix(pattern: &str) -> String {
    // `a|b` does not start with `a`: every top-level branch must agree on the
    // prefix, so only a pattern without top-level alternation is safe.
    if has_top_level_alternation(pattern.as_bytes()) != Some(false) {
        return String::new();
    }
    let mut out = String::new();
    let mut chars = pattern.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => match chars.next() {
                Some(next) if !next.is_alphanumeric() => out.push(next),
                _ => break,
            },
            '(' | '[' | '{' | '.' | '*' | '+' | '?' | '|' | '^' | '$' => break,
            _ => out.push(ch),
        }
    }
    out
}

/// Build a conservative linear guard from the part before the first
/// lookaround/backreference.  If the prefix has an open group, it is cut at
/// that group; the remaining text is still a required prefix of any match.
/// Returns the end index (inclusive) of the group starting at `start`.
fn group_end(pattern: &str, start: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut in_class = false;
    let mut chars = pattern[start..].char_indices().peekable();
    while let Some((offset, ch)) = chars.next() {
        let index = start + offset;
        if ch == '\\' {
            chars.next();
            continue;
        }
        if in_class {
            if ch == ']' {
                in_class = false;
            }
            continue;
        }
        match ch {
            '[' => in_class = true,
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

/// Strip leading zero-width constructs: lookarounds, word boundaries and
/// anchors.  The rest of the pattern is still a prefix every match needs.
fn strip_zero_width(pattern: &str) -> Option<&str> {
    let mut rest = pattern;
    let mut changed = false;
    loop {
        for prefix in ["(?<=", "(?<!", "(?=", "(?!"] {
            if rest.starts_with(prefix) {
                let end = group_end(rest, 0)?;
                rest = &rest[end + 1..];
                changed = true;
                break;
            }
        }
        if changed && rest.len() < pattern.len() && rest.is_empty() {
            return Some(rest);
        }
        if rest.starts_with("\\b") || rest.starts_with("\\B") {
            rest = &rest[2..];
            changed = true;
            continue;
        }
        if rest.starts_with('^') || rest.starts_with('$') {
            rest = &rest[1..];
            changed = true;
            continue;
        }
        // `\A` / `\z` anchors.
        if rest.starts_with("\\A") || rest.starts_with("\\z") {
            rest = &rest[2..];
            changed = true;
            continue;
        }
        break;
    }
    changed.then_some(rest)
}

fn fancy_guard(pattern: &str, flags: Flags) -> Option<Regex> {
    if let Some(rest) = strip_zero_width(pattern) {
        if let Some(guard) = fancy_guard(rest, flags) {
            return Some(guard);
        }
    }
    fancy_guard_inner(pattern, flags)
}

fn fancy_guard_inner(pattern: &str, flags: Flags) -> Option<Regex> {
    let mut in_class = false;
    let mut depth = 0usize;
    let mut groups: Vec<(usize, usize)> = Vec::new();
    let mut fancy_at = None;
    let mut chars = pattern.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        if ch == '\\' {
            if let Some((_, next)) = chars.next()
                && next.is_ascii_digit()
            {
                fancy_at = Some(index);
                break;
            }
            continue;
        }
        if in_class {
            if ch == ']' {
                in_class = false;
            }
            continue;
        }
        match ch {
            '[' => in_class = true,
            '(' => {
                let rest = &pattern[index..];
                if rest.starts_with("(?=")
                    || rest.starts_with("(?!")
                    || rest.starts_with("(?<=")
                    || rest.starts_with("(?<!")
                {
                    fancy_at = Some(index);
                    break;
                }
                groups.push((index, depth));
                depth += 1;
            }
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    let mut prefix = &pattern[..fancy_at?];
    if depth > 0
        && let Some((index, _)) = groups.iter().find(|(_, before)| *before == 0)
    {
        prefix = &pattern[..*index];
    }
    let prefix = prefix.trim_end_matches('|').trim_end();
    if prefix.is_empty() {
        return None;
    }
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
    let source = if inline.is_empty() {
        format!(r"\A(?:{})", translate_pattern(prefix))
    } else {
        format!(r"(?{inline})\A(?:{})", translate_pattern(prefix))
    };
    Regex::new(&source).ok()
}

/// Index just past the character class opened at `start`, with Python's
/// rules: a leading `^` and then a leading `]` are literal members.
fn class_end(pattern: &[u8], start: usize) -> Option<usize> {
    let mut index = start + 1;
    if pattern.get(index) == Some(&b'^') {
        index += 1;
    }
    if pattern.get(index) == Some(&b']') {
        index += 1;
    }
    while index < pattern.len() {
        match pattern[index] {
            b'\\' => index += 2,
            b']' => return Some(index + 1),
            _ => index += 1,
        }
    }
    None
}

/// Index of the `)` that closes the group opened at `start`.
fn closing_paren(pattern: &[u8], start: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut index = start;
    while index < pattern.len() {
        match pattern[index] {
            b'\\' => index += 2,
            b'[' => index = class_end(pattern, index)?,
            b'(' => {
                depth += 1;
                index += 1;
            }
            b')' => {
                depth = depth.checked_sub(1)?;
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

/// Whether `pattern` has a `|` outside every group and class.
fn has_top_level_alternation(pattern: &[u8]) -> Option<bool> {
    let mut depth = 0usize;
    let mut index = 0usize;
    while index < pattern.len() {
        match pattern[index] {
            b'\\' => index += 2,
            b'[' => index = class_end(pattern, index)?,
            b'(' => {
                depth += 1;
                index += 1;
            }
            b')' => {
                depth = depth.checked_sub(1)?;
                index += 1;
            }
            b'|' if depth == 0 => return Some(true),
            _ => index += 1,
        }
    }
    Some(false)
}

/// A lookbehind body that is a fixed sequence of one-character atoms
/// (literals, `.`, `\d`-style escapes, classes): width >= 1, no groups.
fn is_simple_lookbehind_body(body: &str) -> bool {
    let bytes = body.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let mut index = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => {
                let Some(next) = body[index + 1..].chars().next() else {
                    return false;
                };
                // `\b`, `\A`, backreferences, ... are not one character.
                if next.is_ascii_alphanumeric() && !"dDwWsSntrfv".contains(next) {
                    return false;
                }
                index += 1 + next.len_utf8();
            }
            b'[' => match class_end(bytes, index) {
                Some(end) => index = end,
                None => return false,
            },
            b'(' | b')' | b'|' | b'*' | b'+' | b'?' | b'{' | b'}' | b'^' | b'$' => return false,
            _ => index += 1,
        }
    }
    true
}

/// A leading `(?<=X)` / `(?<!X)` with a simple body, on a pattern without
/// top-level alternation.  Returns `(positive, rest_after_lookbehind)`.
///
/// Rules are matched against `text[pos..]`, so at the match start the
/// lookbehind sees an empty past: a positive one always fails and a negative
/// one always succeeds.  This mirrors what `fancy-regex` does on the slice
/// today; it is **not** Pygments' semantics (`re.match(text, pos)` sees the
/// text before `pos`), see `docs/stato.md`.
fn leading_lookbehind(pattern: &str) -> Option<(bool, &str, &str)> {
    let positive = if pattern.starts_with("(?<=") {
        true
    } else if pattern.starts_with("(?<!") {
        false
    } else {
        return None;
    };
    let bytes = pattern.as_bytes();
    if has_top_level_alternation(bytes)? {
        return None;
    }
    let close = closing_paren(bytes, 0)?;
    let body = &pattern[4..close];
    if !is_simple_lookbehind_body(body) {
        return None;
    }
    Some((positive, body, &pattern[close + 1..]))
}

/// Inline flag group (`(?i)`, `(?x:...)`) that turns on verbose mode, where
/// whitespace and `#` comments change the meaning of the text.
fn enables_verbose(rest: &str) -> bool {
    let flags: String = rest[2..]
        .chars()
        .take_while(|ch| ch.is_ascii_alphabetic() || *ch == '-')
        .collect();
    let on = flags.split('-').next().unwrap_or("");
    on.contains('x')
}

/// A linear **superset** of `pattern`: every slice the original matches at
/// offset 0, the result matches at offset 0 too.
///
/// - lookarounds become the empty group (dropping a constraint only widens);
/// - a positive lookahead at the end of a top-level branch becomes a
///   consumed group: the lookahead body must match right there anyway, and
///   the guard only checks for a prefix match;
/// - backreferences become `(?s:.*)`.
///
/// Conditionals, atomic groups, comments and verbose mode give up (`None`).
fn relax(pattern: &str) -> Option<String> {
    let bytes = pattern.as_bytes();
    let mut out = String::with_capacity(pattern.len());
    let mut copied = 0usize;
    let mut index = 0usize;
    let mut depth = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => {
                let next = *bytes.get(index + 1)?;
                if (b'1'..=b'9').contains(&next) {
                    let mut end = index + 2;
                    if bytes.get(end).is_some_and(u8::is_ascii_digit) {
                        end += 1;
                    }
                    out.push_str(&pattern[copied..index]);
                    out.push_str("(?s:.*)");
                    copied = end;
                    index = end;
                } else {
                    index += 2;
                }
            }
            b'[' => index = class_end(bytes, index)?,
            b'(' => {
                let rest = &pattern[index..];
                if rest.starts_with("(?(")
                    || rest.starts_with("(?>")
                    || rest.starts_with("(?#")
                    || (rest.starts_with("(?") && enables_verbose(rest))
                {
                    return None;
                }
                let lookaround = ["(?=", "(?!", "(?<=", "(?<!"]
                    .into_iter()
                    .find(|open| rest.starts_with(open));
                if let Some(open) = lookaround {
                    let close = closing_paren(bytes, index)?;
                    let trailing = depth == 0 && matches!(bytes.get(close + 1), None | Some(b'|'));
                    out.push_str(&pattern[copied..index]);
                    if open == "(?=" && trailing {
                        out.push_str("(?:");
                        out.push_str(&relax(&pattern[index + open.len()..close])?);
                        out.push(')');
                    } else {
                        out.push_str("(?:)");
                    }
                    copied = close + 1;
                    index = close + 1;
                } else if rest.starts_with("(?P=") {
                    let close = closing_paren(bytes, index)?;
                    out.push_str(&pattern[copied..index]);
                    out.push_str("(?s:.*)");
                    copied = close + 1;
                    index = close + 1;
                } else {
                    depth += 1;
                    index += 1;
                }
            }
            b')' => {
                depth = depth.checked_sub(1)?;
                index += 1;
            }
            _ => index += 1,
        }
    }
    if depth != 0 {
        return None;
    }
    out.push_str(pattern.get(copied..)?);
    Some(out)
}

/// Compile [`relax`] with the same translator and flags as the rule; only a
/// linear result is useful as a guard.
fn relaxed_guard(pattern: &str, flags: Flags) -> Option<CompiledRegex> {
    let relaxed = relax(pattern)?;
    let source = format!(r"\A(?:{})", translate_pattern(&relaxed));
    let guard = CompiledRegex::new_with(&source, flags, false).ok()?;
    (guard.classification().engine == Engine::Linear).then_some(guard)
}

/// Compile the body of a simple positive lookbehind as `(?:body)\z` so it is
/// checked against the text before the current position.
fn lookbehind_regex(body: &str, flags: Flags) -> Option<Regex> {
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
    let source = if inline.is_empty() {
        format!(r"(?:{})\z", translate_pattern(body))
    } else {
        format!(r"(?{inline})(?:{})\z", translate_pattern(body))
    };
    Regex::new(&source).ok()
}

fn compile_rules(
    name: &str,
    states: &HashMap<String, Vec<RuleJson>>,
    flags: Flags,
    visiting: &mut HashSet<String>,
) -> Result<Vec<Rule>, EngineError> {
    let Some(rules) = states.get(name) else {
        return Ok(Vec::new());
    };
    if !visiting.insert(name.to_string()) {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for rule in rules {
        match rule.kind.as_str() {
            "include" => {
                if let Some(state) = &rule.state {
                    out.extend(compile_rules(state, states, flags, visiting)?);
                }
            }
            "default" => out.push(Rule {
                regex: None,
                action: Action::None,
                transition: transition_from(rule.new_state.as_ref()),
                default_transition: true,
                line_start_only: false,
                prefix: String::new(),
                lookbehind: None,
                guard: None,
                fancy: false,
                never: false,
                #[cfg(test)]
                reference: None,
                #[cfg(test)]
                source: String::new(),
            }),
            _ => {
                let Some(pattern) = &rule.pattern else {
                    continue;
                };
                // Exact word boundaries force fancy-regex; on the ASCII code
                // corpus Rust's linear boundary is identical.  `\A(?:...)`
                // anchors the match at the current position like Python's
                // `re.match`, instead of scanning the rest of the document.
                // `^` is line-relative, not slice-relative: strip it and
                // check the position explicitly.  Wrapping it in `\A` made
                // it match at every token boundary.
                #[cfg(test)]
                let source = pattern.clone();
                let (pattern, line_start_only) = match pattern.strip_prefix('^') {
                    Some(rest) => (rest, true),
                    None => (pattern.as_str(), false),
                };
                #[cfg(test)]
                let reference = CompiledRegex::new_with(
                    &format!(r"\A(?:{})", translate_pattern(pattern)),
                    flags,
                    false,
                )
                .ok();
                // A leading negative lookbehind is dropped (it always holds at
                // the current position); a positive one with a simple body is
                // checked against the text before the position, matching
                // Python's `re.match(text, pos)` semantics.
                let (pattern, never, lookbehind) = match leading_lookbehind(pattern) {
                    Some((false, _, rest)) => (rest, false, None),
                    Some((true, body, rest)) => match lookbehind_regex(body, flags) {
                        Some(regex) => (rest, false, Some(regex)),
                        None => (pattern, true, None),
                    },
                    None => (pattern, false, None),
                };
                let prefix = literal_prefix(pattern);
                let anchored = format!(r"\A(?:{})", translate_pattern(pattern));
                let regex = CompiledRegex::new_with(&anchored, flags, false)?;
                let fancy = regex.classification().engine == Engine::Fancy;
                let guard = if fancy && !never {
                    relaxed_guard(pattern, flags)
                        .map(Guard::Relaxed)
                        .or_else(|| fancy_guard(pattern, flags).map(Guard::Prefix))
                } else {
                    None
                };
                out.push(Rule {
                    regex: Some(regex),
                    action: action_from(rule.action.as_ref()),
                    transition: transition_from(rule.new_state.as_ref()),
                    default_transition: false,
                    line_start_only,
                    prefix,
                    lookbehind,
                    guard,
                    fancy,
                    never,
                    #[cfg(test)]
                    reference,
                    #[cfg(test)]
                    source,
                });
            }
        }
    }
    visiting.remove(name);
    Ok(out)
}

fn cocoa_names(filters_json: &str, alias: &str) -> Option<HashSet<String>> {
    if alias != "swift" {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(filters_json).ok()?;
    let swift = value.get("tables")?.get("swift")?;
    let mut names = HashSet::new();
    for key in ["COCOA_INTERFACES", "COCOA_PROTOCOLS", "COCOA_PRIMITIVES"] {
        if let Some(values) = swift.get(key).and_then(|value| value.as_array()) {
            names.extend(
                values
                    .iter()
                    .filter_map(|value| value.as_str().map(str::to_string)),
            );
        }
    }
    Some(names)
}

/// Elixir relabels plain `Name` tokens by value.  The order mirrors
/// `ElixirLexer.get_tokens_unprocessed`; the first matching table wins.
fn elixir_relabels(filters_json: &str, alias: &str) -> Option<HashMap<String, String>> {
    if alias != "elixir" {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(filters_json).ok()?;
    let table = value.get("tables")?.get("elixir")?;
    let order = [
        ("KEYWORD", "Token.Keyword"),
        ("KEYWORD_OPERATOR", "Token.Operator.Word"),
        ("BUILTIN", "Token.Keyword"),
        ("BUILTIN_DECLARATION", "Token.Keyword.Declaration"),
        ("BUILTIN_NAMESPACE", "Token.Keyword.Namespace"),
        ("CONSTANT", "Token.Name.Constant"),
        ("PSEUDO_VAR", "Token.Name.Builtin.Pseudo"),
    ];
    let mut relabels = HashMap::new();
    for (key, token_type) in order {
        let Some(values) = table.get(key).and_then(|value| value.as_array()) else {
            continue;
        };
        for name in values.iter().filter_map(|value| value.as_str()) {
            relabels
                .entry(name.to_string())
                .or_insert_with(|| token_type.to_string());
        }
    }
    Some(relabels)
}

fn php_functions(filters_json: &str, alias: &str) -> Option<HashSet<String>> {
    if alias != "php" {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(filters_json).ok()?;
    let functions = value
        .get("tables")?
        .get("php")?
        .get("functions")?
        .as_array()?;
    Some(
        functions
            .iter()
            .filter_map(|value| value.as_str().map(str::to_string))
            .collect(),
    )
}

fn lua_functions(filters_json: &str, alias: &str) -> Option<HashSet<String>> {
    if alias != "lua" {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(filters_json).ok()?;
    let functions = value
        .get("tables")?
        .get("lua")?
        .get("functions")?
        .as_array()?;
    Some(
        functions
            .iter()
            .filter_map(|value| value.as_str().map(str::to_string))
            .collect(),
    )
}

impl Lexer {
    /// Parse `fixtures/syntax/lexers.json` and compile one alias.
    pub fn from_tables(json: &str, alias: &str) -> Result<Self, EngineError> {
        Self::from_tables_with_filters(json, POST_FILTERS_JSON, alias)
    }

    /// Like [`Lexer::from_tables`], with an explicit post-filter table JSON.
    pub fn from_tables_with_filters(
        json: &str,
        filters_json: &str,
        alias: &str,
    ) -> Result<Self, EngineError> {
        let tables: Tables =
            serde_json::from_str(json).map_err(|error| EngineError(error.to_string()))?;
        let mut visiting = HashSet::new();
        let mut lexer = Self::build(&tables.lexers, filters_json, alias, &mut visiting)?;
        if alias == "rst" {
            lexer.tables_json = Some(json.to_string());
            lexer.filters_json = Some(filters_json.to_string());
        }
        Ok(lexer)
    }

    fn build(
        lexers: &[LexerJson],
        filters_json: &str,
        alias: &str,
        visiting: &mut HashSet<String>,
    ) -> Result<Self, EngineError> {
        if !visiting.insert(alias.to_string()) {
            return Err(EngineError(format!("cyclic using(): {alias}")));
        }
        let lexer = lexers
            .iter()
            .find(|lexer| lexer.alias == alias)
            .ok_or_else(|| EngineError(format!("unknown lexer: {alias}")))?;
        let flags = Flags {
            case_insensitive: lexer.flags_value & 2 != 0,
            multiline: lexer.flags_value & 8 != 0,
            dot_all: lexer.flags_value & 16 != 0,
        };
        let states = lexer
            .states
            .keys()
            .map(|name| {
                let compiled = compile_rules(name, &lexer.states, flags, &mut HashSet::new())?;
                Ok((name.clone(), compiled))
            })
            .collect::<Result<HashMap<_, _>, EngineError>>()?;

        let mut nested = HashMap::new();
        for nested_alias in using_aliases(&states) {
            let nested_lexer = Self::build(lexers, filters_json, &nested_alias, visiting)?;
            nested.insert(nested_alias, Box::new(nested_lexer));
        }
        let manual = match lexer.manual.as_deref() {
            Some("json") => Some(ManualLexer::Json),
            Some("makefile") => Some(ManualLexer::Makefile),
            _ => None,
        };
        visiting.remove(alias);
        Ok(Self {
            states,
            initial_stack: if lexer.initial_stack.is_empty() {
                vec!["root".to_string()]
            } else {
                lexer.initial_stack.clone()
            },
            cocoa: cocoa_names(filters_json, alias),
            elixir: elixir_relabels(filters_json, alias),
            php_functions: php_functions(filters_json, alias),
            lua_functions: lua_functions(filters_json, alias),
            multiline: flags.multiline,
            nested,
            manual,
            tables_json: None,
            filters_json: None,
        })
    }

    /// Pygments `get_tokens_unprocessed`, as byte spans.
    pub fn tokenize(&self, text: &str) -> Vec<Token> {
        match self.manual {
            Some(ManualLexer::Json) => tokenize_json(text),
            Some(ManualLexer::Makefile) => tokenize_makefile(self, text),
            None => self.tokenize_with_stack(text, self.initial_stack.clone()),
        }
    }

    fn tokenize_tables(&self, text: &str) -> Vec<Token> {
        self.tokenize_from(text, self.initial_stack.clone(), 0)
    }

    fn tokenize_with_stack(&self, text: &str, stack: Vec<String>) -> Vec<Token> {
        self.tokenize_span(text, stack, 0)
    }

    fn tokenize_span(&self, text: &str, stack: Vec<String>, base: usize) -> Vec<Token> {
        let tokens = self.tokenize_from(text, stack, base);
        self.apply_filters(text, tokens, base)
    }

    fn apply_filters(&self, text: &str, tokens: Vec<Token>, base: usize) -> Vec<Token> {
        let mut tokens = tokens;
        let value = |token: &Token| &text[token.start - base..token.end - base];
        if let Some(cocoa) = &self.cocoa {
            for token in &mut tokens {
                if (token.token_type == "Token.Name" || token.token_type == "Token.Name.Class")
                    && cocoa.contains(value(token))
                {
                    token.token_type = "Token.Name.Builtin.Pseudo".to_string();
                }
            }
        }
        if let Some(relabels) = &self.elixir {
            for token in &mut tokens {
                if token.token_type == "Token.Name"
                    && let Some(token_type) = relabels.get(value(token))
                {
                    token.token_type = token_type.clone();
                }
            }
        }
        if let Some(functions) = &self.php_functions {
            for token in &mut tokens {
                if token.token_type == "Token.Name.Other" && functions.contains(value(token)) {
                    token.token_type = "Token.Name.Builtin".to_string();
                }
            }
        }
        if let Some(functions) = &self.lua_functions {
            let mut out = Vec::with_capacity(tokens.len());
            for token in tokens {
                if token.token_type != "Token.Name.Builtin" || functions.contains(value(&token)) {
                    out.push(token);
                    continue;
                }
                let name = value(&token);
                if let Some((head, _tail)) = name.split_once('.') {
                    let dot = token.start + head.len();
                    out.push(Token {
                        start: token.start,
                        end: dot,
                        token_type: "Token.Name".to_string(),
                    });
                    out.push(Token {
                        start: dot,
                        end: dot + 1,
                        token_type: "Token.Punctuation".to_string(),
                    });
                    out.push(Token {
                        start: dot + 1,
                        end: token.end,
                        token_type: "Token.Name".to_string(),
                    });
                } else {
                    out.push(Token {
                        token_type: "Token.Name".to_string(),
                        ..token
                    });
                }
            }
            tokens = out;
        }
        tokens
    }

    fn tokenize_from(&self, text: &str, stack: Vec<String>, base: usize) -> Vec<Token> {
        let mut tokens = Vec::new();
        let mut stack = stack;
        let mut pos = 0usize;
        while pos < text.len() {
            let state = stack.last().cloned().unwrap_or_else(|| "root".to_string());
            let Some(rules) = self.states.get(&state) else {
                break;
            };
            let mut matched = None;
            for rule in rules {
                if rule.default_transition {
                    continue;
                }
                let Some(regex) = &rule.regex else {
                    continue;
                };
                if rule.line_start_only
                    && !(pos == 0 || (self.multiline && text.as_bytes()[pos - 1] == b'\n'))
                {
                    continue;
                }
                let slice = &text[pos..];
                let Some(end) = rule.match_at_start(slice, &text[..pos]) else {
                    continue;
                };
                let captured = if matches!(rule.action, Action::ByGroups(_) | Action::RstSourceCode)
                {
                    // The whole remaining slice, not just the consumed span:
                    // a trailing lookahead needs the character after `end`.
                    regex.captures(slice).ok().flatten()
                } else {
                    None
                };
                matched = Some((rule, end, captured));
                break;
            }

            let Some((rule, end, captured)) = matched else {
                // Pygments' default rule first, otherwise an Error for one char.
                if let Some(default) = rules.iter().find(|rule| rule.default_transition) {
                    let before = stack.clone();
                    if let Some(transition) = &default.transition {
                        apply_transition(&mut stack, &state, transition);
                    }
                    if stack != before {
                        // Pygments re-processes the same character in the new
                        // state; consuming it lost the first token (`rust`).
                        continue;
                    }
                }
                let character = text[pos..].chars().next();
                let width = character.map_or(1, char::len_utf8);
                if character == Some('\n') {
                    // Pygments resets to `root` on an unmatched newline and
                    // reports it as Whitespace, not Error.
                    stack = vec!["root".to_string()];
                    tokens.push(Token {
                        start: base + pos,
                        end: base + pos + width,
                        token_type: "Token.Text.Whitespace".to_string(),
                    });
                } else {
                    tokens.push(Token {
                        start: base + pos,
                        end: base + pos + width,
                        token_type: "Token.Error".to_string(),
                    });
                }
                pos += width;
                continue;
            };

            match &rule.action {
                Action::Token(token_type) => tokens.push(Token {
                    start: base + pos,
                    end: base + pos + end,
                    token_type: token_type.clone(),
                }),
                Action::UsingSelf(override_stack) => {
                    let stack = if override_stack.is_empty() {
                        vec!["root".to_string()]
                    } else {
                        override_stack.clone()
                    };
                    tokens.extend(self.tokenize_from(&text[pos..pos + end], stack, base + pos));
                }
                Action::UsingOther(alias, override_stack) => {
                    if let Some(nested) = self.nested.get(alias) {
                        let stack = if override_stack.is_empty() {
                            vec!["root".to_string()]
                        } else {
                            override_stack.clone()
                        };
                        tokens.extend(nested.tokenize_span(
                            &text[pos..pos + end],
                            stack,
                            base + pos,
                        ));
                    }
                }
                Action::RstSourceCode => {
                    if let Some(captures) = captured {
                        rst_sourcecode(self, &mut tokens, text, pos, base, &captures);
                    }
                }
                Action::ByGroups(groups) => {
                    if let Some(captures) = captured {
                        for (index, group) in groups.iter().enumerate() {
                            let Some(Some((start, stop))) = captures.get(index + 1) else {
                                continue;
                            };
                            if stop <= start {
                                continue;
                            }
                            match group {
                                GroupAction::Token(token_type) => tokens.push(Token {
                                    start: base + pos + start,
                                    end: base + pos + stop,
                                    token_type: token_type.clone(),
                                }),
                                GroupAction::UsingSelf(override_stack) => {
                                    let stack = if override_stack.is_empty() {
                                        // `using(this)` without a stack starts
                                        // from `root`, like Pygments' default.
                                        vec!["root".to_string()]
                                    } else {
                                        override_stack.clone()
                                    };
                                    tokens.extend(self.tokenize_from(
                                        &text[pos + start..pos + stop],
                                        stack,
                                        base + pos + start,
                                    ));
                                }
                                GroupAction::UsingOther(alias, override_stack) => {
                                    if let Some(nested) = self.nested.get(alias) {
                                        let stack = if override_stack.is_empty() {
                                            vec!["root".to_string()]
                                        } else {
                                            override_stack.clone()
                                        };
                                        tokens.extend(nested.tokenize_span(
                                            &text[pos + start..pos + stop],
                                            stack,
                                            base + pos + start,
                                        ));
                                    }
                                }
                                GroupAction::Skip => {}
                            }
                        }
                    }
                }
                Action::None => {}
            }

            let stack_before = (end == 0).then(|| stack.clone());
            if let Some(transition) = &rule.transition {
                apply_transition(&mut stack, &state, transition);
            }
            if end == 0 {
                // Pygments does not advance `pos` after a zero-width match;
                // the state transition (e.g. the `^(?=\\s|/)` rule before a
                // comment) is what makes progress.  A zero-width match
                // without a transition would loop forever in Pygments; move
                // one character to stay safe.
                if stack_before.as_ref() == Some(&stack) {
                    pos += text[pos..].chars().next().map_or(1, char::len_utf8);
                }
            } else {
                pos += end;
            }
        }
        tokens
    }
}

fn using_aliases(states: &HashMap<String, Vec<Rule>>) -> HashSet<String> {
    let mut aliases = HashSet::new();
    for rule in states.values().flatten() {
        match &rule.action {
            Action::UsingOther(alias, _) => {
                aliases.insert(alias.clone());
            }
            Action::ByGroups(groups) => {
                for group in groups {
                    if let GroupAction::UsingOther(alias, _) = group {
                        aliases.insert(alias.clone());
                    }
                }
            }
            _ => {}
        }
    }
    aliases
}

/// Translation of `pygments.lexers.data.JsonLexer.get_tokens_unprocessed`.
///
/// `JsonLexer` is not a `RegexLexer`: a small character state machine delays
/// strings until the following `:` says whether they are object keys
/// (`Name.Tag`) or values (`String.Double`).
fn tokenize_json(text: &str) -> Vec<Token> {
    fn flush(queue: &mut Vec<(usize, usize, &'static str)>, tokens: &mut Vec<Token>) {
        for (start, end, token_type) in queue.drain(..) {
            tokens.push(Token {
                start,
                end,
                token_type: token_type.to_string(),
            });
        }
    }

    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut tokens = Vec::new();
    let mut queue: Vec<(usize, usize, &'static str)> = Vec::new();
    let mut start = 0usize;

    let mut in_string = false;
    let mut in_escape = false;
    let mut in_unicode_escape = 0u8;
    let mut in_whitespace = false;
    let mut in_constant = false;
    let mut in_number = false;
    let mut in_float = false;
    let mut in_punctuation = false;
    let mut in_comment_single = false;
    let mut in_comment_multiline = false;
    let mut expecting_second_comment_opener = false;
    let mut expecting_second_comment_closer = false;

    for &(byte, character) in &chars {
        let width = character.len_utf8();
        if in_string {
            if in_unicode_escape > 0 {
                if character.is_ascii_hexdigit() {
                    in_unicode_escape -= 1;
                    if in_unicode_escape == 0 {
                        in_escape = false;
                    }
                } else {
                    in_unicode_escape = 0;
                    in_escape = false;
                }
            } else if in_escape {
                if character == 'u' {
                    in_unicode_escape = 4;
                } else {
                    in_escape = false;
                }
            } else if character == '\\' {
                in_escape = true;
            } else if character == '"' {
                queue.push((start, byte + width, "Token.Literal.String.Double"));
                in_string = false;
                in_escape = false;
                in_unicode_escape = 0;
            }
            continue;
        }

        if in_whitespace {
            if matches!(character, ' ' | '\n' | '\r' | '\t') {
                continue;
            }
            if !queue.is_empty() {
                queue.push((start, byte, "Token.Text.Whitespace"));
            } else {
                tokens.push(Token {
                    start,
                    end: byte,
                    token_type: "Token.Text.Whitespace".to_string(),
                });
            }
            in_whitespace = false;
        } else if in_constant {
            if "truefalsenull".contains(character) {
                continue;
            }
            tokens.push(Token {
                start,
                end: byte,
                token_type: "Token.Keyword.Constant".to_string(),
            });
            in_constant = false;
        } else if in_number {
            if matches!(character, '-' | '0'..='9') {
                continue;
            }
            if matches!(character, '.' | 'e' | 'E' | '+') {
                in_float = true;
                continue;
            }
            tokens.push(Token {
                start,
                end: byte,
                token_type: if in_float {
                    "Token.Literal.Number.Float"
                } else {
                    "Token.Literal.Number.Integer"
                }
                .to_string(),
            });
            in_number = false;
            in_float = false;
        } else if in_punctuation {
            if matches!(character, '{' | '}' | '[' | ']' | ',') {
                continue;
            }
            tokens.push(Token {
                start,
                end: byte,
                token_type: "Token.Punctuation".to_string(),
            });
            in_punctuation = false;
        } else if in_comment_single {
            if character != '\n' {
                continue;
            }
            if !queue.is_empty() {
                queue.push((start, byte, "Token.Comment.Single"));
            } else {
                tokens.push(Token {
                    start,
                    end: byte,
                    token_type: "Token.Comment.Single".to_string(),
                });
            }
            in_comment_single = false;
        } else if in_comment_multiline {
            if character == '*' {
                expecting_second_comment_closer = true;
            } else if expecting_second_comment_closer {
                expecting_second_comment_closer = false;
                if character == '/' {
                    if !queue.is_empty() {
                        queue.push((start, byte + width, "Token.Comment.Multiline"));
                    } else {
                        tokens.push(Token {
                            start,
                            end: byte + width,
                            token_type: "Token.Comment.Multiline".to_string(),
                        });
                    }
                    in_comment_multiline = false;
                }
            }
            continue;
        } else if expecting_second_comment_opener {
            expecting_second_comment_opener = false;
            if character == '/' {
                in_comment_single = true;
                continue;
            }
            if character == '*' {
                in_comment_multiline = true;
                continue;
            }
            flush(&mut queue, &mut tokens);
            tokens.push(Token {
                start,
                end: byte,
                token_type: "Token.Error".to_string(),
            });
        }

        start = byte;
        if character == '"' {
            in_string = true;
        } else if matches!(character, ' ' | '\n' | '\r' | '\t') {
            in_whitespace = true;
        } else if matches!(character, 'f' | 'n' | 't') {
            flush(&mut queue, &mut tokens);
            in_constant = true;
        } else if matches!(character, '-' | '0'..='9') {
            flush(&mut queue, &mut tokens);
            in_number = true;
        } else if character == ':' {
            for (token_start, token_end, token_type) in queue.drain(..) {
                tokens.push(Token {
                    start: token_start,
                    end: token_end,
                    token_type: if token_type == "Token.Literal.String.Double" {
                        "Token.Name.Tag"
                    } else {
                        token_type
                    }
                    .to_string(),
                });
            }
            in_punctuation = true;
        } else if matches!(character, '{' | '}' | '[' | ']' | ',') {
            flush(&mut queue, &mut tokens);
            in_punctuation = true;
        } else if character == '/' {
            expecting_second_comment_opener = true;
        } else {
            flush(&mut queue, &mut tokens);
            tokens.push(Token {
                start: byte,
                end: byte + width,
                token_type: "Token.Error".to_string(),
            });
        }
    }

    flush(&mut queue, &mut tokens);
    let tail = |token_type: &'static str| Token {
        start,
        end: text.len(),
        token_type: token_type.to_string(),
    };
    if in_string {
        tokens.push(tail("Token.Error"));
    } else if in_float {
        tokens.push(tail("Token.Literal.Number.Float"));
    } else if in_number {
        tokens.push(tail("Token.Literal.Number.Integer"));
    } else if in_constant {
        tokens.push(tail("Token.Keyword.Constant"));
    } else if in_whitespace {
        tokens.push(tail("Token.Text.Whitespace"));
    } else if in_punctuation {
        tokens.push(tail("Token.Punctuation"));
    } else if in_comment_single {
        tokens.push(tail("Token.Comment.Single"));
    } else if in_comment_multiline || expecting_second_comment_opener {
        tokens.push(tail("Token.Error"));
    }
    tokens
}

static MAKEFILE_SPECIAL: LazyLock<CompiledRegex> = LazyLock::new(|| {
    CompiledRegex::new_with(
        r"^(?:\.\s*(include|undef|error|warning|if|else|elif|endif|for|endfor)|\s*(ifeq|ifneq|ifdef|ifndef|else|endif|-?include|define|endef|:|vpath)|\s*(if|else|endif))(?=\s)",
        Flags::default(),
        false,
    )
    .expect("valid Makefile r_special")
});

static MAKEFILE_COMMENT: LazyLock<CompiledRegex> = LazyLock::new(|| {
    CompiledRegex::new_with(r"^\s*@?#", Flags::default(), false).expect("valid Makefile r_comment")
});

fn split_lines_keepends(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let bytes = text.as_bytes();
    let mut start = 0usize;
    let mut index = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            b'\n' => {
                lines.push(&text[start..=index]);
                index += 1;
                start = index;
            }
            b'\r' => {
                if bytes.get(index + 1) == Some(&b'\n') {
                    lines.push(&text[start..=index + 1]);
                    index += 2;
                } else {
                    lines.push(&text[start..=index]);
                    index += 1;
                }
                start = index;
            }
            _ => index += 1,
        }
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

/// Translation of `pygments.lexers.make.MakefileLexer.get_tokens_unprocessed`.
fn tokenize_makefile(lexer: &Lexer, text: &str) -> Vec<Token> {
    let mut insertions: Vec<(usize, &'static str, String)> = Vec::new();
    let mut done = String::new();
    let mut backslash = false;
    for line in split_lines_keepends(text) {
        let special = MAKEFILE_SPECIAL.is_match(line).unwrap_or(false);
        if special || backslash {
            insertions.push((done.len(), "Token.Comment.Preproc", line.to_string()));
            backslash = line.trim().ends_with('\\');
        } else if MAKEFILE_COMMENT.is_match(line).unwrap_or(false) {
            insertions.push((done.len(), "Token.Comment", line.to_string()));
        } else {
            done.push_str(line);
        }
    }
    do_insertions(insertions, lexer.tokenize_tables(&done))
}

fn capture(captures: &CaptureSpans, index: usize) -> Option<(usize, usize)> {
    captures.get(index).copied().flatten()
}

/// Translation of `RstLexer._handle_sourcecode`.
fn rst_sourcecode(
    lexer: &Lexer,
    tokens: &mut Vec<Token>,
    text: &str,
    pos: usize,
    base: usize,
    captures: &CaptureSpans,
) {
    for (index, token_type) in [
        (1, "Token.Punctuation"),
        (2, "Token.Text"),
        (3, "Token.Operator.Word"),
        (4, "Token.Punctuation"),
        (5, "Token.Text"),
        (6, "Token.Keyword"),
        (7, "Token.Text"),
    ] {
        if let Some((start, end)) = capture(captures, index)
            && end > start
        {
            tokens.push(Token {
                start: base + pos + start,
                end: base + pos + end,
                token_type: token_type.to_string(),
            });
        }
    }
    let Some((indent_start, indent_end)) = capture(captures, 8) else {
        return;
    };
    let code_start = pos + indent_start;
    let code_end = capture(captures, 11)
        .map(|(_, end)| pos + end)
        .unwrap_or(pos + indent_end);
    let code = &text[code_start..code_end];
    let indention = &text[pos + indent_start..pos + indent_end];
    let indent_size = indention.len();

    let language = capture(captures, 6)
        .map(|(start, end)| text[pos + start..pos + end].trim())
        .unwrap_or("");
    if let Some(nested) = lexer.nested.get(language) {
        emit_rst_code(nested, tokens, code, indent_size, base + code_start);
        return;
    }
    if let (Some(json), Some(filters)) = (&lexer.tables_json, &lexer.filters_json)
        && let Ok(nested) = Lexer::from_tables_with_filters(json, filters, language)
    {
        emit_rst_code(&nested, tokens, code, indent_size, base + code_start);
        return;
    }
    tokens.push(Token {
        start: base + code_start,
        end: base + code_end,
        token_type: "Token.Literal.String".to_string(),
    });
}

fn emit_rst_code(
    lexer: &Lexer,
    tokens: &mut Vec<Token>,
    code: &str,
    indent_size: usize,
    code_start: usize,
) {
    let mut dedented = String::with_capacity(code.len());
    let mut insertions: Vec<(usize, &'static str, String)> = Vec::new();
    for line in split_lines_keepends(code) {
        if line.len() > indent_size {
            insertions.push((
                dedented.len(),
                "Token.Text",
                line[..indent_size].to_string(),
            ));
            dedented.push_str(&line[indent_size..]);
        } else {
            dedented.push_str(line);
        }
    }
    let inner = lexer.tokenize_span(&dedented, vec!["root".to_string()], 0);
    for mut token in do_insertions(insertions, inner) {
        token.start += code_start;
        token.end += code_start;
        tokens.push(token);
    }
}

/// `pygments.lexer.do_insertions`, with byte offsets.
fn do_insertions(insertions: Vec<(usize, &'static str, String)>, tokens: Vec<Token>) -> Vec<Token> {
    if insertions.is_empty() {
        return tokens;
    }
    let mut iter = insertions.into_iter().peekable();
    let mut current = iter.next();
    let mut out = Vec::new();
    let mut realpos = 0usize;
    for token in tokens {
        let length = token.end - token.start;
        let mut oldi = 0usize;
        while let Some((index, token_type, value)) = &current {
            if token.start + length < *index {
                break;
            }
            let cut = (*index).saturating_sub(token.start).min(length);
            if cut > oldi {
                out.push(Token {
                    start: realpos,
                    end: realpos + (cut - oldi),
                    token_type: token.token_type.clone(),
                });
                realpos += cut - oldi;
            }
            let inserted_len = value.len();
            out.push(Token {
                start: realpos,
                end: realpos + inserted_len,
                token_type: (*token_type).to_string(),
            });
            realpos += inserted_len;
            oldi = cut.max(oldi);
            current = iter.next();
        }
        if oldi < length {
            out.push(Token {
                start: realpos,
                end: realpos + (length - oldi),
                token_type: token.token_type.clone(),
            });
            realpos += length - oldi;
        }
    }
    while let Some((_, token_type, value)) = current {
        let inserted_len = value.len();
        out.push(Token {
            start: realpos,
            end: realpos + inserted_len,
            token_type: token_type.to_string(),
        });
        realpos += inserted_len;
        current = iter.next();
    }
    out
}

fn pop_state(stack: &mut Vec<String>, count: usize) {
    for _ in 0..count {
        if stack.len() > 1 {
            stack.pop();
        }
    }
}

/// Apply one entry of a Pygments `new_state` list.  Besides regular state
/// names, Pygments accepts `#pop`, `#pop:n` and `#push` here.
fn apply_state_name(stack: &mut Vec<String>, current: &str, name: &str) {
    if name == "#push" {
        stack.push(current.to_string());
    } else if let Some(count) = name.strip_prefix("#pop:") {
        pop_state(stack, count.parse().unwrap_or(1));
    } else if name == "#pop" {
        pop_state(stack, 1);
    } else {
        stack.push(name.to_string());
    }
}

fn apply_transition(stack: &mut Vec<String>, current: &str, transition: &StateOp) {
    match transition {
        StateOp::Push(states) => {
            for state in states {
                apply_state_name(stack, current, state);
            }
        }
        StateOp::PushCurrent => stack.push(current.to_string()),
        StateOp::Pop(count) => pop_state(stack, *count),
    }
}

/// Convenience for the style pipeline: map a token path to its [`Style`].
pub fn token_style(token: &Token) -> Style {
    crate::classify(&token.token_type)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swift_cocoa_names_become_builtin_pseudo() {
        let lexer = Lexer::from_tables(
            include_str!("../../../fixtures/syntax/lexers.json"),
            "swift",
        )
        .expect("swift lexer");
        let tokens = lexer.tokenize("class P: NSObject {}\n");
        assert!(
            tokens
                .iter()
                .any(|token| token.token_type == "Token.Name.Builtin.Pseudo"),
            "{tokens:?}"
        );
    }

    fn flags() -> Flags {
        Flags {
            case_insensitive: false,
            multiline: true,
            dot_all: false,
        }
    }

    #[test]
    fn class_end_follows_python_literal_bracket_rules() {
        assert_eq!(class_end(b"[]a]x", 0), Some(4));
        assert_eq!(class_end(b"[^]a]x", 0), Some(5));
        assert_eq!(class_end(b"[a\\]b]x", 0), Some(6));
        assert_eq!(class_end(b"[ab", 0), None);
    }

    #[test]
    fn relax_drops_lookarounds_and_backreferences() {
        assert_eq!(relax(r"a(?!b)c").as_deref(), Some("a(?:)c"));
        assert_eq!(relax(r"(?<=x)a").as_deref(), Some("(?:)a"));
        // Trailing positive lookahead: consumed, also per top-level branch.
        assert_eq!(relax(r"\w+\s*(?=\()").as_deref(), Some(r"\w+\s*(?:\()"));
        assert_eq!(relax(r"a(?=b)|c").as_deref(), Some("a(?:b)|c"));
        // Not trailing (followed by an atom or inside a group): dropped.
        assert_eq!(relax(r"a(?=b)b").as_deref(), Some("a(?:)b"));
        assert_eq!(relax(r"(a(?=b))").as_deref(), Some("(a(?:))"));
        assert_eq!(relax(r"(['])x\1").as_deref(), Some("(['])x(?s:.*)"));
        assert_eq!(
            relax(r"(?P<q>')x(?P=q)").as_deref(),
            Some("(?P<q>')x(?s:.*)")
        );
        // Parentheses inside classes and escapes are not groups.
        assert_eq!(relax(r"[(?=]\(?!x").as_deref(), Some(r"[(?=]\(?!x"));
        assert_eq!(relax(r"[]()](?!a)").as_deref(), Some("[]()](?:)"));
    }

    #[test]
    fn relax_gives_up_on_constructs_it_does_not_model() {
        assert_eq!(relax(r"(?(1)a|b)"), None);
        assert_eq!(relax(r"(?>ab)"), None);
        assert_eq!(relax(r"(?#c)a"), None);
        assert_eq!(relax(r"(?x) a # b"), None);
        assert_eq!(relax(r"(?ix:a)"), None);
        assert_eq!(relax(r"(a"), None);
        assert_eq!(relax(r"a)"), None);
    }

    #[test]
    fn relaxed_guard_is_linear_and_filters() {
        let guard =
            relaxed_guard(r"(<<<)(['\x22]?)([a-z]\w*)(\2\n.*?\n\s*)(\3)", flags()).expect("guard");
        assert_eq!(guard.classification().engine, Engine::Linear);
        assert!(!guard.is_match("x <<<a\n").unwrap());
        assert!(guard.is_match("<<<a\nb\na").unwrap());
        // Verbose patterns have no relaxed guard.
        assert!(relaxed_guard(r"(?x) a", flags()).is_none());
    }

    #[test]
    fn leading_lookbehind_only_for_simple_bodies_without_alternation() {
        assert_eq!(
            leading_lookbehind(r"(?<=[\n;:])x"),
            Some((true, r"[\n;:]", "x"))
        );
        assert_eq!(
            leading_lookbehind(r"(?<![\]):<>\d.])(:a)"),
            Some((false, r"[\]):<>\d.]", "(:a)"))
        );
        assert_eq!(
            leading_lookbehind(r"(?<=::)(\s*)"),
            Some((true, "::", r"(\s*)"))
        );
        assert_eq!(
            leading_lookbehind(r"(?<!\.)\b(type)"),
            Some((false, r"\.", r"\b(type)"))
        );
        // Alternation: the lookbehind binds only the first branch.
        assert_eq!(leading_lookbehind(r"(?<=x)a|b"), None);
        // Zero-width or non-fixed bodies are left to fancy-regex.
        assert_eq!(leading_lookbehind(r"(?<!\b)a"), None);
        assert_eq!(leading_lookbehind(r"(?<=a|bc)d"), None);
        assert_eq!(leading_lookbehind(r"(?<=a+)d"), None);
        assert_eq!(leading_lookbehind(r"(?<=\1)d"), None);
        assert_eq!(leading_lookbehind(r"a(?<=a)"), None);
    }

    #[test]
    fn positive_leading_lookbehind_sees_the_text_before_the_position() {
        // Pygments' Julia lexer uses `(?<=::)` for type annotations and
        // `(?<=[.\w)\]])\''` for transpose.  Both need the text before the
        // current position, unlike a plain `fancy-regex` on the slice.
        let lexer = Lexer::from_tables(TABLES_JSON, "julia").expect("julia lexer");
        let tokens = lexer.tokenize("y = x'\nz::T\n");
        assert_eq!(tokens[5].token_type, "Token.Operator", "{tokens:?}");
        assert!(
            tokens
                .iter()
                .any(|token| token.token_type == "Token.Keyword.Type"),
            "{tokens:?}"
        );
    }

    /// Every rule of every lexer, at every char boundary of a mixed corpus:
    /// the optimised decision (never / guard / stripped lookbehind) equals
    /// the plain `fancy-regex` match of the original pattern.
    #[test]
    fn optimised_rules_decide_like_the_original_pattern() {
        let samples = [
            ("go", "package main\n\nfunc main() {}\n"),
            (
                "rust",
                "use std::fmt;\nfn main() { let s = r#\"raw\n\"#; 'a: loop {} }\n",
            ),
            (
                "php",
                "<?php\n$y = <<<EOT\nfoo $x\nEOT;\nfunction f($x) { return $x + 1; }\n?>\n",
            ),
            (
                "scala",
                "package a\n@ann case class P(x: Int) extends B with C {\n  given Ord[Int] = ???\n  val c = 'c'; val s = 'sym; val l = xs :+ 1\n  extension (x: Int) def f = x\nend P\n}\n",
            ),
            (
                "r",
                "f <- function(x) { x + 1 }\n`q w`(2); .a(1); g (3)\n# c\n",
            ),
            (
                "julia",
                "mutable struct P{T} <: A\n  x::T\nend\ny = x' .+ a::Int; :sym; 1.5e3; 1..2; 0x1f\nf(x) = x'\n",
            ),
            ("swift", "import Foundation\nlet s = \"v \\(a + 1)\"\n"),
            (
                "kotlin",
                "@Ann class P(val x: Int) : Base() { val s = \"$x ${x}\" }\n",
            ),
            ("dart", "class P { int get(int a) => a; }\n"),
            ("haskell", "f :: Int -> Int\nf x = x + 1 -- c\n"),
            ("elixir", "def bar(x) when is_integer(x), do: :atom\n"),
            ("toml", "a = \"x\"\n[b]\nc = 1979-05-27T07:32:00Z\n"),
        ];
        let tail = " é ü 日本 x' a::b :s <<<E\nE;\n\t(\n";
        for (alias, sample) in samples {
            let lexer = Lexer::from_tables(TABLES_JSON, alias).expect("lexer");
            let text = format!("{sample}{tail}");
            let mut seen = HashSet::new();
            let mut checked = 0usize;
            for rule in lexer.states.values().flatten() {
                let Some(reference) = &rule.reference else {
                    continue;
                };
                if !(rule.fancy || rule.never || rule.source.contains("(?<"))
                    || rule.source.starts_with("(?<=")
                    || !seen.insert(rule.source.clone())
                {
                    continue;
                }
                for (pos, _) in text.char_indices() {
                    let slice = &text[pos..];
                    let expected = match reference.find(slice) {
                        Ok(Some((0, end))) => Some(end),
                        _ => None,
                    };
                    assert_eq!(
                        rule.match_at_start(slice, &text[..pos]),
                        expected,
                        "{alias} @{pos}: {}",
                        rule.source.chars().take(120).collect::<String>()
                    );
                }
                checked += 1;
            }
            if matches!(alias, "php" | "scala" | "r" | "julia") {
                assert!(checked > 0, "{alias}: no fancy rule checked");
            }
        }
    }

    #[test]
    fn slow_languages_now_have_guards_or_linear_rules() {
        // Every fancy rule of the four slow lexers has a filter: no rule
        // should fall back to a bare full-slice fancy-regex scan.
        for alias in ["php", "scala", "r", "julia"] {
            let lexer = Lexer::from_tables(TABLES_JSON, alias).expect("lexer");
            let bare: Vec<_> = lexer
                .states
                .values()
                .flatten()
                .filter(|rule| rule.fancy && !rule.never && rule.guard.is_none())
                .map(|rule| rule.source.chars().take(60).collect::<String>())
                .collect();
            assert!(bare.is_empty(), "{alias}: {bare:?}");
        }
    }

    #[test]
    fn go_fixture_tokenizes_a_small_source() {
        let tables = include_str!("../../../fixtures/syntax/lexers.json");
        let lexer = Lexer::from_tables(tables, "go").expect("go lexer");
        let tokens = lexer.tokenize("package main\nfunc main() {}\n");
        assert!(
            tokens
                .iter()
                .any(|token| token.token_type == "Token.Keyword.Namespace")
        );
        assert!(
            tokens
                .iter()
                .any(|token| token.token_type == "Token.Keyword.Declaration")
        );
        assert!(
            tokens
                .iter()
                .any(|token| token.token_type == "Token.Name.Other")
        );
        assert!(!tokens.iter().any(|token| token.token_type == "Token.Error"));
    }
}
