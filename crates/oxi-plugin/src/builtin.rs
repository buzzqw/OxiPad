//! Plugin integrati in Rust, dietro la stessa interfaccia di quelli esterni.

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::PluginError;
use crate::manifest::{Capability, Manifest, PanelWidget, PluginCommand, PluginPanel};

/// --- Helper comuni: pannelli dichiarativi e parametri -------------
///
/// Il desktop invia i valori dei widget del pannello come
/// `args.params = {"inputs": {id: testo}, "checks": {id: bool}}`.
/// I builtin leggono da lì (priorità) e dagli argomenti top-level
/// (menu senza pannello, test, chiamanti programmatici).
fn param_str(args: &Value, name: &str) -> Option<String> {
    let from_inputs = args
        .get("params")
        .and_then(|p| p.get("inputs"))
        .and_then(|i| i.get(name))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string);
    if from_inputs.is_some() {
        return from_inputs;
    }
    args.get(name)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
        .or_else(|| {
            args.get("params")
                .and_then(|p| p.get(name))
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(str::to_string)
        })
}

fn param_string_raw(args: &Value, name: &str) -> Option<String> {
    // Come `param_str`, ma conserva anche la stringa vuota: serve dove
    // vuoto è un valore legittimo (sostituzione con cancellazione).
    args.get("params")
        .and_then(|p| p.get("inputs"))
        .and_then(|i| i.get(name))
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| {
            args.get(name)
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| {
                    args.get("params")
                        .and_then(|p| p.get(name))
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
        })
}

fn param_bool(args: &Value, name: &str, default: bool) -> bool {
    args.get("params")
        .and_then(|p| p.get("checks"))
        .and_then(|c| c.get(name))
        .and_then(Value::as_bool)
        .or_else(|| args.get(name).and_then(Value::as_bool))
        .or_else(|| {
            args.get("params")
                .and_then(|p| p.get(name))
                .and_then(Value::as_bool)
        })
        .unwrap_or(default)
}

fn panel(id: &str, title: &str, widgets: Vec<PanelWidget>) -> PluginPanel {
    PluginPanel {
        id: id.to_string(),
        title: title.to_string(),
        widgets,
    }
}

fn btn(command: &str, label: &str) -> PanelWidget {
    PanelWidget::Button {
        command: command.to_string(),
        label: label.to_string(),
    }
}

fn inp(id: &str, placeholder: &str) -> PanelWidget {
    PanelWidget::Input {
        id: id.to_string(),
        placeholder: placeholder.to_string(),
    }
}

fn chk(id: &str, label: &str, default: bool) -> PanelWidget {
    PanelWidget::Checkbox {
        id: id.to_string(),
        label: label.to_string(),
        default,
    }
}

fn lbl(text: &str) -> PanelWidget {
    PanelWidget::Label {
        text: text.to_string(),
    }
}

fn buttons_for(commands: &[(String, String)]) -> Vec<PanelWidget> {
    commands.iter().map(|(id, t)| btn(id, t)).collect()
}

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
            .with_panels(vec![panel("tools", "Strumenti testo", {
                let mut w = vec![lbl("Si applicano alla selezione (o a tutto il documento).")];
                w.extend(buttons_for(&[
                    ("sort_lines".into(), "Ordina righe".into()),
                    ("unique_lines".into(), "Righe uniche".into()),
                    ("trim_trailing".into(), "Rimuovi spazi finali".into()),
                    ("uppercase".into(), "Maiuscolo".into()),
                    ("lowercase".into(), "Minuscolo".into()),
                    ("base64_encode".into(), "Codifica Base64".into()),
                    ("base64_decode".into(), "Decodifica Base64".into()),
                ]));
                w
            })]),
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
        // Le operazioni per riga conservano l'eventuale newline finale:
        // sostituire la selezione non deve mangiare l'a-capo conclusivo.
        let trailing_nl = text.ends_with('\n');
        let join_lines = |lines: Vec<&str>| {
            let mut joined = lines.join("\n");
            if trailing_nl && !joined.is_empty() {
                joined.push('\n');
            }
            joined
        };
        let replacement = match command {
            "sort_lines" => {
                let mut lines: Vec<&str> = text.lines().collect();
                lines.sort_unstable();
                join_lines(lines)
            }
            "unique_lines" => {
                let mut seen = std::collections::HashSet::new();
                join_lines(
                    text.lines()
                        .filter(|line| seen.insert(*line))
                        .collect::<Vec<_>>(),
                )
            }
            "trim_trailing" => join_lines(text.lines().map(str::trim_end).collect::<Vec<_>>()),
            "uppercase" => text.to_uppercase(),
            "lowercase" => text.to_lowercase(),
            "base64_encode" => base64::engine::general_purpose::STANDARD.encode(text),
            "base64_decode" => {
                // Tolera spazi/a-capo nel testo incollato (selezioni multilinea).
                let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(compact.trim())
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
            )
            .with_panels(vec![panel(
                "encrypt",
                "Cifra / Decifra",
                vec![
                    lbl("La password viene chiesta in una finestra separata. Algoritmo per la cifratura: aes-gcm (default) o chacha20."),
                    inp("algorithm", "Algoritmo cifratura (aes-gcm|chacha20)"),
                    btn("encrypt", "Cifra selezione"),
                    btn("decrypt", "Decifra selezione"),
                ],
            )]),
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
        let algorithm = param_str(args, "algorithm")
            .unwrap_or_else(|| "aes-gcm".to_string())
            .to_ascii_lowercase();
        let replacement = match command {
            "encrypt" => {
                let algo = match algorithm.as_str() {
                    "aes-gcm" | "aesgcm" | "aes" => oxi_crypto::Algorithm::AesGcm,
                    "chacha20" | "chacha" | "c20p" => oxi_crypto::Algorithm::ChaCha20,
                    other => {
                        return Err(PluginError::Protocol(format!(
                            "algoritmo non supportato: {other} (aes-gcm|chacha20)"
                        )));
                    }
                };
                oxi_crypto::encrypt(algo, text, password)
            }
            "decrypt" => {
                // Senza algoritmo esplicito si riconosce la busta (come 2.3.0);
                // con uno esplicito lo si rispetta.
                let explicit = param_str(args, "algorithm").map(|s| s.to_ascii_lowercase());
                let result = match explicit.as_deref() {
                    Some("chacha20" | "chacha" | "c20p") => {
                        oxi_crypto::decrypt(oxi_crypto::Algorithm::ChaCha20, text, password)
                    }
                    Some("aes-gcm" | "aesgcm" | "aes") => {
                        oxi_crypto::decrypt(oxi_crypto::Algorithm::AesGcm, text, password)
                    }
                    _ if text.contains(":AGCM") => {
                        oxi_crypto::decrypt(oxi_crypto::Algorithm::AesGcm, text, password)
                    }
                    _ => oxi_crypto::decrypt(oxi_crypto::Algorithm::ChaCha20, text, password)
                        .or_else(|_| {
                            oxi_crypto::decrypt(oxi_crypto::Algorithm::AesGcm, text, password)
                        }),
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

/// Git: comandi di lettura sul repository del documento attivo.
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
                    command("branches", "Tutti i branch"),
                    command("log", "Ultimi commit"),
                    command("diff", "Diff non committato"),
                    command("diff_staged", "Diff staged"),
                    command("blame", "Blame del documento"),
                    command("config", "Configurazione locale"),
                ],
                vec![Capability::Process],
            )
            .with_panels(vec![panel(
                "git",
                "Git",
                vec![
                    lbl("Repository del documento attivo. Il pannello Git del desktop ha stage, prepara tutto, commit, push, pull, fetch, stash e ripristino dello stash."),
                    inp("file", "File per il blame (vuoto = documento attivo)"),
                    btn("status", "Stato repository"),
                    btn("branch", "Branch corrente"),
                    btn("branches", "Tutti i branch"),
                    btn("log", "Ultimi commit"),
                    btn("diff", "Diff non committato"),
                    btn("diff_staged", "Diff staged"),
                    btn("blame", "Blame del documento"),
                    btn("config", "Configurazione locale"),
                ],
            )]),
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
            "branches" => (vec!["branch".to_string(), "-a".to_string()], 10),
            "log" => (
                vec![
                    "log".to_string(),
                    "-n".to_string(),
                    "60".to_string(),
                    "--oneline".to_string(),
                ],
                20,
            ),
            "diff" => (vec!["diff".to_string(), "--".to_string()], 30),
            "diff_staged" => (
                vec!["diff".to_string(), "--cached".to_string(), "--".to_string()],
                30,
            ),
            "config" => (
                vec![
                    "config".to_string(),
                    "--local".to_string(),
                    "--list".to_string(),
                ],
                10,
            ),
            "blame" => {
                // File: input del pannello, argomento `file`/`path` o
                // percorso del documento attivo (iniettato dal desktop).
                let file = param_str(args, "file")
                    .or_else(|| args.get("path").and_then(Value::as_str).map(str::to_string))
                    .ok_or_else(|| {
                        PluginError::Protocol(
                            "blame: nessun file (documento senza percorso; indica il file nel pannello)"
                                .into(),
                        )
                    })?;
                let file_path = PathBuf::from(&file);
                let relative = file_path
                    .strip_prefix(&directory)
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or(file);
                (vec!["blame".to_string(), "--".to_string(), relative], 30)
            }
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
                "Visualizzatore Hex",
                vec![
                    command("hex_dump", "Dump esadecimale", true),
                    command("hex_decode", "Decodifica esadecimale", true),
                ],
                vec![],
            )
            .with_panels(vec![panel(
                "hex",
                "Hex viewer",
                vec![
                    lbl("Dump della selezione (o del documento). La decodifica richiede solo cifre esadecimali e spazi."),
                    btn("hex_dump", "Dump esadecimale"),
                    btn("hex_decode", "Decodifica esadecimale"),
                ],
            )]),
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
                "Confronta e unisci…",
                vec![
                    PluginCommand {
                        id: "diff".to_string(),
                        title: "Diff con gli appunti".to_string(),
                        description: "Confronto unificato con gli appunti (o col testo nel pannello)".to_string(),
                        takes_selection: true,
                    },
                    PluginCommand {
                        id: "diff_files".to_string(),
                        title: "Diff tra due file".to_string(),
                        description: "Confronto unificato di due file del pannello".to_string(),
                        takes_selection: false,
                    },
                ],
                vec![Capability::Fs],
            )
            .with_panels(vec![panel(
                "compare",
                "Compare",
                vec![
                    lbl("Diff: contro il testo qui sotto se presente, altrimenti contro gli appunti. Diff file: percorso del secondo file; il primo è il documento attivo."),
                    inp("other", "Testo da confrontare (per Diff)"),
                    inp("other_file", "Secondo file (per Diff tra due file)"),
                    btn("diff", "Diff con gli appunti"),
                    btn("diff_files", "Diff tra due file"),
                ],
            )]),
        }
    }
}

