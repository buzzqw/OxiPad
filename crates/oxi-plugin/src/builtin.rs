//! Plugin integrati in Rust, dietro la stessa interfaccia di quelli esterni.

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::PluginError;
use crate::manifest::{Capability, Manifest, PanelWidget, PluginCommand, PluginPanel};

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
            )
            .with_panels(vec![PluginPanel {
                id: "tools".to_string(),
                title: "Strumenti testo".to_string(),
                widgets: vec![
                    PanelWidget::Label {
                        text: "Si applicano alla selezione (o a tutto il documento).".to_string(),
                    },
                    PanelWidget::Button {
                        command: "sort_lines".to_string(),
                        label: "Ordina righe".to_string(),
                    },
                    PanelWidget::Button {
                        command: "unique_lines".to_string(),
                        label: "Righe uniche".to_string(),
                    },
                    PanelWidget::Button {
                        command: "trim_trailing".to_string(),
                        label: "Rimuovi spazi finali".to_string(),
                    },
                ],
            }]),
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
                    command("format", "Formatta (comando configurato)"),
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

        if command == "format" {
            return format_generic(args);
        }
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
                // `--emit stdout` antepone "percorso:\n\n" al codice: si
                // formatta il file temporaneo sul posto e lo si rilegge.
                vec![
                    "--edition".to_string(),
                    "2024".to_string(),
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
                if command == "prettier" {
                    output.stdout
                } else {
                    std::fs::read_to_string(&temporary).unwrap_or_default()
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

/// Comando `format` generico: comando configurato per linguaggio
/// (default stdin, placeholder `{stdin}`/`-`) oppure formattazione
/// nativa JSON/XML quando il comando è vuoto.
fn format_generic(args: &Value) -> Result<Value, PluginError> {
    use std::time::Duration;
    let text = text_arg(args)?.to_string();
    let language = args
        .get("language")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let cmd_str = args
        .get("formatter_command")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    if cmd_str.is_empty() {
        return match language.as_str() {
            "json" => serde_json::from_str::<Value>(&text)
                .map(|value| {
                    json!({
                        "replacement":
                            serde_json::to_string_pretty(&value).unwrap_or_default()
                    })
                })
                .map_err(|error| PluginError::Protocol(format!("json: {error}"))),
            "xml" => format_xml(&text).map(|formatted| json!({ "replacement": formatted })),
            _ => Err(PluginError::Protocol(format!(
                "comando formatter non configurato per {language}"
            ))),
        };
    }
    let mut tokens = oxi_build::profiles::split_tokens(&cmd_str)
        .ok_or_else(|| PluginError::Protocol("comando formatter non valido".to_string()))?;
    if tokens.is_empty() {
        return Err(PluginError::Protocol("comando formatter vuoto".to_string()));
    }
    for token in &mut tokens {
        if token == "{stdin}" {
            *token = "-".to_string();
        }
    }
    let (program, argv) = tokens.split_first().expect("non vuoto");
    let output = oxi_build::process::run_with_stdin(program, argv, &text, Duration::from_secs(30))
        .map_err(|error| PluginError::Protocol(format!("{program}: {error}")))?;
    if output.success() {
        Ok(json!({ "replacement": output.stdout }))
    } else {
        Err(PluginError::Protocol(format!(
            "{program}: {}",
            output.combined().trim()
        )))
    }
}

/// Pretty-print XML con indentazione a 4 spazi (quick-xml).
fn format_xml(text: &str) -> Result<String, PluginError> {
    use quick_xml::{Reader, Writer, events::Event};
    use std::io::Cursor;
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 4);
    loop {
        match reader.read_event() {
            Ok(Event::Eof) => break,
            Ok(event) => writer
                .write_event(event)
                .map_err(|error| PluginError::Protocol(format!("xml: {error}")))?,
            Err(error) => return Err(PluginError::Protocol(format!("xml: {error}"))),
        }
    }
    let bytes = writer.into_inner().into_inner();
    String::from_utf8(bytes).map_err(|error| PluginError::Protocol(format!("xml: {error}")))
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
            "{}?action=query&list=search&srsearch={}&format=json&utf8=1",
            std::env::var("OXIPAD_WIKIPEDIA_API")
                .unwrap_or_else(|_| "https://it.wikipedia.org/w/api.php".to_string()),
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
        let text_arg = text_arg(args)?;
        let truncated: String;
        let text = if let Some(max_chars) = args
            .get("languagetool_max_chars")
            .and_then(serde_json::Value::as_u64)
            && max_chars > 0
            && text_arg.chars().count() > max_chars as usize
        {
            truncated = text_arg.chars().take(max_chars as usize).collect();
            &truncated
        } else {
            text_arg
        };
        let endpoint = args
            .get("languagetool_endpoint")
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .map(str::to_string)
            .or_else(|| std::env::var("OXIPAD_LANGUAGETOOL_URL").ok())
            .unwrap_or_else(|| "http://127.0.0.1:8081/v2/check".to_string());
        let language = args
            .get("languagetool_language")
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .map(str::to_string)
            .or_else(|| std::env::var("OXIPAD_LANGUAGETOOL_LANG").ok())
            .unwrap_or_else(|| "it".to_string());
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
        let arg_str = |name: &str| {
            args.get(name)
                .and_then(Value::as_str)
                .filter(|value| !value.trim().is_empty())
                .map(str::to_string)
        };
        let endpoint = arg_str("ai_endpoint")
            .or_else(|| std::env::var("OXIPAD_AI_ENDPOINT").ok())
            .unwrap_or_else(|| "https://api.openai.com/v1/chat/completions".to_string());
        let key = arg_str("ai_api_key")
            .or_else(|| std::env::var("OXIPAD_AI_KEY").ok())
            .ok_or_else(|| {
                PluginError::Protocol(
                    "imposta la chiave API nelle impostazioni AI o in OXIPAD_AI_KEY".into(),
                )
            })?;
        let model = arg_str("ai_model")
            .or_else(|| std::env::var("OXIPAD_AI_MODEL").ok())
            .unwrap_or_else(|| "gpt-4o-mini".to_string());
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

/// Database SQLite in Rust puro (Limbo), in sola lettura.
pub struct DatabasePlugin {
    manifest: Manifest,
}

impl Default for DatabasePlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl DatabasePlugin {
    pub fn new() -> Self {
        Self {
            manifest: Manifest::builtin(
                "oxipad.db",
                "Database",
                vec![PluginCommand {
                    id: "query".to_string(),
                    title: "Esegui SELECT sul database".to_string(),
                    description: "SQLite in sola lettura (OXIPAD_DB_PATH)".to_string(),
                    takes_selection: true,
                }],
                vec![],
            ),
        }
    }
}

fn is_read_only_query(sql: &str) -> bool {
    let first = sql
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(first.as_str(), "select" | "with" | "pragma" | "explain")
}

fn sql_value(value: limbo::Value) -> String {
    match value {
        limbo::Value::Null => String::new(),
        limbo::Value::Integer(value) => value.to_string(),
        limbo::Value::Real(value) => value.to_string(),
        limbo::Value::Text(value) => value,
        limbo::Value::Blob(bytes) => format!("<{} byte>", bytes.len()),
    }
}

impl BuiltinPlugin for DatabasePlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        use futures::executor::block_on;
        if command != "query" {
            return Err(PluginError::Protocol(format!(
                "comando sconosciuto: {command}"
            )));
        }
        let sql = text_arg(args)?.trim();
        if !is_read_only_query(sql) {
            return Err(PluginError::Protocol(
                "sono ammesse solo query SELECT/WITH/PRAGMA/EXPLAIN".into(),
            ));
        }
        let path = args
            .get("database")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| std::env::var("OXIPAD_DB_PATH").ok())
            .ok_or_else(|| PluginError::Protocol("imposta OXIPAD_DB_PATH".into()))?;
        let database = block_on(limbo::Builder::new_local(&path).build())
            .map_err(|error| PluginError::Protocol(error.to_string()))?;
        let connection = database
            .connect()
            .map_err(|error| PluginError::Protocol(error.to_string()))?;
        let mut statement = block_on(connection.prepare(sql))
            .map_err(|error| PluginError::Protocol(error.to_string()))?;
        let columns: Vec<String> = statement
            .columns()
            .iter()
            .map(|column| column.name().to_string())
            .collect();
        let mut rows = block_on(statement.query(()))
            .map_err(|error| PluginError::Protocol(error.to_string()))?;
        let mut table_rows = vec![columns];
        while let Some(row) =
            block_on(rows.next()).map_err(|error| PluginError::Protocol(error.to_string()))?
        {
            let mut values = Vec::new();
            for index in 0..row.column_count() {
                values.push(row.get_value(index).map(sql_value).unwrap_or_default());
            }
            table_rows.push(values);
        }
        let table = oxi_spreadsheet::Table {
            delimiter: '\t',
            rows: table_rows,
        };
        Ok(json!({ "output": table.to_text() }))
    }
}

