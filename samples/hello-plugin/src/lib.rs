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
    if request.contains("\"echo\"") {
        let text = extract_text(request).unwrap_or_default();
        format!(
            "{{\"ok\":true,\"result\":{{\"replacement\":\"{}\"}}}}",
            escape_json(&text)
        )
    } else {
        // `hello` (and any unknown command gets the greeting too,
        // to keep the sample tiny): shown in the Plugins panel.
        r#"{"ok":true,"result":{"output":"Ciao da Hello!"}}"#.to_string()
    }
}

/// Minimal `"text":"…"` extraction (handles `\"`, `\\`, `\n`).
fn extract_text(request: &str) -> Option<String> {
    let key_at = request.find("\"text\"")?;
    let colon = request[key_at..].find(':')? + key_at;
    let start = request[colon..].find('"')? + colon + 1;
    let mut out = String::new();
    let mut chars = request[start..].chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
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
            other => out.push(other),
        }
    }
    out
}