impl BuiltinPlugin for ComparePlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        let (left, right, left_name, right_name) = match command {
            "diff" => {
                let left = text_arg(args)?.to_string();
                // Testo del pannello (`other`) oppure appunti iniettati
                // dal desktop come argomento top-level `other`.
                let right = param_str(args, "other")
                    .or_else(|| param_string_raw(args, "other"))
                    .ok_or_else(|| {
                        PluginError::Protocol(
                            "argomento `other` mancante (copia il testo da confrontare o inseriscilo nel pannello)"
                                .into(),
                        )
                    })?;
                (
                    left,
                    right,
                    "selezione".to_string(),
                    "confronto".to_string(),
                )
            }
            "diff_files" => {
                let first = param_str(args, "file")
                    .or_else(|| args.get("path").and_then(Value::as_str).map(str::to_string))
                    .ok_or_else(|| {
                        PluginError::Protocol(
                            "diff_files: nessun documento attivo (indica il primo file nel pannello)"
                                .into(),
                        )
                    })?;
                let second = param_str(args, "other_file").ok_or_else(|| {
                    PluginError::Protocol(
                        "diff_files: indica il secondo file nel campo «Secondo file»".into(),
                    )
                })?;
                let read = |path: &str| {
                    std::fs::read(path)
                        .map_err(|error| PluginError::Protocol(format!("{path}: {error}")))
                };
                let a = read(&first)?;
                let b = read(&second)?;
                let cap = 4 * 1024 * 1024usize;
                let to_text = |bytes: Vec<u8>| {
                    let truncated = bytes.len() > cap;
                    let slice = &bytes[..bytes.len().min(cap)];
                    let mut s = String::from_utf8_lossy(slice).into_owned();
                    if truncated {
                        s.push_str("\n[contenuto troncato a 4 MiB]\n");
                    }
                    s
                };
                (to_text(a), to_text(b), first, second)
            }
            other => {
                return Err(PluginError::Protocol(format!(
                    "comando sconosciuto: {other}"
                )));
            }
        };
        let diff = similar::TextDiff::from_lines(&left, &right);
        let text = diff
            .unified_diff()
            .context_radius(3)
            .header(&left_name, &right_name)
            .to_string();
        Ok(json!({ "output": if text.trim().is_empty() {
            "(nessuna differenza)".to_string()
        } else {
            text
        } }))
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
                    command("ruff", "Formatta con ruff"),
                    command("prettier", "Formatta con prettier"),
                    command("gofmt", "Formatta con gofmt"),
                    command("clang_format", "Formatta con clang-format"),
                    command("shfmt", "Formatta con shfmt"),
                    command("latexindent", "Formatta LaTeX con latexindent"),
                    command("format", "Formatta (comando configurato)"),
                ],
                vec![Capability::Process],
            )
            .with_panels(vec![panel(
                "format",
                "Code formatter",
                vec![
                    lbl("Formattano la selezione (o il documento) con il formatter esterno omonimo; se manca, errore spiegato."),
                    btn("rustfmt", "Formatta con rustfmt"),
                    btn("black", "Formatta con black"),
                    btn("ruff", "Formatta con ruff"),
                    btn("prettier", "Formatta con prettier"),
                    btn("gofmt", "Formatta con gofmt"),
                    btn("clang_format", "Formatta con clang-format"),
                    btn("shfmt", "Formatta con shfmt"),
                    btn("latexindent", "Formatta LaTeX con latexindent"),
                    btn("format", "Formatta (comando configurato)"),
                ],
            )]),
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
        // Formatter che lavorano su stdin (niente file temporaneo).
        let stdin_formatter: Option<(&str, Vec<String>)> = match command {
            "gofmt" => Some(("gofmt", vec![])),
            "clang_format" => Some(("clang-format", vec![])),
            "shfmt" => Some(("shfmt", vec![])),
            "latexindent" => Some(("latexindent", vec![])),
            "ruff" => Some(("ruff", vec!["format".into(), "-".into()])),
            _ => None,
        };
        if let Some((program, argv)) = stdin_formatter {
            let text = text_arg(args)?;
            let output = process::run_with_stdin(program, &argv, text, Duration::from_secs(30))
                .map_err(|error| {
                    PluginError::Protocol(format!(
                        "{program}: {error} (programma installato? cercalo nel PATH)"
                    ))
                })?;
            if output.success() {
                return Ok(json!({ "replacement": output.stdout }));
            }
            return Err(PluginError::Protocol(format!(
                "{program}: {}",
                output.combined().trim()
            )));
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

/// Client REST: GET di un URL e richieste generiche (metodo, header,
/// body) dal pannello, più conversione cURL <-> file `.http`.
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
        let command = |id: &str, title: &str, sel: bool| PluginCommand {
            id: id.to_string(),
            title: title.to_string(),
            description: String::new(),
            takes_selection: sel,
        };
        Self {
            manifest: Manifest::builtin(
                "oxipad.rest",
                "REST Client",
                vec![
                    command("get", "GET dell'URL selezionato", true),
                    command("request", "Esegui la richiesta del pannello", false),
                    command("curl_to_http", "Importa cURL come richiesta .http", true),
                    command("http_to_curl", "Esporta la richiesta .http come cURL", true),
                ],
                vec![Capability::Net],
            )
            .with_panels(vec![panel(
                "rest",
                "REST client",
                vec![
                    lbl("GET usa l'URL nella selezione. «Esegui la richiesta» usa i campi qui sotto (metodo, URL, header uno per riga «Nome: valore», body)."),
                    inp("method", "Metodo (GET, POST, PUT, PATCH, DELETE, HEAD)"),
                    inp("url", "URL (vuoto = selezione)"),
                    inp("headers", "Header, es. Authorization: Bearer …"),
                    inp("body", "Body della richiesta"),
                    btn("request", "Esegui la richiesta del pannello"),
                    btn("get", "GET dell'URL selezionato"),
                    btn("curl_to_http", "Importa cURL come richiesta .http"),
                    btn("http_to_curl", "Esporta la richiesta .http come cURL"),
                ],
            )]),
        }
    }
}

/// Invio e conversioni delegati a `oxi-rest` (lo stesso motore del
/// pannello REST del desktop): niente HTTP/cURL reimplementati qui.
fn rest_validate_url(url: &str) -> Result<(), PluginError> {
    if url.starts_with("http://") || url.starts_with("https://") {
        Ok(())
    } else {
        Err(PluginError::Protocol(
            "URL non valido: sono ammessi solo http:// e https://".into(),
        ))
    }
}

fn rest_output(response: &oxi_rest::Response) -> Value {
    // Il pannello mostra fino a 50 MiB; qui la risposta finisce
    // nell'editor, quindi il tetto di 2 MiB resta (su confine UTF-8).
    let cap = 2 * 1024 * 1024usize;
    let (body, display_truncated) = if response.body.len() > cap {
        let mut end = cap;
        while end > 0 && !response.body.is_char_boundary(end) {
            end -= 1;
        }
        (response.body[..end].to_string(), true)
    } else {
        (response.body.clone(), false)
    };
    let content_type = if response.content_type.is_empty() {
        "application/octet-stream"
    } else {
        &response.content_type
    };
    let mut output = format!(
        "HTTP {} · {} · {} ms\n\n{}",
        response.status,
        content_type,
        response.elapsed.as_millis(),
        body
    );
    if display_truncated || response.truncated {
        output.push_str("\n[risposta troncata a 2 MiB]");
    }
    json!({ "output": output })
}

fn rest_send(request: &oxi_rest::Request) -> Result<Value, PluginError> {
    let response =
        oxi_rest::send(request, &oxi_rest::Env::default()).map_err(PluginError::Protocol)?;
    Ok(rest_output(&response))
}

fn parse_header_lines(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            let name = name.trim();
            if name.is_empty() {
                return None;
            }
            Some((name.to_string(), value.trim().to_string()))
        })
        .collect()
}

impl BuiltinPlugin for RestPlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        match command {
            "get" => {
                let url = param_str(args, "url")
                    .unwrap_or_else(|| text_arg(args).unwrap_or("").trim().to_string());
                rest_validate_url(url.trim())?;
                let mut request = oxi_rest::Request::default();
                request.method = "GET".to_string();
                request.url = url.trim().to_string();
                request.params = oxi_rest::params_of(&request.url);
                request.timeout = 20;
                rest_send(&request)
            }
            "request" => {
                let url = param_str(args, "url")
                    .unwrap_or_else(|| text_arg(args).unwrap_or("").trim().to_string());
                rest_validate_url(url.trim())?;
                let method = param_str(args, "method")
                    .unwrap_or_else(|| "GET".to_string())
                    .trim()
                    .to_ascii_uppercase();
                if !matches!(
                    method.as_str(),
                    "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS"
                ) {
                    return Err(PluginError::Protocol(format!(
                        "metodo HTTP non supportato: {method}"
                    )));
                }
                let mut request = oxi_rest::Request::default();
                request.method = method;
                request.url = url.trim().to_string();
                request.params = oxi_rest::params_of(&request.url);
                request.headers =
                    parse_header_lines(&param_str(args, "headers").unwrap_or_default())
                        .into_iter()
                        .map(|(key, value)| oxi_rest::Pair::new(key, value))
                        .collect();
                if let Some(body) = param_string_raw(args, "body").filter(|b| !b.is_empty()) {
                    request.body_type = oxi_rest::Body::Text;
                    request.body = body;
                }
                request.timeout = 20;
                rest_send(&request)
            }
            "curl_to_http" => {
                let request =
                    oxi_rest::from_curl(text_arg(args)?).map_err(PluginError::Protocol)?;
                Ok(json!({ "output": oxi_rest::to_http_file(&[request]) }))
            }
            "http_to_curl" => {
                let requests = oxi_rest::parse_http(text_arg(args)?);
                let request = requests.into_iter().next().ok_or_else(|| {
                    PluginError::Protocol(
                        "attesa una richiesta .http: «METODO URL HTTP/1.1» nella selezione".into(),
                    )
                })?;
                let curl = oxi_rest::snippets(&request, &oxi_rest::Env::default())[0]
                    .1
                    .clone();
                Ok(json!({ "output": curl }))
            }
            other => Err(PluginError::Protocol(format!(
                "comando sconosciuto: {other}"
            ))),
        }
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
                "Ricerca Web",
                vec![
                    PluginCommand {
                        id: "wikipedia".to_string(),
                        title: "Cerca su Wikipedia".to_string(),
                        description: "Prime voci per la selezione".to_string(),
                        takes_selection: true,
                    },
                    PluginCommand {
                        id: "duckduckgo".to_string(),
                        title: "Cerca sul web (DuckDuckGo)".to_string(),
                        description: "Risultati web per la selezione".to_string(),
                        takes_selection: true,
                    },
                    PluginCommand {
                        id: "search_engine".to_string(),
                        title: "Cerca con un motore (pannello/impostazioni)".to_string(),
                        description: "Motore abilitato o personalizzato ({query} nell'URL)".to_string(),
                        takes_selection: true,
                    },
                ],
                vec![Capability::Net],
            )
            .with_panels(vec![panel(
                "search",
                "Web search",
                vec![
                    lbl("Cercano la selezione (o il testo nel campo Query). I motori seguono le impostazioni di Ricerca Web del desktop (abilitati e personalizzati iniettati dal desktop)."),
                    inp("query", "Query (vuoto = selezione)"),
                    inp("lang", "Lingua Wikipedia: it, en, de… (vuoto = lingua dell'interfaccia)"),
                    inp("engine", "Motore per «Cerca con motore» (nome es. Google o nome personalizzato)"),
                    btn("wikipedia", "Cerca su Wikipedia"),
                    btn("duckduckgo", "Cerca sul web (DuckDuckGo)"),
                    btn("search_engine", "Cerca con il motore indicato"),
                ],
            )]),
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

fn decode_entities(input: &str) -> String {
    let replacements = [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&apos;", "'"),
        ("&#39;", "'"),
        ("&amp;", "&"),
    ];
    let mut out = input.to_string();
    for (entity, value) in replacements {
        out = out.replace(entity, value);
    }
    out
}

fn parse_duckduckgo(body: &str) -> String {
    // html.duckduckgo.com: <a class="result__a" href="...">titolo</a>
    // seguito da <a class="result__snippet">testo</a>.
    let mut out = String::new();
    let mut rest = body;
    while let Some(start) = rest.find("result__a") {
        let after = &rest[start..];
        let Some(gt) = after.find('>') else { break };
        let Some(end) = after[gt..].find("</a>") else {
            break;
        };
        let title = decode_entities(&strip_html(&after[gt + 1..gt + end]));
        let href_start = after.find("href=\"").map(|p| p + 6);
        let href = href_start.and_then(|s| {
            after[s..]
                .find('"')
                .map(|e| decode_entities(&after[s..s + e]))
        });
        let tail = &after[gt + end..];
        let snippet = tail.find("result__snippet").and_then(|s| {
            let t = &tail[s..];
            let gt2 = t.find('>')?;
            let end2 = t[gt2..].find("</a>")?;
            Some(decode_entities(&strip_html(&t[gt2 + 1..gt2 + end2])))
        });
        out.push_str(&format!("• {title}\n"));
        if let Some(href) = href.filter(|h| !h.is_empty()) {
            out.push_str(&format!("  {href}\n"));
        }
        if let Some(snippet) = snippet {
            out.push_str(&format!("  {}\n", snippet.trim()));
        }
        out.push('\n');
        rest = tail;
        if out.matches('•').count() >= 10 {
            break;
        }
    }
    if out.trim().is_empty() {
        "Nessun risultato".to_string()
    } else {
        out
    }
}

/// Template dei motori integrati del desktop (`web_search::BUILTIN`):
/// `(id, nome, url)`; `url` vuoto per Wikipedia (API dedicata).
/// Duplicato qui perché il builtin non dipende dal desktop.
const WEBSEARCH_BUILTIN_ENGINES: [(&str, &str, &str); 6] = [
    ("wiki", "Wikipedia", ""),
    (
        "google",
        "Google",
        "https://www.google.com/search?q={query}",
    ),
    (
        "so",
        "StackOverflow",
        "https://stackoverflow.com/search?q={query}",
    ),
    (
        "reddit",
        "Reddit",
        "https://www.reddit.com/search/?q={query}",
    ),
    ("ddg", "DuckDuckGo", "https://duckduckgo.com/?q={query}"),
    ("github", "GitHub", "https://github.com/search?q={query}"),
];

/// Id/nomi accettati dal desktop nelle impostazioni (`websearch/enabled_engines`):
/// il desktop salva gli id (`wiki`, `ddg`, …); il builtin accetta anche i nomi
/// completi e gli alias usati dai comandi storici, per robustezza.
fn websearch_engine_aliases(id_or_name: &str) -> Vec<&'static str> {
    let lower = id_or_name.trim().to_ascii_lowercase();
    let mut aliases: Vec<&'static str> = Vec::new();
    for (id, name, _) in WEBSEARCH_BUILTIN_ENGINES {
        if lower == id || lower == name.to_ascii_lowercase() {
            aliases.push(id);
            aliases.push(name);
        }
    }
    match lower.as_str() {
        "wikipedia" => aliases.push("wikipedia"),
        "duckduckgo" => aliases.push("duckduckgo"),
        _ => {}
    }
    aliases
}

