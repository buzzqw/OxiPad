//! Client LSP per OxiPad.
//!
//! Le richieste interattive usano una sessione persistente per workspace
//! (avvio unico, `initialize`, `didChange` con il testo corrente). I
//! diagnostici usano invece una sessione one-shot: avvia il server, apre il
//! documento, attende `textDocument/publishDiagnostics` e chiude.
//!
//! Trasporto: JSON-RPC 2.0 su stdio con framing `Content-Length`.

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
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
        Self::for_path_with_command(path, None)
    }

    /// Come [`Self::for_path`], con un comando per linguaggio che sostituisce
    /// programma e argomenti predefiniti (la variabile `OXIPAD_LSP_COMMAND`
    /// resta prioritaria su tutto).
    pub fn for_path_with_command(path: &Path, command: Option<&str>) -> Option<Self> {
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
        let (default_program, default_args): (&str, &[&str]) = match extension.as_str() {
            "tex" | "latex" => ("texlab", &[]),
            "rs" => ("rust-analyzer", &[]),
            "py" => ("pylsp", &[]),
            "go" => ("gopls", &[]),
            "c" | "cc" | "cp" | "cpp" | "cxx" | "c++" | "h" | "hh" | "hpp" | "hxx" | "h++"
            | "inl" | "ipp" | "tpp" | "cppm" | "ixx" | "mxx" => ("clangd", &[]),
            "js" | "mjs" | "cjs" | "jsx" => ("typescript-language-server", &["--stdio"]),
            "ts" | "tsx" | "mts" | "cts" => ("typescript-language-server", &["--stdio"]),
            _ => return None,
        };
        let (program, args): (String, Vec<String>) = match command {
            Some(command) => {
                let mut parts = command.split_whitespace();
                let program = parts.next()?;
                (program.to_string(), parts.map(str::to_string).collect())
            }
            None => (
                default_program.to_string(),
                default_args.iter().map(|arg| arg.to_string()).collect(),
            ),
        };
        Some(Self {
            program,
            args,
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
        "c" => "c",
        "cc" | "cp" | "cpp" | "cxx" | "c++" | "h" | "hh" | "hpp" | "hxx" | "h++" | "inl"
        | "ipp" | "tpp" | "cppm" | "ixx" | "mxx" => "cpp",
        "ts" | "mts" | "cts" => "typescript",
        "tsx" => "typescriptreact",
        "js" | "mjs" | "cjs" => "javascript",
        "jsx" => "javascriptreact",
        _ => "plaintext",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionItem {
    pub label: String,
    pub kind: Option<u64>,
    pub detail: Option<String>,
    pub insert_text: String,
    /// `insertTextFormat`: 1 = testo semplice, 2 = snippet LSP.
    pub insert_text_format: u64,
    pub filter_text: Option<String>,
    pub sort_text: Option<String>,
    /// Modifiche aggiuntive nello stesso documento (es. auto-import).
    pub additional_edits: Vec<TextEdit>,
}

/// Token semantico già convertito in offset byte sul testo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticToken {
    pub start: usize,
    pub end: usize,
    pub kind: String,
}

/// Voce della gerarchia di chiamate (`callHierarchy/*`): il valore JSON
/// originale viene rimandato al server nelle richieste successive.
#[derive(Debug, Clone, PartialEq)]
pub struct CallHierarchyItem {
    pub name: String,
    pub kind: String,
    pub path: PathBuf,
    pub line: u64,
    pub column: u64,
    pub item: Value,
}

/// Inlay hint LSP (posizione 0-based, testo da mostrare).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlayHint {
    pub line: u64,
    pub column: u64,
    pub text: String,
    pub kind: u64,
}

/// Un parametro di una firma (`signatureHelp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignatureParameter {
    pub label: String,
}

/// Una firma (funzione/metodo) restituita da `textDocument/signatureHelp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignatureInfo {
    pub label: String,
    pub documentation: Option<String>,
    pub parameters: Vec<SignatureParameter>,
}

/// Risposta di `textDocument/signatureHelp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignatureHelp {
    pub signatures: Vec<SignatureInfo>,
    pub active_signature: Option<u64>,
    pub active_parameter: Option<u64>,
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

/// Simbolo restituito da `workspace/symbol` o `textDocument/documentSymbol`.
///
/// A differenza di [`LspLocation`] e [`TextEdit`], `line` e `column` sono
/// 0-based, come nel protocollo LSP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspSymbol {
    pub name: String,
    pub kind: String,
    pub path: PathBuf,
    pub line: u64,
    pub column: u64,
    /// Profondità gerarchica (0 per `SymbolInformation` piatti).
    pub depth: u64,
}

/// Azione rapida restituita da `textDocument/codeAction`.
///
/// `edits` raggruppa le modifiche per file (come [`rename`]); `command` è
/// `(identificativo del comando, arguments)` quando l'azione ne espone uno.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspCodeAction {
    pub title: String,
    pub edits: Vec<(PathBuf, Vec<TextEdit>)>,
    /// Operazioni su file (create/rename/delete) incluse nella code action.
    pub resources: Vec<ResourceOperation>,
    pub command: Option<(String, Value)>,
}

/// Operazione su file di un `WorkspaceEdit` (`documentChanges`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResourceOperation {
    Create {
        path: PathBuf,
        overwrite: bool,
    },
    Rename {
        old_path: PathBuf,
        new_path: PathBuf,
        overwrite: bool,
    },
    Delete {
        path: PathBuf,
        recursive: bool,
        ignore_if_not_exists: bool,
    },
}

/// Modifiche testuali più operazioni su file di un `WorkspaceEdit`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkspaceEdit {
    pub edits: Vec<(PathBuf, Vec<TextEdit>)>,
    pub resources: Vec<ResourceOperation>,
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
pub fn text_offset(text: &str, line: u64, column: u64) -> usize {
    offset_for(text, line, column)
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
    parse_workspace_edit_full(result).edits
}

fn parse_workspace_edit_full(result: &Value) -> WorkspaceEdit {
    let mut files: Vec<(PathBuf, Vec<TextEdit>)> = Vec::new();
    let mut resources: Vec<ResourceOperation> = Vec::new();
    if let Some(changes) = result.get("changes").and_then(Value::as_object) {
        for (uri, edits) in changes {
            if let Some(path) = uri_to_path(uri) {
                files.push((path, text_edits_of(edits)));
            }
        }
    }
    if let Some(changes) = result.get("documentChanges").and_then(Value::as_array) {
        for change in changes {
            if let Some(uri) = change
                .get("textDocument")
                .and_then(|document| document.get("uri"))
                .and_then(Value::as_str)
            {
                if let Some(path) = uri_to_path(uri) {
                    let edits = text_edits_of(change.get("edits").unwrap_or(&Value::Null));
                    files.push((path, edits));
                }
                continue;
            }
            let Some(kind) = change.get("kind").and_then(Value::as_str) else {
                continue;
            };
            let options = change.get("options");
            let flag = |name: &str| {
                options
                    .and_then(|options| options.get(name))
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
            };
            match kind {
                "create" => {
                    if let Some(path) = change
                        .get("uri")
                        .and_then(Value::as_str)
                        .and_then(uri_to_path)
                    {
                        resources.push(ResourceOperation::Create {
                            path,
                            overwrite: flag("overwrite") || flag("ignoreIfExists"),
                        });
                    }
                }
                "rename" => {
                    if let (Some(old_path), Some(new_path)) = (
                        change
                            .get("oldUri")
                            .and_then(Value::as_str)
                            .and_then(uri_to_path),
                        change
                            .get("newUri")
                            .and_then(Value::as_str)
                            .and_then(uri_to_path),
                    ) {
                        resources.push(ResourceOperation::Rename {
                            old_path,
                            new_path,
                            overwrite: flag("overwrite"),
                        });
                    }
                }
                "delete" => {
                    if let Some(path) = change
                        .get("uri")
                        .and_then(Value::as_str)
                        .and_then(uri_to_path)
                    {
                        resources.push(ResourceOperation::Delete {
                            path,
                            recursive: flag("recursive"),
                            ignore_if_not_exists: flag("ignoreIfNotExists"),
                        });
                    }
                }
                _ => {}
            }
        }
    }
    WorkspaceEdit {
        edits: group_edits(files),
        resources,
    }
}

/// Risultato di `workspace/willRenameFiles`: un WorkspaceEdit, un array o null.
fn parse_will_rename_result(result: &Value) -> WorkspaceEdit {
    match result {
        Value::Array(items) => {
            let mut merged = WorkspaceEdit::default();
            for item in items {
                let edit = parse_workspace_edit_full(item);
                merged.edits.extend(edit.edits);
                merged.resources.extend(edit.resources);
            }
            merged.edits = group_edits(merged.edits);
            merged
        }
        Value::Object(_) => parse_workspace_edit_full(result),
        _ => WorkspaceEdit::default(),
    }
}

