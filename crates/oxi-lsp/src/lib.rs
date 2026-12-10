//! Client LSP minimale per OxiPad.
//!
//! La sessione è **one-shot**: avvia il server, esegue `initialize`, apre il
//! documento, attende `textDocument/publishDiagnostics`, chiude. È sufficiente
//! per le diagnostiche on-demand senza tenere un processo vivo per ogni tab.
//!
//! Trasporto: JSON-RPC 2.0 su stdio con framing `Content-Length`.

#![forbid(unsafe_code)]

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspDiagnostic {
    pub file: PathBuf,
    /// 1-based.
    pub line: u64,
    /// 1-based.
    pub column: u64,
    pub severity: String,
    pub message: String,
    pub source: String,
    pub code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LspError {
    NoServer(PathBuf),
    Spawn(String),
    Protocol(String),
    Timeout(String),
}

impl std::fmt::Display for LspError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoServer(path) => write!(f, "nessun server LSP per {}", path.display()),
            Self::Spawn(error) => write!(f, "avvio server LSP: {error}"),
            Self::Protocol(error) => write!(f, "protocollo LSP: {error}"),
            Self::Timeout(what) => write!(f, "timeout LSP: {what}"),
        }
    }
}

impl std::error::Error for LspError {}

/// Server LSP da usare per un file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspServer {
    pub program: String,
    pub args: Vec<String>,
    pub language_id: String,
}

impl LspServer {
    pub fn for_path(path: &Path) -> Option<Self> {
        if let Ok(command) = std::env::var("OXIPAD_LSP_COMMAND") {
            let mut parts = command.split_whitespace();
            let program = parts.next()?.to_string();
            return Some(Self {
                program,
                args: parts.map(str::to_string).collect(),
                language_id: language_id(path).to_string(),
            });
        }
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let (program, args): (&str, &[&str]) = match extension.as_str() {
            "tex" | "latex" => ("texlab", &[]),
            "rs" => ("rust-analyzer", &[]),
            "py" => ("pylsp", &[]),
            "go" => ("gopls", &[]),
            "js" | "mjs" | "cjs" => ("typescript-language-server", &["--stdio"]),
            "ts" | "tsx" => ("typescript-language-server", &["--stdio"]),
            _ => return None,
        };
        Some(Self {
            program: program.to_string(),
            args: args.iter().map(|arg| arg.to_string()).collect(),
            language_id: language_id(path).to_string(),
        })
    }
}

fn language_id(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "tex" | "latex" => "latex",
        "rs" => "rust",
        "py" => "python",
        "go" => "go",
        "ts" | "tsx" => "typescript",
        "js" | "mjs" | "cjs" => "javascript",
        _ => "plaintext",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionItem {
    pub label: String,
    pub kind: Option<u64>,
    pub detail: Option<String>,
    pub insert_text: String,
}

/// Posizione in un file (riga e colonna 1-based, come il resto di OxiPad).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspLocation {
    pub file: PathBuf,
    pub line: u64,
    pub column: u64,
}

/// Modifica testuale restituita da `textDocument/formatting` o `rename`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEdit {
    pub start_line: u64,
    pub start_column: u64,
    pub end_line: u64,
    pub end_column: u64,
    pub new_text: String,
}

/// Applica le modifiche dal fondo, così gli offset precedenti restano validi.
#[must_use]
pub fn apply_text_edits(text: &str, edits: &[TextEdit]) -> String {
    let mut edits = edits.to_vec();
    edits.sort_by(|a, b| {
        (b.start_line, b.start_column)
            .cmp(&(a.start_line, a.start_column))
            .then((b.end_line, b.end_column).cmp(&(a.end_line, a.end_column)))
    });
    let mut text = text.to_string();
    for edit in edits {
        let start = offset_for(text.as_str(), edit.start_line, edit.start_column);
        let end = offset_for(text.as_str(), edit.end_line, edit.end_column);
        if start <= end && end <= text.len() {
            text.replace_range(start..end, &edit.new_text);
        }
    }
    text
}

