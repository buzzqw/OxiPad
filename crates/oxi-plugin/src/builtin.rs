//! Plugin integrati in Rust, dietro la stessa interfaccia di quelli esterni.

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::PluginError;
use crate::manifest::{Capability, Manifest, PluginCommand};

/// Interfaccia comune ai plugin integrati.
pub trait BuiltinPlugin: Send + Sync {
    fn manifest(&self) -> &Manifest;
    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError>;
}

/// Trasformazioni di testo comuni.
pub struct TextToolsPlugin {
    manifest: Manifest,
}

impl Default for TextToolsPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl TextToolsPlugin {
    pub fn new() -> Self {
        let command = |id: &str, title: &str| PluginCommand {
            id: id.to_string(),
            title: title.to_string(),
            description: String::new(),
            takes_selection: true,
        };
        Self {
            manifest: Manifest::builtin(
                "oxipad.text",
                "Text tools",
                vec![
                    command("sort_lines", "Ordina righe"),
                    command("unique_lines", "Righe uniche"),
                    command("trim_trailing", "Rimuovi spazi finali"),
                    command("uppercase", "Maiuscolo"),
                    command("lowercase", "Minuscolo"),
                    command("base64_encode", "Codifica Base64"),
                    command("base64_decode", "Decodifica Base64"),
                ],
                vec![],
            ),
        }
    }
}

fn text_arg(args: &Value) -> Result<&str, PluginError> {
    args.get("text")
        .and_then(Value::as_str)
        .ok_or_else(|| PluginError::Protocol("argomento `text` mancante".into()))
}

impl BuiltinPlugin for TextToolsPlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        use base64::Engine as _;
        let text = text_arg(args)?;
        let replacement = match command {
            "sort_lines" => {
                let mut lines: Vec<&str> = text.lines().collect();
                lines.sort_unstable();
                lines.join("\n")
            }
            "unique_lines" => {
                let mut seen = std::collections::HashSet::new();
                text.lines()
                    .filter(|line| seen.insert(*line))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
            "trim_trailing" => text
                .lines()
                .map(str::trim_end)
                .collect::<Vec<_>>()
                .join("\n"),
            "uppercase" => text.to_uppercase(),
            "lowercase" => text.to_lowercase(),
            "base64_encode" => base64::engine::general_purpose::STANDARD.encode(text),
            "base64_decode" => {
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(text.trim())
                    .map_err(|_| PluginError::Protocol("Base64 non valido".into()))?;
                String::from_utf8(bytes)
                    .map_err(|_| PluginError::Protocol("Base64 non UTF-8".into()))?
            }
            other => {
                return Err(PluginError::Protocol(format!(
                    "comando sconosciuto: {other}"
                )));
            }
        };
        Ok(json!({ "replacement": replacement }))
    }
}

/// Cifratura/decifratura AEAD con la stessa busta della 2.3.0.
pub struct EncryptPlugin {
    manifest: Manifest,
}

impl Default for EncryptPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl EncryptPlugin {
    pub fn new() -> Self {
        let command = |id: &str, title: &str| PluginCommand {
            id: id.to_string(),
            title: title.to_string(),
            description: String::new(),
            takes_selection: true,
        };
        Self {
            manifest: Manifest::builtin(
                "oxipad.encrypt",
                "Encrypt",
                vec![
                    command("encrypt", "Cifra selezione"),
                    command("decrypt", "Decifra selezione"),
                ],
                vec![],
            ),
        }
    }
}

impl BuiltinPlugin for EncryptPlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        let text = text_arg(args)?;
        let password = args
            .get("password")
            .and_then(Value::as_str)
            .ok_or_else(|| PluginError::Protocol("argomento `password` mancante".into()))?;
        let replacement = match command {
            "encrypt" => oxi_crypto::encrypt(oxi_crypto::Algorithm::AesGcm, text, password),
            "decrypt" => {
                let result = if text.contains(":AGCM") {
                    oxi_crypto::decrypt(oxi_crypto::Algorithm::AesGcm, text, password)
                } else {
                    oxi_crypto::decrypt(oxi_crypto::Algorithm::ChaCha20, text, password).or_else(
                        |_| oxi_crypto::decrypt(oxi_crypto::Algorithm::AesGcm, text, password),
                    )
                };
                result.map_err(|error| PluginError::Protocol(error.to_string()))?
            }
            other => {
                return Err(PluginError::Protocol(format!(
                    "comando sconosciuto: {other}"
                )));
            }
        };
        Ok(json!({ "replacement": replacement }))
    }
}

