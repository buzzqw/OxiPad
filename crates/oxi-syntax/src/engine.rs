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
use std::sync::{Arc, LazyLock, Mutex, Weak};

use oxi_regex::python_compat::{CaptureSpans, CompiledRegex, Engine, Flags, RegexError};
use regex::Regex;
use serde::Deserialize;

use crate::Style;

/// U0 tables embedded so the wheel does not depend on the repository.
pub const TABLES_JSON: &str = include_str!("../../../fixtures/syntax/lexers.json");
/// Post-filter tables written by the same generator (Swift Cocoa names, ...).
pub const POST_FILTERS_JSON: &str = include_str!("../../../fixtures/syntax/post_filters.json");

/// Interned Pygments token type (e.g. `Token.Name.Builtin`).
///
/// Token types come from a small closed set (the lexer tables and a few
/// literals); storing a shared `&'static str` avoids one heap `String`
/// allocation per emitted token, both in CPU and memory.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct TokenType(&'static str);

impl TokenType {
    /// Wrap a literal token type without touching the interner.
    pub const fn from_static(text: &'static str) -> Self {
        Self(text)
    }

    /// Intern a token type coming from the JSON tables (or user lexers).
    pub fn new(text: &str) -> Self {
        if text.is_empty() {
            return Self("");
        }
        static INTERNED: LazyLock<Mutex<HashSet<&'static str>>> =
            LazyLock::new(|| Mutex::new(HashSet::new()));
        let mut cache = INTERNED
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(&found) = cache.get(text) {
            return Self(found);
        }
        let leaked: &'static str = Box::leak(text.to_owned().into_boxed_str());
        cache.insert(leaked);
        Self(leaked)
    }

    pub fn as_str(self) -> &'static str {
        self.0
    }

    pub fn as_bytes(self) -> &'static [u8] {
        self.0.as_bytes()
    }
}

impl std::ops::Deref for TokenType {
    type Target = str;
    fn deref(&self) -> &str {
        self.0
    }
}

impl AsRef<str> for TokenType {
    fn as_ref(&self) -> &str {
        self.0
    }
}

impl PartialEq<&str> for TokenType {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl PartialEq<str> for TokenType {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl std::fmt::Debug for TokenType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl std::fmt::Display for TokenType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// Shorthand for a static token type literal.
fn tt(text: &'static str) -> TokenType {
    TokenType::from_static(text)
}

/// One emitted token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub start: usize,
    pub end: usize,
    pub token_type: TokenType,
}

/// A state transition attached to a rule.
#[derive(Debug, Clone, PartialEq, Eq)]
enum StateOp {
    Push(Vec<String>),
    PushCurrent,
    Pop(usize),
}

/// A callback the generator exported structurally.  These are the only
/// arbitrary-Python actions of Pygments 2.21 that the editor languages use:
/// Ruby heredocs and interpolated strings, and the YAML indentation context.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Callback {
    RubyHeredoc,
    RubyInterpolated {
        begin: TokenType,
        end: TokenType,
        state: String,
    },
    YamlSomething(TokenType),
    YamlResetIndent(TokenType),
    YamlSaveIndent {
        token: TokenType,
        start: bool,
    },
    YamlSetIndent {
        token: TokenType,
        implicit: bool,
    },
    YamlSetBlockScalarIndent(TokenType),
    YamlBlockScalarEmptyLine {
        indent_token: TokenType,
        content_token: TokenType,
    },
    YamlBlockScalarIndent(TokenType),
    YamlPlainScalarIndent(TokenType),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum GroupAction {
    Token(TokenType),
    /// `using(this)`: re-lex the captured span with the same lexer.
    UsingSelf(Vec<String>),
    /// `using(OtherLexer)`: re-lex the captured span with another alias.
    UsingOther(String, Vec<String>),
    Callback(Callback),
    Skip,
}

enum Action {
    None,
    Token(TokenType),
    UsingSelf(Vec<String>),
    UsingOther(String, Vec<String>),
    ByGroups(Vec<GroupAction>),
    Callback(Callback),
    /// `RstLexer._handle_sourcecode`, which optionally highlights the body of
    /// a `.. code:: language` directive with another lexer.
    RstSourceCode,
}

struct Rule {
    regex: Option<CompiledRegex>,
    /// The whole pattern compiled unanchored.  Needed when a lookbehind has
    /// to see the text before the current position, exactly like Python's
    /// `re.match(text, pos)`; `find_at` then rejects a later start.
    contextual: Option<CompiledRegex>,
    action: Action,
    transition: Option<StateOp>,
    default_transition: bool,
    /// Pattern started with `^`: only valid at the beginning of a line.
    line_start_only: bool,
    /// Literal prefix required before the first fancy construct.  Checking it
    /// avoids a full `fancy-regex` scan when the rule cannot match.
    prefix: String,
    /// Linear necessary condition for a match, used to avoid a full
    /// `fancy-regex` scan when a lookaround is present.
    guard: Option<Guard>,
    fancy: bool,
    /// The untouched pattern compiled as before the optimisations; the
    /// equivalence test compares every decision against it.
    #[cfg(test)]
    reference: Option<CompiledRegex>,
    #[cfg(test)]
    source: String,
}

impl Rule {
    /// Pygments' `re.match(text, pos)`: guards first, then the regex.  Returns
    /// the length of the match at `pos` (within `text[pos..end]`).
    fn match_at_start(&self, text: &str, pos: usize, end: usize) -> Option<usize> {
        let slice = &text[pos..end];
        if self.fancy || self.contextual.is_some() {
            if !self.prefix.is_empty() && !slice.starts_with(&self.prefix) {
                return None;
            }
            if let Some(guard) = &self.guard
                && !guard.accepts(slice)
            {
                return None;
            }
        }
        if let Some(contextual) = &self.contextual {
            // The match is searched on the whole prefix so lookbehinds see
            // the real text before `pos`; only a match starting at `pos` is
            // what Python's `re.match` would accept.
            return match contextual.find_at(&text[..end], pos) {
                Ok(Some((start, stop))) if start == pos => Some(stop - pos),
                _ => None,
            };
        }
        match self.regex.as_ref()?.find(slice) {
            Ok(Some((0, stop))) => Some(stop),
            _ => None,
        }
    }

