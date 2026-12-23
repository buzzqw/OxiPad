//! LaTeX scanner ported from `editor/lexer_latex_custom.py`.
//!
//! The Python implementation is the specification: this crate reproduces
//! `_scan_state`, `_style_with_state` (the painting part) and the helper
//! functions byte for byte, working on UTF-8 bytes like QScintilla does.
//!
//! Two entry points mirror the native accelerator API:
//!
//! - [`style`] returns `(safe, styles, checkpoints)` for one bounded chunk;
//! - [`scan_state`] returns the `(mode, environments)` state at an offset.
//!
//! All internal positions are byte offsets in UTF-8. No `unsafe`.

use oxi_latex_commands::CommandTables;

// Style numbers, identical to `S_*` in the Python lexer.
pub const S_DEFAULT: u8 = 0;
pub const S_COMMAND: u8 = 1;
pub const S_STRUCTURE: u8 = 2;
pub const S_REFERENCE: u8 = 3;
pub const S_COMMENT: u8 = 4;
pub const S_MATH: u8 = 5;
pub const S_BRACE: u8 = 6;
pub const S_OPTION: u8 = 7;
pub const S_REF_ARG: u8 = 8;
pub const S_SPECIAL: u8 = 9;
pub const S_VERBATIM: u8 = 10;

/// Maximum bytes styled in a single call (the native bound).
pub const NATIVE_MAX_STYLE_BYTES: usize = 256 * 1024;
/// A reference argument never realistically exceeds this window.
const MAX_REF_ARG_LOOKAHEAD: usize = 64 * 1024;
/// An environment name never realistically exceeds this many bytes.
const MAX_ENV_NAME_BYTES: usize = 256;

const B_PERCENT: u8 = b'%';
const B_BACKSLASH: u8 = b'\\';
const B_DOLLAR: u8 = b'$';
const B_LBRACE: u8 = b'{';
const B_RBRACE: u8 = b'}';
const B_LBRACKET: u8 = b'[';
const B_RBRACKET: u8 = b']';
const B_NEWLINE: u8 = b'\n';

/// Bytes that stop a plain-text run: the Python reference uses the same set
/// in default and math mode, and always considers the newline too.
const STOP_BYTES: &[u8] = b"%\\${}[]\n";

/// Scanner mode, the same names used by the Python state cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Default,
    Dollar,
    Double,
    Paren,
    Bracket,
    Environment,
    Verbatim,
}

impl Mode {
    /// Name used in the Python state cache.
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Default => "default",
            Mode::Dollar => "dollar",
            Mode::Double => "double",
            Mode::Paren => "paren",
            Mode::Bracket => "bracket",
            Mode::Environment => "environment",
            Mode::Verbatim => "verbatim",
        }
    }

    /// Parse a mode name. Unknown names map to [`Mode::Default`], like the
    /// C++ accelerator.
    pub fn from_name(name: &str) -> Mode {
        match name {
            "dollar" => Mode::Dollar,
            "double" => Mode::Double,
            "paren" => Mode::Paren,
            "bracket" => Mode::Bracket,
            "environment" => Mode::Environment,
            "verbatim" => Mode::Verbatim,
            _ => Mode::Default,
        }
    }
}

/// One line-state checkpoint emitted by [`style`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkpoint {
    pub position: usize,
    pub mode: Mode,
    pub envs: Vec<String>,
}

/// Result of styling one chunk.
#[derive(Debug, Clone)]
pub struct StyleOutput {
    /// First byte actually styled (rounded down to a line start).
    pub safe: usize,
    /// One style byte per character in `safe..safe + styles.len()`.
    pub styles: Vec<u8>,
    /// Line-state checkpoints, one per newline.
    pub checkpoints: Vec<Checkpoint>,
}

fn is_command_first(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'@'
}

fn is_command_continue(b: u8) -> bool {
    is_command_first(b) || b == b'*'
}

/// Command name without trailing `*` (the classification tables only contain
/// the starred-free forms).
fn base_command_name(name: &str) -> &str {
    name.trim_end_matches('*')
}

fn starts_with_at(text: &[u8], pos: usize, needle: &[u8]) -> bool {
    text.get(pos..pos.saturating_add(needle.len())) == Some(needle)
}

fn find_byte(text: &[u8], from: usize, to: usize, needle: u8) -> Option<usize> {
    let to = to.min(text.len());
    if from >= to {
        return None;
    }
    memchr::memchr(needle, &text[from..to]).map(|p| p + from)
}

const fn stop_table() -> [bool; 256] {
    let mut table = [false; 256];
    let mut index = 0;
    while index < STOP_BYTES.len() {
        table[STOP_BYTES[index] as usize] = true;
        index += 1;
    }
    table
}

