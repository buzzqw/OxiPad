//! Zed-compatible `tasks.json` reader (clean-room, per the Zed docs):
//! a JSON array of task-template objects with `label` and `command`.
//!
//! Format tolerated here (strict JSON, no comments): unknown fields are
//! ignored, every optional field falls back to a default, and entries
//! missing `label` or `command` are skipped instead of failing the file.
//!
//! Variable substitution supports both spellings: Zed's `$ZED_FILE` /
//! `${ZED_FILE}` (braced and unbraced) and OxiPad's existing `${FILE}`
//! style (plus `$(FILE)` for the names [`crate::expand_vars`] knows).
//! `${VAR:default}` supplies a fallback. If a *known* variable (one of
//! the [`TaskContext`] values) is referenced but has no value and no
//! default is given, [`resolve`] returns `None` — the task is skipped,
//! matching Zed semantics. Unknown `$FOO` names are environment
//! passthrough: they are replaced from the context env map or the
//! process environment when present, and left literal otherwise (so a
//! shell can still expand them); `${FOO:default}` falls back to the
//! default when no such environment variable exists.
//!
//! This module never spawns processes: it produces plain
//! [`ResolvedTask`] values the desktop can execute later.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// When the task panel is shown (`reveal` in `tasks.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reveal {
    /// Always show the panel.
    #[default]
    Always,
    /// Show the panel without taking focus.
    NoFocus,
    /// Never show the panel automatically.
    Never,
}

impl Reveal {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Always => "always",
            Self::NoFocus => "no_focus",
            Self::Never => "never",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Self {
        match normalize_tag(text).as_str() {
            "no_focus" | "nofocus" => Self::NoFocus,
            "never" => Self::Never,
            _ => Self::Always,
        }
    }
}

/// When the task panel is hidden after the run (`hide` in `tasks.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Hide {
    /// Never hide the panel automatically.
    #[default]
    Never,
    /// Always hide the panel when the task finishes.
    Always,
    /// Hide the panel only when the task succeeds.
    OnSuccess,
}

impl Hide {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Never => "never",
            Self::Always => "always",
            Self::OnSuccess => "on_success",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Self {
        match normalize_tag(text).as_str() {
            "always" => Self::Always,
            "on_success" | "onsuccess" => Self::OnSuccess,
            _ => Self::Never,
        }
    }
}

/// Which buffers to save before running (`save` in `tasks.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SaveAction {
    /// Save nothing (Zed default).
    #[default]
    None,
    /// Save the current buffer only.
    Current,
    /// Save all buffers.
    All,
}

impl SaveAction {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Current => "current",
            Self::All => "all",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Self {
        match normalize_tag(text).as_str() {
            "current" => Self::Current,
            "all" => Self::All,
            _ => Self::None,
        }
    }
}

fn normalize_tag(text: &str) -> String {
    text.trim().to_ascii_lowercase().replace(['-', ' '], "_")
}

/// How the command's shell is chosen (`shell` in `tasks.json`).
///
/// Zed serialises this as the string `"system"` or as an object
/// `{"program": "...", "args": [...]}`; both spellings are tolerated
/// here, as is a bare program name in a string.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Shell {
    /// Use the system shell.
    #[default]
    System,
    /// Run the command through a specific program.
    Program { program: String, args: Vec<String> },
}

impl Shell {
    #[must_use]
    pub fn is_system(&self) -> bool {
        matches!(self, Self::System)
    }

    /// The wrapper program, if a specific shell program was requested.
    #[must_use]
    pub fn program(&self) -> Option<&str> {
        match self {
            Self::System => None,
            Self::Program { program, .. } if !program.is_empty() => Some(program),
            Self::Program { .. } => None,
        }
    }

    /// Extra arguments for the wrapper program (empty for `System`).
    #[must_use]
    pub fn args(&self) -> &[String] {
        match self {
            Self::System => &[],
            Self::Program { args, .. } => args,
        }
    }

    fn from_json(value: &Value) -> Self {
        match value {
            Value::String(text) => {
                let text = text.trim();
                if text.eq_ignore_ascii_case("system") || text.is_empty() {
                    Self::System
                } else {
                    // "program" on its own, or a bare program name/path.
                    Self::Program {
                        program: if text.eq_ignore_ascii_case("program") {
                            String::new()
                        } else {
                            text.to_string()
                        },
                        args: Vec::new(),
                    }
                }
            }
            Value::Object(object) => {
                let program = object
                    .get("program")
                    .and_then(value_to_string)
                    .unwrap_or_default();
                let args = object.get("args").map(string_list).unwrap_or_default();
                if program.eq_ignore_ascii_case("system") && args.is_empty() {
                    Self::System
                } else {
                    Self::Program { program, args }
                }
            }
            // `true`/anything else unspecified: system shell.
            _ => Self::System,
        }
    }
}

/// One task template, as written in `tasks.json` (before substitution).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskTemplate {
    pub label: String,
    pub command: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub cwd: Option<String>,
    pub shell: Shell,
    pub reveal: Reveal,
    pub hide: Hide,
    /// Zed defaults to showing the summary; missing field = `true`.
    pub show_summary: bool,
    /// Zed defaults to showing the command; missing field = `true`.
    pub show_command: bool,
    pub save: SaveAction,
    pub tags: Vec<String>,
    pub use_new_terminal: bool,
    pub allow_concurrent_runs: bool,
}