/// Motori abilitati iniettati dal desktop (`websearch_enabled_engines`).
/// `None` = argomento assente (chiamata diretta/API/test): comportamento
/// storico, tutti i motori storici sono ammessi.
fn websearch_enabled(args: &Value) -> Option<Vec<String>> {
    let raw = args.get("websearch_enabled_engines")?;
    let list = raw.as_array()?;
    Some(
        list.iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
    )
}

/// Motori personalizzati iniettati dal desktop (`websearch_custom_engines`):
/// oggetti `{"name","url"}` (formato delle impostazioni) oppure coppie
/// `[nome, url]`.
fn websearch_custom(args: &Value) -> Vec<(String, String)> {
    let Some(list) = args
        .get("websearch_custom_engines")
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in list {
        let pair = item
            .as_object()
            .and_then(|obj| {
                Some((
                    obj.get("name")?.as_str()?.to_string(),
                    obj.get("url")?.as_str()?.to_string(),
                ))
            })
            .or_else(|| {
                let pair = item.as_array()?;
                Some((
                    pair.first()?.as_str()?.to_string(),
                    pair.get(1)?.as_str()?.to_string(),
                ))
            });
        if let Some((name, url)) = pair
            && !name.trim().is_empty()
            && url.contains("://")
        {
            out.push((name, url));
        }
    }
    out
}

fn websearch_is_enabled(args: &Value, id_or_name: &str) -> bool {
    match websearch_enabled(args) {
        None => true,
        Some(enabled) => {
            let wanted: Vec<String> = websearch_engine_aliases(id_or_name)
                .iter()
                .map(|a| a.to_ascii_lowercase())
                .collect();
            enabled.iter().any(|entry| {
                let entry = entry.trim().to_ascii_lowercase();
                wanted.contains(&entry)
                    || websearch_engine_aliases(&entry)
                        .iter()
                        .any(|a| wanted.iter().any(|w| w == &a.to_ascii_lowercase()))
            })
        }
    }
}

fn websearch_disabled_error(engine: &str) -> PluginError {
    PluginError::Protocol(format!(
        "motore di ricerca «{engine}» non è abilitato nelle impostazioni di Ricerca Web: \
         abilitalo in Plugin › Ricerca Web › Impostazioni Ricerca Web… \
         (impostazione websearch/enabled_engines)"
    ))
}

/// Lingua Wikipedia: pannello → lingua UI iniettata (`websearch_language`/
/// `ui_language`) → `it` (storico).
fn websearch_language(args: &Value) -> String {
    let valid = |raw: String| {
        let code = raw.trim().to_ascii_lowercase();
        let main = code.split('-').next().unwrap_or("");
        (!main.is_empty()
            && main.len() <= 3
            && main.chars().all(|c| c.is_ascii_alphabetic())
            && code.chars().all(|c| c.is_ascii_alphabetic() || c == '-'))
        .then_some(main.to_string())
    };
    param_str(args, "lang")
        .and_then(valid)
        .or_else(|| {
            args.get("websearch_language")
                .and_then(Value::as_str)
                .map(str::to_string)
                .and_then(valid)
        })
        .or_else(|| {
            args.get("ui_language")
                .and_then(Value::as_str)
                .map(str::to_string)
                .and_then(valid)
        })
        .unwrap_or_else(|| "it".to_string())
}

/// URL del motore: sostituisce `{query}` con la query codificata per URL;
/// senza segnaposto, la query codificata è accodata al template.
fn websearch_engine_url(template: &str, query: &str) -> String {
    let encoded = oxi_http::encode_query(query);
    if template.contains("{query}") {
        template.replace("{query}", &encoded)
    } else {
        format!("{template}{encoded}")
    }
}

fn websearch_wikipedia(args: &Value, query: &str) -> Result<Value, PluginError> {
    if !websearch_is_enabled(args, "wiki") {
        return Err(websearch_disabled_error("Wikipedia"));
    }
    let lang = websearch_language(args);
    let endpoint = std::env::var("OXIPAD_WIKIPEDIA_API")
        .unwrap_or_else(|_| format!("https://{lang}.wikipedia.org/w/api.php"));
    let url = format!(
        "{endpoint}?action=query&list=search&srsearch={}&format=json&utf8=1",
        oxi_http::encode_query(query)
    );
    let response = oxi_http::get(&url, std::time::Duration::from_secs(20))
        .map_err(|error| PluginError::Protocol(error.to_string()))?;
    Ok(json!({ "output": parse_wikipedia(&response.body)? }))
}

fn websearch_duckduckgo(args: &Value, query: &str) -> Result<Value, PluginError> {
    if !websearch_is_enabled(args, "ddg") {
        return Err(websearch_disabled_error("DuckDuckGo"));
    }
    let endpoint = std::env::var("OXIPAD_DUCKDUCKGO_URL")
        .unwrap_or_else(|_| "https://html.duckduckgo.com/html/".to_string());
    let url = format!("{endpoint}?q={}", oxi_http::encode_query(query));
    let response = oxi_http::get(&url, std::time::Duration::from_secs(20))
        .map_err(|error| PluginError::Protocol(error.to_string()))?;
    Ok(json!({ "output": parse_duckduckgo(&response.body) }))
}

/// GET generica su un template `{query}` (motore personalizzato o integrato
/// non-Wikipedia/DuckDuckGo): il corpo della risposta è l'output.
fn websearch_get_template(template: &str, query: &str) -> Result<Value, PluginError> {
    if !(template.starts_with("http://") || template.starts_with("https://")) {
        return Err(PluginError::Protocol(format!(
            "URL del motore di ricerca non valido (attesi http:// o https://): {template}"
        )));
    }
    let url = websearch_engine_url(template, query);
    let response = oxi_http::get(&url, std::time::Duration::from_secs(20))
        .map_err(|error| PluginError::Protocol(error.to_string()))?;
    let mut output = response.body;
    if response.truncated {
        output.push_str("\n[risposta troncata a 2 MiB]");
    }
    Ok(json!({ "output": output }))
}

impl BuiltinPlugin for WebSearchPlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        let query_owned;
        let query = match param_str(args, "query") {
            Some(q) => {
                query_owned = q;
                query_owned.trim()
            }
            None => text_arg(args)?.trim(),
        };
        if query.is_empty() {
            return Err(PluginError::Protocol("query vuota".into()));
        }
        match command {
            "wikipedia" => websearch_wikipedia(args, query),
            "duckduckgo" => websearch_duckduckgo(args, query),
            "search_engine" => {
                // Motore: campo `engine` del pannello, poi argomenti
                // `engine`/`engine_id`/`engine_name`/`name` dei chiamanti.
                let engine = param_str(args, "engine")
                    .or_else(|| param_str(args, "engine_id"))
                    .or_else(|| param_str(args, "engine_name"))
                    .or_else(|| param_str(args, "name"))
                    .filter(|e| !e.trim().is_empty())
                    .ok_or_else(|| {
                        PluginError::Protocol(
                            "search_engine: indica il motore di ricerca \
                             (campo «Motore» del pannello o argomento `engine`)"
                                .into(),
                        )
                    })?;
                let engine_key = engine.trim().to_ascii_lowercase();
                // 1) Motore personalizzato iniettato dal desktop: la sua
                //    presenza nelle impostazioni lo rende abilitato.
                if let Some((_, template)) = websearch_custom(args)
                    .into_iter()
                    .find(|(name, _)| name.trim().to_ascii_lowercase() == engine_key)
                {
                    return websearch_get_template(&template, query);
                }
                // 2) Template esplicito del chiamante (`template`/`url`/
                //    `engine_url`): usato solo se il nome non è un motore
                //    integrato disabilitato (i controlli storici sotto
                //    restano prioritari per gli integrati).
                let explicit_template = param_str(args, "template")
                    .or_else(|| param_str(args, "engine_url"))
                    .or_else(|| param_str(args, "url"))
                    .filter(|t| t.contains("://"));
                // 3) Motori integrati (id o nome), filtrati dalle
                //    impostazioni quando il desktop le inietta.
                let builtin = WEBSEARCH_BUILTIN_ENGINES.iter().find(|(id, name, _)| {
                    engine_key == *id || engine_key == name.to_ascii_lowercase()
                });
                if let Some((id, name, template)) = builtin {
                    if !websearch_is_enabled(args, id) {
                        return Err(websearch_disabled_error(name));
                    }
                    return match *id {
                        "wiki" => websearch_wikipedia(args, query),
                        "ddg" => websearch_duckduckgo(args, query),
                        _ => websearch_get_template(template, query),
                    };
                }
                if let Some(template) = explicit_template {
                    return websearch_get_template(&template, query);
                }
                Err(PluginError::Protocol(format!(
                    "motore di ricerca sconosciuto o non abilitato: «{engine}» \
                     (controlla le impostazioni di Ricerca Web: motori integrati \
                     abilitati e motori personalizzati)"
                )))
            }
            other => Err(PluginError::Protocol(format!(
                "comando sconosciuto: {other}"
            ))),
        }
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
                "LanguageTool locale",
                vec![PluginCommand {
                    id: "check".to_string(),
                    title: "Controlla la selezione".to_string(),
                    description: "Errori grammaticali e suggerimenti".to_string(),
                    takes_selection: true,
                }],
                vec![Capability::Net, Capability::Process],
            )
            .with_panels(vec![panel(
                "check",
                "LanguageTool",
                vec![
                    lbl("Controlla la selezione (o il documento) sul server locale, porta 8081. Comandi LaTeX, commenti e formule sono mascherati."),
                    inp("language", "Lingua (vuoto = impostazioni, default it)"),
                    btn("check", "Controlla la selezione"),
                ],
            )]),
        }
    }
}

/// Maschera il non-prosa (comandi LaTeX `\cmd{...}`, commenti `%…`,
/// formule `$…$`/`$$…$$`, URL) sostituendo i caratteri con spazi,
/// newline esclusi: la lunghezza in caratteri resta identica, così gli
/// offset restituiti da LanguageTool restano validi sul testo originale.
fn mask_languagetool_text(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut masked = chars.clone();
    let blank = |masked: &mut Vec<char>, range: std::ops::Range<usize>| {
        for slot in &mut masked[range] {
            if *slot != '\n' {
                *slot = ' ';
            }
        }
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '%' {
            let start = i;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            blank(&mut masked, start..i);
        } else if c == '$' {
            let double = chars.get(i + 1) == Some(&'$');
            let start = i;
            i += if double { 2 } else { 1 };
            while i < chars.len()
                && !(chars[i] == '$' && (!double || chars.get(i + 1) == Some(&'$')))
            {
                i += 1;
            }
            i = (i + if double { 2 } else { 1 }).min(chars.len());
            blank(&mut masked, start..i);
        } else if c == '\\' {
            let start = i;
            i += 1;
            while i < chars.len() && (chars[i].is_ascii_alphabetic() || chars[i] == '*') {
                i += 1;
            }
            // Argomenti obbligatori {…} subito dopo il comando.
            while i < chars.len() && chars[i] == '{' {
                let mut depth = 0;
                while i < chars.len() {
                    match chars[i] {
                        '{' => depth += 1,
                        '}' => {
                            depth -= 1;
                            i += 1;
                            if depth == 0 {
                                break;
                            }
                            continue;
                        }
                        _ => {}
                    }
                    i += 1;
                }
            }
            blank(&mut masked, start..i);
        } else if (c == 'h' || c == 'H')
            && text[char_byte_offset(text, i)..]
                .to_ascii_lowercase()
                .starts_with("http")
        {
            let start = i;
            while i < chars.len() && !chars[i].is_whitespace() {
                i += 1;
            }
            blank(&mut masked, start..i);
        } else {
            i += 1;
        }
    }
    masked.into_iter().collect()
}

fn char_byte_offset(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map_or(text.len(), |(byte, _)| byte)
}

#[cfg(test)]
fn parse_languagetool(body: &str) -> Result<String, PluginError> {
    parse_languagetool_in(body, "")
}