/// Numero massimo di simboli restituiti da [`workspace_symbols`].
const MAX_LSP_SYMBOLS: usize = 200;

/// Etichetta per `SymbolKind` LSP (numeri 1-26); fallback `"symbol"`.
fn symbol_kind_label(kind: Option<u64>) -> String {
    let label = match kind {
        Some(1) => "File",
        Some(2) => "Module",
        Some(3) => "Namespace",
        Some(4) => "Package",
        Some(5) => "Class",
        Some(6) => "Method",
        Some(7) => "Property",
        Some(8) => "Field",
        Some(9) => "Constructor",
        Some(10) => "Enum",
        Some(11) => "Interface",
        Some(12) => "Function",
        Some(13) => "Variable",
        Some(14) => "Constant",
        Some(15) => "String",
        Some(16) => "Number",
        Some(17) => "Boolean",
        Some(18) => "Array",
        Some(19) => "Object",
        Some(20) => "Key",
        Some(21) => "Null",
        Some(22) => "EnumMember",
        Some(23) => "Struct",
        Some(24) => "Event",
        Some(25) => "Operator",
        Some(26) => "TypeParameter",
        _ => "symbol",
    };
    label.to_string()
}

fn range_start(value: &Value) -> Option<(u64, u64)> {
    let start = value.get("start")?;
    Some((
        start.get("line")?.as_u64()?,
        start.get("character")?.as_u64()?,
    ))
}

/// Simbolo singolo (SymbolInformation o DocumentSymbol) più eventuali figli.
fn collect_symbol(item: &Value, fallback: &Path, out: &mut Vec<LspSymbol>, depth: u64) {
    if out.len() >= MAX_LSP_SYMBOLS {
        return;
    }
    if let Some(name) = item.get("name").and_then(Value::as_str) {
        let kind = symbol_kind_label(item.get("kind").and_then(Value::as_u64));
        // SymbolInformation: location completa. DocumentSymbol gerarchico:
        // nessun location, si usa il file aperto con didOpen (fallback).
        let (path, line, column) = if let Some(location) = item.get("location") {
            let path = location
                .get("uri")
                .and_then(Value::as_str)
                .and_then(uri_to_path)
                .unwrap_or_else(|| fallback.to_path_buf());
            let (line, column) = location
                .get("range")
                .and_then(range_start)
                .unwrap_or((0, 0));
            (path, line, column)
        } else {
            let (line, column) = item
                .get("selectionRange")
                .or_else(|| item.get("range"))
                .and_then(range_start)
                .unwrap_or((0, 0));
            (fallback.to_path_buf(), line, column)
        };
        out.push(LspSymbol {
            name: name.to_string(),
            kind,
            path,
            line,
            column,
            depth,
        });
    }
    if let Some(children) = item.get("children").and_then(Value::as_array) {
        for child in children {
            collect_symbol(child, fallback, out, depth + 1);
            if out.len() >= MAX_LSP_SYMBOLS {
                return;
            }
        }
    }
}

fn parse_workspace_symbols(result: &Value, fallback: &Path) -> Vec<LspSymbol> {
    let mut symbols = Vec::new();
    match result {
        Value::Array(items) => {
            for item in items {
                collect_symbol(item, fallback, &mut symbols, 0);
                if symbols.len() >= MAX_LSP_SYMBOLS {
                    break;
                }
            }
        }
        Value::Object(_) => collect_symbol(result, fallback, &mut symbols, 0),
        _ => {}
    }
    symbols.truncate(MAX_LSP_SYMBOLS);
    symbols
}

/// `(identificativo, arguments)` da un oggetto Command LSP, se presente.
fn command_of(value: &Value) -> Option<(String, Value)> {
    let id = value.get("command")?.as_str()?;
    let arguments = value.get("arguments").cloned().unwrap_or(Value::Null);
    Some((id.to_string(), arguments))
}

/// Unisce le modifiche con lo stesso path, conservando l'ordine di arrivo.
fn group_edits(edits: Vec<(PathBuf, Vec<TextEdit>)>) -> Vec<(PathBuf, Vec<TextEdit>)> {
    let mut grouped: Vec<(PathBuf, Vec<TextEdit>)> = Vec::new();
    for (path, file_edits) in edits {
        if let Some((_, existing)) = grouped.iter_mut().find(|(p, _)| *p == path) {
            existing.extend(file_edits);
        } else {
            grouped.push((path, file_edits));
        }
    }
    grouped
}

fn parse_code_actions(result: &Value) -> Vec<LspCodeAction> {
    let items: &[Value] = match result {
        Value::Array(items) => items,
        Value::Object(_) => std::slice::from_ref(result),
        _ => return Vec::new(),
    };
    let mut actions = Vec::new();
    for item in items {
        // CodeAction: `command` è un oggetto Command. Command nudo:
        // `command` è la stringa-identificativo e `arguments` sta sul item.
        let mut command = None;
        let mut title = item.get("title").and_then(Value::as_str);
        if let Some(value) = item.get("command") {
            if value.is_object() {
                command = command_of(value);
                title = title.or_else(|| value.get("title").and_then(Value::as_str));
            } else if let Some(id) = value.as_str() {
                command = Some((
                    id.to_string(),
                    item.get("arguments").cloned().unwrap_or(Value::Null),
                ));
            }
        }
        let title = match title.or_else(|| command.as_ref().map(|(id, _)| id.as_str())) {
            Some(title) => title.to_string(),
            None => continue,
        };
        let edit = item
            .get("edit")
            .map(parse_workspace_edit_full)
            .unwrap_or_default();
        actions.push(LspCodeAction {
            title,
            edits: edit.edits,
            resources: edit.resources,
            command,
        });
    }
    actions
}

/// Sessione persistente per workspace: evita di riavviare il server,
/// ripetere `initialize` e reinviare tutto il documento a ogni richiesta.
/// Ultime diagnostiche pubblicate per URI, aggiornate dal thread reader:
/// `uri -> (istante dell'ultima publish, diagnostiche)`.
type DiagnosticsCache = Arc<Mutex<HashMap<String, (Instant, Vec<LspDiagnostic>)>>>;

struct PersistentSession {
    child: Child,
    stdin: ChildStdin,
    receiver: mpsc::Receiver<Value>,
    next_id: i64,
    documents: HashMap<String, (i64, String)>,
    recent_diagnostics: DiagnosticsCache,
    /// Modifiche ricevute via `workspace/applyEdit` durante un comando.
    pending_edits: Vec<(PathBuf, Vec<TextEdit>)>,
    pending_resources: Vec<ResourceOperation>,
    /// Legenda `semanticTokensProvider.legend.tokenTypes` del server.
    semantic_token_types: Vec<String>,
}

impl Drop for PersistentSession {
    fn drop(&mut self) {
        let _ = write_message(
            &mut self.stdin,
            &json!({"jsonrpc":"2.0","id":self.next_id,"method":"shutdown","params":null}),
        );
        let _ = write_message(&mut self.stdin, &json!({"jsonrpc":"2.0","method":"exit"}));
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl PersistentSession {
    /// Sincronizza il testo del documento con il server; restituisce URI e
    /// se è stato inviato `didOpen`/`didChange`.
    fn ensure_document(
        &mut self,
        server: &LspServer,
        path: &Path,
        text: &str,
    ) -> Result<(String, bool), LspError> {
        let file_uri = path_to_uri(path);
        let mut changed = false;
        let mut open = false;
        let mut new_version = None;
        if let Some((version, previous)) = self.documents.get_mut(&file_uri) {
            if previous != text {
                *version += 1;
                new_version = Some(*version);
                *previous = text.to_string();
                changed = true;
            }
        } else {
            open = true;
            changed = true;
        }
        if open {
            write_message(
                &mut self.stdin,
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
            self.documents
                .insert(file_uri.clone(), (1, text.to_string()));
        } else if let Some(version) = new_version {
            write_message(
                &mut self.stdin,
                &json!({
                    "jsonrpc": "2.0",
                    "method": "textDocument/didChange",
                    "params": {
                        "textDocument": {"uri": file_uri, "version": version},
                        "contentChanges": [{"text": text}]
                    }
                }),
            )?;
        }
        Ok((file_uri, changed))
    }

    fn request(
        &mut self,
        server: &LspServer,
        path: &Path,
        text: &str,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, LspError> {
        self.ensure_document(server, path, text)?;
        let id = self.next_id;
        self.next_id += 1;
        write_message(
            &mut self.stdin,
            &json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}),
        )?;
        self.wait_response(id, timeout)
    }

    /// Attende la risposta `id`; nel frattempo risponde alle richieste del
    /// server (capability, configurazione, `workspace/applyEdit`) invece di
    /// ignorarle, così il server non resta in attesa.
    fn wait_response(&mut self, id: i64, timeout: Duration) -> Result<Value, LspError> {
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(LspError::Timeout(format!("risposta id {id}")));
            }
            let message = self
                .receiver
                .recv_timeout(remaining)
                .map_err(|_| LspError::Timeout(format!("risposta id {id}")))?;
            let message_id = message.get("id");
            let method = message.get("method").and_then(Value::as_str);
            if let Some(method) = method
                && message_id.is_some()
                && message.get("result").is_none()
                && message.get("error").is_none()
            {
                self.answer_server_request(method, message_id, message.get("params"))?;
                continue;
            }
            if message_id.and_then(Value::as_i64) == Some(id) {
                if let Some(error) = message.get("error") {
                    return Err(LspError::Protocol(error.to_string()));
                }
                return Ok(message);
            }
        }
    }