impl Default for TaskTemplate {
    fn default() -> Self {
        Self {
            label: String::new(),
            command: String::new(),
            args: Vec::new(),
            env: BTreeMap::new(),
            cwd: None,
            shell: Shell::System,
            reveal: Reveal::Always,
            hide: Hide::Never,
            show_summary: true,
            show_command: true,
            save: SaveAction::None,
            tags: Vec::new(),
            use_new_terminal: false,
            allow_concurrent_runs: false,
        }
    }
}

impl TaskTemplate {
    /// Template from one JSON object; `None` when `label` or `command`
    /// is missing/empty (the entry is then skipped, not fatal).
    #[must_use]
    pub fn from_json(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        let label = object.get("label").and_then(value_to_string)?;
        let command = object.get("command").and_then(value_to_string)?;
        if label.trim().is_empty() || command.trim().is_empty() {
            return None;
        }
        let cwd = object
            .get("cwd")
            .and_then(value_to_string)
            .filter(|text| !text.trim().is_empty());
        Some(Self {
            label,
            command,
            args: object.get("args").map(string_list).unwrap_or_default(),
            env: object.get("env").map(env_value).unwrap_or_default(),
            cwd,
            shell: object
                .get("shell")
                .map(Shell::from_json)
                .unwrap_or_default(),
            reveal: object
                .get("reveal")
                .and_then(Value::as_str)
                .map(Reveal::parse)
                .unwrap_or_default(),
            hide: object
                .get("hide")
                .and_then(Value::as_str)
                .map(Hide::parse)
                .unwrap_or_default(),
            show_summary: bool_field(object.get("show_summary"), true),
            show_command: bool_field(object.get("show_command"), true),
            save: object
                .get("save")
                .and_then(Value::as_str)
                .map(SaveAction::parse)
                .unwrap_or_default(),
            tags: object.get("tags").map(string_list).unwrap_or_default(),
            use_new_terminal: bool_field(object.get("use_new_terminal"), false),
            allow_concurrent_runs: bool_field(object.get("allow_concurrent_runs"), false),
        })
    }

    /// Substitute variables with `ctx`; `None` means "skip this task"
    /// (a required variable had no value and no default).
    #[must_use]
    pub fn resolve(&self, ctx: &TaskContext) -> Option<ResolvedTask> {
        resolve(self, ctx)
    }
}

/// Values available for variable substitution. Every field is optional;
/// values derivable from `file` (dirname, filename, stem, relative
/// path, extension) are filled in automatically when still `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TaskContext {
    /// Absolute path of the current file (`$ZED_FILE`, `${FILE}`).
    pub file: Option<PathBuf>,
    /// Path relative to the worktree root (`$ZED_RELATIVE_FILE`).
    pub relative_file: Option<PathBuf>,
    /// Directory containing the file (`$ZED_DIRNAME`, `${DIR}`).
    pub dirname: Option<PathBuf>,
    /// File name with extension (`$ZED_FILENAME`, `${FILENAME}`).
    pub filename: Option<String>,
    /// File stem without extension (`$ZED_STEM`, `${BASENAME}`).
    pub stem: Option<String>,
    /// Worktree/project root (`$ZED_WORKTREE_ROOT`).
    pub worktree_root: Option<PathBuf>,
    /// 1-based cursor row (`$ZED_ROW`, `${LINE}`).
    pub row: Option<usize>,
    /// 1-based cursor column (`$ZED_COLUMN`, `${COL}`).
    pub column: Option<usize>,
    /// Current selection text (`$ZED_SELECTED_TEXT`).
    pub selected_text: Option<String>,
    /// Symbol at the cursor (`$ZED_SYMBOL`).
    pub symbol: Option<String>,
    /// Language name of the current file (`$ZED_LANGUAGE`).
    pub language: Option<String>,
    /// Extra environment for unknown `$FOO` passthrough, consulted
    /// before the process environment (useful for tests/callers).
    pub env: BTreeMap<String, String>,
}

impl TaskContext {
    /// Context with only a current file (the rest is derived).
    #[must_use]
    pub fn new(file: impl Into<PathBuf>) -> Self {
        Self {
            file: Some(file.into()),
            ..Self::default()
        }
    }

    /// Context with a current file and a worktree root.
    #[must_use]
    pub fn from_file(file: impl Into<PathBuf>, worktree_root: impl Into<PathBuf>) -> Self {
        Self {
            file: Some(file.into()),
            worktree_root: Some(worktree_root.into()),
            ..Self::default()
        }
    }
}

/// Alias for [`TaskContext`].
pub type ResolveContext = TaskContext;

/// A task after variable substitution: a plain, executable value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTask {
    pub label: String,
    pub command: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub cwd: Option<PathBuf>,
    pub shell: Shell,
    pub reveal: Reveal,
    pub hide: Hide,
    pub show_summary: bool,
    pub show_command: bool,
    pub save: SaveAction,
    pub tags: Vec<String>,
    pub use_new_terminal: bool,
    pub allow_concurrent_runs: bool,
}