fn parse_languagetool_in(body: &str, original: &str) -> Result<String, PluginError> {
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
        let context: String = if original.is_empty() {
            String::new()
        } else {
            let chars: Vec<char> = original.chars().collect();
            let start = (offset as usize).saturating_sub(20).min(chars.len());
            let end = ((offset + length) as usize + 20).min(chars.len());
            let snippet: String = chars[start..end]
                .iter()
                .collect::<String>()
                .replace('\n', " ");
            format!(" «…{snippet}…»")
        };
        out.push_str(&format!(
            "offset {offset} (+{length}) [{rule}] {message}{suggestion}{context}\n"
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
        if args.get("languagetool_enabled").and_then(Value::as_bool) == Some(false) {
            return Err(PluginError::Protocol(
                "LanguageTool disabilitato nelle impostazioni".into(),
            ));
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
        // Maschera comandi/commenti/formule: LanguageTool vede la sola
        // prosa, gli offset restano quelli del testo originale.
        let masked = mask_languagetool_text(text);
        // Precedenza: pannello → variabile d'ambiente → impostazioni
        // iniettate dal desktop → default. Senza la priorità all'env,
        // il default 8081 delle impostazioni oscurerebbe sempre
        // OXIPAD_LANGUAGETOOL_URL (isolamento nei test, CI, uso headless).
        let endpoint = param_str(args, "endpoint")
            .or_else(|| std::env::var("OXIPAD_LANGUAGETOOL_URL").ok())
            .or_else(|| {
                args.get("languagetool_endpoint")
                    .and_then(Value::as_str)
                    .filter(|v| !v.trim().is_empty())
                    .map(str::to_string)
            })
            .unwrap_or_else(|| "http://127.0.0.1:8081/v2/check".to_string());
        let language = param_str(args, "language")
            .or_else(|| {
                args.get("languagetool_language")
                    .and_then(Value::as_str)
                    .filter(|v| !v.trim().is_empty())
                    .map(str::to_string)
            })
            .or_else(|| std::env::var("OXIPAD_LANGUAGETOOL_LANG").ok())
            .unwrap_or_else(|| "it".to_string());
        let post = |endpoint: &str| {
            oxi_http::post_form(
                endpoint,
                &[("text", &masked), ("language", &language)],
                std::time::Duration::from_secs(30),
            )
        };
        let response = match post(&endpoint) {
            Ok(response) => response,
            Err(error) => {
                // Come il plugin 2.3.0: se il server locale non gira e
                // il binario è del PATH, avvialo e riprova una volta.
                // Con l'avvio automatico disattivo nelle impostazioni, no.
                let auto_start = args
                    .get("languagetool_auto_start")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                let command = args
                    .get("languagetool_command")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if auto_start && crate::languagetool::start_server(&endpoint, command) {
                    post(&endpoint).map_err(|retry| {
                        PluginError::Protocol(format!(
                            "LanguageTool: {retry} (server avviato in locale, endpoint {endpoint})"
                        ))
                    })?
                } else {
                    return Err(PluginError::Protocol(format!(
                        "LanguageTool non raggiungibile a {endpoint}: {error}. \
                         Avvia il server locale (languagetool sulla porta 8081) \
                         o imposta l'endpoint nelle impostazioni."
                    )));
                }
            }
        };
        Ok(json!({ "output": parse_languagetool_in(&response.body, text)? }))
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
                "Foglio di calcolo",
                vec![
                    command("preview", "Anteprima tabella"),
                    command("to_tsv", "Converti in TSV"),
                    command("to_csv", "Converti in CSV"),
                    command("to_markdown", "Converti in tabella Markdown"),
                    command("to_json", "Converti in JSON"),
                    command("evaluate", "Valuta le formule (=…)"),
                    command("sort", "Ordina per colonna"),
                    command("to_tabularx", "Converti in tabularx LaTeX"),
                ],
                vec![],
            )
            .with_panels(vec![panel(
                "sheet",
                "Spreadsheet CSV",
                vec![
                    lbl("Operano sulla selezione tabellare (CSV/TSV). «Ordina»: colonna 0-based, lettera (A=0) o nome della prima riga; spunta «intestazione» per tenere ferma la prima riga."),
                    inp("column", "Colonna per Ordina (es. 0, A o nome)"),
                    inp("caption", "Didascalia per tabularx (opzionale)"),
                    chk("ascending", "Crescente", true),
                    chk("header", "La prima riga è intestazione (Ordina)", false),
                    btn("preview", "Anteprima tabella"),
                    btn("to_tsv", "Converti in TSV"),
                    btn("to_csv", "Converti in CSV"),
                    btn("to_markdown", "Converti in tabella Markdown"),
                    btn("to_json", "Converti in JSON"),
                    btn("evaluate", "Valuta le formule (=…)"),
                    btn("sort", "Ordina per colonna"),
                    btn("to_tabularx", "Converti in tabularx LaTeX"),
                ],
            )]),
        }
    }
}

/// Colonna dai soli argomenti: numero 0-based, lettera (`A`=0, `AA`=26)
/// oppure nome esatto (senza distinzione di maiuscole) di una cella della
/// prima riga. Il nome ha precedenza sulle lettere: `nome` non è la colonna
/// «NOME» in base 26.
fn spreadsheet_column(token: &str, header_row: Option<&[String]>) -> Result<usize, PluginError> {
    let token = token.trim();
    if let Ok(index) = token.parse::<usize>() {
        return Ok(index);
    }
    if let Some(row) = header_row
        && let Some(index) = row
            .iter()
            .position(|cell| cell.trim().eq_ignore_ascii_case(token))
    {
        return Ok(index);
    }
    if token.len() <= 2 && token.chars().all(|c| c.is_ascii_alphabetic()) {
        let mut index = 0usize;
        for ch in token.chars() {
            index = index * 26 + (ch.to_ascii_uppercase() as usize - 'A' as usize + 1);
        }
        return Ok(index - 1);
    }
    Err(PluginError::Protocol(format!(
        "sort: colonna sconosciuta: «{token}» (usa un numero 0-based, una lettera o il nome della prima riga)"
    )))
}

/// Chiavi di ordinamento (`sort`) e intestazione ferma, dai soli argomenti:
/// `sort_keys` ([[colonna, crescente], …] o oggetti) oppure i campi
/// `columns`/`column`/`sort_column`/`sort_by` (es. `0,-1` = colonna 1
/// decrescente), col segno della checkbox `ascending` (default: crescente).
fn spreadsheet_sort_keys(
    args: &Value,
    table: &oxi_spreadsheet::Table,
) -> Result<(Vec<(usize, bool)>, bool), PluginError> {
    let header_row = table.rows.first().map(|row| row.as_slice());
    let ascending_default =
        param_bool(args, "ascending", true) && !param_bool(args, "descending", false);
    let mut keys: Vec<(usize, bool)> = Vec::new();
    if let Some(list) = args.get("sort_keys").and_then(Value::as_array) {
        for item in list {
            let (column, ascending) = if let Some(pair) = item.as_array() {
                let column = pair
                    .first()
                    .and_then(|v| {
                        v.as_str()
                            .map(str::to_string)
                            .or_else(|| v.as_u64().map(|n| n.to_string()))
                    })
                    .ok_or_else(|| {
                        PluginError::Protocol("sort: chiave in `sort_keys` senza colonna".into())
                    })?;
                let ascending = pair
                    .get(1)
                    .map(|v| {
                        v.as_bool().unwrap_or_else(|| {
                            !v.as_str().is_some_and(|s| s.eq_ignore_ascii_case("desc"))
                        })
                    })
                    .unwrap_or(ascending_default);
                (column, ascending)
            } else if let Some(obj) = item.as_object() {
                let column = obj
                    .get("column")
                    .and_then(|v| {
                        v.as_str()
                            .map(str::to_string)
                            .or_else(|| v.as_u64().map(|n| n.to_string()))
                    })
                    .ok_or_else(|| {
                        PluginError::Protocol("sort: chiave in `sort_keys` senza colonna".into())
                    })?;
                let ascending = obj
                    .get("ascending")
                    .and_then(Value::as_bool)
                    .unwrap_or_else(|| {
                        !obj.get("descending")
                            .and_then(Value::as_bool)
                            .unwrap_or(false)
                    });
                (column, ascending)
            } else {
                return Err(PluginError::Protocol(
                    "sort: chiave in `sort_keys` non valida (attesa [colonna, crescente] o {column, ascending})"
                        .into(),
                ));
            };
            keys.push((spreadsheet_column(&column, header_row)?, ascending));
        }
    } else {
        // Come param_str, ma accetta anche i numeri dei chiamanti
        // programmatici (`"column": 1` 0-based, non solo dal pannello).
        let spec_value = |name: &str| -> Option<String> {
            param_str(args, name).or_else(|| {
                let value = args
                    .get(name)
                    .or_else(|| args.get("params").and_then(|params| params.get(name)))?;
                match value {
                    Value::String(text) if !text.trim().is_empty() => Some(text.clone()),
                    Value::Number(number) => Some(number.to_string()),
                    _ => None,
                }
            })
        };
        let spec = spec_value("columns")
            .or_else(|| spec_value("column"))
            .or_else(|| spec_value("sort_column"))
            .or_else(|| spec_value("sort_by"))
            .ok_or_else(|| {
                PluginError::Protocol(
                    "sort: indica la colonna da ordinare (campo «Colonna» del pannello \
                     o argomento `column`/`columns`/`sort_keys`)"
                        .into(),
                )
            })?;
        for raw in spec.split(',') {
            let raw = raw.trim();
            if raw.is_empty() {
                continue;
            }
            let (sign_ascending, token) = match raw.strip_prefix('-') {
                Some(rest) => (false, rest),
                None => match raw.strip_prefix('+') {
                    Some(rest) => (true, rest),
                    None => (ascending_default, raw),
                },
            };
            keys.push((spreadsheet_column(token, header_row)?, sign_ascending));
        }
    }
    if keys.is_empty() {
        return Err(PluginError::Protocol(
            "sort: indica la colonna da ordinare (campo «Colonna» del pannello \
             o argomento `column`/`columns`/`sort_keys`)"
                .into(),
        ));
    }
    let width = table.column_count();
    for (column, _) in &keys {
        if *column >= width {
            return Err(PluginError::Protocol(format!(
                "sort: colonna {column} fuori dalla tabella ({width} colonne)"
            )));
        }
    }
    let header = param_bool(args, "header", false)
        || args.get("has_header").and_then(Value::as_bool) == Some(true);
    Ok((keys, header))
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
            "to_markdown" => {
                let width = table.column_count();
                let cell = |row: usize, col: usize| {
                    table
                        .rows
                        .get(row)
                        .and_then(|r| r.get(col))
                        .map_or("", String::as_str)
                        .replace('|', "\\|")
                        .replace('\n', " ")
                };
                let mut out = String::new();
                if !table.rows.is_empty() {
                    let header: Vec<String> = (0..width).map(|c| cell(0, c)).collect();
                    out.push_str(&format!("| {} |\n", header.join(" | ")));
                    out.push_str(&format!("|{}|\n", " --- |".repeat(width)));
                    for row in 1..table.rows.len() {
                        let cells: Vec<String> = (0..width).map(|c| cell(row, c)).collect();
                        out.push_str(&format!("| {} |\n", cells.join(" | ")));
                    }
                }
                Ok(json!({ "output": out }))
            }
            "to_json" => {
                // Prima riga = intestazioni; oggetti JSON per riga.
                let value = if table.rows.is_empty() {
                    json!([])
                } else {
                    let headers = &table.rows[0];
                    json!(
                        table.rows[1..]
                            .iter()
                            .map(|row| {
                                let mut object = serde_json::Map::new();
                                for (index, header) in headers.iter().enumerate() {
                                    let key = if header.trim().is_empty() {
                                        format!("colonna{}", index + 1)
                                    } else {
                                        header.clone()
                                    };
                                    object.insert(
                                        key,
                                        json!(row.get(index).map_or("", String::as_str)),
                                    );
                                }
                                Value::Object(object)
                            })
                            .collect::<Vec<_>>()
                    )
                };
                let text = serde_json::to_string_pretty(&value).unwrap_or_default();
                Ok(json!({ "output": text }))
            }
            "evaluate" => {
                // Formule delle righe via Engine::display (come la scheda
                // del desktop): le celle `=…` diventano il valore calcolato.
                let engine = oxi_spreadsheet::formula::Engine::new(&table.rows);
                let width = table.column_count();
                let evaluated: Vec<Vec<String>> = (0..table.rows.len())
                    .map(|row| (0..width).map(|col| engine.display(row, col)).collect())
                    .collect();
                let evaluated = oxi_spreadsheet::Table {
                    delimiter: table.delimiter,
                    rows: evaluated,
                };
                Ok(json!({ "replacement": evaluated.to_delimited() }))
            }
            "sort" => {
                let (keys, header) = spreadsheet_sort_keys(args, &table)?;
                let (head, body): (Vec<Vec<String>>, &[Vec<String>]) =
                    if header && !table.rows.is_empty() {
                        (vec![table.rows[0].clone()], &table.rows[1..])
                    } else {
                        (Vec::new(), &table.rows)
                    };
                let order = oxi_spreadsheet::book::sort_order(body, &keys);
                let mut taken: Vec<Option<Vec<String>>> = body.iter().cloned().map(Some).collect();
                let mut rows = head;
                for index in order {
                    rows.push(taken[index].take().expect("riga da ordinare"));
                }
                let sorted = oxi_spreadsheet::Table {
                    delimiter: table.delimiter,
                    rows,
                };
                Ok(json!({ "replacement": sorted.to_delimited() }))
            }
            "to_tabularx" => {
                if table.rows.is_empty() {
                    return Err(PluginError::Protocol(
                        "to_tabularx: tabella vuota (la prima riga è l'intestazione)".into(),
                    ));
                }
                let caption = param_str(args, "caption").unwrap_or_default();
                let text =
                    oxi_spreadsheet::book::to_tabularx(&table.rows[0], &table.rows[1..], &caption);
                Ok(json!({ "output": text }))
            }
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
                "AI Assistant",
                vec![
                    PluginCommand {
                        id: "chat".to_string(),
                        title: "Chiedi all'AI sulla selezione".to_string(),
                        description: "Provider del pannello AI (Anthropic, OpenAI, Gemini, DeepSeek, Ollama, llama.cpp); endpoint OpenAI-compatibile come fallback legacy".to_string(),
                        takes_selection: true,
                    },
                    PluginCommand {
                        id: "configure".to_string(),
                        title: "Configura AI…".to_string(),
                        description: "Endpoint, modello e chiave API (dialogo impostazioni)"
                            .to_string(),
                        takes_selection: false,
                    },
                ],
                vec![Capability::Net],
            )
            .with_panels(vec![panel(
                "ai",
                "AI Assistant",
                vec![
                    lbl("Il prompt è la selezione, salvo il campo Prompt. Provider, modello, system prompt e chiavi sono quelli del pannello AI del desktop; in locale (Ollama, llama.cpp) la chiave non serve."),
                    inp("prompt", "Prompt (vuoto = selezione)"),
                    inp("system", "System prompt (opzionale)"),
                    btn("chat", "Chiedi all'AI"),
                    btn("configure", "Configura endpoint/modello/chiave…"),
                ],
            )]),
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
    if let Some(content) = value
        .get("message")
        .and_then(|message| message.get("content"))
        .and_then(Value::as_str)
    {
        // Ollama /api/chat
        return Ok(content.to_string());
    }
    if let Some(content) = value.get("response").and_then(Value::as_str) {
        // Ollama /api/generate
        return Ok(content.to_string());
    }
    if let Some(content) = value.get("output").and_then(Value::as_str) {
        return Ok(content.to_string());
    }
    if let Some(content) = value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|choices| choices.first())
        .and_then(|choice| choice.get("text"))
        .and_then(Value::as_str)
    {
        // API completions (non-chat)
        return Ok(content.to_string());
    }
    if let Some(error) = value.get("error") {
        return Err(PluginError::Protocol(format!("endpoint AI: {error}")));
    }
    Err(PluginError::Protocol(
        "risposta AI senza `choices[0].message.content`".into(),
    ))
}