static STOP_TABLE: [bool; 256] = stop_table();

fn next_special(text: &[u8], from: usize, to: usize) -> Option<usize> {
    let to = to.min(text.len());
    if from >= to {
        return None;
    }
    text[from..to]
        .iter()
        .position(|&b| STOP_TABLE[b as usize])
        .map(|p| p + from)
}

fn is_escaped(text: &[u8], pos: usize) -> bool {
    let mut count = 0usize;
    let mut p = pos;
    while p > 0 && text[p - 1] == B_BACKSLASH {
        count += 1;
        p -= 1;
    }
    count % 2 == 1
}

/// Parse a command starting at the backslash at `pos`.
///
/// Returns the end offset and the ASCII name (letters, `@`, `*`).
fn parse_command(text: &[u8], pos: usize) -> Option<(usize, &str)> {
    parse_command_limited(text, pos, text.len())
}

fn parse_command_limited(text: &[u8], pos: usize, limit: usize) -> Option<(usize, &str)> {
    let n = text.len().min(limit);
    let mut i = pos + 1;
    if i >= n || !is_command_first(text[i]) {
        return None;
    }
    let begin = i;
    i += 1;
    while i < n && is_command_continue(text[i]) {
        i += 1;
    }
    // Command bytes are ASCII by construction.
    let name = std::str::from_utf8(&text[begin..i]).ok()?;
    Some((i, name))
}

/// `\begin{name}` / `\end{name}` token, classified once for math/verbatim.
#[derive(Clone, Copy, PartialEq, Eq)]
enum EnvironmentKind {
    Math,
    Verbatim,
}

fn environment_token_any(
    text: &[u8],
    _pos: usize,
    command: Option<(usize, &str)>,
) -> Option<(usize, bool, String, EnvironmentKind)> {
    let (cmd_end, cmd_name) = match command {
        Some(command) => command,
        None => parse_command(text, _pos)?,
    };
    if cmd_name != "begin" && cmd_name != "end" {
        return None;
    }
    if cmd_end >= text.len() || text[cmd_end] != B_LBRACE {
        return None;
    }
    let limit = (cmd_end + 1 + MAX_ENV_NAME_BYTES).min(text.len());
    let close = find_byte(text, cmd_end + 1, limit, B_RBRACE)?;
    let raw_name = std::str::from_utf8(&text[cmd_end + 1..close]).ok()?;
    let math_name = raw_name.trim_end_matches('*');
    let (name, kind) = if CommandTables::get().is_math_env(math_name) {
        (math_name, EnvironmentKind::Math)
    } else if CommandTables::get().is_verbatim_env(raw_name) {
        (raw_name, EnvironmentKind::Verbatim)
    } else {
        return None;
    };
    Some((close + 1, cmd_name == "begin", name.to_string(), kind))
}

/// Math environment token.
fn math_environment_token(
    text: &[u8],
    pos: usize,
    command: Option<(usize, &str)>,
) -> Option<(usize, bool, String)> {
    environment_token_any(text, pos, command).and_then(|(after, begin, name, kind)| {
        (kind == EnvironmentKind::Math).then_some((after, begin, name))
    })
}

fn verbatim_environment_token(
    text: &[u8],
    pos: usize,
    command: Option<(usize, &str)>,
) -> Option<(usize, bool, String)> {
    environment_token_any(text, pos, command).and_then(|(after, begin, name, kind)| {
        (kind == EnvironmentKind::Verbatim).then_some((after, begin, name))
    })
}

/// Span of an inline `\verb|...|` (or `\verb*`), starting at the backslash.
///
/// Returns the offset just after the closing delimiter, or `None` when the
/// command is not a valid `\verb` start.
#[cfg(test)]
fn verb_inline_span(text: &[u8], pos: usize) -> Option<usize> {
    verb_inline_span_limited(text, pos, text.len())
}

fn verb_inline_span_limited(text: &[u8], pos: usize, limit: usize) -> Option<usize> {
    let n = text.len().min(limit);
    let i = if starts_with_at(text, pos + 1, b"verb*") {
        pos + 6
    } else if starts_with_at(text, pos + 1, b"verb") {
        pos + 5
    } else {
        return None;
    };
    if i >= n {
        return None;
    }
    let delim = text[i];
    if delim == B_BACKSLASH || delim == b' ' || (delim < 128 && delim.is_ascii_alphabetic()) {
        return None;
    }
    let limit = find_byte(text, i + 1, n, B_NEWLINE).unwrap_or(n);
    let close = find_byte(text, i + 1, limit, delim);
    Some(close.map_or(limit, |c| c + 1))
}