impl ResolvedTask {
    /// One display/executable line: the (optional) shell program and its
    /// args, then the command, then the args — each token shell-quoted
    /// with [`crate::quote_shell_value`], except a command that already
    /// contains spaces/shell syntax, which is kept verbatim as the
    /// prefix (Zed tasks often put a whole line in `command`).
    #[must_use]
    pub fn shell_line(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Shell::Program { program, args } = &self.shell {
            if !program.is_empty() {
                parts.push(crate::quote_shell_value(program, false));
            }
            parts.extend(args.iter().map(|arg| crate::quote_shell_value(arg, false)));
        }
        if crate::command_needs_shell(&self.command) || self.command.contains(char::is_whitespace) {
            parts.push(self.command.clone());
        } else {
            parts.push(crate::quote_shell_value(&self.command, false));
        }
        parts.extend(
            self.args
                .iter()
                .map(|arg| crate::quote_shell_value(arg, false)),
        );
        parts.join(" ")
    }

    /// Alias for [`ResolvedTask::shell_line`].
    #[must_use]
    pub fn display(&self) -> String {
        self.shell_line()
    }
}

/// All variable names (aliases included) that count as *known*:
/// referencing one without a value (and without a default) skips the task.
const KNOWN_NAMES: &[&str] = &[
    "ZED_FILE",
    "FILE",
    "ZED_RELATIVE_FILE",
    "RELATIVE_FILE",
    "ZED_RELATIVE_PATH",
    "RELATIVE_PATH",
    "ZED_DIRNAME",
    "DIRNAME",
    "DIR",
    "ZED_FILENAME",
    "FILENAME",
    "ZED_FILE_NAME",
    "ZED_STEM",
    "STEM",
    "BASENAME",
    "ZED_BASENAME",
    "ZED_BASEFILE",
    "BASEFILE",
    "ZED_EXTENSION",
    "EXTENSION",
    "EXT",
    "ZED_WORKTREE_ROOT",
    "WORKTREE_ROOT",
    "ZED_WORKTREE",
    "WORKTREE",
    "ROOT",
    "ZED_ROW",
    "ROW",
    "LINE",
    "ZED_LINE",
    "ZED_COLUMN",
    "COLUMN",
    "COL",
    "ZED_COL",
    "ZED_SELECTED_TEXT",
    "SELECTED_TEXT",
    "ZED_SYMBOL",
    "SYMBOL",
    "ZED_LANGUAGE",
    "LANGUAGE",
];

fn is_known(name: &str) -> bool {
    KNOWN_NAMES.contains(&name.to_ascii_uppercase().as_str())
}

fn insert_nonempty(values: &mut BTreeMap<String, String>, key: &str, value: String) {
    if !value.is_empty() {
        values.insert(key.to_string(), value);
    }
}