/// Offset in byte da riga/colonna 1-based (colonna in unità UTF-16, come LSP).
fn offset_for(text: &str, line: u64, column: u64) -> usize {
    let mut offset = 0usize;
    let mut current_line = 1u64;
    while current_line < line {
        match text[offset..].find('\n') {
            Some(index) => offset += index + 1,
            None => return text.len(),
        }
        current_line += 1;
    }
    let mut utf16 = 1u64;
    for character in text[offset..].chars() {
        if utf16 >= column || character == '\n' {
            break;
        }
        offset += character.len_utf8();
        utf16 += character.len_utf16() as u64;
    }
    offset
}

fn location_of(item: &Value) -> Option<LspLocation> {
    let (uri, range) = if let Some(uri) = item.get("uri") {
        (uri.as_str()?, item.get("range")?)
    } else {
        (
            item.get("targetUri")?.as_str()?,
            item.get("targetSelectionRange")
                .or_else(|| item.get("targetRange"))?,
        )
    };
    let file = uri_to_path(uri)?;
    let start = range.get("start")?;
    Some(LspLocation {
        file,
        line: start.get("line")?.as_u64()? + 1,
        column: start.get("character")?.as_u64()? + 1,
    })
}

fn parse_locations(result: &Value) -> Vec<LspLocation> {
    match result {
        Value::Array(items) => items.iter().filter_map(location_of).collect(),
        Value::Object(_) => location_of(result).into_iter().collect(),
        _ => Vec::new(),
    }
}

fn text_edits_of(value: &Value) -> Vec<TextEdit> {
    let Some(items) = value.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let range = item.get("range")?;
            let start = range.get("start")?;
            let end = range.get("end")?;
            Some(TextEdit {
                start_line: start.get("line")?.as_u64()? + 1,
                start_column: start.get("character")?.as_u64()? + 1,
                end_line: end.get("line")?.as_u64()? + 1,
                end_column: end.get("character")?.as_u64()? + 1,
                new_text: item.get("newText")?.as_str()?.to_string(),
            })
        })
        .collect()
}

fn parse_workspace_edit(result: &Value) -> Vec<(PathBuf, Vec<TextEdit>)> {
    let mut files: Vec<(PathBuf, Vec<TextEdit>)> = Vec::new();
    if let Some(changes) = result.get("changes").and_then(Value::as_object) {
        for (uri, edits) in changes {
            if let Some(path) = uri_to_path(uri) {
                files.push((path, text_edits_of(edits)));
            }
        }
    }
    if let Some(changes) = result.get("documentChanges").and_then(Value::as_array) {
        for change in changes {
            let Some(uri) = change
                .get("textDocument")
                .and_then(|document| document.get("uri"))
                .and_then(Value::as_str)
            else {
                continue;
            };
            let Some(path) = uri_to_path(uri) else {
                continue;
            };
            let edits = text_edits_of(change.get("edits").unwrap_or(&Value::Null));
            files.push((path, edits));
        }
    }
    files
}

