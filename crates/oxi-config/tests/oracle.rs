//! Differential test against the QSettings oracle fixture.
//!
//! The fixture is produced by `tools/oracle/gen_qsettings_fixture.py` and
//! contains, for each INI file, the exact file content and what a freshly
//! started `QSettings` returns for every key. Here the Rust reader parses the
//! same content and must produce identical keys and values.
//!
//! The fixture JSON is small and fixed-shape, so a minimal parser is included
//! to avoid adding dependencies to this crate.

use std::collections::BTreeMap;

use oxi_config::{Settings, Value};

const FIXTURE: &str = include_str!("../../../fixtures/config/qsettings.json");

#[derive(Debug, Clone, PartialEq)]
enum Json {
    Null,
    Str(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(entries) => entries
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(value) => Some(value),
            _ => None,
        }
    }

    fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(items) => Some(items),
            _ => None,
        }
    }

    fn as_object(&self) -> Option<&[(String, Json)]> {
        match self {
            Json::Object(entries) => Some(entries),
            _ => None,
        }
    }
}

struct Parser<'a> {
    input: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input: input.as_bytes(),
            pos: 0,
        }
    }

    fn parse(mut self) -> Json {
        self.skip_whitespace();
        self.parse_value()
    }

    fn skip_whitespace(&mut self) {
        while let Some(&byte) = self.input.get(self.pos) {
            if byte.is_ascii_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn expect(&mut self, expected: u8) {
        assert_eq!(
            self.input.get(self.pos),
            Some(&expected),
            "unexpected input"
        );
        self.pos += 1;
    }

    fn parse_value(&mut self) -> Json {
        match self.input.get(self.pos) {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => Json::Str(self.parse_string()),
            Some(b'n') => {
                assert_eq!(&self.input[self.pos..self.pos + 4], b"null");
                self.pos += 4;
                Json::Null
            }
            other => panic!("unsupported JSON token: {other:?}"),
        }
    }

    fn parse_object(&mut self) -> Json {
        self.expect(b'{');
        let mut entries = Vec::new();
        self.skip_whitespace();
        if self.input.get(self.pos) == Some(&b'}') {
            self.pos += 1;
            return Json::Object(entries);
        }
        loop {
            self.skip_whitespace();
            let key = self.parse_string();
            self.skip_whitespace();
            self.expect(b':');
            self.skip_whitespace();
            let value = self.parse_value();
            entries.push((key, value));
            self.skip_whitespace();
            match self.input.get(self.pos) {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                other => panic!("unexpected token in object: {other:?}"),
            }
        }
        Json::Object(entries)
    }

    fn parse_array(&mut self) -> Json {
        self.expect(b'[');
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.input.get(self.pos) == Some(&b']') {
            self.pos += 1;
            return Json::Array(items);
        }
        loop {
            self.skip_whitespace();
            items.push(self.parse_value());
            self.skip_whitespace();
            match self.input.get(self.pos) {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                other => panic!("unexpected token in array: {other:?}"),
            }
        }
        Json::Array(items)
    }

    fn parse_string(&mut self) -> String {
        self.expect(b'"');
        let mut out = String::new();
        while let Some(&byte) = self.input.get(self.pos) {
            self.pos += 1;
            match byte {
                b'"' => return out,
                b'\\' => {
                    let escaped = self.input[self.pos];
                    self.pos += 1;
                    match escaped {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.parse_hex4();
                            if (0xD800..0xDC00).contains(&code) {
                                // High surrogate: combine with the next \uXXXX.
                                assert_eq!(&self.input[self.pos..self.pos + 2], b"\\u");
                                self.pos += 2;
                                let low = self.parse_hex4();
                                let combined = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                out.push(char::from_u32(combined).expect("valid surrogate pair"));
                            } else {
                                out.push(char::from_u32(code).expect("valid code point"));
                            }
                        }
                        other => panic!("unsupported escape: {}", other as char),
                    }
                }
                _ => {
                    // The fixture is UTF-8; collect the whole code point.
                    let start = self.pos - 1;
                    let width = utf8_width(byte);
                    let end = start + width;
                    out.push_str(
                        std::str::from_utf8(&self.input[start..end]).expect("valid UTF-8"),
                    );
                    self.pos = end;
                }
            }
        }
        panic!("unterminated string");
    }

    fn parse_hex4(&mut self) -> u32 {
        let mut code = 0;
        for _ in 0..4 {
            let digit = (self.input[self.pos] as char)
                .to_digit(16)
                .expect("hex digit");
            code = code * 16 + digit;
            self.pos += 1;
        }
        code
    }
}

fn utf8_width(first: u8) -> usize {
    match first {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        _ => 4,
    }
}

fn parse_fixture() -> Json {
    Parser::new(FIXTURE).parse()
}

fn decode_hex(text: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut chars = text.chars();
    while let (Some(high), Some(low)) = (chars.next(), chars.next()) {
        let value = |c: char| c.to_digit(16).expect("hex digit") as u8;
        bytes.push(value(high) * 16 + value(low));
    }
    bytes
}

fn expected_value(encoded: &Json) -> Value {
    let parts = encoded.as_array().expect("encoded value is an array");
    let kind = parts[0].as_str().expect("type tag");
    let payload = &parts[1];
    match kind {
        "invalid" => Value::Invalid,
        "string" => Value::String(payload.as_str().expect("string payload").to_string()),
        "list" => Value::StringList(
            payload
                .as_array()
                .expect("list payload")
                .iter()
                .map(|item| item.as_str().expect("list item").to_string())
                .collect(),
        ),
        "bytearray" => Value::ByteArray(decode_hex(payload.as_str().expect("hex payload"))),
        "bool" => Value::Bool(payload.as_str().expect("bool payload") == "true"),
        "int" => Value::Int(payload.as_str().expect("int payload").parse().unwrap()),
        "double" => Value::Double(payload.as_str().expect("double payload").parse().unwrap()),
        other => panic!("unsupported fixture type: {other}"),
    }
}

#[test]
fn matches_qsettings_oracle() {
    let fixture = parse_fixture();
    let cases = fixture
        .get("cases")
        .and_then(Json::as_array)
        .expect("cases");
    assert!(!cases.is_empty(), "fixture has no cases");

    for case in cases {
        let name = case.get("name").and_then(Json::as_str).expect("case name");
        let file = case
            .get("file")
            .and_then(Json::as_str)
            .expect("file content");
        let values = case
            .get("values")
            .and_then(Json::as_object)
            .expect("values");

        let settings = Settings::parse(file);

        let expected: BTreeMap<&str, &Json> = values
            .iter()
            .map(|(key, value)| (key.as_str(), value))
            .collect();
        let actual: Vec<&str> = settings.all_keys().collect();
        let expected_keys: Vec<&str> = expected.keys().copied().collect();
        assert_eq!(actual, expected_keys, "key mismatch in case {name}");

        for (key, encoded) in &expected {
            let want = expected_value(encoded);
            let got = settings
                .value(key)
                .cloned()
                .unwrap_or_else(|| panic!("missing key {key} in case {name}"));
            assert_eq!(got, want, "value mismatch for {key} in case {name}");
        }
    }
}