/// Chat non-streaming verso il provider configurato nel pannello AI
/// del desktop (argomenti `ai_provider` & co. iniettati da lì):
/// system prompt vero per-provider, header propri, niente prompt
/// concatenati. Lo streaming resta del pannello: il builtin è
/// sincrono per contratto (`call` restituisce un valore chiuso).
fn ai_provider_chat(
    provider: &str,
    args: &Value,
    prompt: &str,
    system: Option<&str>,
) -> Result<Value, PluginError> {
    let arg_str = |name: &str| {
        args.get(name)
            .and_then(Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .map(str::to_string)
    };
    let key = arg_str("ai_api_key").unwrap_or_default();
    let base = arg_str("ai_base_url").unwrap_or_default();
    let max_tokens = args
        .get("ai_max_tokens")
        .and_then(Value::as_u64)
        .map(|value| value.clamp(256, 1_000_000) as u32)
        .unwrap_or(4096);
    let model = arg_str("ai_model");
    let default_model = |fallback: &str| model.clone().unwrap_or_else(|| fallback.to_string());
    let system = system.map(str::trim).filter(|value| !value.is_empty());
    let need_key = |name: &str| -> Result<(), PluginError> {
        if key.is_empty() {
            Err(PluginError::Protocol(format!(
                "chiave API mancante per {name}: impostala nel pannello AI (⚙)"
            )))
        } else {
            Ok(())
        }
    };
    let messages = {
        let mut list = Vec::new();
        if let Some(system) = system {
            list.push(json!({"role": "system", "content": system}));
        }
        list.push(json!({"role": "user", "content": prompt}));
        list
    };
    let (url, headers_owned, request): (String, Vec<(String, String)>, Value) = match provider {
        "anthropic" => {
            need_key("Anthropic")?;
            let mut body = json!({
                "model": default_model("claude-opus-5-5"),
                "max_tokens": max_tokens,
                "stream": false,
                "messages": [{"role": "user", "content": prompt}],
            });
            if let Some(system) = system {
                body["system"] = json!(system);
            }
            (
                "https://api.anthropic.com/v1/messages".to_string(),
                vec![
                    ("x-api-key".to_string(), key.clone()),
                    ("anthropic-version".to_string(), "2026-10-21".to_string()),
                    ("content-type".to_string(), "application/json".to_string()),
                ],
                body,
            )
        }
        "gemini" => {
            need_key("Gemini")?;
            let model = default_model("gemini-2.5-flash");
            let mut body = json!({
                "contents": [{"role": "user", "parts": [{"text": prompt}]}],
                "generationConfig": {"maxOutputTokens": max_tokens},
            });
            if let Some(system) = system {
                body["systemInstruction"] = json!({"parts": [{"text": system}]});
            }
            (
                format!(
                    "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
                ),
                vec![
                    ("x-goog-api-key".to_string(), key.clone()),
                    ("content-type".to_string(), "application/json".to_string()),
                ],
                body,
            )
        }
        "ollama" => {
            let base = if base.trim().is_empty() {
                "http://localhost:11434".to_string()
            } else {
                base.trim_end_matches('/').to_string()
            };
            (
                format!("{base}/api/chat"),
                vec![("content-type".to_string(), "application/json".to_string())],
                json!({
                    "model": default_model("llama3.2"),
                    "stream": false,
                    "messages": messages,
                }),
            )
        }
        "openai" => {
            need_key("OpenAI")?;
            (
                "https://api.openai.com/v1/chat/completions".to_string(),
                vec![
                    ("authorization".to_string(), format!("Bearer {key}")),
                    ("content-type".to_string(), "application/json".to_string()),
                ],
                json!({
                    "model": default_model("gpt-5"),
                    "messages": messages,
                    "max_completion_tokens": max_tokens,
                }),
            )
        }
        "deepseek" => {
            need_key("DeepSeek")?;
            (
                "https://api.deepseek.com/chat/completions".to_string(),
                vec![
                    ("authorization".to_string(), format!("Bearer {key}")),
                    ("content-type".to_string(), "application/json".to_string()),
                ],
                json!({
                    "model": default_model("deepseek-v4-pro"),
                    "messages": messages,
                    "max_tokens": max_tokens,
                }),
            )
        }
        "llamacpp" => {
            let base = if base.trim().is_empty() {
                "http://localhost:8080".to_string()
            } else {
                base.trim_end_matches('/').to_string()
            };
            let mut headers = vec![("content-type".to_string(), "application/json".to_string())];
            if !key.is_empty() {
                headers.push(("authorization".to_string(), format!("Bearer {key}")));
            }
            (
                format!("{base}/v1/chat/completions"),
                headers,
                json!({
                    "model": default_model("llama-3.2"),
                    "messages": messages,
                }),
            )
        }
        other => {
            return Err(PluginError::Protocol(format!(
                "provider AI sconosciuto: {other} (usa anthropic, openai, gemini, deepseek, ollama, llamacpp)"
            )));
        }
    };
    let headers: Vec<(&str, &str)> = headers_owned
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    let response = oxi_http::post_json(
        &url,
        &headers,
        &request.to_string(),
        std::time::Duration::from_secs(60),
    )
    .map_err(|error| PluginError::Protocol(format!("provider {provider}: {error}")))?;
    let parsed = match provider {
        "anthropic" => parse_anthropic_response(&response.body),
        "gemini" => parse_gemini_response(&response.body),
        _ => parse_ai_response(&response.body),
    };
    match parsed {
        Ok(text) => Ok(json!({ "output": text })),
        Err(error) => {
            let snippet: String = response.body.chars().take(300).collect();
            Err(PluginError::Protocol(format!(
                "{error} (HTTP {}, corpo: {snippet})",
                response.status
            )))
        }
    }
}

fn parse_anthropic_response(body: &str) -> Result<String, PluginError> {
    let value: Value = serde_json::from_str(body)
        .map_err(|error| PluginError::Protocol(format!("JSON Anthropic: {error}")))?;
    if let Some(blocks) = value.get("content").and_then(Value::as_array) {
        let text: String = blocks
            .iter()
            .filter(|block| block.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|block| block.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("");
        if !text.is_empty() {
            return Ok(text);
        }
    }
    if let Some(error) = value.get("error") {
        return Err(PluginError::Protocol(format!(
            "endpoint Anthropic: {error}"
        )));
    }
    Err(PluginError::Protocol(
        "risposta Anthropic senza blocchi di testo".into(),
    ))
}

fn parse_gemini_response(body: &str) -> Result<String, PluginError> {
    let value: Value = serde_json::from_str(body)
        .map_err(|error| PluginError::Protocol(format!("JSON Gemini: {error}")))?;
    if let Some(parts) = value
        .get("candidates")
        .and_then(Value::as_array)
        .and_then(|candidates| candidates.first())
        .and_then(|candidate| candidate.get("content"))
        .and_then(|content| content.get("parts"))
        .and_then(Value::as_array)
    {
        let text: String = parts
            .iter()
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("");
        if !text.is_empty() {
            return Ok(text);
        }
    }
    if let Some(error) = value.get("error") {
        return Err(PluginError::Protocol(format!("endpoint Gemini: {error}")));
    }
    Err(PluginError::Protocol(
        "risposta Gemini senza candidates[0].content.parts".into(),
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
        let prompt_owned;
        let prompt = match param_str(args, "prompt") {
            Some(p) => {
                prompt_owned = p;
                &prompt_owned
            }
            None => text_arg(args)?,
        };
        if prompt.trim().is_empty() {
            return Err(PluginError::Protocol("prompt vuoto".into()));
        }
        let system = param_str(args, "system").or_else(|| {
            args.get("ai_system")
                .and_then(Value::as_str)
                .filter(|v| !v.trim().is_empty())
                .map(str::to_string)
        });
        let arg_str = |name: &str| {
            args.get(name)
                .and_then(Value::as_str)
                .filter(|value| !value.trim().is_empty())
                .map(str::to_string)
        };
        // Provider del pannello AI iniettato dal desktop: stesso store
        // del pannello, builder per-provider. Senza `ai_provider`
        // resta il percorso legacy (endpoint singolo) qui sotto.
        if let Some(provider) = arg_str("ai_provider") {
            return ai_provider_chat(&provider, args, prompt, system.as_deref());
        }
        // Come documentato in docs/plugin-format.md, le variabili
        // d'ambiente hanno precedenza sulle impostazioni iniettate.
        let endpoint = std::env::var("OXIPAD_AI_ENDPOINT")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .or_else(|| arg_str("ai_endpoint"))
            .unwrap_or_else(|| "https://api.openai.com/v1/chat/completions".to_string());
        let key = arg_str("ai_api_key").or_else(|| std::env::var("OXIPAD_AI_KEY").ok());
        let is_local = endpoint.contains("127.0.0.1")
            || endpoint.contains("localhost")
            || endpoint.contains("[::1]");
        if key.is_none() && !is_local && endpoint.contains("openai.com") {
            return Err(PluginError::Protocol(
                "imposta la chiave API nelle impostazioni AI o in OXIPAD_AI_KEY \
                 (per i modelli locali su 127.0.0.1 la chiave non serve)"
                    .into(),
            ));
        }
        let model = std::env::var("OXIPAD_AI_MODEL")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .or_else(|| arg_str("ai_model"))
            .unwrap_or_else(|| "gpt-4o-mini".to_string());
        let full_prompt = match &system {
            Some(system) => format!("{system}\n\n{prompt}"),
            None => prompt.to_string(),
        };
        let request = if endpoint.contains("/api/generate") {
            // Ollama nativo
            json!({
                "model": model,
                "prompt": full_prompt,
                "stream": false
            })
        } else {
            json!({
                "model": model,
                "messages": [{"role": "user", "content": full_prompt}]
            })
        };
        let authorization = key.map(|k| format!("Bearer {k}"));
        let headers: Vec<(&str, &str)> = authorization
            .as_deref()
            .map(|value| ("Authorization", value))
            .into_iter()
            .collect();
        let response = oxi_http::post_json(
            &endpoint,
            &headers,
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
                vec![
                    PluginCommand {
                        id: "query".to_string(),
                        title: "Esegui SELECT sul database".to_string(),
                        description:
                            "SQLite/PostgreSQL/MySQL in sola lettura (connessione salvata o campi del pannello)"
                                .to_string(),
                        takes_selection: true,
                    },
                    PluginCommand {
                        id: "tables".to_string(),
                        title: "Elenca le tabelle".to_string(),
                        description: "Tabelle e viste del database connesso".to_string(),
                        takes_selection: false,
                    },
                    PluginCommand {
                        id: "schema".to_string(),
                        title: "Schema di una tabella".to_string(),
                        description: "Colonne della tabella indicata nel pannello".to_string(),
                        takes_selection: false,
                    },
                ],
                vec![Capability::Fs, Capability::Net],
            )
            .with_panels(vec![panel(
                "db",
                "Database (sola lettura)",
                vec![
                    lbl("Connessione salvata (campo «connection») oppure campi qui sotto; per SQLite basta il percorso. La password non si scrive qui: arriva dal magazzino segreti del desktop. Solo query di lettura."),
                    inp("connection", "Nome connessione salvata (vuoto = campi sotto)"),
                    inp("kind", "Kind: sqlite, postgresql, mysql (vuoto = sqlite)"),
                    inp("host", "Host (PostgreSQL/MySQL)"),
                    inp("port", "Porta (vuota = default del kind)"),
                    inp("dbname", "Nome database (PostgreSQL/MySQL)"),
                    inp("user", "Utente (PostgreSQL/MySQL)"),
                    inp("database", "Percorso SQLite (vuoto = salvato o OXIPAD_DB_PATH)"),
                    inp("sql", "Query SELECT (vuoto = selezione)"),
                    inp("table", "Tabella per lo schema"),
                    btn("query", "Esegui SELECT"),
                    btn("tables", "Elenca le tabelle"),
                    btn("schema", "Schema di una tabella"),
                ],
            )]),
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

/// Argomento top-level iniettato dal desktop (precedenza sui campi
/// pannello) o parametro del pannello: stessa scala di `param_str`.
fn db_arg(args: &Value, injected: &str, field: &str) -> Option<String> {
    args.get(injected)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
        .or_else(|| param_str(args, field))
}

fn db_conn_info(args: &Value) -> Result<(oxi_db::ConnInfo, String), PluginError> {
    let protocol = |a: &str, b: &str| -> String { format!("{a}: {b}") };
    let kind_raw = db_arg(args, "db_kind", "kind").unwrap_or_else(|| "sqlite".to_string());
    let kind = match kind_raw.to_ascii_lowercase().as_str() {
        "sqlite" => oxi_db::Kind::Sqlite,
        "postgresql" | "postgres" => oxi_db::Kind::Postgres,
        "mysql" => oxi_db::Kind::Mysql,
        other => {
            return Err(PluginError::Protocol(protocol(
                "kind non valido",
                &format!("{other} (usa sqlite, postgresql o mysql)"),
            )));
        }
    };
    let mut info = oxi_db::ConnInfo {
        kind,
        ..Default::default()
    };
    info.name = db_arg(args, "db_name", "connection").unwrap_or_default();
    info.sqlite_path = db_arg(args, "db_sqlite_path", "database")
        .or_else(|| std::env::var("OXIPAD_DB_PATH").ok())
        .unwrap_or_default();
    if info.sqlite_path.starts_with("postgres://")
        || info.sqlite_path.starts_with("postgresql://")
        || info.sqlite_path.starts_with("mysql://")
    {
        return Err(PluginError::Protocol(
            "gli URL non sono un campo del pannello: usa una connessione salvata \
             (campo «connection») o i campi kind/host/porta/nome/utente"
                .into(),
        ));
    }
    info.host = db_arg(args, "db_host", "host").unwrap_or_else(|| "localhost".to_string());
    if let Some(port) = db_arg(args, "db_port", "port") {
        info.port = port
            .parse::<u16>()
            .map_err(|_| PluginError::Protocol(format!("porta non valida: {port}")))?;
    }
    info.database = db_arg(args, "db_database", "dbname").unwrap_or_default();
    info.username = db_arg(args, "db_username", "user").unwrap_or_default();
    // La password non arriva mai dai campi del pannello: solo argomento
    // iniettato dal desktop (magazzino segreti) o variabile d'ambiente.
    let password = args
        .get("db_password")
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|v| !v.is_empty())
        .or_else(|| std::env::var("OXIPAD_DB_PASSWORD").ok())
        .unwrap_or_default();
    Ok((info, password))
}

fn db_table_output(headers: Vec<String>, rows: Vec<Vec<String>>) -> Value {
    let mut table_rows = vec![headers];
    table_rows.extend(rows);
    let table = oxi_spreadsheet::Table {
        delimiter: '\t',
        rows: table_rows,
    };
    json!({ "output": table.to_text() })
}

impl BuiltinPlugin for DatabasePlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        if !matches!(command, "query" | "tables" | "schema") {
            return Err(PluginError::Protocol(format!(
                "comando sconosciuto: {command}"
            )));
        }
        let table_name: Option<String> = if command == "schema" {
            let table = param_str(args, "table").ok_or_else(|| {
                PluginError::Protocol(
                    "schema: indica la tabella nel campo «Tabella per lo schema»".into(),
                )
            })?;
            if !table.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return Err(PluginError::Protocol(format!(
                    "schema: nome tabella non valido: {table}"
                )));
            }
            Some(table)
        } else {
            None
        };
        let sql_owned: String = if command == "query" {
            match param_str(args, "sql") {
                Some(s) => s,
                None => text_arg(args)?.to_string(),
            }
        } else {
            String::new()
        };
        let sql = sql_owned.trim();
        if command == "query" && !is_read_only_query(sql) {
            return Err(PluginError::Protocol(
                "sono ammesse solo query SELECT/WITH/PRAGMA/EXPLAIN".into(),
            ));
        }
        let (info, password) = db_conn_info(args)?;
        let (mut db, _cancel) =
            oxi_db::Db::open(&info, &password).map_err(PluginError::Protocol)?;
        match command {
            "tables" => {
                let entries = db.tables().map_err(PluginError::Protocol)?;
                let rows = entries
                    .into_iter()
                    .map(|(name, kind)| vec![kind, name])
                    .collect();
                Ok(db_table_output(
                    vec!["type".to_string(), "name".to_string()],
                    rows,
                ))
            }
            "schema" => {
                let columns = db
                    .columns(table_name.as_deref().unwrap_or_default())
                    .map_err(PluginError::Protocol)?;
                let rows = columns
                    .into_iter()
                    .map(|(name, ty)| vec![name, ty])
                    .collect();
                Ok(db_table_output(
                    vec!["name".to_string(), "type".to_string()],
                    rows,
                ))
            }
            _ => {
                let result = db.query(sql, 1000, 0).map_err(PluginError::Protocol)?;
                let rows: Vec<Vec<String>> = result
                    .rows
                    .into_iter()
                    .map(|row| {
                        row.into_iter()
                            .map(|cell| cell.unwrap_or_default())
                            .collect()
                    })
                    .collect();
                let value = db_table_output(result.headers, rows);
                if result.has_more {
                    let text = value["output"].as_str().unwrap_or_default().to_string();
                    return Ok(json!({
                        "output": format!("{text}\n[… prime 1000 righe: affina la query]")
                    }));
                }
                Ok(value)
            }
        }
    }
}

/// FTP/FTPS/SFTP via `oxi-remote` (lo stesso motore del pannello FTP
/// del desktop): elenco, download, upload e gestione base, con
/// `known_hosts` TOFU per SFTP. SMB resta fuori: nel desktop è un
/// mount del sistema (gio), non una connessione del plugin.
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
                // Titolo fissato dalle fixture upstream (parità menu):
                // il builtin parla FTP/FTPS/SFTP, SMB resta il mount
                // del desktop anche se il titolo storico lo cita.
                "Navigatore FTP/SFTP/SMB",
                vec![
                    PluginCommand {
                        id: "list".to_string(),
                        title: "Elenca directory FTP".to_string(),
                        description: "URL ftp://, ftps:// o sftp:// nella selezione, nel pannello o profilo salvato".to_string(),
                        takes_selection: true,
                    },
                    PluginCommand {
                        id: "get".to_string(),
                        title: "Scarica file FTP".to_string(),
                        description: "Mostra il contenuto del file all'URL".to_string(),
                        takes_selection: true,
                    },
                    PluginCommand {
                        id: "put".to_string(),
                        title: "Carica file FTP".to_string(),
                        description: "Carica il campo contenuto (o la selezione) al percorso remoto".to_string(),
                        takes_selection: true,
                    },
                    PluginCommand {
                        id: "mkdir".to_string(),
                        title: "Crea directory FTP".to_string(),
                        description: "Crea la directory al percorso indicato".to_string(),
                        takes_selection: false,
                    },
                    PluginCommand {
                        id: "rename".to_string(),
                        title: "Rinomina FTP".to_string(),
                        description: "Da percorso a destinazione (campo «target»)".to_string(),
                        takes_selection: false,
                    },
                    PluginCommand {
                        id: "remove".to_string(),
                        title: "Elimina FTP".to_string(),
                        description: "Elimina il file o la directory (nomi con / finale) al percorso".to_string(),
                        takes_selection: false,
                    },
                ],
                vec![Capability::Net],
            )
            .with_panels(vec![panel(
                "ftp",
                "FTP browser",
                vec![
                    lbl("Profilo salvato (campo «profile»: la password arriva dal magazzino segreti del desktop) oppure URL ftp://, ftps:// o sftp:// nella selezione o qui sotto. Path remoto nel campo «path» o nell'URL."),
                    inp("profile", "Profilo salvato (vuoto = URL)"),
                    inp("url", "ftp://, ftps:// o sftp://… (vuoto = selezione)"),
                    inp("path", "Percorso remoto (vuoto = dall'URL)"),
                    inp("content", "Contenuto per «Carica» (vuoto = selezione)"),
                    inp("target", "Destinazione per «Rinomina»"),
                    btn("list", "Elenca directory"),
                    btn("get", "Scarica file"),
                    btn("put", "Carica file"),
                    btn("mkdir", "Crea directory"),
                    btn("rename", "Rinomina"),
                    btn("remove", "Elimina"),
                ],
            )]),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FtpUrl {
    protocol: oxi_remote::Protocol,
    host: String,
    port: u16,
    user: String,
    password: String,
    path: Option<String>,
}