/// Git: comandi di sola lettura sul repository del documento attivo.
pub struct GitPlugin {
    manifest: Manifest,
}

impl Default for GitPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl GitPlugin {
    pub fn new() -> Self {
        let command = |id: &str, title: &str| PluginCommand {
            id: id.to_string(),
            title: title.to_string(),
            description: "Comando git in sola lettura".to_string(),
            takes_selection: false,
        };
        Self {
            manifest: Manifest::builtin(
                "oxipad.git",
                "Git",
                vec![
                    command("status", "Stato repository"),
                    command("branch", "Branch corrente"),
                    command("log", "Ultimi commit"),
                    command("diff", "Diff non committato"),
                ],
                vec![Capability::Process],
            ),
        }
    }
}

fn directory_arg(args: &Value) -> Result<PathBuf, PluginError> {
    args.get("directory")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .ok_or_else(|| PluginError::Protocol("argomento `directory` mancante".into()))
}

impl BuiltinPlugin for GitPlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        use oxi_build::process;
        let directory = directory_arg(args)?;
        let (git_args, timeout) = match command {
            "status" => (vec!["status".to_string(), "--short".to_string()], 20),
            "branch" => (vec!["branch".to_string(), "--show-current".to_string()], 10),
            "log" => (
                vec![
                    "log".to_string(),
                    "-n".to_string(),
                    "20".to_string(),
                    "--oneline".to_string(),
                ],
                20,
            ),
            "diff" => (vec!["diff".to_string(), "--".to_string()], 30),
            other => {
                return Err(PluginError::Protocol(format!(
                    "comando sconosciuto: {other}"
                )));
            }
        };
        let output = process::run(
            "git",
            &git_args,
            Some(&directory),
            std::time::Duration::from_secs(timeout),
        )
        .map_err(|error| PluginError::Protocol(format!("git: {error}")))?;
        let text = output.combined();
        let text = if text.trim().is_empty() {
            if output.success() {
                "(nessun output)".to_string()
            } else {
                format!("git {:?}: uscita {:?}", git_args, output.status)
            }
        } else {
            text
        };
        Ok(json!({ "output": text }))
    }
}

/// Hex viewer: dump/decodifica della selezione.
pub struct HexPlugin {
    manifest: Manifest,
}

impl Default for HexPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl HexPlugin {
    pub fn new() -> Self {
        let command = |id: &str, title: &str, selection: bool| PluginCommand {
            id: id.to_string(),
            title: title.to_string(),
            description: String::new(),
            takes_selection: selection,
        };
        Self {
            manifest: Manifest::builtin(
                "oxipad.hex",
                "Hex viewer",
                vec![
                    command("hex_dump", "Dump esadecimale", true),
                    command("hex_decode", "Decodifica esadecimale", true),
                ],
                vec![],
            ),
        }
    }
}

impl BuiltinPlugin for HexPlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        let text = text_arg(args)?;
        match command {
            "hex_dump" => {
                let mut out = String::new();
                for (line, chunk) in text.as_bytes().chunks(16).enumerate() {
                    out.push_str(&format!("{:08x}  ", line * 16));
                    for byte in chunk {
                        out.push_str(&format!("{byte:02x} "));
                    }
                    for _ in chunk.len()..16 {
                        out.push_str("   ");
                    }
                    out.push_str(" |");
                    for byte in chunk {
                        out.push(if byte.is_ascii_graphic() || *byte == b' ' {
                            *byte as char
                        } else {
                            '.'
                        });
                    }
                    out.push_str("|\n");
                }
                Ok(json!({ "output": out }))
            }
            "hex_decode" => {
                let digits: Vec<u8> = text
                    .chars()
                    .filter(|c| c.is_ascii_hexdigit())
                    .map(|c| c as u8)
                    .collect();
                if !digits.len().is_multiple_of(2) {
                    return Err(PluginError::Protocol(
                        "numero dispari di cifre esadecimali".into(),
                    ));
                }
                let mut bytes = Vec::with_capacity(digits.len() / 2);
                for pair in digits.as_chunks::<2>().0 {
                    let parse = |c: u8| {
                        (c as char)
                            .to_digit(16)
                            .map(|value| value as u8)
                            .ok_or_else(|| {
                                PluginError::Protocol("cifra esadecimale non valida".into())
                            })
                    };
                    bytes.push(parse(pair[0])? * 16 + parse(pair[1])?);
                }
                let decoded = String::from_utf8(bytes)
                    .map_err(|_| PluginError::Protocol("i byte non sono UTF-8".into()))?;
                Ok(json!({ "replacement": decoded }))
            }
            other => Err(PluginError::Protocol(format!(
                "comando sconosciuto: {other}"
            ))),
        }
    }
}

