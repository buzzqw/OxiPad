//! QSettings import, ported from upstream's `config/settings.py`.
//!
//! On Linux `QSettings` stores preferences in an INI file
//! (`~/.config/NotePadPQ/NotePadPQ.conf`). This crate implements a reader for
//! that format with the same observable semantics as
//! `QSettings::allKeys()` / `QSettings::value()` for the value types the
//! application uses (strings, string lists, `@Invalid()` and `@ByteArray`).
//!
//! The reader follows Qt's `QConfFileSettingsPrivate` behaviour:
//!
//! * `[section]` headers set the current group; `[General]` is the root group.
//! * Group separators are written as `\` inside a section and map to `/`.
//! * Keys and section names are percent-decoded (`%20` -> space, `%5C` -> `\`).
//! * Values are unescaped (`\n`, `\t`, `\\`, `\"`, octal `\101`, hex `\x41`);
//!   an unknown escape drops both characters.
//! * A trailing backslash continues the value on the next line.
//! * An unquoted `;` starts a comment; `#` only does so at the start of a line.
//! * A value with unquoted commas becomes a string list; double quotes protect
//!   commas and surrounding spaces.
//! * `@Invalid()`, `@String(...)`, `@ByteArray(...)` and a leading `@@` are
//!   interpreted after unescaping; any other `@...` stays a plain string.
//!
//! Note that a freshly started `QSettings` returns plain values as **strings**
//! (`"true"`, `"11"`, `"0.25"`): the only non-string results are string lists,
//! `@Invalid()` (an invalid variant) and byte arrays. Type coercion for the
//! application's booleans and integers is done by [`Settings::get`], mirroring
//! `config/settings.py`.
//!
//! `@Variant(...)` (Qt's serialized arbitrary variants) is intentionally left
//! as a plain string: the application never writes it, and decoding it would
//! require a full `QDataStream` implementation.

#![forbid(unsafe_code)]
//!
//! # Formato MIRAGGIO
//!
//! Il nuovo formato TOML versionato vive in [`file`] ([`SettingsFile`]),
//! lo schema delle chiavi in [`schema`], l'import una tantum dal formato 2.x
//! in [`import`] ([`import_qsettings_ini`]). Il formato 2.x non viene mai
//! scritto (ADR-0008, D-01).
//!
//! Il lettore `.editorconfig` (scoperta a catena, `root = true`, glob di
//! sezione) vive in [`editorconfig`] ([`EditorConfig::for_file`]).

pub mod editorconfig;
pub mod file;
pub mod import;
pub mod schema;

pub use editorconfig::Properties;
pub use editorconfig::{
    EditorConfig, EndOfLine, IndentSize, IndentStyle, MaxLineLength,
    Properties as EditorConfigProperties,
};
pub use file::{LegacyValue, SettingValue, SettingsError, SettingsFile};
pub use import::{
    ImportNote, ImportReport, import_qsettings_ini, import_qsettings_ini_with_report,
};

use std::collections::BTreeMap;

/// A value as returned by `QSettings::value()` on a freshly loaded INI file,
/// plus the coerced results [`Settings::get`] can produce.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// An invalid variant: `@Invalid()`, or the result of asking for a missing
    /// key without a fallback. Maps to Python `None`.
    Invalid,
    /// A boolean produced by [`Settings::get`] coercion (QSettings itself never
    /// returns one when reading the INI file).
    Bool(bool),
    /// An integer produced by [`Settings::get`] coercion.
    Int(i64),
    /// A floating point number. QSettings does not produce it on read; kept for
    /// API completeness and future `@` variants.
    Double(f64),
    /// A single string, or a quoted value that contained commas.
    String(String),
    /// An unquoted comma-separated value (`QStringList`).
    StringList(Vec<String>),
    /// `@ByteArray(...)`, used by `window/geometry` and `window/state`.
    ByteArray(Vec<u8>),
}

impl Value {
    /// Borrows the value as a string, if it is one.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s),
            _ => None,
        }
    }

    /// Borrows the value as a string list, if it is one.
    #[must_use]
    pub fn as_string_list(&self) -> Option<&[String]> {
        match self {
            Self::StringList(list) => Some(list),
            _ => None,
        }
    }

    /// Borrows the value as a byte array, if it is one.
    #[must_use]
    pub fn as_byte_array(&self) -> Option<&[u8]> {
        match self {
            Self::ByteArray(bytes) => Some(bytes),
            _ => None,
        }
    }

    /// Returns the boolean value, if this is a [`Value::Bool`].
    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// Returns the integer value, if this is a [`Value::Int`].
    #[must_use]
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(i) => Some(*i),
            _ => None,
        }
    }
}