fn parse_ftp_url(input: &str) -> Result<FtpUrl, PluginError> {
    let trimmed = input.trim();
    let (protocol, rest) = if let Some(rest) = trimmed.strip_prefix("ftps://") {
        (oxi_remote::Protocol::Ftps, rest)
    } else if let Some(rest) = trimmed.strip_prefix("sftp://") {
        (oxi_remote::Protocol::Sftp, rest)
    } else if let Some(rest) = trimmed.strip_prefix("ftp://") {
        (oxi_remote::Protocol::Ftp, rest)
    } else {
        return Err(PluginError::Protocol(
            "atteso un URL ftp://, ftps:// o sftp://".into(),
        ));
    };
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
    let default_port = protocol.default_port();
    let (host, port) = match host_port.rsplit_once(':') {
        Some((host, port)) => (
            host.to_string(),
            port.parse::<u16>()
                .map_err(|_| PluginError::Protocol("porta FTP non valida".into()))?,
        ),
        None => (host_port.to_string(), default_port),
    };
    Ok(FtpUrl {
        protocol,
        host,
        port,
        user,
        password,
        path,
    })
}

/// Profilo effettivo: quello iniettato dal desktop (salvato, con
/// password dai segreti) oppure costruito dall'URL esplicito. Per
/// `ftp://` in chiaro l'URL scritto dall'utente è il consenso:
/// `allow_insecure_ftp` viene acceso solo in quel ramo.
fn ftp_target(args: &Value) -> Result<(oxi_remote::Profile, String), PluginError> {
    if let Some(profile) = args.get("ftp_profile").filter(|v| !v.is_null()) {
        let profile: oxi_remote::Profile = serde_json::from_value(profile.clone())
            .map_err(|error| PluginError::Protocol(format!("profilo FTP iniettato: {error}")))?;
        let password = args
            .get("ftp_password")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        return Ok((profile, password));
    }
    let url = match param_str(args, "url") {
        Some(url) => url,
        None => {
            let selected = text_arg(args)?.trim().to_string();
            if selected.is_empty() {
                std::env::var("OXIPAD_FTP_URL")
                    .map_err(|_| PluginError::Protocol("URL FTP mancante".into()))?
            } else {
                selected
            }
        }
    };
    let parsed = parse_ftp_url(&url)?;
    let mut profile = oxi_remote::Profile {
        host: parsed.host.clone(),
        port: parsed.port,
        user: parsed.user.clone(),
        protocol: parsed.protocol,
        // Un URL ftp:// digitato dall'utente è un consenso esplicito
        // al trasporto in chiaro, come il checkbox del pannello.
        allow_insecure_ftp: parsed.protocol == oxi_remote::Protocol::Ftp,
        ..Default::default()
    };
    if let Some(path) = &parsed.path {
        profile.remote_dir = path.clone();
    }
    Ok((profile, parsed.password))
}