/// Scan the LaTeX state between two offsets.
///
/// Port of `LaTeXLexer._scan_state(..., cache_states=False)`. `checkpoint` is
/// the byte where the scan starts with the given state; `offset` is where it
/// must stop. Offsets past the end of the text are clamped (the Python code
/// would raise `IndexError`; callers never rely on that).
pub fn scan_state(
    text: &[u8],
    checkpoint: usize,
    offset: usize,
    mode: Mode,
    envs: &[String],
) -> (Mode, Vec<String>) {
    scan_state_with::<true>(text, checkpoint, offset, mode, envs)
}

/// [`scan_state`]; without `SKIP` it visits every byte (test reference).
fn scan_state_with<const SKIP: bool>(
    text: &[u8],
    checkpoint: usize,
    offset: usize,
    mode: Mode,
    envs: &[String],
) -> (Mode, Vec<String>) {
    let offset = offset.min(text.len());
    let mut envs: Vec<String> = envs.to_vec();
    let mut mode = mode;
    let mut i = checkpoint.min(offset);

    while i < offset {
        if SKIP {
            // Every other byte only advances by one.
            let rest = &text[i..offset];
            let next = if mode == Mode::Verbatim {
                memchr::memchr(B_BACKSLASH, rest)
            } else {
                memchr::memchr3(B_PERCENT, B_DOLLAR, B_BACKSLASH, rest)
            };
            match next {
                Some(skipped) => i += skipped,
                None => break,
            }
        }
        let b = text[i];
        if b == B_NEWLINE {
            i += 1;
            continue;
        }
        if b == B_PERCENT && mode != Mode::Verbatim && !is_escaped(text, i) {
            i = find_byte(text, i, offset, B_NEWLINE).unwrap_or(offset);
            continue;
        }
        if mode == Mode::Default {
            if b == B_DOLLAR && !is_escaped(text, i) {
                let width = if starts_with_at(text, i, b"$$") { 2 } else { 1 };
                mode = if width == 2 {
                    Mode::Double
                } else {
                    Mode::Dollar
                };
                i += width;
                continue;
            }
            if starts_with_at(text, i, b"\\(") || starts_with_at(text, i, b"\\[") {
                mode = if text[i + 1] == b'(' {
                    Mode::Paren
                } else {
                    Mode::Bracket
                };
                i += 2;
                continue;
            }
            if b == B_BACKSLASH {
                let command = parse_command_limited(text, i, offset);
                if command.is_some()
                    && let Some((after, true, name)) = math_environment_token(text, i, command)
                {
                    mode = Mode::Environment;
                    envs.push(name);
                    i = after;
                    continue;
                }
                if command.is_some()
                    && let Some((after, true, name)) = verbatim_environment_token(text, i, command)
                {
                    mode = Mode::Verbatim;
                    envs.push(name);
                    i = after;
                    continue;
                }
                if let Some((_, name)) = command {
                    if name == "verb" || name == "verb*" {
                        if let Some(end) = verb_inline_span_limited(text, i, offset) {
                            i = end;
                            continue;
                        }
                    }
                }
            }
            i += if b == B_BACKSLASH && i + 1 < offset {
                2
            } else {
                1
            };
            continue;
        }
        if mode == Mode::Dollar && b == B_DOLLAR && !is_escaped(text, i) {
            mode = Mode::Default;
            i += 1;
            continue;
        }
        if mode == Mode::Double && starts_with_at(text, i, b"$$") && !is_escaped(text, i) {
            mode = Mode::Default;
            i += 2;
            continue;
        }
        if mode == Mode::Paren && starts_with_at(text, i, b"\\)") && !is_escaped(text, i) {
            mode = Mode::Default;
            i += 2;
            continue;
        }
        if mode == Mode::Bracket && starts_with_at(text, i, b"\\]") && !is_escaped(text, i) {
            mode = Mode::Default;
            i += 2;
            continue;
        }
        if mode == Mode::Environment && b == B_BACKSLASH {
            let command = parse_command_limited(text, i, offset);
            if command.is_some()
                && let Some((after, is_begin, name)) = math_environment_token(text, i, command)
            {
                if is_begin {
                    envs.push(name);
                } else if envs.last() == Some(&name) {
                    envs.pop();
                    if envs.is_empty() {
                        mode = Mode::Default;
                    }
                }
                i = after;
                continue;
            }
        }
        if mode == Mode::Verbatim {
            let newline = find_byte(text, i, offset, B_NEWLINE);
            let backslash = find_byte(text, i, offset, B_BACKSLASH);
            let stop = [newline, backslash]
                .into_iter()
                .flatten()
                .min()
                .unwrap_or(offset);
            if stop > i {
                i = stop;
                continue;
            }
            let command = parse_command_limited(text, i, offset);
            if let Some((after, is_begin, name)) = verbatim_environment_token(text, i, command) {
                if !is_begin && envs.last() == Some(&name) {
                    envs.pop();
                    if envs.is_empty() {
                        mode = Mode::Default;
                    }
                    i = after;
                    continue;
                }
            }
            i += 1;
            continue;
        }
        i += 1;
    }
    (mode, envs)
}

