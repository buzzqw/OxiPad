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

use pq_regex::python_compat::{CompiledRegex, Flags, RegexError};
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
}

/// A compiled lexer ready to tokenize.
pub struct Lexer {
    states: HashMap<String, Vec<Rule>>,
    initial_stack: Vec<String>,
    /// Swift's `get_tokens_unprocessed` post-filter.
    cocoa: Option<HashSet<String>>,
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
            }),
            _ => {
                let Some(pattern) = &rule.pattern else {
                    continue;
                };
                // Exact word boundaries force fancy-regex; on the ASCII code
                // corpus Rust's linear boundary is identical.  `\A(?:...)`
                // anchors the match at the current position like Python's
                // `re.match`, instead of scanning the rest of the document.
                let anchored = format!(r"\A(?:{})", translate_pattern(pattern));
                let regex = CompiledRegex::new_with(&anchored, flags, false)?;
                out.push(Rule {
                    regex: Some(regex),
                    action: action_from(rule.action.as_ref()),
                    transition: transition_from(rule.new_state.as_ref()),
                    default_transition: false,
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
                let slice = &text[pos..];
                let Ok(Some((start, end))) = regex.find(slice) else {
                    continue;
                };
                if start != 0 {
                    continue;
                }
                let captured = if matches!(rule.action, Action::ByGroups(_)) {
                    regex.captures(&text[pos..pos + end]).ok().flatten()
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

fn apply_transition(stack: &mut Vec<String>, current: &str, transition: &StateOp) {
    match transition {
        StateOp::Push(states) => stack.extend(states.iter().cloned()),
        StateOp::PushCurrent => stack.push(current.to_string()),
        StateOp::Pop(count) => {
            for _ in 0..*count {
                if stack.len() > 1 {
                    stack.pop();
                }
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