fn ftp_known_hosts(args: &Value) -> std::path::PathBuf {
    if let Some(path) = args
        .get("ftp_known_hosts")
        .and_then(Value::as_str)
        .filter(|v| !v.trim().is_empty())
    {
        return std::path::PathBuf::from(path);
    }
    if let Ok(path) = std::env::var("OXIPAD_FTP_KNOWN_HOSTS")
        && !path.trim().is_empty()
    {
        return std::path::PathBuf::from(path);
    }
    std::env::temp_dir().join("oxipad-known_hosts")
}

fn ftp_remote_path(args: &Value, profile: &oxi_remote::Profile) -> String {
    if let Some(path) = param_str(args, "path") {
        return path;
    }
    if profile.remote_dir.is_empty() {
        "/".to_string()
    } else {
        profile.remote_dir.clone()
    }
}

impl BuiltinPlugin for FtpPlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        if !matches!(
            command,
            "list" | "get" | "put" | "mkdir" | "rename" | "remove"
        ) {
            return Err(PluginError::Protocol(format!(
                "comando sconosciuto: {command}"
            )));
        }
        let (profile, password) = ftp_target(args)?;
        let known_hosts = ftp_known_hosts(args);
        let mut connection = oxi_remote::Connection::connect(&profile, &password, &known_hosts)
            .map_err(PluginError::Protocol)?;
        let path = ftp_remote_path(args, &profile);
        let output = match command {
            "list" => {
                let entries = connection.list(&path).map_err(PluginError::Protocol)?;
                if entries.is_empty() {
                    "(directory vuota)".to_string()
                } else {
                    entries
                        .iter()
                        .map(|entry| {
                            if entry.is_dir {
                                format!("{}/", entry.name)
                            } else {
                                entry.name.clone()
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                }
            }
            "get" => {
                if path.ends_with('/') {
                    return Err(PluginError::Protocol(format!(
                        "FTP get: {path} è una directory (usa Elenca)"
                    )));
                }
                let cancel = std::sync::atomic::AtomicBool::new(false);
                let bytes = connection
                    .read(&path, &cancel)
                    .map_err(PluginError::Protocol)?;
                let cap = 2 * 1024 * 1024usize;
                let truncated = bytes.len() > cap;
                let mut text = String::from_utf8_lossy(&bytes[..bytes.len().min(cap)]).into_owned();
                if truncated {
                    text.push_str("\n[file troncato a 2 MiB]");
                }
                text
            }
            "put" => {
                if path.ends_with('/') {
                    return Err(PluginError::Protocol(format!(
                        "FTP put: {path} è una directory: indica il nome file remoto nel campo «path»"
                    )));
                }
                let content = match param_str(args, "content") {
                    Some(content) => content,
                    None => text_arg(args)?.to_string(),
                };
                connection
                    .write(&path, content.as_bytes())
                    .map_err(PluginError::Protocol)?;
                format!("Caricato {path} ({} byte)", content.len())
            }
            "mkdir" => {
                connection.mkdir(&path).map_err(PluginError::Protocol)?;
                format!("Directory creata: {path}")
            }
            "rename" => {
                let target = param_str(args, "target").ok_or_else(|| {
                    PluginError::Protocol(
                        "rename: indica la destinazione nel campo «target»".into(),
                    )
                })?;
                connection
                    .rename(&path, &target)
                    .map_err(PluginError::Protocol)?;
                format!("Rinominato {path} → {target}")
            }
            _ => {
                // remove
                let is_dir = path.ends_with('/');
                let clean = path.trim_end_matches('/').to_string();
                connection
                    .remove(&clean, is_dir)
                    .map_err(PluginError::Protocol)?;
                format!("Eliminato: {clean}")
            }
        };
        connection.close();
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
                    command("html_to_plain", "HTML → testo"),
                    command("plain_to_html", "Testo → HTML"),
                    command("rtf_to_plain", "RTF → testo"),
                ],
                vec![],
            )
            .with_panels(vec![panel(
                "rich",
                "Rich text",
                vec![
                    lbl("Conversioni sulla selezione (o sul documento)."),
                    btn("to_html", "Markdown → HTML"),
                    btn("to_plain", "Markdown → testo"),
                    btn("html_to_plain", "HTML → testo"),
                    btn("plain_to_html", "Testo → HTML"),
                    btn("rtf_to_plain", "RTF → testo"),
                ],
            )]),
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

fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            other => out.push(other),
        }
    }
    out
}

fn html_to_plain_text(html: &str) -> String {
    // Tag di blocco → a-capo; <br> → a-capo; poi via gli altri tag,
    // entità decodificate, righe vuote multiple collassate.
    let mut spaced = String::with_capacity(html.len());
    let lower = html.to_ascii_lowercase();
    let mut rest = html;
    let mut lower_rest = lower.as_str();
    loop {
        let Some(open) = rest.find('<') else {
            spaced.push_str(rest);
            break;
        };
        spaced.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('>') else {
            break;
        };
        let tag = lower_rest[open..open + close]
            .trim_start_matches('<')
            .trim();
        if tag == "br"
            || tag.starts_with("br ")
            || tag.starts_with('p')
            || tag.starts_with("div")
            || tag.starts_with("li")
            || tag.starts_with("tr")
            || tag.starts_with('h')
            || tag.starts_with("blockquote")
        {
            spaced.push('\n');
        }
        rest = &rest[open + close + 1..];
        lower_rest = &lower_rest[open + close + 1..];
    }
    let decoded = decode_entities(&spaced);
    // Collassa 3+ newline consecutive in una riga vuota singola.
    let mut collapsed_text = decoded;
    loop {
        let next = collapsed_text.replace("\n\n\n", "\n\n");
        if next == collapsed_text {
            break;
        }
        collapsed_text = next;
    }
    collapsed_text
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

fn plain_to_html_text(text: &str) -> String {
    let mut out = String::new();
    for paragraph in text.split("\n\n") {
        let body = escape_html(paragraph.trim_end());
        if body.is_empty() {
            continue;
        }
        out.push_str("<p>");
        out.push_str(&body.replace('\n', "<br>\n"));
        out.push_str("</p>\n");
    }
    out
}

fn rtf_to_plain_text(rtf: &str) -> String {
    // Parser RTF minimale: gruppi ignorati (fonttbl/colortbl/info/
    // stylesheet/dest), control word \par → newline, \tab → tab,
    // \'xx → byte Latin-1. Non è un renderer: estrae il testo.
    let bytes = rtf.as_bytes();
    let mut out: Vec<char> = Vec::new();
    let mut i = 0;
    let mut skip_depth: Option<usize> = None;
    let mut depth = 0usize;
    // Pila: (era skip quando il gruppo è entrato)
    let mut frames: Vec<bool> = Vec::new();
    while i < bytes.len() {
        let b = bytes[i];
        match b {
            b'{' => {
                depth += 1;
                frames.push(skip_depth.is_some());
                i += 1;
                // Destinazione ignorata subito dopo l'apertura.
                if bytes.get(i) == Some(&b'\\') {
                    let mut j = i + 1;
                    let word_start = j;
                    while j < bytes.len() && bytes[j].is_ascii_alphabetic() {
                        j += 1;
                    }
                    let word = &rtf[word_start..j];
                    if matches!(
                        word,
                        "fonttbl"
                            | "colortbl"
                            | "stylesheet"
                            | "info"
                            | "pict"
                            | "object"
                            | "header"
                            | "footer"
                            | "footnote"
                            | "annotation"
                            | "themedata"
                            | "colorschememapping"
                            | "datastore"
                            | "generator"
                            | "latentstyles"
                            | "listtable"
                            | "listoverridetable"
                            | "revtbl"
                            | "rsidtbl"
                    ) {
                        skip_depth = Some(depth);
                    }
                }
            }
            b'}' => {
                let _ = frames.pop();
                if skip_depth == Some(depth) {
                    skip_depth = None;
                }
                depth = depth.saturating_sub(1);
                i += 1;
            }
            b'\\' => {
                let next = bytes.get(i + 1).copied();
                if next == Some(b'\'') {
                    if skip_depth.is_none()
                        && i + 3 < bytes.len()
                        && let Ok(byte) = u8::from_str_radix(&rtf[i + 2..i + 4], 16)
                    {
                        out.push(byte as char);
                    }
                    i += 4;
                } else if next.is_some_and(|c| c.is_ascii_alphabetic()) {
                    let mut j = i + 1;
                    while j < bytes.len() && bytes[j].is_ascii_alphabetic() {
                        j += 1;
                    }
                    let word = &rtf[i + 1..j];
                    // Parametro numerico eventuale.
                    let mut k = j;
                    if bytes.get(k) == Some(&b'-') {
                        k += 1;
                    }
                    while k < bytes.len() && bytes[k].is_ascii_digit() {
                        k += 1;
                    }
                    if bytes.get(k) == Some(&b' ') {
                        k += 1;
                    }
                    if skip_depth.is_none() {
                        match word {
                            "par" | "line" => out.push('\n'),
                            "tab" => out.push('\t'),
                            // \uN (UTF-16 con fallback): salta il
                            // carattere di fallback che segue.
                            "u" if bytes.get(k) == Some(&b'?') => {
                                k += 1;
                            }
                            _ => {}
                        }
                    }
                    i = k;
                } else if next.is_some_and(|c| !c.is_ascii_alphanumeric()) {
                    if skip_depth.is_none() {
                        match next {
                            Some(b'\\') => out.push('\\'),
                            Some(b'{') => out.push('{'),
                            Some(b'}') => out.push('}'),
                            Some(b'~') => out.push('\u{00a0}'),
                            Some(b'-') => out.push('\u{00ad}'),
                            _ => {}
                        }
                    }
                    i += 2;
                } else {
                    i += 1;
                }
            }
            b'\r' | b'\n' => {
                i += 1;
            }
            _ => {
                if skip_depth.is_none() {
                    // Apri UTF-8 multibyte a partire dal sorgente.
                    let ch_len = utf8_len(b);
                    let end = (i + ch_len).min(bytes.len());
                    out.extend(String::from_utf8_lossy(&bytes[i..end]).chars());
                    i = end;
                } else {
                    i += 1;
                }
            }
        }
    }
    let _ = skip_depth;
    out.into_iter()
        .collect::<String>()
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

fn utf8_len(first: u8) -> usize {
    if first < 0x80 {
        1
    } else if first >> 5 == 0b110 {
        2
    } else if first >> 4 == 0b1110 {
        3
    } else if first >> 3 == 0b11110 {
        4
    } else {
        1
    }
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
            "html_to_plain" => Ok(json!({ "output": html_to_plain_text(text) })),
            "plain_to_html" => Ok(json!({ "replacement": plain_to_html_text(text) })),
            "rtf_to_plain" => Ok(json!({ "output": rtf_to_plain_text(text) })),
            other => Err(PluginError::Protocol(format!(
                "comando sconosciuto: {other}"
            ))),
        }
    }
}

/// Ricerca avanzata: ricerca nel documento (TEXT/REGEXP/LIKE),
/// come il plugin omonimo della 2.3.0. Opera sul testo ricevuto
/// (selezione o documento, deciso dal desktop).
pub struct SearchPlugin {
    manifest: Manifest,
}

impl Default for SearchPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl SearchPlugin {
    pub fn new() -> Self {
        let command = |id: &str, title: &str| PluginCommand {
            id: id.to_string(),
            title: title.to_string(),
            description: String::new(),
            takes_selection: true,
        };
        Self {
            manifest: Manifest::builtin(
                "oxipad.search",
                "Ricerca avanzata",
                vec![
                    command("find", "Trova nel documento"),
                    command("replace", "Sostituisci nel documento"),
                ],
                vec![],
            )
            .with_panels(vec![panel(
                "search",
                "Ricerca avanzata",
                vec![
                    lbl("Modalità: text (default), regexp, like (% = qualunque sequenza, _ = un carattere). La sostituzione REGEXP accetta $1, $2…"),
                    inp("query", "Testo da cercare"),
                    inp("replacement", "Testo di sostituzione"),
                    inp("mode", "Modalità: text|regexp|like"),
                    chk("case", "Distingui maiuscole/minuscole", false),
                    btn("find", "Trova"),
                    btn("replace", "Sostituisci"),
                ],
            )]),
        }
    }
}

fn search_mode(args: &Value) -> Result<String, PluginError> {
    let mode = param_str(args, "mode")
        .unwrap_or_else(|| "text".to_string())
        .to_ascii_lowercase();
    match mode.as_str() {
        "text" | "regexp" | "regex" | "like" => Ok(if mode == "regex" {
            "regexp".into()
        } else {
            mode
        }),
        other => Err(PluginError::Protocol(format!(
            "modalità sconosciuta: {other} (text|regexp|like)"
        ))),
    }
}

fn like_to_regex(pattern: &str, case_sensitive: bool) -> String {
    let mut out = String::new();
    if !case_sensitive {
        out.push_str("(?i)");
    }
    for ch in pattern.chars() {
        match ch {
            '%' => out.push_str(".*"),
            '_' => out.push('.'),
            other => out.push_str(&regex::escape(&other.to_string())),
        }
    }
    out
}