/// The parsed content of a QSettings INI file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Settings {
    values: BTreeMap<String, Value>,
}

impl Settings {
    /// Parses the text of a QSettings INI file.
    ///
    /// The returned keys are flat and nested (`editor/font_size`), in the same
    /// form as `QSettings::allKeys()`.
    #[must_use]
    pub fn parse(content: &str) -> Self {
        let content = content.strip_prefix('\u{feff}').unwrap_or(content);
        let mut values = BTreeMap::new();
        let mut section = String::new();

        for line in logical_lines(content) {
            let trimmed = line.trim_start();
            if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') {
                continue;
            }

            if let Some(rest) = trimmed.strip_prefix('[') {
                if let Some(end) = rest.find(']') {
                    section = parse_section(&rest[..end]);
                }
                continue;
            }

            let Some(eq) = find_equals(&line) else {
                continue;
            };
            let key_path = decode_path(line[..eq].trim());
            let key = if section.is_empty() {
                key_path
            } else if key_path.is_empty() {
                section.clone()
            } else {
                format!("{section}/{key_path}")
            };
            let value = parse_value(&line[eq + 1..]);
            values.insert(key, value);
        }

        Self { values }
    }

    /// Iterates over all keys in sorted order, like `QSettings::allKeys()`.
    pub fn all_keys(&self) -> impl Iterator<Item = &str> {
        self.values.keys().map(String::as_str)
    }

    /// Returns the raw value for `key`, or `None` if the key is absent.
    #[must_use]
    pub fn value(&self, key: &str) -> Option<&Value> {
        self.values.get(key)
    }

    /// Reads `key` applying the same fallback and coercion rules as
    /// `config/settings.py::Settings.get`.
    ///
    /// * If the key is absent, `fallback` is returned.
    /// * If the stored value is invalid (`@Invalid()`), [`Value::Invalid`] is
    ///   returned (PyQt returns `None`, ignoring the fallback).
    /// * If the stored value is a string and the fallback is a bool, the string
    ///   is `"true"`/`"1"`/`"yes"` (case-insensitive) -> true, else false.
    /// * If the stored value is a string and the fallback is an int, it is
    ///   parsed (surrounding whitespace allowed) or the fallback is returned.
    /// * Otherwise the stored value is returned unchanged.
    #[must_use]
    pub fn get(&self, key: &str, fallback: &Value) -> Value {
        match self.values.get(key) {
            None => fallback.clone(),
            Some(Value::Invalid) => Value::Invalid,
            Some(Value::String(s)) => match fallback {
                Value::Bool(_) => {
                    Value::Bool(matches!(s.to_lowercase().as_str(), "true" | "1" | "yes"))
                }
                Value::Int(_) => s
                    .trim()
                    .parse::<i64>()
                    .map_or_else(|_| fallback.clone(), Value::Int),
                _ => Value::String(s.clone()),
            },
            Some(value) => value.clone(),
        }
    }
}

/// Splits the file into logical lines, joining continuations (a trailing
/// backslash at the end of a line).
fn logical_lines(content: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut pending: Option<String> = None;

    for raw in content.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        let continues = trailing_backslashes(line) % 2 == 1;
        let piece = if continues {
            &line[..line.len() - 1]
        } else {
            line
        };

        match &mut pending {
            Some(buffer) => {
                buffer.push_str(piece);
                if !continues {
                    result.push(std::mem::take(buffer));
                    pending = None;
                }
            }
            None => {
                if continues {
                    pending = Some(piece.to_string());
                } else {
                    result.push(piece.to_string());
                }
            }
        }
    }

    if let Some(buffer) = pending {
        result.push(buffer);
    }
    result
}

fn trailing_backslashes(line: &str) -> usize {
    line.bytes().rev().take_while(|&b| b == b'\\').count()
}

/// Parses a section name: outer whitespace trimmed, `\` is a group separator
/// and each part is percent-decoded. `[General]` is the root group.
fn parse_section(raw: &str) -> String {
    let name = decode_path(raw.trim());
    if name == "General" {
        String::new()
    } else {
        name
    }
}