/// The known-variable table derived from `ctx` (explicit fields win over
/// values derived from `file`).
fn context_values(ctx: &TaskContext) -> BTreeMap<String, String> {
    let mut values: BTreeMap<String, String> = BTreeMap::new();
    let file = ctx.file.as_deref();

    let file_text = file
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    insert_nonempty(&mut values, "FILE", file_text.clone());
    insert_nonempty(&mut values, "ZED_FILE", file_text.clone());

    let dirname = ctx
        .dirname
        .clone()
        .or_else(|| file.and_then(Path::parent).map(Path::to_path_buf));
    let dirname_text = dirname.as_deref().map(path_display).unwrap_or_default();
    for key in ["DIR", "DIRNAME", "ZED_DIRNAME"] {
        insert_nonempty(&mut values, key, dirname_text.clone());
    }

    let filename = ctx.filename.clone().unwrap_or_else(|| {
        file.and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    for key in ["FILENAME", "ZED_FILENAME", "ZED_FILE_NAME"] {
        insert_nonempty(&mut values, key, filename.clone());
    }

    let stem = ctx.stem.clone().unwrap_or_else(|| {
        file.and_then(Path::file_stem)
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    for key in ["STEM", "BASENAME", "ZED_STEM", "ZED_BASENAME"] {
        insert_nonempty(&mut values, key, stem.clone());
    }

    let extension = file
        .and_then(Path::extension)
        .map(|ext| format!(".{}", ext.to_string_lossy()))
        .unwrap_or_default();
    for key in ["EXT", "EXTENSION", "ZED_EXTENSION"] {
        insert_nonempty(&mut values, key, extension.clone());
    }

    if !dirname_text.is_empty() && !stem.is_empty() {
        let basefile = format!("{dirname_text}/{stem}");
        insert_nonempty(&mut values, "BASEFILE", basefile.clone());
        insert_nonempty(&mut values, "ZED_BASEFILE", basefile);
    }

    let relative = ctx
        .relative_file
        .as_deref()
        .map(|path| path.display().to_string())
        .filter(|text| !text.is_empty())
        .or_else(|| match (file, ctx.worktree_root.as_deref()) {
            (Some(file), Some(root)) => Some(
                file.strip_prefix(root)
                    .map_or_else(|_| file.display().to_string(), |p| p.display().to_string()),
            ),
            (Some(file), None) => Some(file.display().to_string()),
            _ => None,
        })
        .unwrap_or_default();
    for key in [
        "RELATIVE_FILE",
        "ZED_RELATIVE_FILE",
        "RELATIVE_PATH",
        "ZED_RELATIVE_PATH",
    ] {
        insert_nonempty(&mut values, key, relative.clone());
    }

    let worktree = ctx
        .worktree_root
        .as_deref()
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    for key in [
        "WORKTREE_ROOT",
        "ZED_WORKTREE_ROOT",
        "WORKTREE",
        "ZED_WORKTREE",
    ] {
        insert_nonempty(&mut values, key, worktree.clone());
    }
    // `${ROOT}` in OxiPad's existing style is the root file; fall back to
    // the current file when no worktree root is known.
    let root = if worktree.is_empty() {
        file_text.clone()
    } else {
        worktree.clone()
    };
    insert_nonempty(&mut values, "ROOT", root);

    if let Some(row) = ctx.row {
        let text = row.to_string();
        for key in ["ROW", "LINE", "ZED_ROW", "ZED_LINE"] {
            values.insert(key.to_string(), text.clone());
        }
    }
    if let Some(column) = ctx.column {
        let text = column.to_string();
        for key in ["COLUMN", "COL", "ZED_COLUMN", "ZED_COL"] {
            values.insert(key.to_string(), text.clone());
        }
    }
    if let Some(text) = ctx.selected_text.as_deref() {
        insert_nonempty(&mut values, "SELECTED_TEXT", text.to_string());
        insert_nonempty(&mut values, "ZED_SELECTED_TEXT", text.to_string());
    }
    if let Some(text) = ctx.symbol.as_deref() {
        insert_nonempty(&mut values, "SYMBOL", text.to_string());
        insert_nonempty(&mut values, "ZED_SYMBOL", text.to_string());
    }
    if let Some(text) = ctx.language.as_deref() {
        insert_nonempty(&mut values, "LANGUAGE", text.to_string());
        insert_nonempty(&mut values, "ZED_LANGUAGE", text.to_string());
    }
    values
}

fn path_display(path: &Path) -> String {
    if path.as_os_str().is_empty() {
        ".".to_string()
    } else {
        path.display().to_string()
    }
}

enum TokenOutcome {
    Value(String),
    /// Unknown variable left for the shell to expand (never quoted).
    Literal(String),
    /// A required known variable had no value and no default.
    Skip,
}

/// Resolve one `$NAME` / `${NAME}` / `${NAME:default}` token.
fn token_value(
    name: &str,
    default: Option<&str>,
    literal: &str,
    ctx: &TaskContext,
    values: &BTreeMap<String, String>,
) -> TokenOutcome {
    if is_known(name) {
        if let Some(value) = values.get(&name.to_ascii_uppercase()) {
            return TokenOutcome::Value(value.clone());
        }
        if let Some(default) = default {
            return substitute_into(default, ctx, values)
                .map_or(TokenOutcome::Skip, TokenOutcome::Value);
        }
        return TokenOutcome::Skip;
    }
    // Unknown name: environment passthrough.
    if let Some(value) = ctx.env.get(name) {
        return TokenOutcome::Value(value.clone());
    }
    if let Some(default) = default {
        return substitute_into(default, ctx, values)
            .map_or(TokenOutcome::Skip, TokenOutcome::Value);
    }
    TokenOutcome::Literal(literal.to_string())
}

fn utf8_len(first: u8) -> usize {
    if first < 0x80 {
        1
    } else if first >= 0xF0 {
        4
    } else if first >= 0xE0 {
        3
    } else {
        2
    }
}

/// Substitute variables in `input`; `None` = a required known variable
/// was missing (the caller skips the task).
fn substitute_into(
    input: &str,
    ctx: &TaskContext,
    values: &BTreeMap<String, String>,
) -> Option<String> {
    substitute_into_mode(input, ctx, values, false)
}

fn track_quote_state(text: &str, quote: &mut Option<u8>) {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let byte = bytes[i];
        match *quote {
            Some(active) => {
                if byte == b'\\' && active == b'"' {
                    i += 1;
                } else if byte == active {
                    *quote = None;
                }
            }
            None => match byte {
                b'\'' | b'"' => *quote = Some(byte),
                b'\\' => i += 1,
                _ => {}
            },
        }
        i += 1;
    }
}

fn quote_for_shell(text: &str, quote: Option<u8>) -> String {
    match quote {
        Some(b'\'') => text.replace('\'', "'\\''"),
        Some(b'"') => {
            let mut out = String::with_capacity(text.len());
            for ch in text.chars() {
                if matches!(ch, '\\' | '"' | '$' | '`') {
                    out.push('\\');
                }
                out.push(ch);
            }
            out
        }
        _ => crate::quote_shell_value(text, false),
    }
}

fn substitute_into_mode(
    input: &str,
    ctx: &TaskContext,
    values: &BTreeMap<String, String>,
    quote_values: bool,
) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    let mut shell_quote: Option<u8> = None;
    while i < bytes.len() {
        if bytes[i] != b'$' {
            let len = utf8_len(bytes[i]).min(bytes.len() - i);
            // `len` is a char boundary because `$`/names are ASCII and we
            // always advance over whole UTF-8 chars here.
            let piece = &input[i..i + len];
            if quote_values {
                track_quote_state(piece, &mut shell_quote);
            }
            out.push_str(piece);
            i += len;
            continue;
        }
        // `${NAME}` / `${NAME:default}` / `${NAME:-default}`
        if bytes.get(i + 1) == Some(&b'{') {
            let Some(close) = bytes[i + 2..].iter().position(|b| *b == b'}') else {
                out.push('$');
                i += 1;
                continue;
            };
            let close = i + 2 + close;
            let inner = &input[i + 2..close];
            let (name, default) = match inner.split_once(':') {
                Some((name, rest)) => (name, Some(rest.strip_prefix('-').unwrap_or(rest))),
                None => (inner, None),
            };
            let literal = &input[i..=close];
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                if quote_values {
                    track_quote_state(literal, &mut shell_quote);
                }
                out.push_str(literal);
            } else {
                match token_value(name, default, literal, ctx, values) {
                    TokenOutcome::Value(text) => {
                        if quote_values {
                            out.push_str(&quote_for_shell(&text, shell_quote));
                        } else {
                            out.push_str(&text);
                        }
                    }
                    TokenOutcome::Literal(text) => {
                        if quote_values {
                            track_quote_state(&text, &mut shell_quote);
                        }
                        out.push_str(&text);
                    }
                    TokenOutcome::Skip => return None,
                }
            }
            i = close + 1;
            continue;
        }
        // `$(NAME)`, OxiPad's existing parenthesis style — known names only;
        // anything else is shell command substitution and stays literal.
        if bytes.get(i + 1) == Some(&b'(') {
            let Some(close) = bytes[i + 2..].iter().position(|b| *b == b')') else {
                out.push('$');
                i += 1;
                continue;
            };
            let close = i + 2 + close;
            let name = input[i + 2..close].trim();
            let literal = &input[i..=close];
            if is_known(name) {
                match token_value(name, None, literal, ctx, values) {
                    TokenOutcome::Value(text) => {
                        if quote_values {
                            out.push_str(&quote_for_shell(&text, shell_quote));
                        } else {
                            out.push_str(&text);
                        }
                    }
                    TokenOutcome::Literal(text) => {
                        if quote_values {
                            track_quote_state(&text, &mut shell_quote);
                        }
                        out.push_str(&text);
                    }
                    TokenOutcome::Skip => return None,
                }
            } else {
                if quote_values {
                    track_quote_state(literal, &mut shell_quote);
                }
                out.push_str(literal);
            }
            i = close + 1;
            continue;
        }
        // `$NAME`
        if bytes
            .get(i + 1)
            .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
        {
            let mut j = i + 1;
            while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                j += 1;
            }
            let name = &input[i + 1..j];
            let literal = &input[i..j];
            match token_value(name, None, literal, ctx, values) {
                TokenOutcome::Value(text) => {
                    if quote_values {
                        out.push_str(&quote_for_shell(&text, shell_quote));
                    } else {
                        out.push_str(&text);
                    }
                }
                TokenOutcome::Literal(text) => {
                    if quote_values {
                        track_quote_state(&text, &mut shell_quote);
                    }
                    out.push_str(&text);
                }
                TokenOutcome::Skip => return None,
            }
            i = j;
            continue;
        }
        out.push('$');
        i += 1;
    }
    Some(out)
}