    fn answer_server_request(
        &mut self,
        method: &str,
        id: Option<&Value>,
        params: Option<&Value>,
    ) -> Result<(), LspError> {
        let request_id = id.cloned().unwrap_or(Value::Null);
        match method {
            "workspace/applyEdit" => {
                let edit = params
                    .and_then(|params| params.get("edit"))
                    .unwrap_or(&Value::Null);
                let workspace = parse_workspace_edit_full(edit);
                self.pending_edits.extend(workspace.edits);
                self.pending_resources.extend(workspace.resources);
                write_message(
                    &mut self.stdin,
                    &json!({"jsonrpc":"2.0","id":request_id,"result":{"applied":true}}),
                )?;
            }
            "client/registerCapability"
            | "client/unregisterCapability"
            | "window/workDoneProgress/create"
            | "window/showMessageRequest" => {
                write_message(
                    &mut self.stdin,
                    &json!({"jsonrpc":"2.0","id":request_id,"result":null}),
                )?;
            }
            "workspace/configuration" => {
                let count = params
                    .and_then(|params| params.get("items"))
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len);
                let result = vec![Value::Null; count];
                write_message(
                    &mut self.stdin,
                    &json!({"jsonrpc":"2.0","id":request_id,"result":result}),
                )?;
            }
            _ => {
                write_message(
                    &mut self.stdin,
                    &json!({
                        "jsonrpc":"2.0",
                        "id":request_id,
                        "error":{"code":-32601,"message":format!("Metodo non supportato: {method}")}
                    }),
                )?;
            }
        }
        Ok(())
    }

    fn execute_command_workspace(
        &mut self,
        server: &LspServer,
        path: &Path,
        text: &str,
        command: &str,
        arguments: Value,
        timeout: Duration,
    ) -> Result<WorkspaceEdit, LspError> {
        self.ensure_document(server, path, text)?;
        self.pending_edits.clear();
        self.pending_resources.clear();
        let id = self.next_id;
        self.next_id += 1;
        write_message(
            &mut self.stdin,
            &json!({
                "jsonrpc":"2.0",
                "id":id,
                "method":"workspace/executeCommand",
                "params":{"command":command,"arguments":arguments}
            }),
        )?;
        let response = self.wait_response(id, timeout)?;
        let mut edits = std::mem::take(&mut self.pending_edits);
        let mut resources = std::mem::take(&mut self.pending_resources);
        let result = response.get("result").unwrap_or(&Value::Null);
        let direct = command_result_workspace(result);
        edits.extend(direct.edits);
        resources.extend(direct.resources);
        Ok(WorkspaceEdit {
            edits: group_edits(edits),
            resources,
        })
    }

    fn will_rename_files(
        &mut self,
        server: &LspServer,
        path: &Path,
        text: &str,
        files: &[(PathBuf, PathBuf)],
        timeout: Duration,
    ) -> Result<WorkspaceEdit, LspError> {
        self.ensure_document(server, path, text)?;
        let file_list: Vec<Value> = files
            .iter()
            .map(|(old_path, new_path)| {
                json!({
                    "oldUri": path_to_uri(old_path),
                    "newUri": path_to_uri(new_path)
                })
            })
            .collect();
        let id = self.next_id;
        self.next_id += 1;
        write_message(
            &mut self.stdin,
            &json!({
                "jsonrpc":"2.0",
                "id":id,
                "method":"workspace/willRenameFiles",
                "params":{"files": file_list}
            }),
        )?;
        let response = match self.wait_response(id, timeout) {
            Ok(response) => response,
            Err(LspError::Protocol(message))
                if message.contains("-32601")
                    || message.to_ascii_lowercase().contains("method not found") =>
            {
                return Ok(WorkspaceEdit::default());
            }
            Err(error) => return Err(error),
        };
        Ok(parse_will_rename_result(
            response.get("result").unwrap_or(&Value::Null),
        ))
    }

    fn notify(&mut self, method: &str, params: Value) -> Result<(), LspError> {
        // Le notifiche non hanno `id`; DAP/LSP non richiedono una risposta.
        write_message(
            &mut self.stdin,
            &json!({"jsonrpc": "2.0", "method": method, "params": params}),
        )
    }

    fn semantic_tokens(
        &mut self,
        server: &LspServer,
        path: &Path,
        text: &str,
        timeout: Duration,
    ) -> Result<Vec<SemanticToken>, LspError> {
        if self.semantic_token_types.is_empty() {
            return Ok(Vec::new());
        }
        let uri = path_to_uri(path);
        let response = self.request(
            server,
            path,
            text,
            "textDocument/semanticTokens/full",
            json!({"textDocument": {"uri": uri}}),
            timeout,
        )?;
        Ok(decode_semantic_tokens(
            text,
            &self.semantic_token_types,
            response.get("result").unwrap_or(&Value::Null),
        ))
    }

    fn diagnostics(
        &mut self,
        server: &LspServer,
        path: &Path,
        text: &str,
        timeout: Duration,
    ) -> Result<Vec<LspDiagnostic>, LspError> {
        let started = Instant::now();
        let (file_uri, changed) = self.ensure_document(server, path, text)?;
        let cached = self
            .recent_diagnostics
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&file_uri)
            .cloned();
        if !changed && let Some((_, diagnostics)) = cached.as_ref() {
            return Ok(diagnostics.clone());
        }
        if !changed {
            // Testo identico ma nessuna publish in cache: una didChange
            // identica sollecita il server a pubblicare lo stato corrente.
            if let Some((version, previous)) = self.documents.get_mut(&file_uri) {
                *version += 1;
                let version = *version;
                let body = previous.clone();
                write_message(
                    &mut self.stdin,
                    &json!({
                        "jsonrpc": "2.0",
                        "method": "textDocument/didChange",
                        "params": {
                            "textDocument": {"uri": file_uri, "version": version},
                            "contentChanges": [{"text": body}]
                        }
                    }),
                )?;
            }
        }
        let deadline = Instant::now() + timeout;
        let mut latest: Option<Vec<LspDiagnostic>> = None;
        let mut last_publish: Option<Instant> = None;
        let result = loop {
            let published = self
                .recent_diagnostics
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get(&file_uri)
                .cloned();
            if let Some((at, diagnostics)) = published
                && at >= started
                && last_publish != Some(at)
            {
                latest = Some(diagnostics);
                last_publish = Some(at);
            }
            if let Some(at) = last_publish
                && at.elapsed() >= Duration::from_millis(1000)
            {
                break latest;
            }
            let now = Instant::now();
            if now >= deadline {
                break latest
                    .or_else(|| cached.as_ref().map(|(_, diagnostics)| diagnostics.clone()));
            }
            let wait = if let Some(at) = last_publish {
                Duration::from_millis(1000).saturating_sub(at.elapsed())
            } else {
                deadline.saturating_duration_since(now)
            }
            .min(Duration::from_millis(25));
            thread::sleep(wait);
        };
        result.ok_or_else(|| LspError::Timeout("publishDiagnostics".into()))
    }
}

type SessionMap = Mutex<HashMap<String, Arc<Mutex<PersistentSession>>>>;

fn sessions() -> &'static SessionMap {
    static SESSIONS: std::sync::OnceLock<SessionMap> = std::sync::OnceLock::new();
    SESSIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn workspace_root(path: &Path) -> PathBuf {
    let start = path.parent().unwrap_or_else(|| Path::new("."));
    for ancestor in start.ancestors() {
        if [
            "Cargo.toml",
            ".git",
            "pyproject.toml",
            "go.mod",
            "package.json",
            "tsconfig.json",
            "CMakeLists.txt",
            "compile_commands.json",
        ]
        .iter()
        .any(|marker| ancestor.join(marker).exists())
        {
            return ancestor.to_path_buf();
        }
    }
    start.to_path_buf()
}

fn session_key(server: &LspServer, path: &Path) -> String {
    format!(
        "{}\x1f{}\x1f{}",
        server.program,
        server.args.join("\x1f"),
        path_to_uri(&workspace_root(path))
    )
}