/// Converts a raw key/section fragment into a slash separated path.
fn decode_path(raw: &str) -> String {
    raw.split('\\')
        .map(percent_decode)
        .collect::<Vec<_>>()
        .join("/")
}

/// Decodes `%HH` sequences as UTF-8 bytes; malformed sequences are kept.
fn percent_decode(part: &str) -> String {
    let bytes = part.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(high), Some(low)) = (hex_value(bytes[i + 1]), hex_value(bytes[i + 2]))
        {
            out.push(high * 16 + low);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Finds the first `=` that is neither quoted nor escaped.
fn find_equals(line: &str) -> Option<usize> {
    let mut in_quotes = false;
    let mut escaped = false;
    for (index, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '"' => in_quotes = !in_quotes,
            '=' if !in_quotes => return Some(index),
            _ => {}
        }
    }
    None
}

/// Parses a raw value (text after `=`), reproducing QSettings' behaviour.
fn parse_value(raw: &str) -> Value {
    let raw = strip_inline_comment(raw);
    let tokens = split_tokens(raw);

    if tokens.len() == 1 {
        to_variant(unescape(tokens[0].trim()))
    } else {
        Value::StringList(tokens.iter().map(|token| unescape(token.trim())).collect())
    }
}

/// Cuts the value at the first unquoted, unescaped `;`.
fn strip_inline_comment(value: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    for (index, ch) in value.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '"' => in_quotes = !in_quotes,
            ';' if !in_quotes => return &value[..index],
            _ => {}
        }
    }
    value
}