/// Paints one style byte per character into a bounded window.
struct Painter {
    safe: usize,
    end: usize,
    styles: Vec<u8>,
}

impl Painter {
    fn new(safe: usize, end: usize) -> Self {
        Painter {
            safe,
            end,
            styles: vec![S_DEFAULT; end - safe],
        }
    }

    fn paint(&mut self, pos: usize, stop: usize, style: u8) {
        let lo = pos.max(self.safe) - self.safe;
        let hi = stop.min(self.end).saturating_sub(self.safe);
        if hi > lo {
            self.styles[lo..hi].fill(style);
        }
    }
}

/// Marker speciali nei commenti: magic commenti `% !TEX ...` (tutta la
/// riga) e parole TODO/FIXME/XXX in stile speciale.
fn paint_comment_markers(text: &[u8], start: usize, stop: usize, painter: &mut Painter) {
    let comment = &text[start..stop];
    let mut i = 1usize;
    while i < comment.len() && comment[i] == b' ' {
        i += 1;
    }
    if comment[i..].starts_with(b"!TEX") {
        painter.paint(start, stop, S_SPECIAL);
        return;
    }
    for marker in [&b"TODO"[..], b"FIXME", b"XXX"] {
        let mut from = 0usize;
        while from + marker.len() <= comment.len() {
            match find_byte(comment, from, comment.len() - marker.len() + 1, marker[0]) {
                Some(at)
                    if comment[at..].starts_with(marker)
                        && (at == 0
                            || !(comment[at - 1].is_ascii_alphanumeric()
                                || comment[at - 1] == b'_')) =>
                {
                    painter.paint(start + at, start + at + marker.len(), S_SPECIAL);
                    from = at + marker.len();
                }
                Some(at) => from = at + 1,
                None => break,
            }
        }
    }
}