/// Confronto tra la selezione e un secondo testo (per esempio gli appunti).
pub struct ComparePlugin {
    manifest: Manifest,
}

impl Default for ComparePlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl ComparePlugin {
    pub fn new() -> Self {
        Self {
            manifest: Manifest::builtin(
                "oxipad.compare",
                "Compare",
                vec![PluginCommand {
                    id: "diff".to_string(),
                    title: "Diff con gli appunti".to_string(),
                    description: "Confronto unificato".to_string(),
                    takes_selection: true,
                }],
                vec![],
            ),
        }
    }
}

impl BuiltinPlugin for ComparePlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        if command != "diff" {
            return Err(PluginError::Protocol(format!(
                "comando sconosciuto: {command}"
            )));
        }
        let left = text_arg(args)?;
        let right = args
            .get("other")
            .and_then(Value::as_str)
            .ok_or_else(|| PluginError::Protocol("argomento `other` mancante".into()))?;
        let diff = similar::TextDiff::from_lines(left, right);
        let text = diff
            .unified_diff()
            .context_radius(3)
            .header("selezione", "appunti")
            .to_string();
        Ok(json!({ "output": text }))
    }
}

/// Formattazione del codice con gli strumenti esterni installati.
pub struct FormatterPlugin {
    manifest: Manifest,
}

impl Default for FormatterPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl FormatterPlugin {
    pub fn new() -> Self {
        let command = |id: &str, title: &str| PluginCommand {
            id: id.to_string(),
            title: title.to_string(),
            description: String::new(),
            takes_selection: true,
        };
        Self {
            manifest: Manifest::builtin(
                "oxipad.formatter",
                "Code formatter",
                vec![
                    command("rustfmt", "Formatta con rustfmt"),
                    command("black", "Formatta con black"),
                    command("prettier", "Formatta con prettier"),
                ],
                vec![Capability::Process],
            ),
        }
    }
}

impl BuiltinPlugin for FormatterPlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        use oxi_build::process;
        use std::time::{Duration, SystemTime, UNIX_EPOCH};

        let text = text_arg(args)?;
        let original = args
            .get("path")
            .and_then(Value::as_str)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("selezione.rs"));
        let extension = original
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("rs");
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_nanos());
        let temporary = std::env::temp_dir().join(format!(
            "oxi-format-{}-{stamp}.{extension}",
            std::process::id()
        ));
        std::fs::write(&temporary, text)
            .map_err(|error| PluginError::Protocol(format!("file temporaneo: {error}")))?;
        let (program, arguments) = match command {
            "rustfmt" => (
                "rustfmt",
                vec![
                    "--edition".to_string(),
                    "2024".to_string(),
                    "--emit".to_string(),
                    "stdout".to_string(),
                    temporary.display().to_string(),
                ],
            ),
            "black" => (
                "black",
                vec!["-q".to_string(), temporary.display().to_string()],
            ),
            "prettier" => ("prettier", vec![temporary.display().to_string()]),
            other => {
                let _ = std::fs::remove_file(&temporary);
                return Err(PluginError::Protocol(format!(
                    "comando sconosciuto: {other}"
                )));
            }
        };
        let result = process::run(program, &arguments, None, Duration::from_secs(30));
        let replacement = match result {
            Ok(output) if output.success() => {
                if command == "black" {
                    std::fs::read_to_string(&temporary).unwrap_or_default()
                } else {
                    output.stdout
                }
            }
            Ok(output) => {
                let _ = std::fs::remove_file(&temporary);
                return Err(PluginError::Protocol(format!(
                    "{program}: {}",
                    output.combined().trim()
                )));
            }
            Err(error) => {
                let _ = std::fs::remove_file(&temporary);
                return Err(PluginError::Protocol(format!("{program}: {error}")));
            }
        };
        let _ = std::fs::remove_file(&temporary);
        Ok(json!({ "replacement": replacement }))
    }
}