/// Splits a value on unquoted, unescaped commas.
fn split_tokens(value: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut start = 0;
    let mut in_quotes = false;
    let mut escaped = false;
    for (index, ch) in value.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                tokens.push(&value[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    tokens.push(&value[start..]);
    tokens
}

/// Removes quotes and resolves escapes in one token.
fn unescape(token: &str) -> String {
    let mut out = String::new();
    let mut chars = token.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {}
            '\\' => unescape_one(&mut chars, &mut out),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_one(chars: &mut std::iter::Peekable<std::str::Chars<'_>>, out: &mut String) {
    let Some(ch) = chars.next() else {
        return;
    };
    match ch {
        'a' => out.push('\u{7}'),
        'b' => out.push('\u{8}'),
        'f' => out.push('\u{c}'),
        'n' => out.push('\n'),
        'r' => out.push('\r'),
        't' => out.push('\t'),
        'v' => out.push('\u{b}'),
        '0'..='7' => {
            let mut code = ch.to_digit(8).unwrap_or(0);
            for _ in 0..2 {
                match chars.peek().and_then(|c| c.to_digit(8)) {
                    Some(digit) => {
                        code = code * 8 + digit;
                        chars.next();
                    }
                    None => break,
                }
            }
            if let Some(decoded) = char::from_u32(code) {
                out.push(decoded);
            }
        }
        'x' => {
            // Qt: `\x` consuma al massimo due cifre esadecimali (`\x41B` = "AB").
            let mut code: u32 = 0;
            let mut any = false;
            for _ in 0..2 {
                match chars.peek().and_then(|c| c.to_digit(16)) {
                    Some(digit) => {
                        code = code * 16 + digit;
                        chars.next();
                        any = true;
                    }
                    None => break,
                }
            }
            if any && let Some(decoded) = char::from_u32(code) {
                out.push(decoded);
            }
        }
        '"' => out.push('"'),
        '\'' => out.push('\''),
        '\\' => out.push('\\'),
        // Unknown escapes are dropped, matching Qt's INI unescaper.
        _ => {}
    }
}

/// Interprets the `@...` markers QSettings writes.
fn to_variant(value: String) -> Value {
    if let Some(rest) = value.strip_prefix("@@") {
        return Value::String(format!("@{rest}"));
    }
    if value == "@Invalid()" {
        return Value::Invalid;
    }
    if let Some(inner) = value
        .strip_prefix("@String(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        return Value::String(inner.to_string());
    }
    if let Some(inner) = value
        .strip_prefix("@ByteArray(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        // The content was already unescaped; QSettings converts the resulting
        // string to bytes using Latin-1, replacing unrepresentable chars with
        // '?'. Bytes above 0x7F are written as \xNN, so this only matters for
        // hand-edited files.
        let bytes = inner
            .chars()
            .map(|ch| {
                let code = ch as u32;
                if code <= 0xFF { code as u8 } else { b'?' }
            })
            .collect();
        return Value::ByteArray(bytes);
    }
    Value::String(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(content: &str) -> Settings {
        Settings::parse(content)
    }

    fn string(value: &str) -> Value {
        Value::String(value.to_string())
    }

    #[test]
    fn boolean_values_stay_strings() {
        let settings = parsed("[a]\ntrue_key=true\nfalse_key=false\n");
        assert_eq!(settings.value("a/true_key"), Some(&string("true")));
        assert_eq!(settings.value("a/false_key"), Some(&string("false")));
    }

    #[test]
    fn numbers_stay_strings() {
        let settings = parsed("[a]\nint=11\nfloat=0.25\nleading=007\nplus=+5\n");
        assert_eq!(settings.value("a/int"), Some(&string("11")));
        assert_eq!(settings.value("a/float"), Some(&string("0.25")));
        assert_eq!(settings.value("a/leading"), Some(&string("007")));
        assert_eq!(settings.value("a/plus"), Some(&string("+5")));
    }

    #[test]
    fn unquoted_commas_become_lists() {
        let settings = parsed("[a]\nlist=one, two, three\nempty=,\n");
        assert_eq!(
            settings.value("a/list"),
            Some(&Value::StringList(vec![
                "one".into(),
                "two".into(),
                "three".into()
            ]))
        );
        assert_eq!(
            settings.value("a/empty"),
            Some(&Value::StringList(vec![String::new(), String::new()]))
        );
    }

    #[test]
    fn quoted_commas_stay_single_strings() {
        let settings = parsed("[a]\nquoted=\"x, y\"\n");
        assert_eq!(settings.value("a/quoted"), Some(&string("x, y")));
    }

    #[test]
    fn list_items_can_be_quoted() {
        let settings = parsed("[a]\nlist=\"a,b\", c\nspaced=\"  x  \", y\n");
        assert_eq!(
            settings.value("a/list"),
            Some(&Value::StringList(vec!["a,b".into(), "c".into()]))
        );
        assert_eq!(
            settings.value("a/spaced"),
            Some(&Value::StringList(vec!["  x  ".into(), "y".into()]))
        );
    }

    #[test]
    fn values_can_contain_equals_and_semicolons_when_quoted() {
        let settings = parsed("[a]\neq=\"x=y\"\nsemi=\"a;b\"\n");
        assert_eq!(settings.value("a/eq"), Some(&string("x=y")));
        assert_eq!(settings.value("a/semi"), Some(&string("a;b")));
    }

    #[test]
    fn unquoted_semicolon_starts_a_comment() {
        let settings = parsed("[a]\nk=a;b\nhash=a#b\n");
        assert_eq!(settings.value("a/k"), Some(&string("a")));
        assert_eq!(settings.value("a/hash"), Some(&string("a#b")));
    }

    #[test]
    fn hash_only_comments_at_line_start() {
        let settings = parsed("# comment\n[a]\n# comment\nk=v\n");
        assert_eq!(settings.all_keys().collect::<Vec<_>>(), vec!["a/k"]);
    }

    #[test]
    fn whitespace_is_trimmed_but_quoted_space_is_kept() {
        let settings = parsed("[a]\nplain=  value  \nquoted=\"  value  \"\n");
        assert_eq!(settings.value("a/plain"), Some(&string("value")));
        assert_eq!(settings.value("a/quoted"), Some(&string("  value  ")));
    }

    #[test]
    fn non_ascii_is_preserved() {
        let settings = parsed("[a]\nkey=città àèìòù\n");
        assert_eq!(settings.value("a/key"), Some(&string("città àèìòù")));
    }

    #[test]
    fn nested_keys_and_repeated_sections() {
        let content = "[a]\nx=1\ngrouped\\key=nested\n[a]\ny=2\n[a/sub]\nz=3\n";
        let settings = parsed(content);
        assert_eq!(settings.value("a/x"), Some(&string("1")));
        assert_eq!(settings.value("a/y"), Some(&string("2")));
        assert_eq!(settings.value("a/grouped/key"), Some(&string("nested")));
        assert_eq!(settings.value("a/sub/z"), Some(&string("3")));
    }

    #[test]
    fn general_section_is_the_root() {
        let settings = parsed("[General]\ntop=v\n");
        assert_eq!(settings.value("top"), Some(&string("v")));
    }

    #[test]
    fn empty_values_are_empty_strings() {
        let settings = parsed("[a]\nk=\nq=\"\"\n");
        assert_eq!(settings.value("a/k"), Some(&string("")));
        assert_eq!(settings.value("a/q"), Some(&string("")));
    }

    #[test]
    fn escapes_are_decoded() {
        let settings = parsed("[a]\nnl=line1\\nline2\ntab=a\\tb\nbs=C:\\\\path\nq=a\\\"b\n");
        assert_eq!(settings.value("a/nl"), Some(&string("line1\nline2")));
        assert_eq!(settings.value("a/tab"), Some(&string("a\tb")));
        assert_eq!(settings.value("a/bs"), Some(&string("C:\\path")));
        assert_eq!(settings.value("a/q"), Some(&string("a\"b")));
    }

    #[test]
    fn octal_and_hex_escapes() {
        let settings = parsed("[a]\noct=\\101\nhex=\\x41\n");
        assert_eq!(settings.value("a/oct"), Some(&string("A")));
        assert_eq!(settings.value("a/hex"), Some(&string("A")));
    }

    #[test]
    fn unknown_escape_drops_both_characters() {
        let settings = parsed("[a]\nk=A\\,B\n");
        assert_eq!(settings.value("a/k"), Some(&string("AB")));
    }

    #[test]
    fn continuation_lines_are_joined() {
        let settings = parsed("[a]\nk=line1\\\nline2\nj=line1\\\n   line2\n");
        assert_eq!(settings.value("a/k"), Some(&string("line1line2")));
        assert_eq!(settings.value("a/j"), Some(&string("line1   line2")));
    }

    #[test]
    fn invalid_and_byte_array_markers() {
        let settings = parsed("[a]\ninv=@Invalid()\nbytes=@ByteArray(\\x41\\0B)\n");
        assert_eq!(settings.value("a/inv"), Some(&Value::Invalid));
        assert_eq!(
            settings.value("a/bytes"),
            Some(&Value::ByteArray(vec![b'A', 0, b'B']))
        );
    }

    #[test]
    fn at_sign_is_escaped_by_doubling() {
        let settings = parsed("[a]\nk=@@foo\n");
        assert_eq!(settings.value("a/k"), Some(&string("@foo")));
    }

    #[test]
    fn percent_encoded_keys_are_decoded() {
        let settings = parsed("[a]\nkey%20with%20space=v\nkey%5Cback=v2\n");
        assert_eq!(settings.value("a/key with space"), Some(&string("v")));
        assert_eq!(settings.value("a/key\\back"), Some(&string("v2")));
    }

    #[test]
    fn get_coerces_booleans() {
        let settings = parsed("[a]\nt=true\ny=yes\none=1\nz=0\nf=false\n");
        for key in ["a/t", "a/y", "a/one"] {
            assert_eq!(settings.get(key, &Value::Bool(false)), Value::Bool(true));
        }
        for key in ["a/z", "a/f"] {
            assert_eq!(settings.get(key, &Value::Bool(true)), Value::Bool(false));
        }
    }

    #[test]
    fn get_coerces_integers() {
        let settings = parsed("[a]\nok=12\nspace= 5 \nbad=abc\n");
        assert_eq!(settings.get("a/ok", &Value::Int(0)), Value::Int(12));
        assert_eq!(settings.get("a/space", &Value::Int(0)), Value::Int(5));
        assert_eq!(settings.get("a/bad", &Value::Int(5)), Value::Int(5));
    }

    #[test]
    fn get_uses_fallback_for_missing_keys() {
        let settings = parsed("[a]\nk=v\n");
        assert_eq!(
            settings.get("missing", &Value::Bool(true)),
            Value::Bool(true)
        );
        assert_eq!(settings.get("a/k", &Value::Bool(false)), Value::Bool(false));
    }

    #[test]
    fn get_returns_invalid_even_with_fallback() {
        let settings = parsed("[a]\nk=@Invalid()\n");
        assert_eq!(settings.get("a/k", &Value::Bool(true)), Value::Invalid);
        assert_eq!(
            settings.get("a/k", &Value::StringList(vec![])),
            Value::Invalid
        );
    }

    #[test]
    fn get_leaves_floats_as_strings() {
        let settings = parsed("[a]\nk=0.25\n");
        assert_eq!(
            settings.get("a/k", &Value::Double(0.0)),
            Value::String("0.25".into())
        );
    }
}