/// Style one bounded UTF-8 LaTeX chunk.
///
/// Port of `LaTeXLexer._style_with_state`'s painting loop (and of
/// `native/latex_native.cpp`'s `native_style`): the window is rounded down to a
/// line start, clipped to `NATIVE_MAX_STYLE_BYTES`, and each newline emits a
/// line-state checkpoint. `mode`/`envs` must be the state at `start`.
pub fn style(text: &[u8], start: usize, end: usize, mode: Mode, envs: &[String]) -> StyleOutput {
    let length = text.len();
    let requested_start = start.min(length);
    let requested_end = end.max(requested_start).min(length);

    let mut safe = requested_start;
    while safe > 0 && text[safe - 1] != B_NEWLINE {
        safe -= 1;
    }
    let hard_end = requested_end.min(safe + NATIVE_MAX_STYLE_BYTES);
    if safe >= hard_end {
        return StyleOutput {
            safe,
            styles: Vec::new(),
            checkpoints: Vec::new(),
        };
    }

    let mut painter = Painter::new(safe, hard_end);
    let mut envs: Vec<String> = envs.to_vec();
    let mut mode = mode;
    let mut last_cmd = "";
    // Roughly one line every 64 bytes on real documents; reserving avoids
    // repeated reallocations while collecting tens of thousands of lines.
    let mut checkpoints: Vec<Checkpoint> = Vec::with_capacity((hard_end - safe) / 64 + 16);
    let mut pos = safe;

    while pos < hard_end {
        let b = text[pos];
        if b == B_NEWLINE {
            checkpoints.push(Checkpoint {
                position: pos + 1,
                mode,
                envs: envs.clone(),
            });
            pos += 1;
            last_cmd = "";
            continue;
        }
        if b == B_PERCENT && mode != Mode::Verbatim && !is_escaped(text, pos) {
            let stop = find_byte(text, pos, hard_end, B_NEWLINE).unwrap_or(hard_end);
            painter.paint(pos, stop, S_COMMENT);
            paint_comment_markers(text, pos, stop, &mut painter);
            pos = stop;
            continue;
        }

        if mode == Mode::Default {
            if b == B_DOLLAR && !is_escaped(text, pos) {
                let width = if starts_with_at(text, pos, b"$$") {
                    2
                } else {
                    1
                };
                painter.paint(pos, pos + width, S_MATH);
                mode = if width == 2 {
                    Mode::Double
                } else {
                    Mode::Dollar
                };
                pos += width;
                continue;
            }
            if b == B_BACKSLASH {
                if starts_with_at(text, pos, b"\\(") || starts_with_at(text, pos, b"\\[") {
                    painter.paint(pos, pos + 2, S_MATH);
                    mode = if text[pos + 1] == b'(' {
                        Mode::Paren
                    } else {
                        Mode::Bracket
                    };
                    pos += 2;
                    continue;
                }
                let command = parse_command_limited(text, pos, hard_end);
                if command.is_some()
                    && let Some((after, true, name, kind)) =
                        environment_token_any(text, pos, command)
                {
                    match kind {
                        EnvironmentKind::Math => {
                            painter.paint(pos, after, S_MATH);
                            mode = Mode::Environment;
                        }
                        EnvironmentKind::Verbatim => {
                            painter.paint(pos, after, S_STRUCTURE);
                            mode = Mode::Verbatim;
                        }
                    }
                    envs.push(name);
                    pos = after;
                    continue;
                }
                let verb_end = match command {
                    Some((_, name)) if name == "verb" || name == "verb*" => {
                        verb_inline_span_limited(text, pos, hard_end)
                    }
                    _ => None,
                };
                if let Some(verb_end) = verb_end {
                    let name_end = command.map_or(pos, |c| c.0);
                    painter.paint(pos, name_end.min(verb_end), S_COMMAND);
                    painter.paint(name_end, verb_end, S_VERBATIM);
                    pos = verb_end;
                    last_cmd = "";
                    continue;
                }
                if let Some((stop, cmd_name)) = command {
                    last_cmd = base_command_name(cmd_name);
                    let tables = CommandTables::get();
                    let style = if tables.is_structure(last_cmd) {
                        S_STRUCTURE
                    } else if tables.is_reference(last_cmd) {
                        S_REFERENCE
                    } else {
                        S_COMMAND
                    };
                    painter.paint(pos, stop, style);
                    pos = stop;
                    continue;
                }
                painter.paint(pos, (pos + 2).min(hard_end), S_SPECIAL);
                pos += if pos + 1 < hard_end { 2 } else { 1 };
                last_cmd = "";
                continue;
            }
            if b == B_LBRACE {
                painter.paint(pos, pos + 1, S_BRACE);
                pos += 1;
                if CommandTables::get().is_reference(last_cmd) {
                    let mut i = pos;
                    let mut depth: i32 = 1;
                    let arg_limit = hard_end.min(pos + MAX_REF_ARG_LOOKAHEAD);
                    while i < arg_limit && depth != 0 {
                        if text[i] == B_BACKSLASH && i + 1 < arg_limit {
                            i += 2;
                            continue;
                        }
                        if text[i] == B_LBRACE {
                            depth += 1;
                        } else if text[i] == B_RBRACE {
                            depth -= 1;
                        }
                        i += 1;
                    }
                    let content_end = if depth == 0 { i - 1 } else { i };
                    painter.paint(pos, content_end, S_REF_ARG);
                    pos = content_end.min(hard_end);
                }
                last_cmd = "";
                continue;
            }
            if b == B_LBRACKET {
                painter.paint(pos, pos + 1, S_BRACE);
                let close = find_byte(text, pos + 1, hard_end, B_RBRACKET);
                let newline = find_byte(text, pos + 1, hard_end, B_NEWLINE);
                match close {
                    Some(close) if newline.is_none_or(|nl| close < nl) => {
                        painter.paint(pos + 1, close, S_OPTION);
                        // Valori `chiave=valore`: pittura distinta dopo `=`.
                        let mut segment = pos + 1;
                        let mut i = pos + 1;
                        while i <= close {
                            if i == close || text[i] == b',' {
                                if let Some(eq) = find_byte(text, segment, i, b'=') {
                                    painter.paint(eq + 1, i, S_REF_ARG);
                                }
                                segment = i + 1;
                            }
                            i += 1;
                        }
                        pos = close;
                    }
                    _ => pos += 1,
                }
                continue;
            }
            if b == B_RBRACE || b == B_RBRACKET {
                painter.paint(pos, pos + 1, S_BRACE);
                pos += 1;
                continue;
            }
            let stop = next_special(text, pos, hard_end).unwrap_or(hard_end);
            if stop > pos {
                pos = stop;
                last_cmd = "";
            } else {
                last_cmd = "";
                pos += 1;
            }
            continue;
        }

        if mode == Mode::Environment && b == B_BACKSLASH {
            let command = parse_command_limited(text, pos, hard_end);
            if command.is_some()
                && let Some((after, is_begin, name)) = math_environment_token(text, pos, command)
            {
                painter.paint(pos, after, S_MATH);
                if is_begin {
                    envs.push(name);
                } else if envs.last() == Some(&name) {
                    envs.pop();
                    if envs.is_empty() {
                        mode = Mode::Default;
                    }
                }
                pos = after;
                continue;
            }
        }

        if mode == Mode::Verbatim {
            let stop = memchr::memchr2(B_NEWLINE, B_BACKSLASH, &text[pos..hard_end])
                .map_or(hard_end, |skipped| pos + skipped);
            if stop > pos {
                painter.paint(pos, stop, S_VERBATIM);
                pos = stop;
                continue;
            }
            let command = parse_command_limited(text, pos, hard_end);
            match command.and_then(|command| verbatim_environment_token(text, pos, Some(command))) {
                Some((after, false, name)) if envs.last() == Some(&name) => {
                    painter.paint(pos, after, S_STRUCTURE);
                    envs.pop();
                    if envs.is_empty() {
                        mode = Mode::Default;
                    }
                    pos = after;
                }
                _ => pos += 1,
            }
            continue;
        }

        let closing = match mode {
            Mode::Dollar => b == B_DOLLAR && !is_escaped(text, pos),
            Mode::Double => starts_with_at(text, pos, b"$$") && !is_escaped(text, pos),
            Mode::Paren => starts_with_at(text, pos, b"\\)") && !is_escaped(text, pos),
            Mode::Bracket => starts_with_at(text, pos, b"\\]") && !is_escaped(text, pos),
            _ => false,
        };
        if closing {
            let width = if matches!(mode, Mode::Double | Mode::Paren | Mode::Bracket) {
                2
            } else {
                1
            };
            painter.paint(pos, pos + width, S_MATH);
            mode = Mode::Default;
            pos += width;
            continue;
        }
        let stop = next_special(text, pos, hard_end).unwrap_or(hard_end);
        if stop > pos {
            painter.paint(pos, stop, S_MATH);
            pos = stop;
        } else {
            painter.paint(pos, pos + 1, S_MATH);
            pos += 1;
        }
    }

    StyleOutput {
        safe,
        styles: painter.styles,
        checkpoints,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaped_backslash_parity() {
        assert!(!is_escaped(b"abc", 3));
        assert!(!is_escaped(b"\\\\%", 2));
        assert!(is_escaped(b"\\\\\\%", 3));
    }

    #[test]
    fn command_names_include_star_and_at() {
        assert_eq!(parse_command(b"\\section*{x}", 0), Some((9, "section*")));
        assert_eq!(parse_command(b"\\@foo", 0), Some((5, "@foo")));
        assert_eq!(parse_command(b"\\%", 0), None);
        assert_eq!(base_command_name("section*"), "section");
    }

    #[test]
    fn verb_span_stops_at_delimiter() {
        assert_eq!(verb_inline_span(b"\\verb|x| rest", 0), Some(8));
        assert_eq!(verb_inline_span(b"\\verb!a b!", 0), Some(10));
        assert_eq!(verb_inline_span(b"\\verb", 0), None);
        assert_eq!(verb_inline_span(b"\\verb x", 0), None);
    }

    #[test]
    fn environment_tokens() {
        assert_eq!(
            math_environment_token(b"\\begin{equation}", 0, None),
            Some((16, true, "equation".to_string()))
        );
        assert_eq!(
            math_environment_token(b"\\begin{equation*}", 0, None),
            Some((17, true, "equation".to_string()))
        );
        assert_eq!(
            verbatim_environment_token(b"\\end{verbatim}", 0, None),
            Some((14, false, "verbatim".to_string()))
        );
        assert_eq!(math_environment_token(b"\\begin{verbatim}", 0, None), None);
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(4096))]
        #[test]
        fn skipping_scan_matches_every_byte(
            pieces in proptest::collection::vec(0usize..18, 0..40),
            from in 0usize..60,
            until in 0usize..400,
        ) {
            const PIECES: [&str; 18] = [
                "a", " è", "\n", "\\", "%", "$", "$$", "\\(", "\\)", "\\[", "\\]",
                "\\begin{equation}", "\\end{equation}", "\\begin{verbatim}",
                "\\end{verbatim}", "\\verb|", "|", "\\textbf{x}",
            ];
            let text: String = pieces.iter().map(|&piece| PIECES[piece]).collect();
            for mode in [Mode::Default, Mode::Dollar, Mode::Double, Mode::Paren, Mode::Bracket] {
                proptest::prop_assert_eq!(
                    scan_state_with::<true>(text.as_bytes(), from, until, mode, &[]),
                    scan_state_with::<false>(text.as_bytes(), from, until, mode, &[])
                );
            }
        }
    }

    #[test]
    fn state_tracks_math_environment() {
        let text = b"before\n\\begin{equation}\nx=1\n\\end{equation}\nafter\n";
        let (mode, envs) = scan_state(text, 0, text.len(), Mode::Default, &[]);
        assert_eq!(mode, Mode::Default);
        assert!(envs.is_empty());
        let offset = text.windows(3).position(|w| w == b"x=1").unwrap();
        let (mode, envs) = scan_state(text, 0, offset, Mode::Default, &[]);
        assert_eq!(mode, Mode::Environment);
        assert_eq!(envs, vec!["equation".to_string()]);
    }

    #[test]
    fn style_paints_command_and_comment() {
        let text = b"\\section{A}\n% comment\n";
        let out = style(text, 0, text.len(), Mode::Default, &[]);
        assert_eq!(out.safe, 0);
        assert_eq!(out.styles.len(), text.len());
        assert_eq!(out.styles[0], S_STRUCTURE);
        assert_eq!(out.styles[8], S_BRACE);
        assert_eq!(out.styles[12], S_COMMENT);
        assert_eq!(out.styles[20], S_COMMENT);
        assert_eq!(out.styles[text.len() - 1], S_DEFAULT);
    }

    #[test]
    fn style_starts_at_line_boundary() {
        let text = b"line one\nline two\n";
        let out = style(text, 12, text.len(), Mode::Default, &[]);
        assert_eq!(out.safe, 9);
        assert_eq!(out.styles.len(), text.len() - 9);
    }

    mod prop_tests {
        use crate::*;
        use proptest::prelude::*;

        fn word(min: usize, max: usize) -> impl Strategy<Value = String> {
            proptest::collection::vec((0u8..26).prop_map(|i| char::from(b'a' + i)), min..=max)
                .prop_map(|chars| chars.into_iter().collect())
        }

        fn sloppy_word() -> impl Strategy<Value = String> {
            proptest::collection::vec(any::<char>(), 0..=8)
                .prop_map(|chars| chars.into_iter().collect())
        }

        fn mode_strategy() -> impl Strategy<Value = Mode> {
            prop_oneof![
                Just(Mode::Default),
                Just(Mode::Dollar),
                Just(Mode::Double),
                Just(Mode::Paren),
                Just(Mode::Bracket),
                Just(Mode::Environment),
                Just(Mode::Verbatim),
            ]
        }

        fn envs_strategy() -> impl Strategy<Value = Vec<String>> {
            proptest::collection::vec(sloppy_word(), 0..=3)
        }

        fn assert_style_invariants(text: &[u8], requested_end: usize, out: &StyleOutput) {
            assert!(
                out.safe <= text.len(),
                "safe {} past {:?}",
                out.safe,
                text.len()
            );
            assert!(
                out.safe == 0 || text[out.safe - 1] == B_NEWLINE,
                "safe {} not at a line start",
                out.safe
            );
            let hard_end = requested_end.min(out.safe.saturating_add(NATIVE_MAX_STYLE_BYTES));
            if out.safe >= hard_end {
                assert!(out.styles.is_empty());
                assert!(out.checkpoints.is_empty());
            } else {
                assert_eq!(out.styles.len(), hard_end - out.safe);
            }
            assert!(out.safe + out.styles.len() <= text.len());
            assert!(out.safe + out.styles.len() <= requested_end);
            assert!(out.styles.len() <= NATIVE_MAX_STYLE_BYTES);
            assert!(out.styles.iter().all(|style| *style <= S_VERBATIM));

            let styled_end = out.safe + out.styles.len();
            let mut previous = 0usize;
            for checkpoint in &out.checkpoints {
                assert!(checkpoint.position > previous, "checkpoints not increasing");
                assert!(checkpoint.position > out.safe);
                assert!(checkpoint.position <= styled_end);
                assert!(checkpoint.position <= text.len());
                assert_eq!(text[checkpoint.position - 1], B_NEWLINE);
                previous = checkpoint.position;
            }
        }

        proptest! {
            #[test]
            fn prop_style_never_panics_on_arbitrary_bytes(
                bytes in proptest::collection::vec(any::<u8>(), 0..=384),
                raw_start in 0..1024usize,
                raw_end in 0..1024usize,
                mode in mode_strategy(),
                envs in envs_strategy(),
            ) {
                // Clamp the window like callers do (style itself clamps too).
                let start = raw_start.min(bytes.len());
                let end = raw_end.min(bytes.len()).max(start);
                let out = style(&bytes, start, end, mode, &envs);
                assert!(out.safe <= start);
                assert_style_invariants(&bytes, end, &out);
            }

            #[test]
            fn prop_scan_state_never_panics_on_arbitrary_bytes(
                bytes in proptest::collection::vec(any::<u8>(), 0..=384),
                raw_checkpoint in 0..1024usize,
                raw_offset in 0..1024usize,
                mode in mode_strategy(),
                envs in envs_strategy(),
            ) {
                let (end_mode, _end_envs) =
                    scan_state(&bytes, raw_checkpoint, raw_offset, mode, &envs);
                let _ = end_mode.as_str();
            }
        }

        #[derive(Debug, Clone)]
        enum Fragment {
            Text(String),
            Command {
                name: String,
                option: Option<String>,
                argument: String,
            },
            Ref(String),
            Math(String),
            DisplayMath(String),
            ParenMath(String),
            BracketMath(String),
            Environment {
                name: String,
                body: String,
            },
            VerbatimEnvironment(String),
            Comment(String),
            Verb(String),
            Newline,
        }

        fn render(fragment: &Fragment) -> String {
            match fragment {
                Fragment::Text(text) => text.clone(),
                Fragment::Command {
                    name,
                    option,
                    argument,
                } => {
                    let mut out = format!("\\{name}");
                    if let Some(option) = option {
                        out.push_str(&format!("[{option}]"));
                    }
                    out.push_str(&format!("{{{argument}}}"));
                    out
                }
                Fragment::Ref(label) => format!("\\ref{{{label}}}"),
                Fragment::Math(body) => format!("${body}$"),
                Fragment::DisplayMath(body) => format!("$${body}$$"),
                Fragment::ParenMath(body) => format!("\\({body}\\)"),
                Fragment::BracketMath(body) => format!("\\[{body}\\]"),
                Fragment::Environment { name, body } => {
                    format!("\\begin{{{name}}}\n{body}\n\\end{{{name}}}")
                }
                Fragment::VerbatimEnvironment(body) => {
                    format!("\\begin{{verbatim}}\n{body}\n\\end{{verbatim}}")
                }
                Fragment::Comment(text) => format!("% {text}"),
                Fragment::Verb(text) => format!("\\verb|{text}|"),
                Fragment::Newline => "\n".to_string(),
            }
        }

        fn body_word() -> impl Strategy<Value = String> {
            (word(1, 6), word(1, 6)).prop_map(|(first, second)| format!("{first} {second}"))
        }

        fn fragment() -> impl Strategy<Value = Fragment> {
            let command_name = word(1, 8).prop_filter("ordinary command", |name| {
                !matches!(
                    name.as_str(),
                    "begin" | "end" | "verb" | "ref" | "label" | "eqref"
                )
            });
            prop_oneof![
                proptest::collection::vec(word(1, 8), 1..=3)
                    .prop_map(|words| Fragment::Text(words.join(" ")))
                    .boxed(),
                (command_name, proptest::option::of(word(1, 8)), word(1, 8))
                    .prop_map(|(name, option, argument)| Fragment::Command {
                        name,
                        option,
                        argument,
                    })
                    .boxed(),
                word(1, 8).prop_map(Fragment::Ref).boxed(),
                body_word().prop_map(Fragment::Math).boxed(),
                body_word().prop_map(Fragment::DisplayMath).boxed(),
                body_word().prop_map(Fragment::ParenMath).boxed(),
                body_word().prop_map(Fragment::BracketMath).boxed(),
                (word(1, 8), body_word())
                    .prop_map(|(name, body)| Fragment::Environment { name, body })
                    .boxed(),
                word(1, 8)
                    .prop_map(|word| {
                        Fragment::VerbatimEnvironment(format!("{word} $ \\x % {{ }}"))
                    })
                    .boxed(),
                word(1, 8).prop_map(Fragment::Comment).boxed(),
                word(1, 8).prop_map(Fragment::Verb).boxed(),
                Just(Fragment::Newline).boxed(),
            ]
        }

        fn latex_like_text() -> impl Strategy<Value = String> {
            proptest::collection::vec(fragment(), 0..=10)
                .prop_map(|fragments| fragments.iter().map(render).collect())
        }

        proptest! {
            #[test]
            fn prop_style_latex_like_text_invariants(
                text in latex_like_text(),
                raw_start in 0..256usize,
                raw_end in 0..256usize,
            ) {
                let bytes = text.as_bytes();
                let start = raw_start.min(bytes.len());
                let end = raw_end.min(bytes.len()).max(start);
                let out = style(bytes, start, end, Mode::Default, &[]);
                assert!(out.safe <= start);
                assert_style_invariants(bytes, end, &out);

                let full = style(bytes, 0, bytes.len(), Mode::Default, &[]);
                assert_eq!(full.safe, 0);
                assert_eq!(full.styles.len(), bytes.len());
                assert_style_invariants(bytes, bytes.len(), &full);
                let _ = scan_state(bytes, 0, bytes.len(), Mode::Default, &[]);
            }
        }
    }
}