/// Client REST minimale: GET dell'URL nella selezione.
pub struct RestPlugin {
    manifest: Manifest,
}

impl Default for RestPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl RestPlugin {
    pub fn new() -> Self {
        Self {
            manifest: Manifest::builtin(
                "oxipad.rest",
                "REST client",
                vec![PluginCommand {
                    id: "get".to_string(),
                    title: "GET dell'URL selezionato".to_string(),
                    description: "Risposta HTTP nel pannello".to_string(),
                    takes_selection: true,
                }],
                vec![Capability::Net],
            ),
        }
    }
}

impl BuiltinPlugin for RestPlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        if command != "get" {
            return Err(PluginError::Protocol(format!(
                "comando sconosciuto: {command}"
            )));
        }
        let url = text_arg(args)?.trim();
        let response = oxi_http::get(url, std::time::Duration::from_secs(20))
            .map_err(|error| PluginError::Protocol(error.to_string()))?;
        let mut output = format!(
            "HTTP {} · {}\n\n{}",
            response.status, response.content_type, response.body
        );
        if response.truncated {
            output.push_str("\n[risposta troncata a 2 MiB]");
        }
        Ok(json!({ "output": output }))
    }
}

/// Ricerca Wikipedia (API MediaWiki) sul testo selezionato.
pub struct WebSearchPlugin {
    manifest: Manifest,
}

impl Default for WebSearchPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl WebSearchPlugin {
    pub fn new() -> Self {
        Self {
            manifest: Manifest::builtin(
                "oxipad.websearch",
                "Web search",
                vec![PluginCommand {
                    id: "wikipedia".to_string(),
                    title: "Cerca su Wikipedia".to_string(),
                    description: "Prime voci per la selezione".to_string(),
                    takes_selection: true,
                }],
                vec![Capability::Net],
            ),
        }
    }
}

fn strip_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for character in input.chars() {
        match character {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(character),
            _ => {}
        }
    }
    out
}

fn parse_wikipedia(body: &str) -> Result<String, PluginError> {
    let value: Value = serde_json::from_str(body)
        .map_err(|error| PluginError::Protocol(format!("JSON Wikipedia: {error}")))?;
    let Some(items) = value
        .get("query")
        .and_then(|query| query.get("search"))
        .and_then(Value::as_array)
    else {
        return Ok("Nessun risultato".to_string());
    };
    if items.is_empty() {
        return Ok("Nessun risultato".to_string());
    }
    let mut out = String::new();
    for item in items.iter().take(10) {
        let title = item.get("title").and_then(Value::as_str).unwrap_or("");
        let snippet = item
            .get("snippet")
            .and_then(Value::as_str)
            .map(strip_html)
            .unwrap_or_default();
        out.push_str(&format!("• {title}\n  {snippet}\n\n"));
    }
    Ok(out)
}

impl BuiltinPlugin for WebSearchPlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        if command != "wikipedia" {
            return Err(PluginError::Protocol(format!(
                "comando sconosciuto: {command}"
            )));
        }
        let query = text_arg(args)?.trim();
        if query.is_empty() {
            return Err(PluginError::Protocol("query vuota".into()));
        }
        let url = format!(
            "https://it.wikipedia.org/w/api.php?action=query&list=search&srsearch={}&format=json&utf8=1",
            oxi_http::encode_query(query)
        );
        let response = oxi_http::get(&url, std::time::Duration::from_secs(20))
            .map_err(|error| PluginError::Protocol(error.to_string()))?;
        Ok(json!({ "output": parse_wikipedia(&response.body)? }))
    }
}

/// LanguageTool: correzioni grammaticali via HTTP locale o remoto.
pub struct LanguageToolPlugin {
    manifest: Manifest,
}

impl Default for LanguageToolPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl LanguageToolPlugin {
    pub fn new() -> Self {
        Self {
            manifest: Manifest::builtin(
                "oxipad.languagetool",
                "LanguageTool",
                vec![PluginCommand {
                    id: "check".to_string(),
                    title: "Controlla la selezione".to_string(),
                    description: "Errori grammaticali e suggerimenti".to_string(),
                    takes_selection: true,
                }],
                vec![Capability::Net],
            ),
        }
    }
}