/// FTP: elenco directory da un URL `ftp://utente:password@host:porta/percorso`.
pub struct FtpPlugin {
    manifest: Manifest,
}

impl Default for FtpPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl FtpPlugin {
    pub fn new() -> Self {
        Self {
            manifest: Manifest::builtin(
                "oxipad.ftp",
                "FTP browser",
                vec![PluginCommand {
                    id: "list".to_string(),
                    title: "Elenca directory FTP".to_string(),
                    description: "URL ftp:// nella selezione".to_string(),
                    takes_selection: true,
                }],
                vec![Capability::Net],
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FtpUrl {
    host: String,
    port: u16,
    user: String,
    password: String,
    path: Option<String>,
}

fn parse_ftp_url(input: &str) -> Result<FtpUrl, PluginError> {
    let rest = input
        .trim()
        .strip_prefix("ftp://")
        .ok_or_else(|| PluginError::Protocol("atteso un URL ftp://".into()))?;
    let (authority, path) = match rest.split_once('/') {
        Some((authority, path)) => (authority, Some(format!("/{path}"))),
        None => (rest, None),
    };
    let (user, password, host_port) = match authority.rsplit_once('@') {
        Some((userinfo, host_port)) => match userinfo.split_once(':') {
            Some((user, password)) => (user.to_string(), password.to_string(), host_port),
            None => (userinfo.to_string(), String::new(), host_port),
        },
        None => ("anonymous".to_string(), String::new(), authority),
    };
    if host_port.is_empty() {
        return Err(PluginError::Protocol("host FTP mancante".into()));
    }
    let (host, port) = match host_port.rsplit_once(':') {
        Some((host, port)) => (
            host.to_string(),
            port.parse::<u16>()
                .map_err(|_| PluginError::Protocol("porta FTP non valida".into()))?,
        ),
        None => (host_port.to_string(), 21),
    };
    Ok(FtpUrl {
        host,
        port,
        user,
        password,
        path,
    })
}

impl BuiltinPlugin for FtpPlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        if command != "list" {
            return Err(PluginError::Protocol(format!(
                "comando sconosciuto: {command}"
            )));
        }
        let url = {
            let selected = text_arg(args)?.trim().to_string();
            if selected.is_empty() {
                std::env::var("OXIPAD_FTP_URL")
                    .map_err(|_| PluginError::Protocol("URL FTP mancante".into()))?
            } else {
                selected
            }
        };
        let parsed = parse_ftp_url(&url)?;
        let mut stream = suppaftp::FtpStream::connect((parsed.host.as_str(), parsed.port))
            .map_err(|error| PluginError::Protocol(format!("FTP: {error}")))?;
        stream
            .login(&parsed.user, &parsed.password)
            .map_err(|error| PluginError::Protocol(format!("FTP login: {error}")))?;
        let lines = stream
            .list(parsed.path.as_deref())
            .map_err(|error| PluginError::Protocol(format!("FTP list: {error}")))?;
        let _ = stream.quit();
        let output = if lines.is_empty() {
            "(directory vuota)".to_string()
        } else {
            lines.join("\n")
        };
        Ok(json!({ "output": output }))
    }
}

/// Markdown/rich text: conversione HTML e testo.
pub struct RichTextPlugin {
    manifest: Manifest,
}

impl Default for RichTextPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl RichTextPlugin {
    pub fn new() -> Self {
        let command = |id: &str, title: &str| PluginCommand {
            id: id.to_string(),
            title: title.to_string(),
            description: String::new(),
            takes_selection: true,
        };
        Self {
            manifest: Manifest::builtin(
                "oxipad.richtext",
                "Rich text",
                vec![
                    command("to_html", "Markdown → HTML"),
                    command("to_plain", "Markdown → testo"),
                ],
                vec![],
            ),
        }
    }
}

fn markdown_html(text: &str) -> String {
    use pulldown_cmark::{Options, Parser, html};
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    let parser = Parser::new_ext(text, options);
    let mut output = String::new();
    html::push_html(&mut output, parser);
    output
}

fn markdown_plain(text: &str) -> String {
    use pulldown_cmark::{Event, Options, Parser};
    let parser = Parser::new_ext(text, Options::ENABLE_TABLES);
    let mut output = String::new();
    for event in parser {
        match event {
            Event::Text(value) | Event::Code(value) => output.push_str(&value),
            Event::SoftBreak | Event::HardBreak => output.push('\n'),
            Event::End(_) => output.push('\n'),
            _ => {}
        }
    }
    output
        .split('\n')
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
}

impl BuiltinPlugin for RichTextPlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        let text = text_arg(args)?;
        match command {
            "to_html" => Ok(json!({ "output": markdown_html(text) })),
            "to_plain" => Ok(json!({ "replacement": markdown_plain(text) })),
            other => Err(PluginError::Protocol(format!(
                "comando sconosciuto: {other}"
            ))),
        }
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
                Box::new(DatabasePlugin::new()),
                Box::new(FtpPlugin::new()),
                Box::new(RichTextPlugin::new()),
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
    fn database_runs_read_only_queries() {
        let plugin = DatabasePlugin::new();
        let value = plugin
            .call(
                "query",
                &json!({
                    "text": "select 1 as uno, 'ciao' as testo",
                    "database": ":memory:"
                }),
            )
            .unwrap();
        let output = value["output"].as_str().unwrap();
        assert!(output.contains("uno"));
        assert!(output.contains("ciao"));
        assert!(
            plugin
                .call(
                    "query",
                    &json!({"text": "delete from x", "database": ":memory:"})
                )
                .is_err()
        );
    }

    #[test]
    fn ftp_urls_are_parsed() {
        let url = parse_ftp_url("ftp://utente:segreta@example.org:2121/pub/file.txt").unwrap();
        assert_eq!(url.host, "example.org");
        assert_eq!(url.port, 2121);
        assert_eq!(url.user, "utente");
        assert_eq!(url.path.as_deref(), Some("/pub/file.txt"));
        let anonymous = parse_ftp_url("ftp://example.org/").unwrap();
        assert_eq!(anonymous.user, "anonymous");
        assert_eq!(anonymous.port, 21);
        assert!(parse_ftp_url("http://example.org").is_err());
    }

    #[test]
    fn richtext_converts_markdown() {
        let plugin = RichTextPlugin::new();
        let html = plugin
            .call("to_html", &json!({"text": "# Titolo\n\n**grassetto**"}))
            .unwrap();
        assert!(html["output"].as_str().unwrap().contains("<h1>"));
        let plain = plugin
            .call("to_plain", &json!({"text": "# Titolo\n\n**grassetto**"}))
            .unwrap();
        assert!(plain["replacement"].as_str().unwrap().contains("grassetto"));
    }

    #[test]
    fn formatter_manifest_requires_process_capability() {
        let plugin = FormatterPlugin::new();
        assert!(plugin.manifest().can(Capability::Process));
        assert_eq!(plugin.manifest().commands.len(), 4);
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
        assert!(registry.find("oxipad.db").is_some());
        assert!(registry.find("oxipad.ftp").is_some());
        assert!(registry.find("oxipad.richtext").is_some());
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