fn spawn_session(
    server: &LspServer,
    path: &Path,
    timeout: Duration,
) -> Result<PersistentSession, LspError> {
    let mut child = Command::new(&server.program)
        .args(&server.args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| LspError::Spawn(format!("{}: {error}", server.program)))?;
    let recent: DiagnosticsCache = Arc::new(Mutex::new(HashMap::new()));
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
        let recent_reader = Arc::clone(&recent);
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            while let Ok(Some(message)) = read_message(&mut reader) {
                if message.get("method").and_then(Value::as_str)
                    == Some("textDocument/publishDiagnostics")
                    && let Some(params) = message.get("params")
                    && let Some(uri) = params.get("uri").and_then(Value::as_str)
                {
                    let diagnostics = parse_diagnostics(params, Path::new(""));
                    recent_reader
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .insert(uri.to_string(), (Instant::now(), diagnostics));
                }
                if sender.send(message).is_err() {
                    break;
                }
            }
        });
        let root_uri = path_to_uri(&workspace_root(path));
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
                        "semanticTokens": {
                            "requests": {"full": true, "range": false},
                            "tokenTypes": [
                                "namespace", "type", "class", "enum", "interface",
                                "struct", "typeParameter", "parameter", "variable",
                                "property", "enumMember", "event", "function", "method",
                                "macro", "keyword", "modifier", "comment", "string",
                                "number", "regexp", "operator", "decorator"
                            ],
                            "tokenModifiers": [
                                "declaration", "definition", "readonly", "static",
                                "deprecated", "abstract", "async", "modification",
                                "documentation", "defaultLibrary"
                            ],
                            "formats": ["relative"],
                            "overlappingTokenSupport": false,
                            "multilineTokenSupport": false
                        },
                        "textDocument": {
                            "completion": {"completionItem": {"snippetSupport": true}},
                            "hover": {"contentFormat": ["plaintext", "markdown"]},
                            "signatureHelp": {
                                "signatureInformation": {
                                    "documentationFormat": ["plaintext", "markdown"],
                                    "parameterInformation": {"labelOffsetSupport": true}
                                }
                            },
                            "publishDiagnostics": {"relatedInformation": false},
                            "inlayHint": {},
                            "definition": {"linkSupport": true},
                            "references": {},
                            "rename": {"prepareSupport": false},
                            "formatting": {},
                            "codeAction": {
                                "codeActionLiteralSupport": {
                                    "codeActionKind": {
                                        "valueSet": ["quickfix", "refactor", "source"]
                                    }
                                }
                            }
                        }
                    }
                }
            }),
        )?;
        let initialize = wait_response(&receiver, 1, timeout)?;
        let semantic_token_types = initialize
            .get("result")
            .and_then(|result| result.get("capabilities"))
            .and_then(|capabilities| capabilities.get("semanticTokensProvider"))
            .and_then(|provider| provider.get("legend"))
            .and_then(|legend| legend.get("tokenTypes"))
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        write_message(
            &mut stdin,
            &json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
        )?;
        Ok((stdin, receiver, semantic_token_types))
    })();
    match result {
        Ok((stdin, receiver, semantic_token_types)) => Ok(PersistentSession {
            child,
            stdin,
            receiver,
            next_id: 2,
            documents: HashMap::new(),
            recent_diagnostics: recent,
            pending_edits: Vec::new(),
            pending_resources: Vec::new(),
            semantic_token_types,
        }),
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            Err(error)
        }
    }
}

/// Sessione persistente per `(server, workspace)`, creata al primo uso.
fn acquire_session(
    server: &LspServer,
    path: &Path,
    timeout: Duration,
) -> Result<(String, Arc<Mutex<PersistentSession>>), LspError> {
    let key = session_key(server, path);
    let existing = sessions()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&key)
        .cloned();
    if let Some(session) = existing {
        return Ok((key, session));
    }
    let spawned = Arc::new(Mutex::new(spawn_session(server, path, timeout)?));
    let mut map = sessions()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if map.len() >= 8
        && let Some(old_key) = map.keys().next().cloned()
    {
        map.remove(&old_key);
    }
    let session = map.entry(key.clone()).or_insert(spawned).clone();
    Ok((key, session))
}

fn request(
    server: &LspServer,
    path: &Path,
    text: &str,
    method: &str,
    params: Value,
    timeout: Duration,
) -> Result<Value, LspError> {
    for attempt in 0..2 {
        let (key, session) = acquire_session(server, path, timeout)?;
        let result = {
            let mut guard = session
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.request(server, path, text, method, params.clone(), timeout)
        };
        match result {
            Ok(value) => return Ok(value),
            Err(error) => {
                sessions()
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .remove(&key);
                if attempt == 1 {
                    return Err(error);
                }
            }
        }
    }
    unreachable!("loop ritorna")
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
    let default_format = result
        .get("itemDefaults")
        .and_then(|defaults| defaults.get("insertTextFormat"))
        .and_then(Value::as_u64)
        .unwrap_or(1);
    let items = if let Some(items) = result.as_array() {
        items.clone()
    } else if let Some(items) = result.get("items").and_then(Value::as_array) {
        items.clone()
    } else {
        return Ok(Vec::new());
    };
    Ok(items
        .iter()
        .filter_map(|item| parse_completion_item(item, default_format))
        .collect())
}