fn parse_languagetool(body: &str) -> Result<String, PluginError> {
    let value: Value = serde_json::from_str(body)
        .map_err(|error| PluginError::Protocol(format!("JSON LanguageTool: {error}")))?;
    let Some(matches) = value.get("matches").and_then(Value::as_array) else {
        return Ok("Nessun errore segnalato".to_string());
    };
    if matches.is_empty() {
        return Ok("Nessun errore segnalato".to_string());
    }
    let mut out = String::new();
    for item in matches {
        let message = item.get("message").and_then(Value::as_str).unwrap_or("");
        let offset = item.get("offset").and_then(Value::as_u64).unwrap_or(0);
        let length = item.get("length").and_then(Value::as_u64).unwrap_or(0);
        let rule = item
            .get("rule")
            .and_then(|rule| rule.get("id"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let replacements: Vec<&str> = item
            .get("replacements")
            .and_then(Value::as_array)
            .map(|values| {
                values
                    .iter()
                    .filter_map(|value| value.get("value").and_then(Value::as_str))
                    .collect()
            })
            .unwrap_or_default();
        let suggestion = if replacements.is_empty() {
            String::new()
        } else {
            format!(" → {}", replacements.join(", "))
        };
        out.push_str(&format!(
            "offset {offset} (+{length}) [{rule}] {message}{suggestion}\n"
        ));
    }
    Ok(out)
}

impl BuiltinPlugin for LanguageToolPlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        if command != "check" {
            return Err(PluginError::Protocol(format!(
                "comando sconosciuto: {command}"
            )));
        }
        let text = text_arg(args)?;
        let endpoint = std::env::var("OXIPAD_LANGUAGETOOL_URL")
            .unwrap_or_else(|_| "http://127.0.0.1:8081/v2/check".to_string());
        let language =
            std::env::var("OXIPAD_LANGUAGETOOL_LANG").unwrap_or_else(|_| "it".to_string());
        let response = oxi_http::post_form(
            &endpoint,
            &[("text", text), ("language", &language)],
            std::time::Duration::from_secs(30),
        )
        .map_err(|error| PluginError::Protocol(error.to_string()))?;
        Ok(json!({ "output": parse_languagetool(&response.body)? }))
    }
}

/// CSV/TSV: anteprima tabellare e conversioni.
pub struct SpreadsheetPlugin {
    manifest: Manifest,
}

impl Default for SpreadsheetPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl SpreadsheetPlugin {
    pub fn new() -> Self {
        let command = |id: &str, title: &str| PluginCommand {
            id: id.to_string(),
            title: title.to_string(),
            description: String::new(),
            takes_selection: true,
        };
        Self {
            manifest: Manifest::builtin(
                "oxipad.spreadsheet",
                "Spreadsheet CSV",
                vec![
                    command("preview", "Anteprima tabella"),
                    command("to_tsv", "Converti in TSV"),
                    command("to_csv", "Converti in CSV"),
                ],
                vec![],
            ),
        }
    }
}

impl BuiltinPlugin for SpreadsheetPlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        let text = text_arg(args)?;
        let table = oxi_spreadsheet::parse(text)
            .map_err(|error| PluginError::Protocol(error.to_string()))?;
        match command {
            "preview" => Ok(json!({
                "output": format!(
                    "{} righe × {} colonne (delimitatore {:?})\n\n{}",
                    table.rows.len(),
                    table.column_count(),
                    table.delimiter,
                    table.to_text()
                )
            })),
            "to_tsv" => Ok(json!({ "replacement": table.to_tsv() })),
            "to_csv" => Ok(json!({ "replacement": table.to_csv() })),
            other => Err(PluginError::Protocol(format!(
                "comando sconosciuto: {other}"
            ))),
        }
    }
}

/// Assistente AI su endpoint OpenAI-compatibile, configurato dall'utente.
pub struct AiPlugin {
    manifest: Manifest,
}

impl Default for AiPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl AiPlugin {
    pub fn new() -> Self {
        Self {
            manifest: Manifest::builtin(
                "oxipad.ai",
                "AI",
                vec![PluginCommand {
                    id: "chat".to_string(),
                    title: "Chiedi all'AI sulla selezione".to_string(),
                    description: "Endpoint compatibile OpenAI".to_string(),
                    takes_selection: true,
                }],
                vec![Capability::Net],
            ),
        }
    }
}