/// Substitute variables in one string (see module docs for semantics).
/// Exposed for callers that only need a single value expanded.
/// Returns `None` when a required known variable is missing.
#[must_use]
pub fn substitute(template: &str, ctx: &TaskContext) -> Option<String> {
    let values = context_values(ctx);
    substitute_into(template, ctx, &values)
}

/// Resolve `template` against `ctx`; `None` means the task must be
/// skipped (a required variable is missing and has no default).
#[must_use]
pub fn resolve(template: &TaskTemplate, ctx: &TaskContext) -> Option<ResolvedTask> {
    let values = context_values(ctx);
    let sub = |text: &str| substitute_into(text, ctx, &values);

    let mut env = BTreeMap::new();
    for (key, value) in &template.env {
        let key = sub(key)?;
        let value = sub(value)?;
        env.insert(key, value);
    }
    let mut tags = Vec::with_capacity(template.tags.len());
    for tag in &template.tags {
        tags.push(sub(tag)?);
    }
    let shell = match &template.shell {
        Shell::System => Shell::System,
        Shell::Program { program, args } => {
            let mut resolved_args = Vec::with_capacity(args.len());
            for arg in args {
                resolved_args.push(sub(arg)?);
            }
            Shell::Program {
                program: sub(program)?,
                args: resolved_args,
            }
        }
    };
    let cwd = match template.cwd.as_deref() {
        None => None,
        Some(text) => Some(sub(text)?)
            .filter(|text| !text.trim().is_empty())
            .map(PathBuf::from),
    };
    Some(ResolvedTask {
        label: sub(&template.label)?,
        command: substitute_into_mode(&template.command, ctx, &values, true)?,
        args: template
            .args
            .iter()
            .map(|arg| sub(arg))
            .collect::<Option<Vec<_>>>()?,
        env,
        cwd,
        shell,
        reveal: template.reveal,
        hide: template.hide,
        show_summary: template.show_summary,
        show_command: template.show_command,
        save: template.save,
        tags,
        use_new_terminal: template.use_new_terminal,
        allow_concurrent_runs: template.allow_concurrent_runs,
    })
}

/// Resolve every template, dropping the ones [`resolve`] skips.
#[must_use]
pub fn resolve_tasks(templates: &[TaskTemplate], ctx: &TaskContext) -> Vec<ResolvedTask> {
    templates.iter().filter_map(|t| resolve(t, ctx)).collect()
}