/// Esegue una sessione one-shot e restituisce il risultato di una richiesta
/// dopo `didOpen` (completion, hover, ...).
fn request(
    server: &LspServer,
    path: &Path,
    text: &str,
    method: &str,
    params: Value,
    timeout: Duration,
) -> Result<Value, LspError> {
    let mut child = Command::new(&server.program)
        .args(&server.args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| LspError::Spawn(error.to_string()))?;
    let result = (|| {
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| LspError::Spawn("stdin".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| LspError::Spawn("stdout".into()))?;
        let (sender, receiver) = mpsc::channel::<Value>();
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            while let Ok(Some(message)) = read_message(&mut reader) {
                if sender.send(message).is_err() {
                    break;
                }
            }
        });
        let file_uri = path_to_uri(path);
        let root_uri = path_to_uri(path.parent().unwrap_or_else(|| Path::new("/")));
        write_message(
            &mut stdin,
            &json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "processId": std::process::id(),
                    "rootUri": root_uri,
                    "capabilities": {
                        "textDocument": {
                            "completion": {"completionItem": {"snippetSupport": false}},
                            "hover": {"contentFormat": ["plaintext", "markdown"]},
                            "definition": {"linkSupport": true},
                            "references": {},
                            "rename": {"prepareSupport": false},
                            "formatting": {}
                        }
                    }
                }
            }),
        )?;
        wait_response(&receiver, 1, timeout)?;
        write_message(
            &mut stdin,
            &json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
        )?;
        write_message(
            &mut stdin,
            &json!({
                "jsonrpc": "2.0",
                "method": "textDocument/didOpen",
                "params": {"textDocument": {
                    "uri": file_uri,
                    "languageId": server.language_id,
                    "version": 1,
                    "text": text
                }}
            }),
        )?;
        write_message(
            &mut stdin,
            &json!({"jsonrpc":"2.0","id":3,"method":method,"params":params}),
        )?;
        let response = wait_response(&receiver, 3, timeout)?;
        let _ = write_message(
            &mut stdin,
            &json!({"jsonrpc":"2.0","id":2,"method":"shutdown","params":null}),
        );
        let _ = write_message(&mut stdin, &json!({"jsonrpc":"2.0","method":"exit"}));
        Ok(response)
    })();
    let _ = child.kill();
    let _ = child.wait();
    result
}

/// Completioni alla posizione (0-based, colonna UTF-16).
pub fn completion(
    server: &LspServer,
    path: &Path,
    text: &str,
    line: u64,
    column: u64,
    timeout: Duration,
) -> Result<Vec<CompletionItem>, LspError> {
    let uri = path_to_uri(path);
    let response = request(
        server,
        path,
        text,
        "textDocument/completion",
        json!({
            "textDocument": {"uri": uri},
            "position": {"line": line, "character": column}
        }),
        timeout,
    )?;
    let result = response.get("result").cloned().unwrap_or(Value::Null);
    let items = if let Some(items) = result.as_array() {
        items.clone()
    } else if let Some(items) = result.get("items").and_then(Value::as_array) {
        items.clone()
    } else {
        return Ok(Vec::new());
    };
    Ok(items
        .iter()
        .filter_map(|item| {
            let label = item.get("label").and_then(Value::as_str)?;
            Some(CompletionItem {
                label: label.to_string(),
                kind: item.get("kind").and_then(Value::as_u64),
                detail: item
                    .get("detail")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                insert_text: item
                    .get("insertText")
                    .and_then(Value::as_str)
                    .unwrap_or(label)
                    .to_string(),
            })
        })
        .collect())
}

/// Testo di hover, se il server lo fornisce.
pub fn hover(
    server: &LspServer,
    path: &Path,
    text: &str,
    line: u64,
    column: u64,
    timeout: Duration,
) -> Result<Option<String>, LspError> {
    let uri = path_to_uri(path);
    let response = request(
        server,
        path,
        text,
        "textDocument/hover",
        json!({
            "textDocument": {"uri": uri},
            "position": {"line": line, "character": column}
        }),
        timeout,
    )?;
    let result = response.get("result").cloned().unwrap_or(Value::Null);
    let Some(contents) = result.get("contents") else {
        return Ok(None);
    };
    let text = hover_text(contents);
    Ok((!text.trim().is_empty()).then_some(text))
}

fn hover_text(contents: &Value) -> String {
    if let Some(text) = contents.as_str() {
        return text.to_string();
    }
    if let Some(value) = contents.get("value").and_then(Value::as_str) {
        return value.to_string();
    }
    if let Some(items) = contents.as_array() {
        return items
            .iter()
            .map(hover_text)
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
    }
    String::new()
}