fn search_regex(
    query: &str,
    mode: &str,
    case_sensitive: bool,
) -> Result<regex::Regex, PluginError> {
    let pattern = match mode {
        "regexp" => {
            if case_sensitive {
                query.to_string()
            } else {
                format!("(?i){query}")
            }
        }
        "like" => like_to_regex(query, case_sensitive),
        _ => {
            let escaped = regex::escape(query);
            if case_sensitive {
                escaped
            } else {
                format!("(?i){escaped}")
            }
        }
    };
    regex::Regex::new(&pattern)
        .map_err(|error| PluginError::Protocol(format!("espressione non valida: {error}")))
}

fn line_of(text: &str, byte_offset: usize) -> usize {
    text[..byte_offset.min(text.len())].matches('\n').count() + 1
}

impl BuiltinPlugin for SearchPlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        let doc = text_arg(args)?.to_string();
        let query = param_str(args, "query")
            .or_else(|| {
                args.get("query")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_else(|| doc.clone());
        if query.is_empty() {
            return Err(PluginError::Protocol("query vuota".into()));
        }
        let mode = search_mode(args)?;
        let case_sensitive = param_bool(args, "case", false);
        match command {
            "find" => {
                let re = search_regex(&query, &mode, case_sensitive)?;
                let mut out = String::new();
                let mut count = 0usize;
                for m in re.find_iter(&doc) {
                    count += 1;
                    if count > 200 {
                        out.push_str("… (troncato a 200 occorrenze)\n");
                        break;
                    }
                    let line_text = doc.lines().nth(line_of(&doc, m.start()) - 1).unwrap_or("");
                    out.push_str(&format!(
                        "riga {}: {}\n",
                        line_of(&doc, m.start()),
                        line_text.trim()
                    ));
                }
                if count == 0 {
                    out = "Nessuna occorrenza".to_string();
                } else {
                    out.push_str(&format!("\n{count} occorrenze"));
                }
                Ok(json!({ "output": out }))
            }
            "replace" => {
                let replacement = param_string_raw(args, "replacement").ok_or_else(|| {
                    PluginError::Protocol(
                        "testo di sostituzione mancante: indicalo nel pannello Ricerca avanzata"
                            .into(),
                    )
                })?;
                let re = search_regex(&query, &mode, case_sensitive)?;
                let replaced = if mode == "regexp" {
                    re.replace_all(&doc, replacement.as_str()).into_owned()
                } else {
                    // text/like: la sostituzione è letterale.
                    re.replace_all(&doc, regex::NoExpand(&replacement))
                        .into_owned()
                };
                let count = re.find_iter(&doc).count();
                if count == 0 {
                    return Err(PluginError::Protocol(format!(
                        "nessuna occorrenza di «{query}»: nulla da sostituire"
                    )));
                }
                Ok(json!({ "replacement": replaced, "output_replaced": count }))
            }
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
                Box::new(SearchPlugin::new()),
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
        assert_eq!(anonymous.protocol, oxi_remote::Protocol::Ftp);
        let secure = parse_ftp_url("ftps://example.org/pub").unwrap();
        assert_eq!(secure.protocol, oxi_remote::Protocol::Ftps);
        assert_eq!(secure.port, 21);
        let sftp = parse_ftp_url("sftp://example.org/").unwrap();
        assert_eq!(sftp.protocol, oxi_remote::Protocol::Sftp);
        assert_eq!(sftp.port, 22);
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
        assert_eq!(plugin.manifest().commands.len(), 9);
    }

    #[test]
    fn rest_converts_between_curl_and_http() {
        // Conversioni delegate a oxi-rest (stesso motore del pannello).
        let plugin = RestPlugin::new();
        let http = plugin
            .call(
                "curl_to_http",
                &json!({"text": "curl -X POST 'https://example.org/api' -H 'Content-Type: application/json' -d '{\"a\":1}'"}),
            )
            .unwrap()["output"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(http.contains("POST https://example.org/api\n"), "{http}");
        assert!(http.contains("Content-Type: application/json"), "{http}");
        assert!(http.contains("{\"a\":1}"), "{http}");
        let curl = plugin.call("http_to_curl", &json!({"text": http})).unwrap()["output"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(
            curl.starts_with("curl -X POST 'https://example.org/api'"),
            "{curl}"
        );
        assert!(
            curl.contains("-H 'Content-Type: application/json'"),
            "{curl}"
        );
        assert!(
            plugin
                .call("curl_to_http", &json!({"text": "wget https://example.org"}))
                .is_err()
        );
        assert!(
            plugin
                .call("http_to_curl", &json!({"text": "non una richiesta"}))
                .is_err()
        );
    }

    #[test]
    fn duckduckgo_results_are_extracted() {
        let body = r#"<a class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.org">Esempio &amp; Co</a><a class="result__snippet">snip</a>"#;
        let out = parse_duckduckgo(body);
        assert!(out.contains("Esempio & Co"), "{out}");
        assert!(out.contains("snip"));
    }

    #[test]
    fn languagetool_masks_latex_preserving_offsets() {
        let text = "\\section{Errori} testoo\n% commento\n$formula_x$ fine";
        let masked = mask_languagetool_text(text);
        assert_eq!(masked.chars().count(), text.chars().count());
        assert!(masked.contains("testoo"), "{masked}");
        assert!(!masked.contains("section"), "{masked}");
        assert!(!masked.contains("commento"), "{masked}");
        assert!(!masked.contains("formula_x"), "{masked}");
    }

    #[test]
    fn encrypt_supports_chacha20_explicitly() {
        let plugin = EncryptPlugin::new();
        let encrypted = plugin
            .call(
                "encrypt",
                &json!({"text": "segreto", "password": "pw", "algorithm": "chacha20"}),
            )
            .unwrap();
        let envelope = encrypted["replacement"].as_str().unwrap();
        assert!(envelope.contains("C20P"), "{envelope}");
        let plain = plugin
            .call("decrypt", &json!({"text": envelope, "password": "pw"}))
            .unwrap();
        assert_eq!(plain, json!({"replacement": "segreto"}));
        assert!(
            plugin
                .call(
                    "encrypt",
                    &json!({"text": "x", "password": "pw", "algorithm": "rot13"})
                )
                .is_err()
        );
    }

    #[test]
    fn search_find_and_replace_modes() {
        let plugin = SearchPlugin::new();
        let doc = "foo bar Foo\nfoobar\n";
        let found = plugin
            .call(
                "find",
                &json!({"text": doc, "params": {"inputs": {"query": "foo", "mode": "text"}, "checks": {"case": false}}}),
            )
            .unwrap();
        assert!(
            found["output"].as_str().unwrap().contains("3 occorrenze"),
            "{found}"
        );
        let replaced = plugin
            .call(
                "replace",
                &json!({"text": doc, "query": "f(o+)", "replacement": "[$1]", "params": {"inputs": {"mode": "regexp"}}}),
            )
            .unwrap();
        assert!(
            replaced["replacement"].as_str().unwrap().contains("[oo]"),
            "{replaced}"
        );
        let like = plugin
            .call(
                "replace",
                &json!({"text": doc, "query": "f%bar", "replacement": "X", "params": {"inputs": {"mode": "like"}}}),
            )
            .unwrap();
        assert_eq!(like["replacement"].as_str().unwrap(), "X Foo\nX\n");
        // Senza replacement: errore spiegato, mai no-op silenzioso.
        assert!(plugin.call("replace", &json!({"text": doc})).is_err());
    }

    #[test]
    fn richtext_html_and_rtf_conversions() {
        let plugin = RichTextPlugin::new();
        let html = plugin
            .call(
                "html_to_plain",
                &json!({"text": "<p>Ciao <b>mondo</b></p><p>Seconda</p>"}),
            )
            .unwrap();
        let plain = html["output"].as_str().unwrap();
        assert!(plain.contains("Ciao mondo"), "{plain}");
        assert!(plain.contains("Seconda"));
        let made = plugin
            .call("plain_to_html", &json!({"text": "a < b\n\nsecondo"}))
            .unwrap();
        assert!(
            made["replacement"]
                .as_str()
                .unwrap()
                .contains("<p>a &lt; b</p>")
        );
        let rtf = r"{\rtf1\ansi {\fonttbl {\f0 Arial;}} Ciao \par \'e8 andato\par}";
        let out = plugin.call("rtf_to_plain", &json!({"text": rtf})).unwrap();
        let text = out["output"].as_str().unwrap();
        assert!(text.contains("Ciao"), "{text}");
        assert!(text.contains("è andato"), "{text}");
        assert!(!text.contains("fonttbl"), "{text}");
    }

    #[test]
    fn spreadsheet_markdown_and_json() {
        let plugin = SpreadsheetPlugin::new();
        let md = plugin
            .call("to_markdown", &json!({"text": "nome;valore\nx;1\n"}))
            .unwrap();
        assert!(
            md["output"].as_str().unwrap().contains("| nome | valore |"),
            "{md}"
        );
        let js = plugin
            .call("to_json", &json!({"text": "nome;valore\nx;1\n"}))
            .unwrap();
        assert!(
            js["output"].as_str().unwrap().contains("\"nome\": \"x\""),
            "{js}"
        );
    }

    #[test]
    fn database_schema_rejects_non_sqlite_and_bad_table() {
        let plugin = DatabasePlugin::new();
        // Gli URL nel campo percorso non sono più un vicolo cieco
        // silenzioso: errore che rimanda a connessione salvata/campi.
        let err = plugin
            .call(
                "query",
                &json!({"text": "select 1", "database": "postgres://u@h/db"}),
            )
            .expect_err("URL nel campo percorso deve essere rifiutato");
        assert!(err.to_string().contains("connessione salvata"), "{err}");
        // PostgreSQL senza server raggiungibile: errore di connessione,
        // non un output finto.
        assert!(
            plugin
                .call(
                    "query",
                    &json!({
                        "text": "select 1",
                        "params": {"inputs": {"kind": "postgresql", "host": "127.0.0.1", "port": "1", "dbname": "x", "user": "u"}}
                    })
                )
                .is_err()
        );
        assert!(
            plugin
                .call(
                    "schema",
                    &json!({"database": ":memory:", "params": {"inputs": {"table": "x;drop"}}})
                )
                .is_err()
        );
    }

    #[test]
    fn ai_provider_responses_are_extracted() {
        let anthropic = r#"{"content":[{"type":"thinking","thinking":"segreto"},{"type":"text","text":"risposta "},{"type":"text","text":"finale"}],"stop_reason":"end_turn"}"#;
        assert_eq!(
            parse_anthropic_response(anthropic).unwrap(),
            "risposta finale"
        );
        let gemini = r#"{"candidates":[{"content":{"parts":[{"text":"parte "},{"text":"due"}]}}]}"#;
        assert_eq!(parse_gemini_response(gemini).unwrap(), "parte due");
        assert!(parse_anthropic_response(r#"{"error":{"message":"boom"}}"#).is_err());
        assert!(parse_gemini_response(r#"{"error":{"message":"boom"}}"#).is_err());
    }

    #[test]
    fn ai_provider_without_key_is_a_clear_error() {
        let plugin = AiPlugin::new();
        let err = plugin
            .call(
                "chat",
                &json!({"text": "ciao", "ai_provider": "anthropic", "ai_api_key": ""}),
            )
            .expect_err("senza chiave deve rifiutare prima della rete");
        assert!(err.to_string().contains("chiave API mancante"), "{err}");
        let err = plugin
            .call(
                "chat",
                &json!({"text": "ciao", "ai_provider": "sconosciuto"}),
            )
            .expect_err("provider ignoto deve rifiutare");
        assert!(err.to_string().contains("sconosciuto"), "{err}");
    }

    #[test]
    fn ai_unreachable_is_a_clear_error_not_output() {
        let plugin = AiPlugin::new();
        let result = plugin.call(
            "chat",
            &json!({"text": "ciao", "ai_endpoint": "http://127.0.0.1:9/v1/chat/completions", "ai_api_key": "test"}),
        );
        assert!(result.is_err(), "{result:?}");
    }

    #[test]
    fn every_builtin_has_a_panel_with_working_buttons() {
        let registry = BuiltinRegistry::new();
        for plugin in registry.plugins() {
            let manifest = plugin.manifest();
            assert!(
                !manifest.panels.is_empty(),
                "{} senza pannello",
                manifest.id
            );
            assert!(
                manifest.validate().is_ok(),
                "{}: manifest non valido: {:?}",
                manifest.id,
                manifest.validate()
            );
            // Ogni comando è raggiungibile da almeno un bottone.
            let buttoned: Vec<&str> = manifest
                .panels
                .iter()
                .flat_map(|p| p.widgets.iter())
                .filter_map(|w| match w {
                    PanelWidget::Button { command, .. } => Some(command.as_str()),
                    _ => None,
                })
                .collect();
            for command in &manifest.commands {
                assert!(
                    buttoned.contains(&command.id.as_str()),
                    "{}: comando {} senza bottone nel pannello",
                    manifest.id,
                    command.id
                );
            }
        }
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
        assert!(registry.find("oxipad.search").is_some());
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