fn value_to_string(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn string_list(value: &Value) -> Vec<String> {
    match value {
        Value::Array(items) => items.iter().filter_map(value_to_string).collect(),
        Value::String(text) => vec![text.clone()],
        _ => Vec::new(),
    }
}

fn env_value(value: &Value) -> BTreeMap<String, String> {
    let mut env = BTreeMap::new();
    match value {
        Value::Object(object) => {
            for (key, value) in object {
                env.insert(key.clone(), value_to_string(value).unwrap_or_default());
            }
        }
        Value::Array(items) => {
            for item in items.iter().filter_map(value_to_string) {
                if let Some((key, value)) = item.split_once('=') {
                    env.insert(key.trim().to_string(), value.trim().to_string());
                }
            }
        }
        Value::String(text) => {
            for line in text.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if let Some((key, value)) = line.split_once('=') {
                    env.insert(key.trim().to_string(), value.trim().to_string());
                }
            }
        }
        _ => {}
    }
    env
}

fn bool_field(value: Option<&Value>, default: bool) -> bool {
    match value {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::String(text)) => match normalize_tag(text).as_str() {
            "true" | "yes" | "1" => true,
            "false" | "no" | "0" => false,
            _ => default,
        },
        Some(Value::Number(number)) => number.as_i64().is_some_and(|n| n != 0),
        _ => default,
    }
}

/// Parse every task in a `tasks.json` text. Malformed JSON yields an
/// error; individual entries missing `label`/`command` are skipped.
/// A top-level array is the Zed format; a single object or an object
/// with a `tasks` array are also tolerated.
pub fn try_parse_tasks(text: &str) -> Result<Vec<TaskTemplate>, serde_json::Error> {
    let value: Value = serde_json::from_str(text)?;
    Ok(tasks_from_value(&value))
}

/// Tolerant variant of [`try_parse_tasks`]: malformed JSON gives an
/// empty vec.
#[must_use]
pub fn parse_tasks(text: &str) -> Vec<TaskTemplate> {
    try_parse_tasks(text).unwrap_or_default()
}

/// [`parse_tasks`] under the name callers naturally reach for.
#[must_use]
pub fn parse_tasks_json(text: &str) -> Vec<TaskTemplate> {
    parse_tasks(text)
}

fn tasks_from_value(value: &Value) -> Vec<TaskTemplate> {
    match value {
        Value::Array(items) => items.iter().filter_map(TaskTemplate::from_json).collect(),
        Value::Object(object) => {
            if let Some(Value::Array(items)) = object.get("tasks") {
                items.iter().filter_map(TaskTemplate::from_json).collect()
            } else {
                TaskTemplate::from_json(value).into_iter().collect()
            }
        }
        _ => Vec::new(),
    }
}

/// Tasks from one `tasks.json` file; missing or malformed files give
/// an empty vec.
#[must_use]
pub fn load_tasks_from_file(path: &Path) -> Vec<TaskTemplate> {
    std::fs::read_to_string(path).map_or_else(
        |_| Vec::new(),
        |text| try_parse_tasks(&text).unwrap_or_default(),
    )
}