    /// Captures for the match at `pos`, with **absolute** byte spans.
    fn captures_at(&self, text: &str, pos: usize, end: usize) -> Option<CaptureSpans> {
        if let Some(contextual) = &self.contextual {
            let caps = contextual.captures_at(&text[..end], pos).ok().flatten()?;
            return (caps.first().copied().flatten()?.0 == pos).then_some(caps);
        }
        let regex = self.regex.as_ref()?;
        let mut caps = regex.captures(&text[pos..end]).ok().flatten()?;
        if caps.first().copied().flatten()?.0 != 0 {
            return None;
        }
        for span in caps.iter_mut().flatten() {
            span.0 += pos;
            span.1 += pos;
        }
        Some(caps)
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

/// `YamlLexerContext`, exactly the mutable fields of the Python class.
#[derive(Debug, Clone)]
struct YamlState {
    indent_stack: Vec<i64>,
    indent: i64,
    next_indent: i64,
    block_scalar_indent: Option<i64>,
}

impl YamlState {
    fn new() -> Self {
        Self {
            indent_stack: Vec::new(),
            indent: -1,
            next_indent: 0,
            block_scalar_indent: None,
        }
    }
}

/// `LexerContext` plus the state Pygments stores in `ctx.__dict__`.
struct ContextState {
    pos: usize,
    end: usize,
    stack: Vec<String>,
    yaml: YamlState,
    /// Ruby heredoc stack: `(tolerant, name)`.
    heredoc: Vec<(bool, String)>,
}

impl ContextState {
    fn new(stack: Vec<String>, end: usize) -> Self {
        Self {
            pos: 0,
            end,
            stack,
            yaml: YamlState::new(),
            heredoc: Vec::new(),
        }
    }
}

/// A compiled lexer ready to tokenize.
pub struct Lexer {
    states: HashMap<String, Vec<Rule>>,
    initial_stack: Vec<String>,
    /// `ExtendedRegexLexer`: `pos`, `end` and `stack` live in a context and
    /// callbacks may mutate them.
    extended: bool,
    /// Swift's `get_tokens_unprocessed` post-filter.
    cocoa: Option<HashSet<String>>,
    /// Elixir's value-based token relabeling (`KEYWORD`, `BUILTIN`, ...).
    elixir: Option<HashMap<String, TokenType>>,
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
    /// Lexers compiled on demand by RST code blocks, one per alias.
    nested_cache: Mutex<HashMap<String, Arc<Lexer>>>,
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
    extended: bool,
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
    #[serde(default)]
    state: Option<String>,
    #[serde(default)]
    start: bool,
    #[serde(default)]
    implicit: bool,
    #[serde(default)]
    begin: Option<String>,
    #[serde(default)]
    end: Option<String>,
    #[serde(default)]
    indent_token: Option<String>,
    #[serde(default)]
    content_token: Option<String>,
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
    #[serde(default)]
    state: Option<String>,
    #[serde(default)]
    start: bool,
    #[serde(default)]
    implicit: bool,
    #[serde(default)]
    begin: Option<String>,
    #[serde(default)]
    end: Option<String>,
    #[serde(default)]
    indent_token: Option<String>,
    #[serde(default)]
    content_token: Option<String>,
}

#[derive(Deserialize)]
struct StateJson {
    kind: String,
    #[serde(default)]
    states: Vec<String>,
    #[serde(default)]
    count: usize,
}

/// Common fields of an action or of a `bygroups` group.
struct CallbackFields<'a> {
    kind: &'a str,
    token: Option<&'a str>,
    state: Option<&'a str>,
    start: bool,
    implicit: bool,
    begin: Option<&'a str>,
    end: Option<&'a str>,
    indent_token: Option<&'a str>,
    content_token: Option<&'a str>,
}

fn callback_from(fields: CallbackFields<'_>) -> Option<Callback> {
    let token = || TokenType::new(fields.token.unwrap_or_default());
    Some(match fields.kind {
        "ruby_heredoc" => Callback::RubyHeredoc,
        "ruby_interpolated" => Callback::RubyInterpolated {
            begin: TokenType::new(fields.begin.unwrap_or_default()),
            end: TokenType::new(fields.end.unwrap_or_default()),
            state: fields.state.unwrap_or("root").to_string(),
        },
        "yaml_something" => Callback::YamlSomething(token()),
        "yaml_reset_indent" => Callback::YamlResetIndent(token()),
        "yaml_save_indent" => Callback::YamlSaveIndent {
            token: token(),
            start: fields.start,
        },
        "yaml_set_indent" => Callback::YamlSetIndent {
            token: token(),
            implicit: fields.implicit,
        },
        "yaml_set_block_scalar_indent" => Callback::YamlSetBlockScalarIndent(token()),
        "yaml_block_scalar_empty_line" => Callback::YamlBlockScalarEmptyLine {
            indent_token: TokenType::new(fields.indent_token.unwrap_or_default()),
            content_token: TokenType::new(fields.content_token.unwrap_or_default()),
        },
        "yaml_block_scalar_indent" => Callback::YamlBlockScalarIndent(token()),
        "yaml_plain_scalar_indent" => Callback::YamlPlainScalarIndent(token()),
        _ => return None,
    })
}

fn group_action_from(group: Option<&GroupJson>) -> GroupAction {
    let Some(group) = group else {
        return GroupAction::Skip;
    };
    match group.kind.as_str() {
        "token" => GroupAction::Token(TokenType::new(&group.token)),
        "using" => match group.lexer.as_deref() {
            None | Some("this") => GroupAction::UsingSelf(group.stack.clone()),
            Some(alias) => GroupAction::UsingOther(alias.to_string(), group.stack.clone()),
        },
        kind => match callback_from(CallbackFields {
            kind,
            token: Some(&group.token),
            state: group.state.as_deref(),
            start: group.start,
            implicit: group.implicit,
            begin: group.begin.as_deref(),
            end: group.end.as_deref(),
            indent_token: group.indent_token.as_deref(),
            content_token: group.content_token.as_deref(),
        }) {
            Some(callback) => GroupAction::Callback(callback),
            None => GroupAction::Skip,
        },
    }
}

fn action_from(json: Option<&ActionJson>) -> Action {
    let Some(json) = json else {
        return Action::None;
    };
    match json.kind.as_str() {
        "token" => Action::Token(TokenType::new(json.token.as_deref().unwrap_or_default())),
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
        kind => match callback_from(CallbackFields {
            kind,
            token: json.token.as_deref(),
            state: json.state.as_deref(),
            start: json.start,
            implicit: json.implicit,
            begin: json.begin.as_deref(),
            end: json.end.as_deref(),
            indent_token: json.indent_token.as_deref(),
            content_token: json.content_token.as_deref(),
        }) {
            Some(callback) => Action::Callback(callback),
            None => Action::None,
        },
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

/// Drop the backslash before `'` (a no-op in Python, an unknown escape in
/// Rust), leaving `\\'` as an escaped backslash plus a literal quote.
fn unescape_quote(pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut chars = pattern.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\'
            && let Some(next) = chars.peek().copied()
        {
            if next == '\\' {
                out.push('\\');
                out.push('\\');
            } else if next == '\'' {
                out.push('\'');
            } else {
                out.push('\\');
                out.push(next);
            }
            chars.next();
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
    // the unknown escape.  The escape is semantically a no-op, but a doubled
    // backslash (`\\'`) is an escaped backslash followed by a literal quote
    // and must keep the backslash (Ruby's `[^\\'#]`).
    let pattern = unescape_angle(&unescape_quote(pattern));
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

/// Whether `pattern` needs the real text before `pos` or the absolute start
/// of the document.  Such a rule is matched on the whole prefix, like
/// Python's `re.match(text, pos)`:
///
/// - a lookbehind must see the text before the position;
/// - `\A` must not match the start of every slice (Ruby's shebang rule).
fn needs_context(pattern: &str) -> bool {
    let bytes = pattern.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => {
                if pattern[index..].starts_with("\\A") {
                    return true;
                }
                index += 2;
            }
            b'[' => match class_end(bytes, index) {
                Some(end) => index = end,
                None => return false,
            },
            b'(' if pattern[index..].starts_with("(?<=")
                || pattern[index..].starts_with("(?<!") =>
            {
                return true;
            }
            _ => index += 1,
        }
    }
    false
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
                contextual: None,
                action: Action::None,
                transition: transition_from(rule.new_state.as_ref()),
                default_transition: true,
                line_start_only: false,
                prefix: String::new(),
                guard: None,
                fancy: false,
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
                let lookbehind = needs_context(pattern);
                let (pattern, line_start_only) = if lookbehind {
                    (pattern.as_str(), false)
                } else {
                    match pattern.strip_prefix('^') {
                        Some(rest) => (rest, true),
                        None => (pattern.as_str(), false),
                    }
                };
                #[cfg(test)]
                let reference = CompiledRegex::new_with(
                    &format!(r"\A(?:{})", translate_pattern(pattern)),
                    flags,
                    false,
                )
                .ok();
                // A lookbehind (or `\A`) needs the real prefix, exactly
                // like Python's `re.match(text, pos)`.  The whole pattern is
                // compiled unanchored and `find_at` rejects a later start.
                let contextual = if lookbehind {
                    Some(CompiledRegex::new_with(
                        &translate_pattern(pattern),
                        flags,
                        false,
                    )?)
                } else {
                    None
                };
                let prefix = literal_prefix(pattern);
                let anchored = format!(r"\A(?:{})", translate_pattern(pattern));
                let regex = CompiledRegex::new_with(&anchored, flags, false)?;
                let fancy = regex.classification().engine == Engine::Fancy;
                let guard = if fancy {
                    relaxed_guard(pattern, flags)
                        .map(Guard::Relaxed)
                        .or_else(|| fancy_guard(pattern, flags).map(Guard::Prefix))
                } else {
                    None
                };
                out.push(Rule {
                    regex: Some(regex),
                    contextual,
                    action: action_from(rule.action.as_ref()),
                    transition: transition_from(rule.new_state.as_ref()),
                    default_transition: false,
                    line_start_only,
                    prefix,
                    guard,
                    fancy,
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
fn elixir_relabels(filters_json: &str, alias: &str) -> Option<HashMap<String, TokenType>> {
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
                .or_insert_with(|| TokenType::from_static(token_type));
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

/// Lexers compiled from [`TABLES_JSON`], shared while at least one
/// document uses them. Compiling is costly (Python ~70 ms on an Intel N97,
/// mostly regex compilation), and restoring a session with twenty Python
/// files used to pay it twenty times on the UI thread. `Weak` keeps memory
/// from growing: when the last document of a language closes, its lexer is
/// freed.
static SHARED: LazyLock<Mutex<HashMap<String, Weak<Lexer>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

impl Lexer {
    /// The built-in lexer for `alias`, reused from another open document
    /// when possible (see [`SHARED`]). The cache is never locked while
    /// compiling.
    pub fn shared(alias: &str) -> Result<Arc<Self>, EngineError> {
        let alive = |cache: &HashMap<String, Weak<Lexer>>| cache.get(alias).and_then(Weak::upgrade);
        if let Some(lexer) = alive(&SHARED.lock().expect("lexer cache poisoned")) {
            return Ok(lexer);
        }
        let compiled = Arc::new(Self::from_tables(TABLES_JSON, alias)?);
        let mut cache = SHARED.lock().expect("lexer cache poisoned");
        // Another thread may have compiled it meanwhile: keep a single copy.
        if let Some(lexer) = alive(&cache) {
            return Ok(lexer);
        }
        cache.retain(|_, weak| weak.strong_count() > 0);
        cache.insert(alias.to_string(), Arc::downgrade(&compiled));
        Ok(compiled)
    }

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
            verbose: false,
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
            extended: lexer.extended,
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
            nested_cache: Mutex::new(HashMap::new()),
        })
    }

    /// The lexer for a RST `.. code::` directive, compiled on demand and then
    /// reused: a document may contain hundreds of code blocks.
    fn rst_nested(&self, alias: &str) -> Option<Arc<Lexer>> {
        let (json, filters) = (self.tables_json.as_ref()?, self.filters_json.as_ref()?);
        if let Some(cached) = self
            .nested_cache
            .lock()
            .expect("nested cache poisoned")
            .get(alias)
        {
            return Some(Arc::clone(cached));
        }
        let lexer = Arc::new(Lexer::from_tables_with_filters(json, filters, alias).ok()?);
        self.nested_cache
            .lock()
            .expect("nested cache poisoned")
            .insert(alias.to_string(), Arc::clone(&lexer));
        Some(lexer)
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
        if self.extended {
            let mut tokens = Vec::new();
            let mut context = ContextState::new(self.initial_stack.clone(), text.len());
            self.run_extended(text, 0, &mut context, &mut tokens);
            tokens
        } else {
            self.tokenize_from(text, self.initial_stack.clone(), 0)
        }
    }

    fn tokenize_with_stack(&self, text: &str, stack: Vec<String>) -> Vec<Token> {
        self.tokenize_span(text, stack, 0)
    }

    fn tokenize_span(&self, text: &str, stack: Vec<String>, base: usize) -> Vec<Token> {
        let tokens = if self.extended {
            let mut tokens = Vec::new();
            let mut context = ContextState::new(stack, text.len());
            self.run_extended(text, base, &mut context, &mut tokens);
            tokens
        } else {
            self.tokenize_from(text, stack, base)
        };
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
                    token.token_type = tt("Token.Name.Builtin.Pseudo");
                }
            }
        }
        if let Some(relabels) = &self.elixir {
            for token in &mut tokens {
                if token.token_type == "Token.Name"
                    && let Some(token_type) = relabels.get(value(token))
                {
                    token.token_type = *token_type;
                }
            }
        }
        if let Some(functions) = &self.php_functions {
            for token in &mut tokens {
                if token.token_type == "Token.Name.Other" && functions.contains(value(token)) {
                    token.token_type = tt("Token.Name.Builtin");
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
                        token_type: tt("Token.Name"),
                    });
                    out.push(Token {
                        start: dot,
                        end: dot + 1,
                        token_type: tt("Token.Punctuation"),
                    });
                    out.push(Token {
                        start: dot + 1,
                        end: token.end,
                        token_type: tt("Token.Name"),
                    });
                } else {
                    out.push(Token {
                        token_type: tt("Token.Name"),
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
            // Regole cercate per `&str`: prima il nome dello stato era
            // clonato a ogni token; ora si copia solo quando una
            // transizione ne ha bisogno (`apply_transition_from_top`).
            let Some(rules) = self.states.get(current_state(&stack)) else {
                break;
            };
            let mut matched = None;
            for rule in rules {
                if rule.default_transition {
                    continue;
                }
                if rule.line_start_only
                    && !(pos == 0 || (self.multiline && text.as_bytes()[pos - 1] == b'\n'))
                {
                    continue;
                }
                let Some(end) = rule.match_at_start(text, pos, text.len()) else {
                    continue;
                };
                let captured = if matches!(
                    rule.action,
                    Action::ByGroups(_) | Action::RstSourceCode | Action::Callback(_)
                ) {
                    // The whole remaining slice, not just the consumed span:
                    // a trailing lookahead needs the character after `end`.
                    rule.captures_at(text, pos, text.len())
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
                        apply_transition_from_top(&mut stack, transition);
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
                        token_type: tt("Token.Text.Whitespace"),
                    });
                } else {
                    tokens.push(Token {
                        start: base + pos,
                        end: base + pos + width,
                        token_type: tt("Token.Error"),
                    });
                }
                pos += width;
                continue;
            };

            match &rule.action {
                Action::Token(token_type) => tokens.push(Token {
                    start: base + pos,
                    end: base + pos + end,
                    token_type: *token_type,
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
                        rst_sourcecode(self, &mut tokens, text, base, &captures);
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
                                    start: base + start,
                                    end: base + stop,
                                    token_type: *token_type,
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
                                        &text[*start..*stop],
                                        stack,
                                        base + start,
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
                                            &text[*start..*stop],
                                            stack,
                                            base + start,
                                        ));
                                    }
                                }
                                GroupAction::Callback(_) | GroupAction::Skip => {}
                            }
                        }
                    }
                }
                Action::Callback(_) | Action::None => {}
            }

            let stack_before = (end == 0).then(|| stack.clone());
            if let Some(transition) = &rule.transition {
                apply_transition_from_top(&mut stack, transition);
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

    /// Translation of `ExtendedRegexLexer.get_tokens_unprocessed`: the
    /// position, the end bound and the state stack live in `context` and a
    /// callback may change any of them.  Offsets are relative to `text`;
    /// `base` shifts them to the caller's document.
    fn run_extended(
        &self,
        text: &str,
        base: usize,
        context: &mut ContextState,
        tokens: &mut Vec<Token>,
    ) {
        while let Some(rules) = self.states.get(current_state(&context.stack)) {
            let mut matched = None;
            for rule in rules {
                if rule.default_transition || context.pos > context.end {
                    continue;
                }
                if rule.line_start_only
                    && !(context.pos == 0
                        || (self.multiline && text.as_bytes().get(context.pos - 1) == Some(&b'\n')))
                {
                    continue;
                }
                if let Some(length) = rule.match_at_start(text, context.pos, context.end) {
                    matched = Some((rule, length));
                    break;
                }
            }

            let Some((rule, length)) = matched else {
                if let Some(default) = rules.iter().find(|rule| rule.default_transition) {
                    let before = context.stack.clone();
                    if let Some(transition) = &default.transition {
                        apply_transition_from_top(&mut context.stack, transition);
                    }
                    if context.stack != before {
                        continue;
                    }
                }
                if context.pos >= context.end {
                    break;
                }
                let character = text[context.pos..].chars().next().expect("in bounds");
                let width = character.len_utf8();
                if character == '\n' {
                    // ExtendedRegexLexer resets to `root` and reports the
                    // newline as `Text`, not `Whitespace`.
                    context.stack = vec!["root".to_string()];
                    tokens.push(Token {
                        start: base + context.pos,
                        end: base + context.pos + width,
                        token_type: tt("Token.Text"),
                    });
                } else {
                    tokens.push(Token {
                        start: base + context.pos,
                        end: base + context.pos + width,
                        token_type: tt("Token.Error"),
                    });
                }
                context.pos += width;
                continue;
            };

            let start = context.pos;
            let end = start + length;
            // Only a zero-width match or a callback can leave the position
            // unchanged; every other action sets `pos = end` (and `length > 0`
            // advances it), so the stack clone is skipped on the common
            // token path.
            let stack_before = (length == 0 || matches!(&rule.action, Action::Callback(_)))
                .then(|| context.stack.clone());
            match &rule.action {
                Action::Token(token_type) => {
                    tokens.push(Token {
                        start: base + start,
                        end: base + end,
                        token_type: *token_type,
                    });
                    context.pos = end;
                }
                Action::Callback(callback) => {
                    let captured = rule.captures_at(text, start, context.end);
                    self.run_callback(callback, text, base, context, captured, start, end, tokens);
                }
                Action::UsingSelf(override_stack) => {
                    let stack = if override_stack.is_empty() {
                        vec!["root".to_string()]
                    } else {
                        override_stack.clone()
                    };
                    let mut nested = ContextState::new(stack, end - start);
                    self.run_extended(&text[start..end], base + start, &mut nested, tokens);
                    context.pos = end;
                }
                Action::UsingOther(alias, override_stack) => {
                    if let Some(nested) = self.nested.get(alias) {
                        let stack = if override_stack.is_empty() {
                            vec!["root".to_string()]
                        } else {
                            override_stack.clone()
                        };
                        tokens.extend(nested.tokenize_span(&text[start..end], stack, base + start));
                    }
                    context.pos = end;
                }
                Action::ByGroups(groups) => {
                    if let Some(captures) = rule.captures_at(text, start, context.end) {
                        for (index, group) in groups.iter().enumerate() {
                            let Some(Some((group_start, group_end))) = captures.get(index + 1)
                            else {
                                continue;
                            };
                            if group_end <= group_start {
                                continue;
                            }
                            match group {
                                GroupAction::Token(token_type) => tokens.push(Token {
                                    start: base + group_start,
                                    end: base + group_end,
                                    token_type: *token_type,
                                }),
                                GroupAction::Callback(callback) => self.run_callback(
                                    callback,
                                    text,
                                    base,
                                    context,
                                    None,
                                    *group_start,
                                    *group_end,
                                    tokens,
                                ),
                                GroupAction::UsingSelf(override_stack) => {
                                    let stack = if override_stack.is_empty() {
                                        vec!["root".to_string()]
                                    } else {
                                        override_stack.clone()
                                    };
                                    self.run_extended(
                                        &text[*group_start..*group_end],
                                        base + group_start,
                                        &mut ContextState::new(stack, group_end - group_start),
                                        tokens,
                                    );
                                }
                                GroupAction::UsingOther(alias, override_stack) => {
                                    if let Some(nested) = self.nested.get(alias) {
                                        let stack = if override_stack.is_empty() {
                                            vec!["root".to_string()]
                                        } else {
                                            override_stack.clone()
                                        };
                                        tokens.extend(nested.tokenize_span(
                                            &text[*group_start..*group_end],
                                            stack,
                                            base + group_start,
                                        ));
                                    }
                                }
                                GroupAction::Skip => {}
                            }
                        }
                    }
                    context.pos = end;
                }
                Action::RstSourceCode | Action::None => context.pos = end,
            }

            if let Some(transition) = &rule.transition {
                apply_transition_from_top(&mut context.stack, transition);
            }
            if context.pos == start
                && stack_before
                    .as_ref()
                    .is_some_and(|before| &context.stack == before)
            {
                // No callback of the exported languages can make no progress;
                // advance one character instead of looping forever.
                context.pos = start + text[start..].chars().next().map_or(1, char::len_utf8);
            }
        }
    }

    /// One exported callback.  `match_start..match_end` are the byte spans of
    /// the current match (a group span for `bygroups` callbacks).
    #[allow(clippy::too_many_arguments)]
    fn run_callback(
        &self,
        callback: &Callback,
        text: &str,
        base: usize,
        context: &mut ContextState,
        captures: Option<CaptureSpans>,
        match_start: usize,
        match_end: usize,
        tokens: &mut Vec<Token>,
    ) {
        let matched = &text[match_start..match_end];
        let span = |index: usize| {
            captures
                .as_ref()
                .and_then(|captures| captures.get(index).copied().flatten())
        };
        match callback {
            Callback::RubyHeredoc => {
                // match: 1 = <<[-~]?, 2 = quote? 3 = name 4 = quote? 5 = rest of line
                let (start1, end1) = span(1).unwrap_or((match_start, match_start));
                push_token(tokens, base, start1, end1, tt("Token.Operator"));
                for (index, token_type) in [
                    (2, tt("Token.Literal.String.Heredoc")),
                    (3, tt("Token.Literal.String.Delimiter")),
                    (4, tt("Token.Literal.String.Heredoc")),
                ] {
                    if let Some((start, end)) = span(index) {
                        push_token(tokens, base, start, end, token_type);
                    }
                }
                let tolerant = matches!(&text[start1..end1], "<<-" | "<<~");
                let name = span(3)
                    .map(|(start, end)| text[start..end].to_string())
                    .unwrap_or_default();
                let outermost = context.heredoc.is_empty();
                context.heredoc.push((tolerant, name));
                let (start5, end5) = span(5).unwrap_or((match_end, match_end));
                context.pos = start5;
                context.end = end5;
                if context.heredoc.len() < 100 {
                    self.run_extended(text, base, context, tokens);
                } else if let Some((start, end)) = span(5) {
                    push_token(tokens, base, start, end, tt("Token.Literal.String.Heredoc"));
                }
                context.pos = match_end;
                if outermost {
                    let heredocs = std::mem::take(&mut context.heredoc);
                    for (tolerant, name) in heredocs {
                        let mut lines: Vec<(usize, usize)> = Vec::new();
                        let mut found = false;
                        let mut position = context.pos;
                        while let Some(offset) = text[position..].find('\n') {
                            let line_end = position + offset + 1;
                            let line = &text[position..line_end];
                            let check = if tolerant {
                                line.trim()
                            } else {
                                line.trim_end()
                            };
                            if check == name {
                                for (start, end) in lines.drain(..) {
                                    push_token(
                                        tokens,
                                        base,
                                        start,
                                        end,
                                        tt("Token.Literal.String.Heredoc"),
                                    );
                                }
                                push_token(
                                    tokens,
                                    base,
                                    position,
                                    line_end,
                                    tt("Token.Literal.String.Delimiter"),
                                );
                                context.pos = line_end;
                                found = true;
                                break;
                            }
                            lines.push((position, line_end));
                            position = line_end;
                        }
                        if !found {
                            let last_end = lines.last().map(|(_, end)| *end);
                            for (start, end) in lines.drain(..) {
                                push_token(tokens, base, start, end, tt("Token.Error"));
                            }
                            if let Some(last_end) = last_end {
                                context.pos = last_end;
                            }
                        }
                    }
                    context.end = text.len();
                }
            }
            Callback::RubyInterpolated { begin, end, state } => {
                if let Some((start, stop)) = span(1) {
                    push_token(tokens, base, start, stop, *begin);
                }
                if let Some((start, stop)) = span(3) {
                    let mut nested = ContextState::new(vec![state.clone()], stop - start);
                    self.run_extended(&text[start..stop], base + start, &mut nested, tokens);
                }
                if let Some((start, stop)) = span(4) {
                    push_token(tokens, base, start, stop, *end);
                }
                context.pos = match_end;
            }
            Callback::YamlSomething(token_type) => {
                if !matched.is_empty() {
                    push_token(tokens, base, match_start, match_end, *token_type);
                    context.pos = match_end;
                }
            }
            Callback::YamlResetIndent(token_type) => {
                context.yaml = YamlState::new();
                push_token(tokens, base, match_start, match_end, *token_type);
                context.pos = match_end;
            }
            Callback::YamlSaveIndent { token, start } => {
                let mut value_len = matched.chars().count() as i64;
                let mut extra_start = None;
                if *start {
                    context.yaml.next_indent = value_len;
                    if context.yaml.next_indent < context.yaml.indent {
                        while context.yaml.next_indent < context.yaml.indent {
                            match context.yaml.indent_stack.pop() {
                                Some(indent) => context.yaml.indent = indent,
                                None => {
                                    context.yaml.indent = -1;
                                    break;
                                }
                            }
                        }
                        if context.yaml.next_indent > context.yaml.indent {
                            let cut = context.yaml.indent.max(0) as usize;
                            extra_start = Some(match_start + cut);
                            value_len = cut as i64;
                        }
                    }
                } else {
                    context.yaml.next_indent += value_len;
                }
                let text_end = match_start + value_len as usize;
                if text_end > match_start {
                    push_token(tokens, base, match_start, text_end, *token);
                }
                if let Some(extra_start) = extra_start {
                    push_token(tokens, base, extra_start, match_end, tt("Token.Error"));
                }
                context.pos = match_end;
            }
            Callback::YamlSetIndent { token, implicit } => {
                if context.yaml.indent < context.yaml.next_indent {
                    context.yaml.indent_stack.push(context.yaml.indent);
                    context.yaml.indent = context.yaml.next_indent;
                }
                if !implicit {
                    context.yaml.next_indent += matched.chars().count() as i64;
                }
                push_token(tokens, base, match_start, match_end, *token);
                context.pos = match_end;
            }
            Callback::YamlSetBlockScalarIndent(token_type) => {
                context.yaml.block_scalar_indent = None;
                if matched.is_empty() {
                    return;
                }
                if let Some((start, end)) = span(1)
                    && end > start
                {
                    let increment = text[start..end].parse::<i64>().unwrap_or(0);
                    let current = context.yaml.indent.max(0);
                    context.yaml.block_scalar_indent = Some(current + increment);
                }
                push_token(tokens, base, match_start, match_end, *token_type);
                context.pos = match_end;
            }
            Callback::YamlBlockScalarEmptyLine {
                indent_token,
                content_token,
            } => {
                let length = matched.chars().count() as i64;
                if context
                    .yaml
                    .block_scalar_indent
                    .is_none_or(|indent| length <= indent)
                {
                    if !matched.is_empty() {
                        push_token(tokens, base, match_start, match_end, *indent_token);
                    }
                } else {
                    let indent = context.yaml.block_scalar_indent.unwrap_or(0) as usize;
                    push_token(
                        tokens,
                        base,
                        match_start,
                        match_start + indent,
                        *indent_token,
                    );
                    push_token(
                        tokens,
                        base,
                        match_start + indent,
                        match_end,
                        *content_token,
                    );
                }
                context.pos = match_end;
            }
            Callback::YamlBlockScalarIndent(token_type) => {
                let length = matched.chars().count() as i64;
                match context.yaml.block_scalar_indent {
                    None => {
                        if length <= context.yaml.indent.max(0) {
                            pop2(context);
                            return;
                        }
                        context.yaml.block_scalar_indent = Some(length);
                    }
                    Some(indent) => {
                        if length < indent {
                            pop2(context);
                            return;
                        }
                    }
                }
                if !matched.is_empty() {
                    push_token(tokens, base, match_start, match_end, *token_type);
                    context.pos = match_end;
                }
            }
            Callback::YamlPlainScalarIndent(token_type) => {
                let length = matched.chars().count() as i64;
                if length <= context.yaml.indent {
                    pop2(context);
                    return;
                }
                if !matched.is_empty() {
                    push_token(tokens, base, match_start, match_end, *token_type);
                    context.pos = match_end;
                }
            }
        }
    }
}