/// Vai a definizione (`textDocument/definition`).
pub fn definition(
    server: &LspServer,
    path: &Path,
    text: &str,
    line: u64,
    column: u64,
    timeout: Duration,
) -> Result<Vec<LspLocation>, LspError> {
    let uri = path_to_uri(path);
    let response = request(
        server,
        path,
        text,
        "textDocument/definition",
        json!({
            "textDocument": {"uri": uri},
            "position": {"line": line, "character": column}
        }),
        timeout,
    )?;
    Ok(parse_locations(
        response.get("result").unwrap_or(&Value::Null),
    ))
}

/// Trova riferimenti (`textDocument/references`, inclusa la dichiarazione).
pub fn references(
    server: &LspServer,
    path: &Path,
    text: &str,
    line: u64,
    column: u64,
    timeout: Duration,
) -> Result<Vec<LspLocation>, LspError> {
    let uri = path_to_uri(path);
    let response = request(
        server,
        path,
        text,
        "textDocument/references",
        json!({
            "textDocument": {"uri": uri},
            "position": {"line": line, "character": column},
            "context": {"includeDeclaration": true}
        }),
        timeout,
    )?;
    Ok(parse_locations(
        response.get("result").unwrap_or(&Value::Null),
    ))
}

/// Rinomina un simbolo (`textDocument/rename`).
///
/// Restituisce le modifiche per file; il chiamante le applica ai documenti
/// aperti e a quelli su disco.
pub fn rename(
    server: &LspServer,
    path: &Path,
    text: &str,
    line: u64,
    column: u64,
    new_name: &str,
    timeout: Duration,
) -> Result<Vec<(PathBuf, Vec<TextEdit>)>, LspError> {
    let uri = path_to_uri(path);
    let response = request(
        server,
        path,
        text,
        "textDocument/rename",
        json!({
            "textDocument": {"uri": uri},
            "position": {"line": line, "character": column},
            "newName": new_name
        }),
        timeout,
    )?;
    Ok(parse_workspace_edit(
        response.get("result").unwrap_or(&Value::Null),
    ))
}

/// Formattazione dell'intero documento (`textDocument/formatting`).
pub fn formatting(
    server: &LspServer,
    path: &Path,
    text: &str,
    tab_size: u64,
    insert_spaces: bool,
    timeout: Duration,
) -> Result<Vec<TextEdit>, LspError> {
    let uri = path_to_uri(path);
    let response = request(
        server,
        path,
        text,
        "textDocument/formatting",
        json!({
            "textDocument": {"uri": uri},
            "options": {"tabSize": tab_size, "insertSpaces": insert_spaces}
        }),
        timeout,
    )?;
    Ok(text_edits_of(
        response.get("result").unwrap_or(&Value::Null),
    ))
}

/// Esegue una sessione LSP e restituisce le diagnostiche del documento.
pub fn diagnostics(
    server: &LspServer,
    path: &Path,
    text: &str,
    timeout: Duration,
) -> Result<Vec<LspDiagnostic>, LspError> {
    let mut child = Command::new(&server.program)
        .args(&server.args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| LspError::Spawn(error.to_string()))?;
    let result = run_session(&mut child, server, path, text, timeout);
    let _ = child.kill();
    let _ = child.wait();
    result
}