/// Interpreta un `CompletionItem` LSP: `textEdit` vince su `insertText`,
/// conserva formato snippet, testo di filtro/ordinamento e modifiche
/// aggiuntive (auto-import).
fn parse_completion_item(item: &Value, default_format: u64) -> Option<CompletionItem> {
    let label = item.get("label").and_then(Value::as_str)?;
    let text_edit = item
        .get("textEdit")
        .and_then(|edit| edit.get("newText"))
        .and_then(Value::as_str);
    let insert_text = text_edit
        .or_else(|| item.get("insertText").and_then(Value::as_str))
        .unwrap_or(label)
        .to_string();
    Some(CompletionItem {
        label: label.to_string(),
        kind: item.get("kind").and_then(Value::as_u64),
        detail: item
            .get("detail")
            .and_then(Value::as_str)
            .map(str::to_string),
        insert_text,
        insert_text_format: item
            .get("insertTextFormat")
            .and_then(Value::as_u64)
            .unwrap_or(default_format),
        filter_text: item
            .get("filterText")
            .and_then(Value::as_str)
            .map(str::to_string),
        sort_text: item
            .get("sortText")
            .and_then(Value::as_str)
            .map(str::to_string),
        additional_edits: text_edits_of(item.get("additionalTextEdits").unwrap_or(&Value::Null)),
    })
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

/// Testo di documentazione LSP: stringa o `MarkupContent { value }`.
fn documentation_text(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::to_string)
        .or_else(|| {
            value
                .get("value")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .filter(|text| !text.trim().is_empty())
}

/// Sotto-stringa tra due posizioni UTF-16 (gli offset dei parametri LSP).
fn utf16_slice(text: &str, start: u64, end: u64) -> String {
    let mut out = String::new();
    let mut position = 0u64;
    for character in text.chars() {
        let next = position + character.len_utf16() as u64;
        if next > start && position < end {
            out.push(character);
        }
        position = next;
    }
    out
}

fn parse_signature_help(result: &Value) -> Option<SignatureHelp> {
    let items = result.get("signatures")?.as_array()?;
    let mut signatures = Vec::new();
    for item in items {
        let Some(label) = item.get("label").and_then(Value::as_str) else {
            continue;
        };
        let documentation = item.get("documentation").and_then(documentation_text);
        let mut parameters = Vec::new();
        if let Some(values) = item.get("parameters").and_then(Value::as_array) {
            for parameter in values {
                let label = match parameter.get("label") {
                    Some(Value::String(text)) => text.clone(),
                    Some(Value::Array(offsets)) => {
                        let start = offsets.first().and_then(Value::as_u64).unwrap_or(0);
                        let end = offsets.get(1).and_then(Value::as_u64).unwrap_or(start);
                        utf16_slice(label, start, end)
                    }
                    _ => String::new(),
                };
                parameters.push(SignatureParameter { label });
            }
        }
        signatures.push(SignatureInfo {
            label: label.to_string(),
            documentation,
            parameters,
        });
    }
    if signatures.is_empty() {
        return None;
    }
    Some(SignatureHelp {
        signatures,
        active_signature: result.get("activeSignature").and_then(Value::as_u64),
        active_parameter: result.get("activeParameter").and_then(Value::as_u64),
    })
}

/// Firma della funzione/metodo alla posizione (`textDocument/signatureHelp`).
pub fn signature_help(
    server: &LspServer,
    path: &Path,
    text: &str,
    line: u64,
    column: u64,
    timeout: Duration,
) -> Result<Option<SignatureHelp>, LspError> {
    let uri = path_to_uri(path);
    let response = request(
        server,
        path,
        text,
        "textDocument/signatureHelp",
        json!({
            "textDocument": {"uri": uri},
            "position": {"line": line, "character": column},
            "context": {"triggerKind": 1}
        }),
        timeout,
    )?;
    Ok(parse_signature_help(
        response.get("result").unwrap_or(&Value::Null),
    ))
}

/// Vai a definizione (`textDocument/definition`), con fallback su
/// dichiarazione, tipo e implementazione quando il server non ha una
/// definizione diretta (metodi di trait/interface, alias di tipo).
pub fn definition(
    server: &LspServer,
    path: &Path,
    text: &str,
    line: u64,
    column: u64,
    timeout: Duration,
) -> Result<Vec<LspLocation>, LspError> {
    let uri = path_to_uri(path);
    let params = json!({
        "textDocument": {"uri": uri},
        "position": {"line": line, "character": column}
    });
    let methods = [
        "textDocument/definition",
        "textDocument/declaration",
        "textDocument/typeDefinition",
        "textDocument/implementation",
    ];
    let mut fallback_error: Option<LspError> = None;
    for (index, method) in methods.iter().enumerate() {
        match request(server, path, text, method, params.clone(), timeout) {
            Ok(response) => {
                let locations = parse_locations(response.get("result").unwrap_or(&Value::Null));
                if !locations.is_empty() {
                    return Ok(locations);
                }
            }
            Err(LspError::Protocol(_)) if index > 0 => continue,
            Err(error) => {
                if index == 0 {
                    return Err(error);
                }
                if fallback_error.is_none() {
                    fallback_error = Some(error);
                }
            }
        }
    }
    if let Some(error) = fallback_error {
        return Err(error);
    }
    Ok(Vec::new())
}

/// Definizione del tipo sotto il cursore (`textDocument/typeDefinition`).
pub fn type_definition(
    server: &LspServer,
    path: &Path,
    text: &str,
    line: u64,
    column: u64,
    timeout: Duration,
) -> Result<Vec<LspLocation>, LspError> {
    optional_locations(
        server,
        path,
        text,
        "textDocument/typeDefinition",
        line,
        column,
        timeout,
    )
}

/// Implementazioni del simbolo sotto il cursore (`textDocument/implementation`).
pub fn implementation(
    server: &LspServer,
    path: &Path,
    text: &str,
    line: u64,
    column: u64,
    timeout: Duration,
) -> Result<Vec<LspLocation>, LspError> {
    optional_locations(
        server,
        path,
        text,
        "textDocument/implementation",
        line,
        column,
        timeout,
    )
}

fn optional_locations(
    server: &LspServer,
    path: &Path,
    text: &str,
    method: &str,
    line: u64,
    column: u64,
    timeout: Duration,
) -> Result<Vec<LspLocation>, LspError> {
    let uri = path_to_uri(path);
    let response = match request(
        server,
        path,
        text,
        method,
        json!({
            "textDocument": {"uri": uri},
            "position": {"line": line, "character": column}
        }),
        timeout,
    ) {
        Ok(response) => response,
        Err(LspError::Protocol(message))
            if message.contains("-32601")
                || message.to_ascii_lowercase().contains("method not found") =>
        {
            return Ok(Vec::new());
        }
        Err(error) => return Err(error),
    };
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

/// Cerca simboli nel workspace (`workspace/symbol`).
///
/// `root_file` è il documento aperto con `didOpen` nella sessione one-shot
/// (serve anche da fallback per i `DocumentSymbol` gerarchici, che non
/// portano un URI). I risultati sono limitati a 200.
pub fn workspace_symbols(
    server: &LspServer,
    root_file: &Path,
    text: &str,
    query: &str,
    timeout: Duration,
) -> Result<Vec<LspSymbol>, LspError> {
    let response = request(
        server,
        root_file,
        text,
        "workspace/symbol",
        json!({"query": query}),
        timeout,
    )?;
    Ok(parse_workspace_symbols(
        response.get("result").unwrap_or(&Value::Null),
        root_file,
    ))
}

/// Simboli del documento (`textDocument/documentSymbol`), con profondità
/// gerarchica per le risposte `DocumentSymbol`.
pub fn document_symbols(
    server: &LspServer,
    path: &Path,
    text: &str,
    timeout: Duration,
) -> Result<Vec<LspSymbol>, LspError> {
    let response = request(
        server,
        path,
        text,
        "textDocument/documentSymbol",
        json!({"textDocument": {"uri": path_to_uri(path)}}),
        timeout,
    )?;
    Ok(parse_workspace_symbols(
        response.get("result").unwrap_or(&Value::Null),
        path,
    ))
}

fn parse_call_item(item: &Value) -> Option<CallHierarchyItem> {
    let name = item.get("name")?.as_str()?.to_string();
    let path = item
        .get("uri")
        .and_then(Value::as_str)
        .and_then(uri_to_path)?;
    let (line, column) = item
        .get("selectionRange")
        .or_else(|| item.get("range"))
        .and_then(range_start)
        .unwrap_or((0, 0));
    Some(CallHierarchyItem {
        name,
        kind: symbol_kind_label(item.get("kind").and_then(Value::as_u64)),
        path,
        line: line + 1,
        column: column + 1,
        item: item.clone(),
    })
}

fn parse_call_items(result: &Value) -> Vec<CallHierarchyItem> {
    match result {
        Value::Array(items) => items.iter().filter_map(parse_call_item).collect(),
        Value::Object(_) => parse_call_item(result).into_iter().collect(),
        _ => Vec::new(),
    }
}

fn parse_calls(result: &Value, key: &str) -> Vec<(String, LspLocation)> {
    let Some(items) = result.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|entry| {
            let item = entry.get(key)?;
            let parsed = parse_call_item(item)?;
            let location = LspLocation {
                file: parsed.path,
                line: parsed.line,
                column: parsed.column,
            };
            Some((parsed.name, location))
        })
        .collect()
}

/// Prepara la gerarchia di chiamate alla posizione corrente.
pub fn prepare_call_hierarchy(
    server: &LspServer,
    path: &Path,
    text: &str,
    line: u64,
    column: u64,
    timeout: Duration,
) -> Result<Vec<CallHierarchyItem>, LspError> {
    let uri = path_to_uri(path);
    let response = match request(
        server,
        path,
        text,
        "textDocument/prepareCallHierarchy",
        json!({
            "textDocument": {"uri": uri},
            "position": {"line": line, "character": column}
        }),
        timeout,
    ) {
        Ok(response) => response,
        Err(LspError::Protocol(message))
            if message.contains("-32601")
                || message.to_ascii_lowercase().contains("method not found") =>
        {
            return Ok(Vec::new());
        }
        Err(error) => return Err(error),
    };
    Ok(parse_call_items(
        response.get("result").unwrap_or(&Value::Null),
    ))
}

/// Chiamate entranti (`callHierarchy/incomingCalls`) per una voce.
pub fn incoming_calls(
    server: &LspServer,
    path: &Path,
    text: &str,
    item: &Value,
    timeout: Duration,
) -> Result<Vec<(String, LspLocation)>, LspError> {
    let response = request(
        server,
        path,
        text,
        "callHierarchy/incomingCalls",
        json!({"item": item}),
        timeout,
    )?;
    Ok(parse_calls(
        response.get("result").unwrap_or(&Value::Null),
        "from",
    ))
}

/// Chiamate uscenti (`callHierarchy/outgoingCalls`) per una voce.
pub fn outgoing_calls(
    server: &LspServer,
    path: &Path,
    text: &str,
    item: &Value,
    timeout: Duration,
) -> Result<Vec<(String, LspLocation)>, LspError> {
    let response = request(
        server,
        path,
        text,
        "callHierarchy/outgoingCalls",
        json!({"item": item}),
        timeout,
    )?;
    Ok(parse_calls(
        response.get("result").unwrap_or(&Value::Null),
        "to",
    ))
}

/// Inlay hints dell'intero documento (`textDocument/inlayHint`).
pub fn inlay_hints(
    server: &LspServer,
    path: &Path,
    text: &str,
    timeout: Duration,
) -> Result<Vec<InlayHint>, LspError> {
    let uri = path_to_uri(path);
    let line_count = text.lines().count().max(1) as u64;
    let response = request(
        server,
        path,
        text,
        "textDocument/inlayHint",
        json!({
            "textDocument": {"uri": uri},
            "range": {
                "start": {"line": 0, "character": 0},
                "end": {"line": line_count, "character": 0}
            }
        }),
        timeout,
    )?;
    Ok(parse_inlay_hints(
        response.get("result").unwrap_or(&Value::Null),
    ))
}

fn parse_inlay_hints(result: &Value) -> Vec<InlayHint> {
    let Some(items) = result.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let position = item.get("position")?;
            let line = position.get("line")?.as_u64()?;
            let column = position
                .get("character")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let label = match item.get("label") {
                Some(Value::String(text)) => text.clone(),
                Some(Value::Array(parts)) => parts
                    .iter()
                    .filter_map(|part| part.get("value").and_then(Value::as_str))
                    .collect::<String>(),
                _ => return None,
            };
            let text = label.trim().to_string();
            if text.is_empty() {
                return None;
            }
            Some(InlayHint {
                line,
                column,
                text,
                kind: item.get("kind").and_then(Value::as_u64).unwrap_or(0),
            })
        })
        .collect()
}