fn parse_ai_response(body: &str) -> Result<String, PluginError> {
    let value: Value = serde_json::from_str(body)
        .map_err(|error| PluginError::Protocol(format!("JSON AI: {error}")))?;
    if let Some(content) = value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|choices| choices.first())
        .and_then(|choice| choice.get("message"))
        .and_then(|message| message.get("content"))
        .and_then(Value::as_str)
    {
        return Ok(content.to_string());
    }
    if let Some(content) = value.get("response").and_then(Value::as_str) {
        return Ok(content.to_string());
    }
    Err(PluginError::Protocol(
        "risposta AI senza `choices[0].message.content`".into(),
    ))
}

impl BuiltinPlugin for AiPlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        if command != "chat" {
            return Err(PluginError::Protocol(format!(
                "comando sconosciuto: {command}"
            )));
        }
        let prompt = text_arg(args)?;
        let endpoint = std::env::var("OXIPAD_AI_ENDPOINT")
            .unwrap_or_else(|_| "https://api.openai.com/v1/chat/completions".to_string());
        let key = std::env::var("OXIPAD_AI_KEY").map_err(|_| {
            PluginError::Protocol("imposta OXIPAD_AI_KEY per usare il plugin AI".into())
        })?;
        let model = std::env::var("OXIPAD_AI_MODEL").unwrap_or_else(|_| "gpt-4o-mini".to_string());
        let request = json!({
            "model": model,
            "messages": [{"role": "user", "content": prompt}]
        });
        let authorization = format!("Bearer {key}");
        let response = oxi_http::post_json(
            &endpoint,
            &[("Authorization", authorization.as_str())],
            &request.to_string(),
            std::time::Duration::from_secs(60),
        )
        .map_err(|error| PluginError::Protocol(error.to_string()))?;
        Ok(json!({ "output": parse_ai_response(&response.body)? }))
    }
}

/// Registro dei plugin integrati.
pub struct BuiltinRegistry {
    plugins: Vec<Box<dyn BuiltinPlugin>>,
}

impl Default for BuiltinRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl BuiltinRegistry {
    pub fn new() -> Self {
        Self {
            plugins: vec![
                Box::new(TextToolsPlugin::new()),
                Box::new(EncryptPlugin::new()),
                Box::new(GitPlugin::new()),
                Box::new(HexPlugin::new()),
                Box::new(ComparePlugin::new()),
                Box::new(FormatterPlugin::new()),
                Box::new(RestPlugin::new()),
                Box::new(WebSearchPlugin::new()),
                Box::new(LanguageToolPlugin::new()),
                Box::new(SpreadsheetPlugin::new()),
                Box::new(AiPlugin::new()),
            ],
        }
    }

    pub fn plugins(&self) -> impl Iterator<Item = &dyn BuiltinPlugin> {
        self.plugins.iter().map(Box::as_ref)
    }

    pub fn find(&self, plugin_id: &str) -> Option<&dyn BuiltinPlugin> {
        self.plugins
            .iter()
            .find(|plugin| plugin.manifest().id == plugin_id)
            .map(Box::as_ref)
    }