fn run_session(
    child: &mut Child,
    server: &LspServer,
    path: &Path,
    text: &str,
    timeout: Duration,
) -> Result<Vec<LspDiagnostic>, LspError> {
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| LspError::Spawn("stdin".into()))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| LspError::Spawn("stdout".into()))?;
    let (sender, receiver) = mpsc::channel::<Value>();
    thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        while let Ok(Some(message)) = read_message(&mut reader) {
            if sender.send(message).is_err() {
                break;
            }
        }
    });

    let file_uri = path_to_uri(path);
    let root = path.parent().unwrap_or_else(|| Path::new("/"));
    let root_uri = path_to_uri(root);
    write_message(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "processId": std::process::id(),
                "rootUri": root_uri,
                "capabilities": {
                    "textDocument": {
                        "publishDiagnostics": {"relatedInformation": false}
                    }
                }
            }
        }),
    )?;

    wait_response(&receiver, 1, timeout)?;
    write_message(
        &mut stdin,
        &json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
    )?;
    write_message(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": {
                "textDocument": {
                    "uri": file_uri,
                    "languageId": server.language_id,
                    "version": 1,
                    "text": text
                }
            }
        }),
    )?;

    let deadline = Instant::now() + timeout;
    let diagnostics = loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(LspError::Timeout("publishDiagnostics".into()));
        }
        let message = receiver
            .recv_timeout(remaining)
            .map_err(|_| LspError::Timeout("publishDiagnostics".into()))?;
        if message.get("method").and_then(Value::as_str) == Some("textDocument/publishDiagnostics")
            && let Some(params) = message.get("params")
        {
            break parse_diagnostics(params, path);
        }
    };

    let _ = write_message(
        &mut stdin,
        &json!({"jsonrpc":"2.0","id":2,"method":"shutdown","params":null}),
    );
    let _ = write_message(&mut stdin, &json!({"jsonrpc":"2.0","method":"exit"}));
    Ok(diagnostics)
}

fn wait_response(
    receiver: &mpsc::Receiver<Value>,
    id: i64,
    timeout: Duration,
) -> Result<Value, LspError> {
    let deadline = Instant::now() + timeout;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(LspError::Timeout(format!("risposta id {id}")));
        }
        let message = receiver
            .recv_timeout(remaining)
            .map_err(|_| LspError::Timeout(format!("risposta id {id}")))?;
        if message.get("id").and_then(Value::as_i64) == Some(id) {
            if let Some(error) = message.get("error") {
                return Err(LspError::Protocol(error.to_string()));
            }
            return Ok(message);
        }
    }
}

fn parse_diagnostics(params: &Value, fallback: &Path) -> Vec<LspDiagnostic> {
    let uri = params
        .get("uri")
        .and_then(Value::as_str)
        .and_then(uri_to_path)
        .unwrap_or_else(|| fallback.to_path_buf());
    let Some(items) = params.get("diagnostics").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .map(|item| {
            let severity = match item.get("severity").and_then(Value::as_u64) {
                Some(1) => "error",
                Some(2) => "warning",
                Some(3) => "info",
                _ => "hint",
            };
            let start = item.get("range").and_then(|range| range.get("start"));
            let line = start
                .and_then(|start| start.get("line"))
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let character = start
                .and_then(|start| start.get("character"))
                .and_then(Value::as_u64)
                .unwrap_or(0);
            LspDiagnostic {
                file: uri.clone(),
                line: line + 1,
                column: character + 1,
                severity: severity.to_string(),
                message: item
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                source: item
                    .get("source")
                    .and_then(Value::as_str)
                    .unwrap_or("lsp")
                    .to_string(),
                code: item.get("code").map(|code| code.to_string()),
            }
        })
        .collect()
}

fn write_message(writer: &mut impl Write, value: &Value) -> Result<(), LspError> {
    let body = serde_json::to_vec(value).map_err(|error| LspError::Protocol(error.to_string()))?;
    write!(writer, "Content-Length: {}\r\n\r\n", body.len())
        .map_err(|error| LspError::Protocol(error.to_string()))?;
    writer
        .write_all(&body)
        .and_then(|()| writer.flush())
        .map_err(|error| LspError::Protocol(error.to_string()))
}

fn read_message(reader: &mut impl BufRead) -> Result<Option<Value>, LspError> {
    let mut length = None;
    loop {
        let mut line = String::new();
        let read = reader
            .read_line(&mut line)
            .map_err(|error| LspError::Protocol(error.to_string()))?;
        if read == 0 {
            return Ok(None);
        }
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            break;
        }
        if let Some(value) = line.strip_prefix("Content-Length:") {
            length = value.trim().parse::<usize>().ok();
        }
    }
    let Some(length) = length else {
        return Err(LspError::Protocol("manca Content-Length".into()));
    };
    let mut body = vec![0u8; length];
    reader
        .read_exact(&mut body)
        .map_err(|error| LspError::Protocol(error.to_string()))?;
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(|error| LspError::Protocol(error.to_string()))
}