/// Token semantici dell'intero documento (`textDocument/semanticTokens/full`),
/// già convertiti in offset byte. Vuoto se il server non espone la legenda.
pub fn semantic_tokens(
    server: &LspServer,
    path: &Path,
    text: &str,
    timeout: Duration,
) -> Result<Vec<SemanticToken>, LspError> {
    for attempt in 0..2 {
        let (key, session) = acquire_session(server, path, timeout)?;
        let result = {
            let mut guard = session
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.semantic_tokens(server, path, text, timeout)
        };
        match result {
            Ok(tokens) => return Ok(tokens),
            Err(error) => {
                sessions()
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .remove(&key);
                if attempt == 1 {
                    return Err(error);
                }
            }
        }
    }
    unreachable!("loop ritorna")
}

fn decode_semantic_tokens(
    text: &str,
    token_types: &[String],
    result: &Value,
) -> Vec<SemanticToken> {
    let Some(data) = result.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    let numbers: Vec<u64> = data.iter().filter_map(Value::as_u64).collect();
    let mut line = 0u64;
    let mut start_char = 0u64;
    let mut tokens = Vec::new();
    for chunk in numbers.as_chunks::<5>().0 {
        let delta_line = chunk[0];
        let delta_start = chunk[1];
        let length = chunk[2];
        line += delta_line;
        if delta_line == 0 {
            start_char += delta_start;
        } else {
            start_char = delta_start;
        }
        let Some(kind) = token_types.get(chunk[3] as usize) else {
            continue;
        };
        if length == 0 {
            continue;
        }
        let start = offset_for(text, line + 1, start_char + 1);
        let end = offset_for(text, line + 1, start_char + length + 1);
        if end > start {
            tokens.push(SemanticToken {
                start,
                end,
                kind: kind.clone(),
            });
        }
    }
    tokens
}

/// Esegue un comando di code action (`workspace/executeCommand`) e
/// restituisce le modifiche raccolte da `workspace/applyEdit` o dal risultato.
pub fn execute_command_workspace(
    server: &LspServer,
    path: &Path,
    text: &str,
    command: &str,
    arguments: Value,
    timeout: Duration,
) -> Result<WorkspaceEdit, LspError> {
    for attempt in 0..2 {
        let (key, session) = acquire_session(server, path, timeout)?;
        let result = {
            let mut guard = session
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.execute_command_workspace(server, path, text, command, arguments.clone(), timeout)
        };
        match result {
            Ok(workspace) => return Ok(workspace),
            Err(error) => {
                sessions()
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .remove(&key);
                if attempt == 1 {
                    return Err(error);
                }
            }
        }
    }
    unreachable!("loop ritorna")
}

/// Come [`execute_command_workspace`], ma restituisce solo le modifiche
/// testuali (compatibilità con i chiamanti esistenti).
pub fn execute_command(
    server: &LspServer,
    path: &Path,
    text: &str,
    command: &str,
    arguments: Value,
    timeout: Duration,
) -> Result<Vec<(PathBuf, Vec<TextEdit>)>, LspError> {
    execute_command_workspace(server, path, text, command, arguments, timeout)
        .map(|workspace| workspace.edits)
}

/// Chiede al server le modifiche necessarie prima di rinominare/spostare file
/// (`workspace/willRenameFiles`), ad esempio gli import aggiornati.
pub fn will_rename_files(
    server: &LspServer,
    path: &Path,
    text: &str,
    files: &[(PathBuf, PathBuf)],
    timeout: Duration,
) -> Result<WorkspaceEdit, LspError> {
    for attempt in 0..2 {
        let (key, session) = acquire_session(server, path, timeout)?;
        let result = {
            let mut guard = session
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.will_rename_files(server, path, text, files, timeout)
        };
        match result {
            Ok(workspace) => return Ok(workspace),
            Err(error) => {
                sessions()
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .remove(&key);
                if attempt == 1 {
                    return Err(error);
                }
            }
        }
    }
    unreachable!("loop ritorna")
}

/// Notifica `workspace/didRenameFiles` dopo che i file sono stati rinominati.
pub fn did_rename_files(
    server: &LspServer,
    path: &Path,
    text: &str,
    files: &[(PathBuf, PathBuf)],
) -> Result<(), LspError> {
    let (_, session) = acquire_session(server, path, Duration::from_secs(6))?;
    let mut guard = session
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.ensure_document(server, path, text)?;
    let file_list: Vec<Value> = files
        .iter()
        .map(|(old_path, new_path)| {
            json!({
                "oldUri": path_to_uri(old_path),
                "newUri": path_to_uri(new_path)
            })
        })
        .collect();
    guard.notify("workspace/didRenameFiles", json!({"files": file_list}))
}

/// Modifiche dirette nel risultato di `workspace/executeCommand` (oggetto
/// `WorkspaceEdit` o `{ edit: ... }`), se il server le restituisce lì invece
/// di usare `workspace/applyEdit`.
fn command_result_workspace(result: &Value) -> WorkspaceEdit {
    let direct = if result.get("changes").is_some() || result.get("documentChanges").is_some() {
        result
    } else {
        result.get("edit").unwrap_or(&Value::Null)
    };
    parse_workspace_edit_full(direct)
}

#[cfg(test)]
fn command_result_edits(result: &Value) -> Vec<(PathBuf, Vec<TextEdit>)> {
    command_result_workspace(result).edits
}

/// Diagnostic in formato JSON del protocollo LSP, per `context.diagnostics`.
///
/// `line`/`column` sono 1-based in [`LspDiagnostic`] e tornano 0-based qui;
/// l'estremo finale è sintetizzato a un carattere perché il protocollo
/// interno non conserva la fine originale dell'intervallo. Il `code`
/// numerico o stringa viene ripristinato dal valore JSON prodotto da
/// `parse_diagnostics` quando è possibile.
fn diagnostic_json(diagnostic: &LspDiagnostic) -> Value {
    let severity = match diagnostic.severity.as_str() {
        "error" => 1,
        "warning" => 2,
        "info" | "information" => 3,
        _ => 4,
    };
    let line = diagnostic.line.saturating_sub(1);
    let character = diagnostic.column.saturating_sub(1);
    let mut value = json!({
        "range": {
            "start": {"line": line, "character": character},
            "end": {"line": line, "character": character + 1}
        },
        "severity": severity,
        "message": diagnostic.message,
    });
    if !diagnostic.source.is_empty() {
        value["source"] = json!(diagnostic.source);
    }
    if let Some(code) = &diagnostic.code {
        let parsed = serde_json::from_str::<Value>(code)
            .ok()
            .filter(|value| value.is_string() || value.is_number())
            .unwrap_or_else(|| json!(code));
        value["code"] = parsed;
    }
    value
}

/// Azioni disponibili per un intervallo (`textDocument/codeAction`).
///
/// Le posizioni sono 0-based (colonna in unità UTF-16), come il protocollo.
/// `diagnostics` sono le diagnostiche correnti del documento, inviate in
/// `context.diagnostics` perché molte azioni rapide (quickfix) ne hanno
/// bisogno per essere proposte.
#[allow(clippy::too_many_arguments)]
pub fn code_actions(
    server: &LspServer,
    path: &Path,
    text: &str,
    start_line: u64,
    start_column: u64,
    end_line: u64,
    end_column: u64,
    diagnostics: Vec<LspDiagnostic>,
    timeout: Duration,
) -> Result<Vec<LspCodeAction>, LspError> {
    let uri = path_to_uri(path);
    let context_diagnostics: Vec<Value> = diagnostics.iter().map(diagnostic_json).collect();
    let response = request(
        server,
        path,
        text,
        "textDocument/codeAction",
        json!({
            "textDocument": {"uri": uri},
            "range": {
                "start": {"line": start_line, "character": start_column},
                "end": {"line": end_line, "character": end_column}
            },
            "context": {"diagnostics": context_diagnostics}
        }),
        timeout,
    )?;
    Ok(parse_code_actions(
        response.get("result").unwrap_or(&Value::Null),
    ))
}