/// Discover tasks in each of `dirs` (project root, config dir, …),
/// reading — per directory, in this order — `tasks.json`,
/// `.zed/tasks.json` and `.oxipad/tasks.json`. Missing or malformed
/// files are silently skipped; tasks keep discovery order.
#[must_use]
pub fn load_tasks(dirs: &[PathBuf]) -> Vec<TaskTemplate> {
    let mut tasks = Vec::new();
    for dir in dirs {
        for candidate in [
            dir.join("tasks.json"),
            dir.join(".zed").join("tasks.json"),
            dir.join(".oxipad").join("tasks.json"),
        ] {
            tasks.extend(load_tasks_from_file(&candidate));
        }
    }
    tasks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> TaskContext {
        let mut ctx = TaskContext::from_file("/home/u/proj/src/main.rs", "/home/u/proj");
        ctx.row = Some(12);
        ctx.column = Some(4);
        ctx.selected_text = Some("hello".to_string());
        ctx.symbol = Some("main".to_string());
        ctx.language = Some("Rust".to_string());
        ctx
    }

    fn template(label: &str, command: &str) -> TaskTemplate {
        TaskTemplate {
            label: label.to_string(),
            command: command.to_string(),
            ..TaskTemplate::default()
        }
    }

    #[test]
    fn parses_sample_zed_json() {
        let text = r#"[
          {
            "label": "build",
            "command": "cargo",
            "args": ["build", "--release"],
            "cwd": "$ZED_WORKTREE_ROOT",
            "env": {"RUSTFLAGS": "-D warnings"},
            "reveal": "no_focus",
            "hide": "on_success",
            "show_summary": false,
            "show_command": true,
            "save": "all",
            "tags": ["ci"],
            "use_new_terminal": true,
            "allow_concurrent_runs": true,
            "some_future_field": {"whatever": 1}
          },
          {
            "label": "run file",
            "command": "cargo run -- ${ZED_FILE}",
            "shell": {"program": "bash", "args": ["-e"]}
          }
        ]"#;
        let tasks = parse_tasks(text);
        assert_eq!(tasks.len(), 2);
        let build = &tasks[0];
        assert_eq!(build.label, "build");
        assert_eq!(build.command, "cargo");
        assert_eq!(
            build.args,
            vec!["build".to_string(), "--release".to_string()]
        );
        assert_eq!(build.cwd.as_deref(), Some("$ZED_WORKTREE_ROOT"));
        assert_eq!(
            build.env.get("RUSTFLAGS").map(String::as_str),
            Some("-D warnings")
        );
        assert_eq!(build.reveal, Reveal::NoFocus);
        assert_eq!(build.hide, Hide::OnSuccess);
        assert!(!build.show_summary);
        assert!(build.show_command);
        assert_eq!(build.save, SaveAction::All);
        assert_eq!(build.tags, vec!["ci".to_string()]);
        assert!(build.use_new_terminal);
        assert!(build.allow_concurrent_runs);
        assert_eq!(build.shell, Shell::System);

        let run = &tasks[1];
        assert_eq!(
            run.shell,
            Shell::Program {
                program: "bash".to_string(),
                args: vec!["-e".to_string()],
            }
        );
        // Missing optionals get defaults.
        assert_eq!(run.reveal, Reveal::Always);
        assert_eq!(run.hide, Hide::Never);
        assert!(run.show_summary && run.show_command);
        assert_eq!(run.save, SaveAction::None);
        assert!(!run.use_new_terminal && !run.allow_concurrent_runs);
        assert!(run.env.is_empty() && run.tags.is_empty());
        assert_eq!(run.cwd, None);
    }

    #[test]
    fn shell_string_and_object_forms_are_tolerated() {
        let text = r#"[
          {"label": "a", "command": "ls", "shell": "system"},
          {"label": "b", "command": "ls", "shell": "program"},
          {"label": "c", "command": "ls", "shell": "pwsh"},
          {"label": "d", "command": "ls", "shell": {"program": "bash"}}
        ]"#;
        let tasks = parse_tasks(text);
        assert_eq!(tasks[0].shell, Shell::System);
        assert_eq!(
            tasks[1].shell,
            Shell::Program {
                program: String::new(),
                args: Vec::new()
            }
        );
        assert_eq!(tasks[2].shell.program(), Some("pwsh"));
        assert_eq!(tasks[3].shell.program(), Some("bash"));
        assert!(tasks[3].shell.args().is_empty());
    }

    #[test]
    fn entries_missing_required_fields_are_skipped_not_fatal() {
        let text = r#"[
          {"label": "ok", "command": "true"},
          {"command": "no label"},
          {"label": "no command"},
          {"label": "", "command": "true"}
        ]"#;
        let tasks = parse_tasks(text);
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].label, "ok");
        assert!(parse_tasks("not json").is_empty());
        assert!(try_parse_tasks("not json").is_err());
        assert!(parse_tasks(r#"{"tasks": [{"label": "x", "command": "y"}]}"#).len() == 1);
    }

    #[test]
    fn substitution_braced_unbraced_and_oxipad_style() {
        let mut task = template("run $ZED_FILENAME", "cargo");
        task.args = vec![
            "run".to_string(),
            "$ZED_FILE".to_string(),
            "${ZED_RELATIVE_FILE}".to_string(),
            "${FILE}:${LINE}:${COL}".to_string(),
            "$(DIR)/$(BASENAME)${EXT}".to_string(),
            "stem=$ZED_STEM lang=${LANGUAGE} sym=$ZED_SYMBOL row=$ZED_ROW col=$COLUMN".to_string(),
            "sel=$ZED_SELECTED_TEXT worktree=$ZED_WORKTREE_ROOT dir=${ZED_DIRNAME} fn=$FILENAME"
                .to_string(),
            "base=${BASEFILE}".to_string(),
        ];
        task.cwd = Some("${ZED_DIRNAME}".to_string());
        task.env
            .insert("WHO".to_string(), "$ZED_FILENAME".to_string());
        let resolved = resolve(&task, &ctx()).expect("all variables present");
        assert_eq!(resolved.label, "run main.rs");
        assert_eq!(resolved.command, "cargo");
        assert_eq!(resolved.args[1], "/home/u/proj/src/main.rs");
        assert_eq!(resolved.args[2], "src/main.rs");
        assert_eq!(resolved.args[3], "/home/u/proj/src/main.rs:12:4");
        assert_eq!(resolved.args[4], "/home/u/proj/src/main.rs");
        assert_eq!(
            resolved.args[5],
            "stem=main lang=Rust sym=main row=12 col=4"
        );
        assert_eq!(
            resolved.args[6],
            "sel=hello worktree=/home/u/proj dir=/home/u/proj/src fn=main.rs"
        );
        assert_eq!(resolved.args[7], "base=/home/u/proj/src/main");
        assert_eq!(resolved.cwd, Some(PathBuf::from("/home/u/proj/src")));
        assert_eq!(resolved.env.get("WHO").map(String::as_str), Some("main.rs"));
        assert_eq!(
            resolved.shell_line(),
            "cargo run /home/u/proj/src/main.rs src/main.rs \
             /home/u/proj/src/main.rs:12:4 /home/u/proj/src/main.rs \
             'stem=main lang=Rust sym=main row=12 col=4' \
             'sel=hello worktree=/home/u/proj dir=/home/u/proj/src fn=main.rs' \
             base=/home/u/proj/src/main"
        );
    }

    #[test]
    fn defaults_fill_missing_variables_and_present_ones_win() {
        let mut task = template("x", "run");
        task.args = vec![
            "${ZED_SYMBOL:fallback}".to_string(),
            "${ZED_SELECTED_TEXT:empty selection}".to_string(),
            "${ZED_ROW:1}".to_string(),
        ];
        let mut bare = TaskContext::new("/tmp/a.rs");
        bare.env
            .insert("OXIPAD_TEST_VAR".to_string(), "from-env".to_string());
        task.args.push("${OXIPAD_UNSET_XYZ:def}".to_string());
        task.args.push("$OXIPAD_TEST_VAR".to_string());
        task.args.push("${OXIPAD_TEST_VAR}".to_string());
        let resolved = resolve(&task, &bare).expect("defaults cover everything");
        assert_eq!(resolved.args[0], "fallback");
        assert_eq!(resolved.args[1], "empty selection");
        assert_eq!(resolved.args[2], "1");
        assert_eq!(resolved.args[3], "def");
        assert_eq!(resolved.args[4], "from-env");
        assert_eq!(resolved.args[5], "from-env");

        let resolved = resolve(&task, &ctx()).expect("symbol present");
        assert_eq!(resolved.args[0], "main");
        assert_eq!(resolved.args[1], "hello");
        assert_eq!(resolved.args[2], "12");
    }

    #[test]
    fn missing_required_variable_skips_the_task() {
        let bare = TaskContext::default();
        // $ZED_FILE with no file at all.
        let task = template("needs file", "$ZED_FILE");
        assert!(resolve(&task, &bare).is_none());
        assert!(task.resolve(&bare).is_none());
        // ${FILE} spelling, same rule.
        let task = template("needs file", "run ${FILE}");
        assert!(resolve(&task, &bare).is_none());
        // Selected text referenced but nothing selected.
        let mut task = template("needs selection", "grep");
        task.args = vec!["$ZED_SELECTED_TEXT".to_string()];
        assert!(resolve(&task, &TaskContext::new("/tmp/a.rs")).is_none());
        // With a default the same task resolves instead of skipping.
        task.args = vec!["${ZED_SELECTED_TEXT:all}".to_string()];
        let resolved = resolve(&task, &TaskContext::new("/tmp/a.rs")).unwrap();
        assert_eq!(resolved.args, vec!["all".to_string()]);
        // resolve_tasks filters skipped tasks out.
        let tasks = vec![template("ok", "true"), template("skipped", "$ZED_SYMBOL")];
        let done = resolve_tasks(&tasks, &TaskContext::new("/tmp/a.rs"));
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].label, "ok");
    }

    #[test]
    fn unknown_variables_pass_through_to_the_shell() {
        let task = template("x", "echo $OXIPAD_UNSET_XYZ ${OXIPAD_UNSET_XYZ} $(date)");
        let resolved = resolve(&task, &TaskContext::new("/tmp/a.rs")).unwrap();
        assert_eq!(
            resolved.command,
            "echo $OXIPAD_UNSET_XYZ ${OXIPAD_UNSET_XYZ} $(date)"
        );
        // A set environment variable is substituted (ctx env wins here).
        let mut ctx = TaskContext::new("/tmp/a.rs");
        ctx.env
            .insert("OXIPAD_UNSET_XYZ".to_string(), "now-set".to_string());
        let task = template("x", "echo $OXIPAD_UNSET_XYZ");
        assert_eq!(resolve(&task, &ctx).unwrap().command, "echo now-set");
    }

    #[test]
    fn shell_line_joins_and_quotes() {
        let mut task = template("x", "cargo");
        task.args = vec!["test".to_string(), "a b".to_string()];
        assert_eq!(
            task.resolve(&ctx()).unwrap().shell_line(),
            "cargo test 'a b'"
        );
        // A whole line in `command` stays verbatim.
        let task = template("x", "cargo test -- --nocapture");
        assert_eq!(
            task.resolve(&ctx()).unwrap().shell_line(),
            "cargo test -- --nocapture"
        );
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("oxipad-zed-tasks-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn discovery_reads_all_three_locations_and_skips_garbage() {
        let dir = temp_dir("disc");
        std::fs::write(
            dir.join("tasks.json"),
            r#"[{"label": "root", "command": "true"}]"#,
        )
        .unwrap();
        std::fs::create_dir_all(dir.join(".zed")).unwrap();
        std::fs::write(
            dir.join(".zed").join("tasks.json"),
            r#"[{"label": "zed", "command": "true"}]"#,
        )
        .unwrap();
        std::fs::create_dir_all(dir.join(".oxipad")).unwrap();
        std::fs::write(dir.join(".oxipad").join("tasks.json"), "this is not json").unwrap();
        let other = temp_dir("other");
        std::fs::write(
            other.join("tasks.json"),
            r#"[{"label": "cfg", "command": "true"}, {"label": "broken"}]"#,
        )
        .unwrap();

        let tasks = load_tasks(&[dir.clone(), other.clone()]);
        let labels: Vec<&str> = tasks.iter().map(|t| t.label.as_str()).collect();
        assert_eq!(labels, vec!["root", "zed", "cfg"]);
        // Missing dirs/files are fine.
        assert!(load_tasks(&[temp_dir("empty")]).is_empty());
        assert!(load_tasks(&[]).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::remove_dir_all(&other).unwrap();
    }
}