fn path_to_uri(path: &Path) -> String {
    let absolute = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let text = absolute.to_string_lossy().replace('\\', "/");
    let mut encoded = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'/') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    format!("file://{encoded}")
}

fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let mut bytes = Vec::new();
    let mut chars = rest.bytes();
    while let Some(byte) = chars.next() {
        if byte == b'%' {
            let high = chars.next()?;
            let low = chars.next()?;
            let value = u8::from_str_radix(&String::from_utf8_lossy(&[high, low]), 16).ok()?;
            bytes.push(value);
        } else {
            bytes.push(byte);
        }
    }
    Some(PathBuf::from(String::from_utf8_lossy(&bytes).into_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn framed(value: &Value) -> Vec<u8> {
        let mut buffer = Vec::new();
        write_message(&mut buffer, value).unwrap();
        buffer
    }

    #[test]
    fn framing_round_trip() {
        let value = json!({"jsonrpc":"2.0","id":1,"result":{}});
        let bytes = framed(&value);
        let mut cursor = Cursor::new(bytes);
        assert_eq!(read_message(&mut cursor).unwrap(), Some(value));
        assert_eq!(read_message(&mut cursor).unwrap(), None);
    }

    #[test]
    fn parses_diagnostics_and_uris() {
        let params = json!({
            "uri": "file:///tmp/citt%C3%A0.tex",
            "diagnostics": [{
                "range": {"start": {"line": 4, "character": 2}, "end": {"line": 4, "character": 5}},
                "severity": 2,
                "message": "Undefined reference",
                "source": "texlab",
                "code": "LATEX"
            }]
        });
        let diagnostics = parse_diagnostics(&params, Path::new("/tmp/fallback.tex"));
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].file, PathBuf::from("/tmp/città.tex"));
        assert_eq!(diagnostics[0].line, 5);
        assert_eq!(diagnostics[0].column, 3);
        assert_eq!(diagnostics[0].severity, "warning");
    }

    #[test]
    fn parses_locations_and_workspace_edits() {
        let locations = parse_locations(&json!([
            {"uri": "file:///tmp/doc.tex", "range": {"start": {"line": 2, "character": 4}}},
            {"targetUri": "file:///tmp/other.tex", "targetSelectionRange": {"start": {"line": 0, "character": 0}}}
        ]));
        assert_eq!(locations.len(), 2);
        assert_eq!(locations[0].line, 3);
        assert_eq!(locations[0].column, 5);
        assert_eq!(locations[1].file, PathBuf::from("/tmp/other.tex"));

        let workspace = parse_workspace_edit(&json!({
            "changes": {
                "file:///tmp/doc.tex": [
                    {"range": {"start": {"line": 0, "character": 1}, "end": {"line": 0, "character": 3}}, "newText": "X"}
                ]
            }
        }));
        assert_eq!(workspace.len(), 1);
        assert_eq!(workspace[0].1[0].start_line, 1);
        assert_eq!(workspace[0].1[0].new_text, "X");
    }

    #[test]
    fn applies_edits_back_to_front() {
        let text = "uno due tre\n";
        let edits = vec![
            TextEdit {
                start_line: 1,
                start_column: 1,
                end_line: 1,
                end_column: 4,
                new_text: "UNO".into(),
            },
            TextEdit {
                start_line: 1,
                start_column: 5,
                end_line: 1,
                end_column: 8,
                new_text: "DUE".into(),
            },
        ];
        assert_eq!(apply_text_edits(text, &edits), "UNO DUE tre\n");
    }

    #[test]
    fn server_selection_uses_extensions() {
        assert_eq!(
            LspServer::for_path(Path::new("a.tex")).unwrap().program,
            "texlab"
        );
        assert_eq!(
            LspServer::for_path(Path::new("a.rs")).unwrap().program,
            "rust-analyzer"
        );
        assert!(LspServer::for_path(Path::new("a.txt")).is_none());
    }
}