/// Restituisce le diagnostiche del documento usando la sessione persistente.
///
/// Il server pubblica `textDocument/publishDiagnostics` in modo asincrono:
/// il reader della sessione aggiorna una cache per URI e qui si attende la
/// publish successiva al `didOpen`/`didChange`, con una finestra di quiete
/// di un secondo (l'ultima vince).
pub fn diagnostics(
    server: &LspServer,
    path: &Path,
    text: &str,
    timeout: Duration,
) -> Result<Vec<LspDiagnostic>, LspError> {
    for attempt in 0..2 {
        let (key, session) = acquire_session(server, path, timeout)?;
        let result = {
            let mut guard = session
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.diagnostics(server, path, text, timeout)
        };
        match result {
            Ok(diagnostics) => return Ok(diagnostics),
            Err(error) => {
                sessions()
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .remove(&key);
                if attempt == 1 {
                    return Err(error);
                }
            }
        }
    }
    unreachable!("loop ritorna")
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
    const MAX_MESSAGE_BYTES: usize = 16 * 1024 * 1024;
    let Some(length) = length else {
        return Err(LspError::Protocol("manca Content-Length".into()));
    };
    if length > MAX_MESSAGE_BYTES {
        return Err(LspError::Protocol(format!(
            "messaggio LSP troppo grande ({length} byte)"
        )));
    }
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
        for path in ["a.c", "a.h", "a.cpp", "a.hpp", "a.cc"] {
            let server = LspServer::for_path(Path::new(path)).unwrap();
            assert_eq!(server.program, "clangd", "{path}");
            let expected = if path.ends_with(".c") { "c" } else { "cpp" };
            assert_eq!(server.language_id, expected, "{path}");
        }
        for (path, id) in [
            ("a.jsx", "javascriptreact"),
            ("a.tsx", "typescriptreact"),
            ("a.mts", "typescript"),
            ("a.cts", "typescript"),
            ("a.js", "javascript"),
        ] {
            let server = LspServer::for_path(Path::new(path)).unwrap();
            assert_eq!(server.program, "typescript-language-server", "{path}");
            assert_eq!(server.language_id, id, "{path}");
        }
        assert!(LspServer::for_path(Path::new("a.txt")).is_none());
    }

    #[test]
    fn parses_symbol_information() {
        let fallback = Path::new("/tmp/main.rs");
        let symbols = parse_workspace_symbols(
            &json!([
                {
                    "name": "main",
                    "kind": 12,
                    "location": {
                        "uri": "file:///tmp/main.rs",
                        "range": {"start": {"line": 3, "character": 4}, "end": {"line": 3, "character": 8}}
                    }
                },
                {
                    "name": "Widget",
                    "kind": 5,
                    "location": {
                        "uri": "file:///tmp/other.rs",
                        "range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 6}}
                    }
                },
                {
                    "name": "mystery",
                    "kind": 99,
                    "location": {
                        "uri": "file:///tmp/main.rs",
                        "range": {"start": {"line": 9, "character": 1}, "end": {"line": 9, "character": 8}}
                    }
                }
            ]),
            fallback,
        );
        assert_eq!(symbols.len(), 3);
        // Linea/colonna 0-based, come da LSP.
        assert_eq!(
            symbols[0],
            LspSymbol {
                name: "main".into(),
                kind: "Function".into(),
                path: PathBuf::from("/tmp/main.rs"),
                line: 3,
                column: 4,
                depth: 0,
            }
        );
        assert_eq!(symbols[1].kind, "Class");
        assert_eq!(symbols[1].path, PathBuf::from("/tmp/other.rs"));
        assert_eq!(symbols[2].kind, "symbol");
    }

    #[test]
    fn parses_document_symbols_flattened() {
        let fallback = Path::new("/tmp/main.rs");
        let symbols = parse_workspace_symbols(
            &json!([
                {
                    "name": "Outer",
                    "kind": 5,
                    "range": {"start": {"line": 1, "character": 2}, "end": {"line": 20, "character": 1}},
                    "selectionRange": {"start": {"line": 1, "character": 6}, "end": {"line": 1, "character": 11}},
                    "children": [
                        {
                            "name": "inner",
                            "kind": 6,
                            "range": {"start": {"line": 3, "character": 4}, "end": {"line": 7, "character": 5}},
                            "selectionRange": {"start": {"line": 3, "character": 8}, "end": {"line": 3, "character": 13}},
                            "children": [
                                {
                                    "name": "deep",
                                    "kind": 13,
                                    "range": {"start": {"line": 4, "character": 8}, "end": {"line": 4, "character": 12}}
                                }
                            ]
                        }
                    ]
                }
            ]),
            fallback,
        );
        assert_eq!(symbols.len(), 3);
        // selectionRange ha precedenza su range; path = file aperto (didOpen).
        assert_eq!(symbols[0].name, "Outer");
        assert_eq!(symbols[0].kind, "Class");
        assert_eq!(symbols[0].path, PathBuf::from("/tmp/main.rs"));
        assert_eq!((symbols[0].line, symbols[0].column), (1, 6));
        assert_eq!(symbols[0].depth, 0);
        assert_eq!(symbols[1].name, "inner");
        assert_eq!(symbols[1].kind, "Method");
        assert_eq!((symbols[1].line, symbols[1].column), (3, 8));
        assert_eq!(symbols[1].depth, 1);
        // Senza selectionRange si usa range.
        assert_eq!(symbols[2].name, "deep");
        assert_eq!(symbols[2].kind, "Variable");
        assert_eq!((symbols[2].line, symbols[2].column), (4, 8));
        assert_eq!(symbols[2].depth, 2);
        assert_eq!(symbols[2].path, PathBuf::from("/tmp/main.rs"));
    }

    #[test]
    fn workspace_symbols_caps_at_200_and_tolerates_empty() {
        let fallback = Path::new("/tmp/main.rs");
        let many: Vec<Value> = (0..250)
            .map(|i| {
                json!({
                    "name": format!("sym{i}"),
                    "kind": 12,
                    "location": {
                        "uri": "file:///tmp/main.rs",
                        "range": {"start": {"line": i, "character": 0}}
                    }
                })
            })
            .collect();
        let symbols = parse_workspace_symbols(&Value::Array(many), fallback);
        assert_eq!(symbols.len(), 200);
        assert_eq!(symbols[199].name, "sym199");
        assert!(parse_workspace_symbols(&Value::Null, fallback).is_empty());
        assert!(parse_workspace_symbols(&json!([]), fallback).is_empty());
    }

    #[test]
    fn parses_code_action_with_edit_and_command() {
        let actions = parse_code_actions(&json!([
            {
                "title": "Fix import",
                "kind": "quickfix",
                "edit": {
                    "changes": {
                        "file:///tmp/main.rs": [
                            {"range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 3}}, "newText": "use crate::x;\n"}
                        ],
                        "file:///tmp/other.rs": [
                            {"range": {"start": {"line": 2, "character": 1}, "end": {"line": 2, "character": 4}}, "newText": "y"}
                        ]
                    }
                },
                "command": {"title": "Apply fix", "command": "fix.import", "arguments": [{"uri": "file:///tmp/main.rs"}]}
            }
        ]));
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].title, "Fix import");
        assert_eq!(actions[0].edits.len(), 2);
        let by_path: Vec<&(PathBuf, Vec<TextEdit>)> = actions[0].edits.iter().collect();
        assert!(
            by_path
                .iter()
                .any(|(p, _)| p.as_path() == Path::new("/tmp/main.rs"))
        );
        assert!(
            by_path
                .iter()
                .any(|(p, _)| p.as_path() == Path::new("/tmp/other.rs"))
        );
        let main_edits = &actions[0]
            .edits
            .iter()
            .find(|(p, _)| p.as_path() == Path::new("/tmp/main.rs"))
            .unwrap()
            .1;
        assert_eq!(main_edits[0].start_line, 1);
        assert_eq!(main_edits[0].new_text, "use crate::x;\n");
        assert_eq!(
            actions[0].command,
            Some((
                "fix.import".to_string(),
                json!([{"uri": "file:///tmp/main.rs"}])
            ))
        );
    }

    #[test]
    fn parses_completion_item_with_text_edit_snippet_and_auto_import() {
        let item = parse_completion_item(
            &json!({
                "label": "new",
                "kind": 3,
                "detail": "fn new() -> Self",
                "textEdit": {
                    "range": {"start": {"line": 1, "character": 4}, "end": {"line": 1, "character": 7}},
                    "newText": "new(${1:value})"
                },
                "insertTextFormat": 2,
                "filterText": "new",
                "sortText": "0001",
                "additionalTextEdits": [
                    {"range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 0}}, "newText": "use crate::Thing;\n"}
                ]
            }),
            1,
        )
        .unwrap();
        assert_eq!(item.label, "new");
        assert_eq!(item.insert_text, "new(${1:value})");
        assert_eq!(item.insert_text_format, 2);
        assert_eq!(item.filter_text.as_deref(), Some("new"));
        assert_eq!(item.sort_text.as_deref(), Some("0001"));
        assert_eq!(item.additional_edits.len(), 1);
        assert_eq!(item.additional_edits[0].new_text, "use crate::Thing;\n");
        // Formato di default da `itemDefaults` quando l'item non lo dichiara.
        let plain = parse_completion_item(&json!({"label": "x", "insertText": "xyz"}), 2).unwrap();
        assert_eq!(plain.insert_text, "xyz");
        assert_eq!(plain.insert_text_format, 2);
    }

    #[test]
    fn parses_signature_help_and_parameter_offsets() {
        let help = parse_signature_help(&json!({
            "signatures": [{
                "label": "fn add(a: i32, b: i32) -> i32",
                "documentation": {"kind": "markdown", "value": "Somma due interi.\nAltro"},
                "parameters": [
                    {"label": [7, 13]},
                    {"label": [15, 21]}
                ]
            }],
            "activeSignature": 0,
            "activeParameter": 1
        }))
        .unwrap();
        assert_eq!(help.signatures.len(), 1);
        assert_eq!(help.signatures[0].label, "fn add(a: i32, b: i32) -> i32");
        assert_eq!(help.signatures[0].parameters[0].label, "a: i32");
        assert_eq!(help.signatures[0].parameters[1].label, "b: i32");
        assert_eq!(
            help.signatures[0].documentation.as_deref(),
            Some("Somma due interi.\nAltro")
        );
        assert_eq!(help.active_parameter, Some(1));
        assert!(parse_signature_help(&json!({"signatures": []})).is_none());
        assert!(parse_signature_help(&Value::Null).is_none());
    }

    #[test]
    fn decodes_relative_semantic_tokens() {
        let legend = vec![
            "keyword".to_string(),
            "comment".to_string(),
            "function".to_string(),
        ];
        let text = "fn foo() {}\n";
        let tokens = decode_semantic_tokens(
            text,
            &legend,
            &json!({"data": [0, 0, 2, 0, 0, 0, 3, 3, 2, 0]}),
        );
        assert_eq!(tokens.len(), 2);
        assert_eq!((tokens[0].start, tokens[0].end), (0, 2));
        assert_eq!(tokens[0].kind, "keyword");
        assert_eq!((tokens[1].start, tokens[1].end), (3, 6));
        assert_eq!(tokens[1].kind, "function");
        assert!(decode_semantic_tokens(text, &legend, &json!({"data": [1, 2]})).is_empty());
        assert!(decode_semantic_tokens(text, &legend, &Value::Null).is_empty());
    }

    #[test]
    fn parses_call_hierarchy_items_and_calls() {
        let items = parse_call_items(&json!([
            {
                "name": "caller",
                "kind": 12,
                "uri": "file:///tmp/a.rs",
                "selectionRange": {"start": {"line": 4, "character": 2}, "end": {"line": 4, "character": 8}}
            }
        ]));
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "caller");
        assert_eq!(items[0].line, 5);
        assert_eq!(items[0].column, 3);
        let calls = parse_calls(
            &json!([{
                "from": {
                    "name": "caller",
                    "kind": 12,
                    "uri": "file:///tmp/a.rs",
                    "range": {"start": {"line": 1, "character": 0}}
                },
                "fromRanges": []
            }]),
            "from",
        );
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, "caller");
        assert_eq!(calls[0].1.file, PathBuf::from("/tmp/a.rs"));
        assert_eq!(calls[0].1.line, 2);
        assert!(parse_call_items(&Value::Null).is_empty());
    }

    #[test]
    fn parses_inlay_hints_with_string_and_array_labels() {
        let hints = parse_inlay_hints(&json!([
            {"position": {"line": 2, "character": 5}, "label": ": i32", "kind": 1},
            {"position": {"line": 3, "character": 1}, "label": [{"value": "name"}, {"value": ":"}], "kind": 2},
            {"position": {"line": 4, "character": 0}, "label": "   "},
            {"label": "senza posizione"}
        ]));
        assert_eq!(hints.len(), 2);
        assert_eq!(hints[0].line, 2);
        assert_eq!(hints[0].text, ": i32");
        assert_eq!(hints[1].text, "name:");
        assert_eq!(hints[1].kind, 2);
        assert!(parse_inlay_hints(&Value::Null).is_empty());
    }

    #[test]
    fn text_offset_counts_utf16_columns() {
        let text = "a😀b\nc";
        assert_eq!(text_offset(text, 1, 1), 0);
        assert_eq!(text_offset(text, 1, 3), 5); // 'b' dopo emoji (2 unità UTF-16)
        assert_eq!(text_offset(text, 2, 1), 7);
    }

    #[test]
    fn parses_will_rename_result_array_and_object() {
        let merged = parse_will_rename_result(&json!([
            {"changes": {"file:///tmp/a.rs": [
                {"range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 3}}, "newText": "use b;"}
            ]}},
            {"documentChanges": [
                {"kind": "create", "uri": "file:///tmp/new.rs"}
            ]}
        ]));
        assert_eq!(merged.edits.len(), 1);
        assert_eq!(merged.resources.len(), 1);
        assert_eq!(merged.edits[0].0, PathBuf::from("/tmp/a.rs"));
        assert!(parse_will_rename_result(&Value::Null).edits.is_empty());
        let single = parse_will_rename_result(&json!({"changes": {"file:///tmp/b.rs": []}}));
        assert_eq!(single.edits.len(), 1);
    }

    #[test]
    fn parses_workspace_edit_resource_operations() {
        let workspace = parse_workspace_edit_full(&json!({
            "documentChanges": [
                {"kind": "create", "uri": "file:///tmp/new.rs", "options": {"overwrite": true}},
                {"kind": "rename", "oldUri": "file:///tmp/a.rs", "newUri": "file:///tmp/b.rs"},
                {"kind": "delete", "uri": "file:///tmp/old.rs", "options": {"recursive": true, "ignoreIfNotExists": true}},
                {"textDocument": {"uri": "file:///tmp/c.rs", "version": 1}, "edits": [
                    {"range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 1}}, "newText": "x"}
                ]}
            ]
        }));
        assert_eq!(workspace.edits.len(), 1);
        assert_eq!(workspace.edits[0].0, PathBuf::from("/tmp/c.rs"));
        assert_eq!(workspace.resources.len(), 3);
        assert_eq!(
            workspace.resources[0],
            ResourceOperation::Create {
                path: PathBuf::from("/tmp/new.rs"),
                overwrite: true
            }
        );
        assert_eq!(
            workspace.resources[1],
            ResourceOperation::Rename {
                old_path: PathBuf::from("/tmp/a.rs"),
                new_path: PathBuf::from("/tmp/b.rs"),
                overwrite: false
            }
        );
        assert_eq!(
            workspace.resources[2],
            ResourceOperation::Delete {
                path: PathBuf::from("/tmp/old.rs"),
                recursive: true,
                ignore_if_not_exists: true
            }
        );
    }

    #[test]
    fn parses_command_result_workspace_edits() {
        let edits = command_result_edits(&json!({
            "changes": {
                "file:///tmp/a.rs": [
                    {"range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 3}}, "newText": "use x;\n"}
                ]
            }
        }));
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].0, PathBuf::from("/tmp/a.rs"));
        assert_eq!(edits[0].1[0].new_text, "use x;\n");
        let wrapped = command_result_edits(&json!({
            "edit": {
                "changes": {
                    "file:///tmp/b.rs": [
                        {"range": {"start": {"line": 1, "character": 0}, "end": {"line": 1, "character": 1}}, "newText": "y"}
                    ]
                }
            }
        }));
        assert_eq!(wrapped.len(), 1);
        assert_eq!(wrapped[0].0, PathBuf::from("/tmp/b.rs"));
        assert!(command_result_edits(&Value::Null).is_empty());
        assert!(command_result_edits(&json!(null)).is_empty());
    }

    #[test]
    fn parses_bare_command_as_code_action() {
        let actions = parse_code_actions(&json!([
            {"title": "Organize imports", "command": "source.organizeImports", "arguments": ["file:///tmp/main.rs"]},
            {"title": "No command here"}
        ]));
        assert_eq!(actions.len(), 2);
        assert_eq!(actions[0].title, "Organize imports");
        assert!(actions[0].edits.is_empty());
        assert_eq!(
            actions[0].command,
            Some((
                "source.organizeImports".to_string(),
                json!(["file:///tmp/main.rs"])
            ))
        );
        assert_eq!(actions[1].title, "No command here");
        assert_eq!(actions[1].command, None);
    }

    #[test]
    fn code_actions_group_document_changes_by_path() {
        let actions = parse_code_actions(&json!([
            {
                "title": "Everywhere",
                "edit": {
                    "documentChanges": [
                        {
                            "textDocument": {"uri": "file:///tmp/a.rs", "version": 1},
                            "edits": [
                                {"range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 1}}, "newText": "A"}
                            ]
                        },
                        {
                            "textDocument": {"uri": "file:///tmp/a.rs", "version": 1},
                            "edits": [
                                {"range": {"start": {"line": 1, "character": 0}, "end": {"line": 1, "character": 1}}, "newText": "B"}
                            ]
                        },
                        {
                            "textDocument": {"uri": "file:///tmp/b.rs", "version": 1},
                            "edits": [
                                {"range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 1}}, "newText": "C"}
                            ]
                        }
                    ]
                }
            }
        ]));
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].edits.len(), 2);
        let a_edits = &actions[0]
            .edits
            .iter()
            .find(|(p, _)| p.as_path() == Path::new("/tmp/a.rs"))
            .unwrap()
            .1;
        assert_eq!(a_edits.len(), 2);
        assert_eq!(a_edits[0].new_text, "A");
        assert_eq!(a_edits[1].new_text, "B");
        assert!(parse_code_actions(&Value::Null).is_empty());
    }
}
