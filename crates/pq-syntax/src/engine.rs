//! Interpreter for the Pygments `RegexLexer` tables exported by U0.
//!
//! Only the subset used by the editor's 12 languages lives here: ordered
//! state rules, `include`, token/bygroups actions, push/pop/push_current and
//! the fallback `default` transition.  Patterns are compiled with
//! `pq_regex::python_compat` so Python's classes and anchors are preserved.
//!
//! Offsets are **bytes**; the Python oracle reports character offsets.  The
//! differential corpus is ASCII for now; the binding can convert later.

use std::collections::{HashMap, HashSet};

use pq_regex::python_compat::{CompiledRegex, Engine, Flags, RegexError};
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
    Skip,
}

enum Action {
    None,
    Token(String),
    ByGroups(Vec<GroupAction>),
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
    /// Linear regex every match must start with, used to avoid a full
    /// `fancy-regex` scan when a lookaround is present.
    guard: Option<Regex>,
    fancy: bool,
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
    /// `re.MULTILINE` from the Pygments lexer flags.
    multiline: bool,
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
}

#[derive(Deserialize)]
struct GroupJson {
    #[serde(default)]
    kind: String,
    #[serde(default)]
    token: String,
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

fn action_from(json: Option<&ActionJson>) -> Action {
    let Some(json) = json else {
        return Action::None;
    };
    match json.kind.as_str() {
        "token" => Action::Token(json.token.clone().unwrap_or_default()),
        "bygroups" => Action::ByGroups(
            json.groups
                .iter()
                .map(|group| match group {
                    Some(group) if group.kind == "token" => GroupAction::Token(group.token.clone()),
                    Some(group) if group.kind == "using" => {
                        GroupAction::UsingSelf(group.stack.clone())
                    }
                    _ => GroupAction::Skip,
                })
                .collect(),
        ),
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

/// Pygments' `[^\\W\\d]` = word characters minus decimal digits.  The generic
/// translator rejects `\\W` inside a class; this exact set is equivalent.
fn translate_pattern(pattern: &str) -> String {
    // Python allows escaping a quote inside a character class; Rust rejects
    // the unknown escape.  The escape is semantically a no-op.
    let pattern = pattern.replace("\\'", "'");
    pattern
        .replace(r"[^\W\d]", r"[\p{L}\p{Nl}\p{No}_]")
        .replace(r"[^\S\n]", r"[\t\x0b\f\r\x1c-\x1f \x85\p{Z}]")
        .replace(r"[\w\W]", r"(?s:.)")
}

/// Longest literal prefix that every match must start with.  Stops at the
/// first metacharacter, group, class or escape that is not a literal.
fn literal_prefix(pattern: &str) -> String {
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
        for prefix in ["(?<=", "(?<!", "(?=", "(?!" ] {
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
                guard: None,
                fancy: false,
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
                let (pattern, line_start_only) = match pattern.strip_prefix('^') {
                    Some(rest) => (rest, true),
                    None => (pattern.as_str(), false),
                };
                let prefix = literal_prefix(pattern);
                let anchored = format!(r"\A(?:{})", translate_pattern(pattern));
                let regex = CompiledRegex::new_with(&anchored, flags, false)?;
                let fancy = regex.classification().engine == Engine::Fancy;
                let guard = if fancy {
                    fancy_guard(pattern, flags)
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
                    guard,
                    fancy,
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
    let functions = value.get("tables")?.get("php")?.get("functions")?.as_array()?;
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
        let lexer = tables
            .lexers
            .into_iter()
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
        Ok(Self {
            states,
            initial_stack: if lexer.initial_stack.is_empty() {
                vec!["root".to_string()]
            } else {
                lexer.initial_stack
            },
            cocoa: cocoa_names(filters_json, alias),
            elixir: elixir_relabels(filters_json, alias),
            php_functions: php_functions(filters_json, alias),
            multiline: flags.multiline,
        })
    }

    /// Pygments `get_tokens_unprocessed`, as byte spans.
    pub fn tokenize(&self, text: &str) -> Vec<Token> {
        let mut tokens = self.tokenize_from(text, self.initial_stack.clone(), 0);
        if let Some(cocoa) = &self.cocoa {
            for token in &mut tokens {
                if (token.token_type == "Token.Name" || token.token_type == "Token.Name.Class")
                    && cocoa.contains(&text[token.start..token.end])
                {
                    token.token_type = "Token.Name.Builtin.Pseudo".to_string();
                }
            }
        }
        if let Some(relabels) = &self.elixir {
            for token in &mut tokens {
                if token.token_type == "Token.Name"
                    && let Some(token_type) = relabels.get(&text[token.start..token.end])
                {
                    token.token_type = token_type.clone();
                }
            }
        }
        if let Some(functions) = &self.php_functions {
            for token in &mut tokens {
                if token.token_type == "Token.Name.Other"
                    && functions.contains(&text[token.start..token.end])
                {
                    token.token_type = "Token.Name.Builtin".to_string();
                }
            }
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
                    && !(pos == 0
                        || (self.multiline && text.as_bytes()[pos - 1] == b'\n'))
                {
                    continue;
                }
                let slice = &text[pos..];
                if rule.fancy {
                    if !rule.prefix.is_empty() && !slice.starts_with(&rule.prefix) {
                        continue;
                    }
                    if let Some(guard) = &rule.guard
                        && !guard.is_match(slice)
                    {
                        continue;
                    }
                }
                let Ok(Some((start, end))) = regex.find(slice) else {
                    continue;
                };
                if start != 0 {
                    continue;
                }
                let captured = if matches!(rule.action, Action::ByGroups(_)) {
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
                                GroupAction::Skip => {}
                            }
                        }
                    }
                }
                Action::None => {}
            }

            if let Some(transition) = &rule.transition {
                apply_transition(&mut stack, &state, transition);
            }
            pos += end.max(1);
        }
        tokens
    }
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
