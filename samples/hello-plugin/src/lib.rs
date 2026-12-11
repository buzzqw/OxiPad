#![allow(static_mut_refs)]
//! Example OxiPad plugin (ABI 1) — see `docs/plugin-format.md`.
//!
//! The host (oxi-plugin runtime, wasmi) allocates memory with
//! `oxipad_alloc`, writes a JSON request such as
//! `{"command":"hello","args":{"text":"…"}}`, then calls
//! `oxipad_call`, which must return `(ptr << 32) | len` of a JSON
//! response: `{"ok":true,"result":{…}}` (or `{"ok":false,"error":…}`).
//! A `replacement` result replaces the selection; any other result
//! is shown in the Plugins panel.
//!
//! Panel buttons arrive with `args.params = {"inputs": {…},
//! "checks": {…}}` (see `plugin.toml`): `hello` reads the `name`
//! input and the `enthusiastic` checkbox from there. Unknown
//! commands are an error, never a silent greeting.

static mut REQUEST: Vec<u8> = Vec::new();
static mut RESPONSE: Vec<u8> = Vec::new();

#[no_mangle]
pub extern "C" fn oxipad_abi() -> i32 {
    1
}

#[no_mangle]
pub extern "C" fn oxipad_alloc(length: i32) -> i32 {
    unsafe {
        REQUEST.resize(length.max(0) as usize, 0);
        REQUEST.as_mut_ptr() as i32
    }
}

#[no_mangle]
pub extern "C" fn oxipad_call(ptr: i32, length: i32) -> i64 {
    let request = unsafe {
        let slice = std::slice::from_raw_parts(ptr as *const u8, length.max(0) as usize);
        String::from_utf8_lossy(slice).into_owned()
    };
    let response = handle(&request);
    unsafe {
        RESPONSE = response.into_bytes();
        ((RESPONSE.as_ptr() as u64) << 32 | RESPONSE.len() as u64) as i64
    }
}

fn handle(request: &str) -> String {
    let command = extract_string(request, "\"command\"").unwrap_or_default();
    match command.as_str() {
        "echo" => {
            let text = extract_string(request, "\"text\"").unwrap_or_default();
            format!(
                "{{\"ok\":true,\"result\":{{\"replacement\":\"{}\"}}}}",
                escape_json(&text)
            )
        }
        "hello" => {
            let name = extract_string(request, "\"name\"").unwrap_or_default();
            let enthusiastic = request.contains("\"enthusiastic\":true")
                || request.contains("\"enthusiastic\": true");
            let greeting = if name.trim().is_empty() {
                "Ciao da Hello!".to_string()
            } else if enthusiastic {
                format!("Ciao, {}!!!", name.trim())
            } else {
                format!("Ciao, {}!", name.trim())
            };
            format!(
                "{{\"ok\":true,\"result\":{{\"output\":\"{}\"}}}}",
                escape_json(&greeting)
            )
        }
        "" => r#"{"ok":false,"error":"comando mancante nella richiesta"}"#.to_string(),
        other => format!(
            "{{\"ok\":false,\"error\":\"comando sconosciuto: {}\"}}",
            escape_json(other)
        ),
    }
}

/// Minimal `"key":"…"` extraction (handles `\"`, `\\`, `\n`, `\uXXXX`).
fn extract_string(request: &str, key: &str) -> Option<String> {
    let key_at = request.find(key)?;
    let colon = request[key_at..].find(':')? + key_at;
    let start = request[colon..].find('"')? + colon + 1;
    let mut out = String::new();
    let mut chars = request[start..].chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                'b' => out.push('\u{8}'),
                'f' => out.push('\u{c}'),
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    let code = if hex.len() == 4 {
                        u32::from_str_radix(&hex, 16).ok()
                    } else {
                        None
                    };
                    match code {
                        // Coppia surrogate `\uD83D\uDE00`: unisce i due
                        // code unit nel code point astrale risultante.
                        Some(0xD800..=0xDBFF) => {
                            let mut low_hex = String::new();
                            if chars.next() == Some('\\') && chars.next() == Some('u') {
                                low_hex = chars.by_ref().take(4).collect();
                            }
                            let low = if low_hex.len() == 4 {
                                u32::from_str_radix(&low_hex, 16).ok()
                            } else {
                                None
                            };
                            if let Some(0xDC00..=0xDFFF) = low {
                                let c = 0x10000
                                    + ((code.unwrap() - 0xD800) << 10)
                                    + (low.unwrap() - 0xDC00);
                                if let Some(c) = char::from_u32(c) {
                                    out.push(c);
                                }
                            }
                        }
                        Some(0xDC00..=0xDFFF) => {} // surrogate basso solitario
                        Some(code) => {
                            if let Some(c) = char::from_u32(code) {
                                out.push(c);
                            }
                        }
                        None => {}
                    }
                }
                other => out.push(other),
            },
            other => out.push(other),
        }
    }
    None
}

fn escape_json(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            // Altri controlli (< 0x20): grezzi renderebbero il JSON
            // invalido per il parser dell'host.
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::handle;

    #[test]
    fn hello_uses_panel_inputs() {
        let plain = handle(r#"{"command":"hello","args":{}}"#);
        assert!(plain.contains("Ciao da Hello!"), "{plain}");
        let named = handle(
            r#"{"command":"hello","args":{"params":{"inputs":{"name":"Ada"},"checks":{"enthusiastic":true}}}}"#,
        );
        assert!(named.contains("Ciao, Ada!!!"), "{named}");
    }

    #[test]
    fn echo_round_trips_unicode_escapes() {
        let out = handle(r#"{"command":"echo","args":{"text":"citt\u00e0 \"x\""}}"#);
        assert!(out.contains("città"), "{out}");
        assert!(out.contains("\\\"x\\\""), "{out}");
    }

    #[test]
    fn echo_round_trips_control_and_astral_escapes() {
        // \b \f corti, \u0001 grezzo vietato in JSON, coppia surrogate.
        let out = handle(r#"{"command":"echo","args":{"text":"a\bb\fc\u0001d\ud83d\ude00"}}"#);
        assert!(out.contains("a\\bb\\fc"), "{out}");
        assert!(out.contains("\\u0001"), "{out}");
        assert!(!out.contains('\u{1}'), "{out}");
        assert!(out.contains("😀"), "{out}");
    }

    #[test]
    fn unknown_commands_are_errors() {
        let out = handle(r#"{"command":"bogus","args":{}}"#);
        assert!(out.contains("\"ok\":false"), "{out}");
        assert!(out.contains("bogus"), "{out}");
    }
}