fn push_token(
    tokens: &mut Vec<Token>,
    base: usize,
    start: usize,
    end: usize,
    token_type: TokenType,
) {
    tokens.push(Token {
        start: base + start,
        end: base + end,
        token_type,
    });
}

fn pop2(context: &mut ContextState) {
    if context.stack.len() > 1 {
        context.stack.pop();
    }
    if context.stack.len() > 1 {
        context.stack.pop();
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
                token_type: tt(token_type),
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
                    token_type: tt("Token.Text.Whitespace"),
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
                token_type: tt("Token.Keyword.Constant"),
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
                    tt("Token.Literal.Number.Float")
                } else {
                    tt("Token.Literal.Number.Integer")
                },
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
                token_type: tt("Token.Punctuation"),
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
                    token_type: tt("Token.Comment.Single"),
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
                            token_type: tt("Token.Comment.Multiline"),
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
                token_type: tt("Token.Error"),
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
                        tt("Token.Name.Tag")
                    } else {
                        tt(token_type)
                    },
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
                token_type: tt("Token.Error"),
            });
        }
    }

    flush(&mut queue, &mut tokens);
    let tail = |token_type: &'static str| Token {
        start,
        end: text.len(),
        token_type: tt(token_type),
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
    let mut insertions: Vec<(usize, TokenType, String)> = Vec::new();
    let mut done = String::new();
    let mut backslash = false;
    for line in split_lines_keepends(text) {
        let special = MAKEFILE_SPECIAL.is_match(line).unwrap_or(false);
        if special || backslash {
            insertions.push((done.len(), tt("Token.Comment.Preproc"), line.to_string()));
            backslash = line.trim().ends_with('\\');
        } else if MAKEFILE_COMMENT.is_match(line).unwrap_or(false) {
            insertions.push((done.len(), tt("Token.Comment"), line.to_string()));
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
    base: usize,
    captures: &CaptureSpans,
) {
    for (index, token_type) in [
        (1, tt("Token.Punctuation")),
        (2, tt("Token.Text")),
        (3, tt("Token.Operator.Word")),
        (4, tt("Token.Punctuation")),
        (5, tt("Token.Text")),
        (6, tt("Token.Keyword")),
        (7, tt("Token.Text")),
    ] {
        if let Some((start, end)) = capture(captures, index)
            && end > start
        {
            tokens.push(Token {
                start: base + start,
                end: base + end,
                token_type,
            });
        }
    }
    let Some((indent_start, indent_end)) = capture(captures, 8) else {
        return;
    };
    let code_start = indent_start;
    let code_end = capture(captures, 11)
        .map(|(_, end)| end)
        .unwrap_or(indent_end);
    let code = &text[code_start..code_end];
    let indention = &text[indent_start..indent_end];
    let indent_size = indention.len();

    let language = capture(captures, 6)
        .map(|(start, end)| text[start..end].trim())
        .unwrap_or("");
    if let Some(nested) = lexer.nested.get(language) {
        emit_rst_code(nested, tokens, code, indent_size, base + code_start);
        return;
    }
    if let Some(nested) = lexer.rst_nested(language) {
        emit_rst_code(&nested, tokens, code, indent_size, base + code_start);
        return;
    }
    tokens.push(Token {
        start: base + code_start,
        end: base + code_end,
        token_type: tt("Token.Literal.String"),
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
    let mut insertions: Vec<(usize, TokenType, String)> = Vec::new();
    for line in split_lines_keepends(code) {
        if line.len() > indent_size {
            insertions.push((
                dedented.len(),
                tt("Token.Text"),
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
fn do_insertions(insertions: Vec<(usize, TokenType, String)>, tokens: Vec<Token>) -> Vec<Token> {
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
                    token_type: token.token_type,
                });
                realpos += cut - oldi;
            }
            let inserted_len = value.len();
            out.push(Token {
                start: realpos,
                end: realpos + inserted_len,
                token_type: *token_type,
            });
            realpos += inserted_len;
            oldi = cut.max(oldi);
            current = iter.next();
        }
        if oldi < length {
            out.push(Token {
                start: realpos,
                end: realpos + (length - oldi),
                token_type: token.token_type,
            });
            realpos += length - oldi;
        }
    }
    while let Some((_, token_type, value)) = current {
        let inserted_len = value.len();
        out.push(Token {
            start: realpos,
            end: realpos + inserted_len,
            token_type,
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
fn apply_state_name(stack: &mut Vec<String>, name: &str) {
    if name == "#push" {
        let current = stack.last().cloned().unwrap_or_else(|| "root".to_string());
        stack.push(current);
    } else if let Some(count) = name.strip_prefix("#pop:") {
        pop_state(stack, count.parse().unwrap_or(1));
    } else if name == "#pop" {
        pop_state(stack, 1);
    } else {
        stack.push(name.to_string());
    }
}

/// Nome dello stato in cima allo stack (`root` se vuoto).
fn current_state(stack: &[String]) -> &str {
    stack.last().map_or("root", String::as_str)
}

/// [`StateOp`] applicata con lo stato corrente preso dalla cima dello stack:
/// niente `to_string()` del nome corrente per le transizioni `push` normali,
/// che non lo usano (`#push` lo legge dallo stack al momento dell'uso).
fn apply_transition_from_top(stack: &mut Vec<String>, transition: &StateOp) {
    match transition {
        StateOp::Pop(count) => pop_state(stack, *count),
        StateOp::PushCurrent => {
            let current = stack.last().cloned().unwrap_or_else(|| "root".to_string());
            stack.push(current);
        }
        StateOp::Push(states) => {
            for name in states {
                apply_state_name(stack, name);
            }
        }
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
            verbose: false,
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
    fn ruby_heredocs_and_interpolation_use_the_lexer_context() {
        let lexer = Lexer::from_tables(TABLES_JSON, "ruby").expect("ruby lexer");
        let tokens = lexer.tokenize("x = <<~EOS\n  ciao #{nome}\nEOS\ny = %r{a#{b}}i\n");
        let types: Vec<&str> = tokens.iter().map(|t| t.token_type.as_str()).collect();
        assert!(
            types
                .iter()
                .filter(|ty| **ty == "Token.Literal.String.Heredoc")
                .count()
                >= 2,
            "{types:?}"
        );
        assert!(
            types.contains(&"Token.Literal.String.Interpol"),
            "{types:?}"
        );
        assert!(types.contains(&"Token.Literal.String.Regex"), "{types:?}");
    }

    #[test]
    fn yaml_block_scalars_follow_the_indentation_context() {
        let lexer = Lexer::from_tables(TABLES_JSON, "yaml").expect("yaml lexer");
        let tokens = lexer.tokenize("a: |\n  riga\n  altra\nb: 1\n");
        let types: Vec<&str> = tokens.iter().map(|t| t.token_type.as_str()).collect();
        assert!(
            types
                .iter()
                .filter(|ty| **ty == "Token.Literal.Scalar.Plain" || **ty == "Token.Name.Constant")
                .count()
                >= 2,
            "{types:?}"
        );
        assert!(types.contains(&"Token.Name.Tag"), "{types:?}");
    }

    #[test]
    fn an_escaped_backslash_before_a_quote_is_not_a_quote_escape() {
        // Ruby's `[^\\'#]` excludes backslash, quote and hash; a naive
        // `\'` -> `'` rewrite would drop the backslash from the class.
        assert_eq!(unescape_quote(r"[^\\'#]+"), r"[^\\'#]+");
        assert_eq!(unescape_quote(r"\'"), "'");
        assert_eq!(unescape_quote(r"\\\'"), r"\\'");
    }

    #[test]
    fn context_is_needed_for_lookbehinds_and_absolute_start() {
        assert!(needs_context(r"(?<![\w)\]}])(<<)"));
        assert!(needs_context(r"(?:^|(?<=[=<>~!:]))(\s*)(/)"));
        assert!(needs_context(r"a(?<=a)"));
        assert!(needs_context(r"\A#!.+$"));
        assert!(!needs_context(r"[(?<=](?=x)"));
        // An escaped backslash does not hide a real lookbehind after it.
        assert!(needs_context(r"\\(?<=a)"));
        assert!(!needs_context(r"def(?=[*%&])"));
        assert!(!needs_context(r"[\A]"));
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

    /// Every anchored rule of every lexer, at every char boundary of a mixed
    /// corpus: the optimised decision (guard / literal prefix) equals the
    /// plain `fancy-regex` match of the original pattern.  Lookbehind rules
    /// take the contextual path, whose semantics are Python's `re.match`.
    /// The differential tests pin that path against Pygments itself.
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
                if rule.contextual.is_some() || !rule.fancy || !seen.insert(rule.source.clone()) {
                    continue;
                }
                for (pos, _) in text.char_indices() {
                    let slice = &text[pos..];
                    let expected = match reference.find(slice) {
                        Ok(Some((0, end))) => Some(end),
                        _ => None,
                    };
                    assert_eq!(
                        rule.match_at_start(&text, pos, text.len()),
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
                .filter(|rule| rule.fancy && rule.contextual.is_none() && rule.guard.is_none())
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

#[cfg(test)]
mod shared_tests {
    use super::*;

    /// Two documents of the same language share one compiled lexer; once
    /// both are gone the next request compiles a fresh one.
    #[test]
    fn shared_lexers_are_reused_while_alive_and_then_freed() {
        let first = Lexer::shared("python").expect("python");
        let second = Lexer::shared("python").expect("python");
        assert!(Arc::ptr_eq(&first, &second), "compiled twice");
        let weak = Arc::downgrade(&first);
        drop((first, second));
        assert!(weak.upgrade().is_none(), "kept alive by the cache");
        let tokens = Lexer::shared("python")
            .unwrap()
            .tokenize("def f():\n    return 1\n");
        assert!(!tokens.is_empty());
        assert!(Lexer::shared("no-such-language").is_err());
    }
}