    pub fn run(&self, plugin_id: &str, command: &str, args: &Value) -> Result<Value, PluginError> {
        self.find(plugin_id)
            .ok_or_else(|| PluginError::Protocol(format!("plugin sconosciuto: {plugin_id}")))?
            .call(command, args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_tools_transform_selection() {
        let plugin = TextToolsPlugin::new();
        assert_eq!(
            plugin
                .call("sort_lines", &json!({"text": "b\na\nc"}))
                .unwrap(),
            json!({"replacement": "a\nb\nc"})
        );
        assert_eq!(
            plugin
                .call("unique_lines", &json!({"text": "a\nb\na"}))
                .unwrap(),
            json!({"replacement": "a\nb"})
        );
        let encoded = plugin
            .call("base64_encode", &json!({"text": "città"}))
            .unwrap();
        let encoded = encoded["replacement"].as_str().unwrap();
        assert_eq!(
            plugin
                .call("base64_decode", &json!({"text": encoded}))
                .unwrap(),
            json!({"replacement": "città"})
        );
    }

    #[test]
    fn encrypt_round_trip_through_the_plugin() {
        let plugin = EncryptPlugin::new();
        let encrypted = plugin
            .call("encrypt", &json!({"text": "segretò", "password": "pw"}))
            .unwrap();
        let envelope = encrypted["replacement"].as_str().unwrap();
        assert!(envelope.contains("AGCM"));
        assert_eq!(
            plugin
                .call("decrypt", &json!({"text": envelope, "password": "pw"}))
                .unwrap(),
            json!({"replacement": "segretò"})
        );
        assert!(
            plugin
                .call(
                    "decrypt",
                    &json!({"text": envelope, "password": "sbagliata"})
                )
                .is_err()
        );
    }

    #[test]
    fn compare_returns_a_unified_diff() {
        let plugin = ComparePlugin::new();
        let value = plugin
            .call("diff", &json!({"text": "a\nb\n", "other": "a\nc\n"}))
            .unwrap();
        let output = value["output"].as_str().unwrap();
        assert!(output.contains("-b"));
        assert!(output.contains("+c"));
    }

    #[test]
    fn git_status_reads_a_repository() {
        let dir = std::env::temp_dir().join(format!(
            "oxi-git-plugin-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let init = std::process::Command::new("git")
            .arg("init")
            .arg("-q")
            .current_dir(&dir)
            .status();
        if init.map(|status| !status.success()).unwrap_or(true) {
            std::fs::remove_dir_all(dir).ok();
            return;
        }
        std::fs::write(dir.join("nuovo.txt"), "ciao\n").unwrap();
        let plugin = GitPlugin::new();
        let value = plugin
            .call("status", &json!({"directory": dir.display().to_string()}))
            .unwrap();
        let output = value["output"].as_str().unwrap();
        assert!(output.contains("nuovo.txt"), "{output}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn wikipedia_json_is_rendered() {
        let body = r#"{"query":{"search":[{"title":"LaTeX","snippet":"<span class=\"searchmatch\">LaTeX</span> è un sistema"}]}}"#;
        let output = parse_wikipedia(body).unwrap();
        assert!(output.contains("LaTeX"));
        assert!(output.contains("è un sistema"));
        assert!(!output.contains("<span"));
    }

    #[test]
    fn languagetool_json_is_rendered() {
        let body = r#"{"matches":[{"message":"Errore di accordo","offset":3,"length":4,"replacements":[{"value":"ciao"}],"rule":{"id":"MOCK"}}]}"#;
        let output = parse_languagetool(body).unwrap();
        assert!(output.contains("Errore di accordo"));
        assert!(output.contains("→ ciao"));
        assert!(output.contains("MOCK"));
    }

    #[test]
    fn spreadsheet_preview_and_conversion() {
        let plugin = SpreadsheetPlugin::new();
        let preview = plugin
            .call("preview", &json!({"text": "a;b\n1;2\n"}))
            .unwrap();
        assert!(preview["output"].as_str().unwrap().contains("2 righe"));
        let csv = plugin
            .call("to_csv", &json!({"text": "a;b\n1;2\n"}))
            .unwrap();
        assert_eq!(csv, json!({"replacement": "a,b\n1,2\n"}));
    }

    #[test]
    fn ai_response_is_extracted() {
        let body = r#"{"choices":[{"message":{"content":"risposta"}}]}"#;
        assert_eq!(parse_ai_response(body).unwrap(), "risposta");
    }

    #[test]
    fn formatter_manifest_requires_process_capability() {
        let plugin = FormatterPlugin::new();
        assert!(plugin.manifest().can(Capability::Process));
        assert_eq!(plugin.manifest().commands.len(), 3);
    }

    #[test]
    fn registry_exposes_builtin_manifests() {
        let registry = BuiltinRegistry::new();
        assert!(registry.find("oxipad.text").is_some());
        assert!(registry.find("oxipad.encrypt").is_some());
        assert!(registry.find("oxipad.git").is_some());
        assert!(registry.find("oxipad.hex").is_some());
        assert!(registry.find("oxipad.compare").is_some());
        assert!(registry.find("oxipad.formatter").is_some());
        assert!(registry.find("oxipad.rest").is_some());
        assert!(registry.find("oxipad.websearch").is_some());
        assert!(registry.find("oxipad.languagetool").is_some());
        assert!(registry.find("oxipad.spreadsheet").is_some());
        assert!(registry.find("oxipad.ai").is_some());
        assert!(
            registry
                .find("oxipad.encrypt")
                .unwrap()
                .manifest()
                .capabilities
                .is_empty()
        );
        assert_eq!(
            registry
                .run("oxipad.text", "uppercase", &json!({"text": "ciao"}))
                .unwrap(),
            json!({"replacement": "CIAO"})
        );
    }
}
