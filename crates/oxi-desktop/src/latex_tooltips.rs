//! Tooltip dei comandi LaTeX al passaggio del mouse.
//!
//! I contenuti base sono la tabella dell'upstream (`editor/latex_tooltips.py`,
//! 339 comandi), estratta in `fixtures/ui/npq_latex_tooltips.json` da
//! `tools/npq_latex_tooltips.py`: firma, descrizione, pacchetto ed esempio.
//! La fixture viene arricchita con opzioni ed esempi più completi per i
//! comandi/ambienti più usati e con i dati CWL (`fixtures/cwl/*.cwl`) per
//! coprire tutti i comandi e gli ambienti noti. Le definizioni locali del
//! documento (`\newcommand`, `\NewDocumentCommand`, `\newenvironment`,
//! `\newtcolorbox`, `\newtheorem`…) vengono lette dinamicamente.

use std::collections::HashMap;
use std::sync::OnceLock;

const FIXTURE: &str = include_str!("../../../fixtures/ui/npq_latex_tooltips.json");

/// Documentazione di una singola opzione (chiave-valore o parametro).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, Default)]
pub struct OptionDoc {
    pub name: String,
    #[serde(default)]
    pub arg: String,
    #[serde(default)]
    pub description: String,
}

/// Documentazione di un comando.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, Default)]
pub struct Entry {
    pub signature: String,
    pub description: String,
    pub package: String,
    pub example: String,
    /// Firme alternative (es. `\includegraphics*`).
    #[serde(default)]
    pub variants: Vec<String>,
    /// Opzioni principali o note dai CWL.
    #[serde(default)]
    pub options: Vec<OptionDoc>,
    /// Provenienza per le definizioni locali (es. `OBSSv2.tex:365`).
    #[serde(default)]
    pub source: String,
}

/// Definizioni personalizzate trovate nel documento corrente.
#[derive(Debug, Clone, Default)]
pub struct CustomDefinitions {
    commands: HashMap<String, Entry>,
    environments: HashMap<String, Entry>,
}

#[cfg(test)]
impl CustomDefinitions {
    #[must_use]
    pub fn command(&self, name: &str) -> Option<&Entry> {
        self.commands.get(name)
    }

    #[must_use]
    pub fn environment(&self, name: &str) -> Option<&Entry> {
        self.environments.get(name)
    }
}

fn docs() -> &'static HashMap<String, Entry> {
    static DOCS: OnceLock<HashMap<String, Entry>> = OnceLock::new();
    DOCS.get_or_init(|| serde_json::from_str(FIXTURE).unwrap_or_default())
}

/// Documentazione del comando (senza barra), se esiste.
#[must_use]
pub fn lookup(command: &str) -> Option<&'static Entry> {
    docs().get(command)
}

fn is_name(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'@'
}

/// Intervallo (byte) del nome del comando LaTeX sotto `offset`, senza la
/// barra rovesciata. Una doppia barra (`\\`, a capo) non è un comando.
fn command_span_at(text: &str, offset: usize) -> Option<(usize, usize)> {
    let offset = offset.min(text.len());
    if !text.is_char_boundary(offset) {
        return None;
    }
    let bytes = text.as_bytes();
    if bytes.get(offset) == Some(&b'\\') {
        let mut end = offset + 1;
        while end < bytes.len() && is_name(bytes[end]) {
            end += 1;
        }
        if end == offset + 1 {
            return None;
        }
        return Some((offset + 1, end));
    }
    let mut start = offset;
    while start > 0 && is_name(bytes[start - 1]) {
        start -= 1;
    }
    if start == 0 || bytes[start - 1] != b'\\' {
        return None;
    }
    let mut end = offset;
    while end < bytes.len() && is_name(bytes[end]) {
        end += 1;
    }
    if end == start {
        return None;
    }
    Some((start, end))
}

/// Nome del comando LaTeX sotto `offset` (byte), senza la barra.
///
/// Accetta il puntatore sia sul nome sia sulla barra rovesciata; una
/// doppia barra (`\\`, a capo) non è un comando.
#[cfg(test)]
#[must_use]
pub fn command_at(text: &str, offset: usize) -> Option<String> {
    let (start, end) = command_span_at(text, offset)?;
    Some(text[start..end].to_string())
}

fn is_env_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'*' | b'@' | b'-' | b'_')
}

/// Nome di `{ambiente}` subito dopo `\begin`/`\end`, se presente e valido.
fn env_after(text: &str, mut pos: usize) -> Option<&str> {
    let bytes = text.as_bytes();
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    if bytes.get(pos) != Some(&b'{') {
        return None;
    }
    let close = text[pos + 1..].find('}')? + pos + 1;
    let name = text[pos + 1..close].trim();
    if name.is_empty() || name.chars().any(char::is_whitespace) {
        return None;
    }
    Some(name)
}

/// Ambiente il cui `{nome}` contiene `offset`, se immediatamente dopo
/// `\begin` o `\end`. Restituisce il nome e il comando (`begin`/`end`).
fn env_name_at(text: &str, offset: usize) -> Option<(&str, &'static str)> {
    if !text.is_char_boundary(offset) {
        return None;
    }
    let bytes = text.as_bytes();
    let mut start = offset;
    while start > 0 && is_env_char(bytes[start - 1]) {
        start -= 1;
    }
    let mut end = offset;
    while end < bytes.len() && is_env_char(bytes[end]) {
        end += 1;
    }
    if end == start {
        return None;
    }
    let name = &text[start..end];
    let before = text[..start].trim_end();
    let brace = before.strip_suffix('{')?;
    let before_brace = brace.trim_end();
    let kind = if before_brace.ends_with("\\begin") {
        "begin"
    } else if before_brace.ends_with("\\end") {
        "end"
    } else {
        return None;
    };
    Some((name, kind))
}

/// Documentazione da mostrare per il puntatore a `offset` (byte): un
/// comando con la sua voce, oppure l'ambiente specifico quando si punta
/// `\begin{env}`, `\end{env}` o il nome dell'ambiente tra le graffe.
/// L'etichetta restituita è quella mostrata nel piè del tooltip
/// (es. «begin{tabularx}»).
#[cfg(test)]
#[must_use]
pub fn entry_at(text: &str, offset: usize) -> Option<(String, &'static Entry)> {
    if let Some((start, end)) = command_span_at(text, offset) {
        let command = &text[start..end];
        if (command == "begin" || command == "end")
            && let Some(env) = env_after(text, end)
            && let Some(entry) = lookup(env)
        {
            return Some((format!("{command}{{{env}}}"), entry));
        }
        return lookup(command).map(|entry| (command.to_string(), entry));
    }
    let (env, kind) = env_name_at(text, offset)?;
    if let Some(entry) = lookup(env) {
        return Some((format!("{kind}{{{env}}}"), entry));
    }
    lookup(kind).map(|entry| (kind.to_string(), entry))
}

/// Risolve la voce sotto il puntatore includendo le definizioni locali e,
/// se il puntatore è dentro un gruppo di opzioni (`\cmd[...]`), restituisce
/// anche la chiave d'opzione attiva.
#[must_use]
pub fn entry_at_with_custom(
    text: &str,
    offset: usize,
    custom: &CustomDefinitions,
) -> Option<(String, Entry, Option<String>)> {
    if let Some((start, end)) = command_span_at(text, offset) {
        let command = &text[start..end];
        if command == "begin" || command == "end" {
            if let Some(env) = env_after(text, end) {
                if let Some(entry) = custom.environments.get(env) {
                    return Some((format!("{command}{{{env}}}"), entry.clone(), None));
                }
                if let Some(entry) = lookup(env) {
                    return Some((format!("{command}{{{env}}}"), entry.clone(), None));
                }
            }
        } else {
            if let Some(entry) = custom.commands.get(command) {
                return Some((command.to_string(), entry.clone(), None));
            }
            if let Some(entry) = lookup(command) {
                return Some((command.to_string(), entry.clone(), None));
            }
        }
        return lookup(command).map(|entry| (command.to_string(), entry.clone(), None));
    }
    if let Some((env, kind)) = env_name_at(text, offset) {
        if let Some(entry) = custom.environments.get(env) {
            return Some((format!("{kind}{{{env}}}"), entry.clone(), None));
        }
        if let Some(entry) = lookup(env) {
            return Some((format!("{kind}{{{env}}}"), entry.clone(), None));
        }
        return lookup(kind).map(|entry| (kind.to_string(), entry.clone(), None));
    }
    option_hover(text, offset, custom)
}

fn is_escaped_bytes(bytes: &[u8], pos: usize) -> bool {
    let mut backslashes = 0usize;
    let mut cursor = pos;
    while cursor > 0 && bytes[cursor - 1] == b'\\' {
        backslashes += 1;
        cursor -= 1;
    }
    backslashes % 2 == 1
}

/// Trova la `[` non chiusa che contiene `offset` (al massimo 8 KiB indietro).
fn option_bracket_before(text: &str, offset: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let offset = offset.min(bytes.len());
    if !text.is_char_boundary(offset) {
        return None;
    }
    let floor = offset.saturating_sub(8 * 1024);
    let mut depth = 0usize;
    let mut brace_depth = 0usize;
    let mut cursor = offset;
    while cursor > floor {
        cursor -= 1;
        let byte = bytes[cursor];
        match byte {
            b'}' => brace_depth += 1,
            b'{' => brace_depth = brace_depth.saturating_sub(1),
            b']' if brace_depth == 0 && !is_escaped_bytes(bytes, cursor) => depth += 1,
            b'[' if brace_depth == 0 && !is_escaped_bytes(bytes, cursor) => {
                if depth == 0 {
                    return Some(cursor);
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    None
}

/// Comando (o ambiente `\begin{...}`) che precede `[`.
fn command_before_option_bracket(text: &str, bracket: usize) -> Option<(String, bool)> {
    let bytes = text.as_bytes();
    let mut end = bracket;
    while end > 0 && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    if end > 0 && bytes[end - 1] == b'*' {
        end -= 1;
    }
    if end == 0 {
        return None;
    }
    // `\begin{ambiente}[...]`
    if bytes[end - 1] == b'}' {
        let open = text[..end - 1].rfind('{')?;
        let env = text[open + 1..end - 1].trim();
        let before = text[..open].trim_end();
        if !env.is_empty()
            && env.bytes().all(is_env_char)
            && (before.ends_with("\\begin") || before.ends_with("\\end"))
        {
            return Some((env.to_string(), true));
        }
    }
    let mut start = end;
    while start > 0 && is_name(bytes[start - 1]) {
        start -= 1;
    }
    if start == end || start == 0 || bytes[start - 1] != b'\\' {
        return None;
    }
    if is_escaped_bytes(bytes, start - 1) {
        return None;
    }
    Some((text[start..end].to_string(), false))
}

fn active_option_key(text: &str, bracket: usize, offset: usize) -> Option<String> {
    let bytes = text.as_bytes();
    let offset = offset.min(bytes.len());
    if offset <= bracket + 1 || !text.is_char_boundary(offset) {
        return None;
    }
    // Inizio dell'opzione corrente: dopo la virgola che precede il puntatore
    // (o subito dopo `[`).
    let mut start = bracket + 1;
    let mut cursor = offset;
    while cursor > bracket + 1 {
        cursor -= 1;
        if bytes[cursor] == b',' {
            start = cursor + 1;
            break;
        }
    }
    // Fine dell'opzione corrente: prossima virgola o `]` fuori dalle graffe.
    let mut end = offset;
    let mut brace_depth = 0usize;
    while end < bytes.len() {
        let byte = bytes[end];
        match byte {
            b'{' => brace_depth += 1,
            b'}' => brace_depth = brace_depth.saturating_sub(1),
            b',' if brace_depth == 0 => break,
            b']' if brace_depth == 0 => break,
            b'\n' if brace_depth == 0 => {
                // Le opzioni possono andare a capo: si prosegue finché
                // non si trova la chiusura del gruppo.
            }
            _ => {}
        }
        end += 1;
    }
    let segment = text[start..end].trim();
    if segment.is_empty() {
        return None;
    }
    let key = segment.split('=').next().unwrap_or(segment).trim();
    if key.is_empty()
        || !key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'*'))
    {
        return None;
    }
    Some(key.to_string())
}

fn option_hover(
    text: &str,
    offset: usize,
    custom: &CustomDefinitions,
) -> Option<(String, Entry, Option<String>)> {
    let bracket = option_bracket_before(text, offset)?;
    let (name, is_env) = command_before_option_bracket(text, bracket)?;
    let (label, entry) = if is_env {
        let entry = custom
            .environments
            .get(&name)
            .or_else(|| lookup(&name))?
            .clone();
        (format!("begin{{{name}}}"), entry)
    } else {
        let entry = custom
            .commands
            .get(&name)
            .or_else(|| lookup(&name))?
            .clone();
        (name, entry)
    };
    if entry.options.is_empty() {
        return None;
    }
    let active = active_option_key(text, bracket, offset);
    Some((label, entry, active))
}

// ---------------------------------------------------------------------------
// Definizioni personalizzate del documento
// ---------------------------------------------------------------------------

fn skip_space(bytes: &[u8], mut pos: usize) -> usize {
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    pos
}

/// Apre un gruppo `{...}`/`[...]` a `start`: `(contenuto_inizio,
/// contenuto_fine, dopo_la_chiusura)` in byte.
fn group_content(text: &str, start: usize, open: u8) -> Option<(usize, usize, usize)> {
    let bytes = text.as_bytes();
    if bytes.get(start) != Some(&open) {
        return None;
    }
    let close = if open == b'{' { b'}' } else { b']' };
    let mut depth = 1usize;
    let mut index = start + 1;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\\' {
            index = (index + 2).min(bytes.len());
            continue;
        }
        if byte == open {
            depth += 1;
        } else if byte == close {
            depth -= 1;
            if depth == 0 {
                return Some((start + 1, index, index + 1));
            }
        }
        index += 1;
    }
    None
}

fn command_name_at(text: &str, start: usize) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    if bytes.get(start) != Some(&b'\\') {
        return None;
    }
    let mut end = start + 1;
    while end < bytes.len() && is_name(bytes[end]) {
        end += 1;
    }
    if end == start + 1 {
        return None;
    }
    Some((text[start + 1..end].to_string(), end))
}

/// Nome di comando (`{\foo}` o `\foo`), senza barra.
fn read_command_name(text: &str, start: usize) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    let cursor = skip_space(bytes, start);
    if bytes.get(cursor) == Some(&b'{') {
        let (content_start, content_end, after) = group_content(text, cursor, b'{')?;
        let inner = text[content_start..content_end].trim();
        let name = inner.strip_prefix('\\')?;
        if name.is_empty() || !name.bytes().all(is_name) {
            return None;
        }
        return Some((name.to_string(), after));
    }
    let (name, end) = command_name_at(text, cursor)?;
    Some((name, end))
}

/// Nome di ambiente (`{nome}`) senza barra.
fn read_braced_name(text: &str, start: usize) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    let cursor = skip_space(bytes, start);
    if bytes.get(cursor) != Some(&b'{') {
        return None;
    }
    let (content_start, content_end, after) = group_content(text, cursor, b'{')?;
    let name = text[content_start..content_end].trim();
    if name.is_empty() {
        return None;
    }
    Some((name.to_string(), after))
}

fn line_at(text: &str, offset: usize) -> usize {
    text[..offset.min(text.len())]
        .bytes()
        .filter(|byte| *byte == b'\n')
        .count()
        + 1
}

fn source_label(file_name: Option<&str>, line: usize) -> String {
    match file_name.filter(|name| !name.is_empty()) {
        Some(name) => format!("Definizione locale · {name}:{line}"),
        None => format!("Definizione locale · riga {line}"),
    }
}

fn collapse_ws(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Intestazione compatta della definizione (`\newcommand{\foo}[1]{…}`).
fn definition_header(text: &str, start: usize, end: usize, tail: &str) -> String {
    let head = truncate_chars(&collapse_ws(&text[start..end]), 120);
    format!("{head}{tail}")
}

fn describe_args(optional: usize, mandatory: usize, default: Option<&str>) -> String {
    let mut parts: Vec<String> = Vec::new();
    if optional > 0 {
        let mut part = match optional {
            1 => "1 argomento opzionale".to_string(),
            n => format!("{n} argomenti opzionali"),
        };
        if let Some(default) = default.filter(|value| !value.is_empty()) {
            part.push_str(&format!(" (predefinito: {default})"));
        }
        parts.push(part);
    }
    if mandatory > 0 {
        parts.push(match mandatory {
            1 => "1 argomento obbligatorio".to_string(),
            n => format!("{n} argomenti obbligatori"),
        });
    }
    if parts.is_empty() {
        "nessun argomento".to_string()
    } else {
        parts.join(", ")
    }
}

fn env_signature(env: &str, tail: &str) -> String {
    format!("\\begin{{{env}}}{tail} ... \\end{{{env}}}")
}

/// Legge `[n]` e `[default]` dopo il nome di comando/ambiente.
fn read_declared_args(text: &str, start: usize) -> (Option<usize>, Option<String>, usize) {
    let bytes = text.as_bytes();
    let mut cursor = skip_space(bytes, start);
    let mut count: Option<usize> = None;
    let mut default: Option<String> = None;
    if bytes.get(cursor) == Some(&b'[')
        && let Some((content_start, content_end, after)) = group_content(text, cursor, b'[')
    {
        let raw = text[content_start..content_end].trim();
        if let Ok(parsed) = raw.parse::<usize>() {
            count = Some(parsed);
            cursor = skip_space(bytes, after);
            if bytes.get(cursor) == Some(&b'[')
                && let Some((default_start, default_end, after_default)) =
                    group_content(text, cursor, b'[')
            {
                default = Some(text[default_start..default_end].trim().to_string());
                cursor = skip_space(bytes, after_default);
            }
        }
    }
    (count, default, cursor)
}

fn parse_newcommand(
    text: &str,
    start: usize,
    after: usize,
    kind: &str,
    file_name: Option<&str>,
) -> Option<(String, Entry, usize)> {
    let (name, cursor) = read_command_name(text, after)?;
    let (count, default, body_start) = read_declared_args(text, cursor);
    let bytes = text.as_bytes();
    if bytes.get(body_start) != Some(&b'{') {
        return None;
    }
    let (_, _, after_body) = group_content(text, body_start, b'{')?;
    let total = count.unwrap_or(0);
    let optional = usize::from(default.is_some());
    let mandatory = total.saturating_sub(optional);
    let mut signature = format!("\\{name}");
    let mut next_index = 1usize;
    if optional > 0 {
        signature.push_str(&format!("[arg{next_index}]"));
        next_index += 1;
    }
    for _ in 0..mandatory {
        signature.push_str(&format!("{{arg{next_index}}}"));
        next_index += 1;
    }
    let line = line_at(text, start);
    let header = definition_header(text, start, body_start, "{…}");
    let description = format!(
        "Comando personalizzato definito nel documento con \\{kind} (riga {line}). Argomenti: {}.",
        describe_args(optional, mandatory, default.as_deref())
    );
    let entry = Entry {
        signature,
        description,
        package: String::new(),
        example: header,
        variants: Vec::new(),
        options: Vec::new(),
        source: source_label(file_name, line),
    };
    Some((name, entry, after_body))
}

struct XparseSpec {
    tail: String,
    summary: Vec<String>,
}

fn parse_xparse_spec(spec: &str) -> XparseSpec {
    let bytes = spec.as_bytes();
    let mut index = 0usize;
    let mut tail = String::new();
    let mut summary: Vec<String> = Vec::new();
    let mut optional = 0usize;
    let mut mandatory = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        match byte {
            b' ' | b'\t' | b'\n' | b'\r' | b'+' | b'!' => index += 1,
            b'>' => {
                index = skip_space(bytes, index + 1);
                if bytes.get(index) == Some(&b'{')
                    && let Some((_, _, after)) = group_content(spec, index, b'{')
                {
                    index = after;
                }
            }
            b'<' => {
                // Delimitatori `<>` di argomenti opzionali.
                if let Some(close) = spec[index + 1..].find('>') {
                    index += close + 2;
                } else {
                    index += 1;
                }
            }
            b'm' | b'v' | b'b' | b'r' | b'R' => {
                index += 1;
                if matches!(byte, b'r' | b'R') {
                    if let Some(ch) = spec[index..].chars().next() {
                        index += ch.len_utf8();
                    }
                    if byte == b'R' {
                        index = skip_space(bytes, index);
                        if bytes.get(index) == Some(&b'{')
                            && let Some((_, _, after)) = group_content(spec, index, b'{')
                        {
                            index = after;
                        }
                    }
                }
                mandatory += 1;
                let n = optional + mandatory;
                tail.push_str(&format!("{{arg{n}}}"));
                summary.push(format!("{} (obbligatorio)", byte as char));
            }
            b'o' | b'O' | b'd' | b'D' => {
                let kind = byte;
                index += 1;
                if matches!(kind, b'd' | b'D') {
                    while bytes.get(index) == Some(&b'<') {
                        if let Some(close) = spec[index + 1..].find('>') {
                            index += close + 2;
                        } else {
                            index += 1;
                            break;
                        }
                        index = skip_space(bytes, index);
                    }
                }
                if matches!(kind, b'O' | b'D') {
                    index = skip_space(bytes, index);
                    if bytes.get(index) == Some(&b'{')
                        && let Some((_, _, after)) = group_content(spec, index, b'{')
                    {
                        index = after;
                    }
                }
                optional += 1;
                let n = optional + mandatory;
                tail.push_str(&format!("[arg{n}]"));
                summary.push(format!("{} (opzionale)", kind as char));
            }
            b's' => {
                index += 1;
                tail.push('*');
                summary.push("s (stella opzionale)".to_string());
            }
            b't' => {
                index += 1;
                if let Some(ch) = spec[index..].chars().next() {
                    index += ch.len_utf8();
                    tail.push_str(&format!("[{ch}]"));
                    summary.push(format!("t{ch} (token opzionale)"));
                }
            }
            _ => {
                let width = spec[index..].chars().next().map_or(1, char::len_utf8);
                index += width;
            }
        }
    }
    XparseSpec { tail, summary }
}

fn parse_document_command(
    text: &str,
    start: usize,
    after: usize,
    kind: &str,
    file_name: Option<&str>,
) -> Option<(String, Entry, usize)> {
    let (name, cursor) = read_command_name(text, after)?;
    let bytes = text.as_bytes();
    let spec_at = skip_space(bytes, cursor);
    if bytes.get(spec_at) != Some(&b'{') {
        return None;
    }
    let (spec_start, spec_end, after_spec) = group_content(text, spec_at, b'{')?;
    let spec = &text[spec_start..spec_end];
    let body_at = skip_space(bytes, after_spec);
    if bytes.get(body_at) != Some(&b'{') {
        return None;
    }
    let (_, _, after_body) = group_content(text, body_at, b'{')?;
    let parsed = parse_xparse_spec(spec);
    let signature = format!("\\{name}{}", parsed.tail);
    let line = line_at(text, start);
    let header = definition_header(text, start, body_at, "{…}");
    let args_text = if parsed.summary.is_empty() {
        "nessun argomento".to_string()
    } else {
        format!("argomenti: {}", parsed.summary.join(", "))
    };
    let description = format!(
        "Comando personalizzato definito nel documento con \\{kind} (riga {line}); specifica xparse «{}» — {args_text}.",
        spec.trim()
    );
    let entry = Entry {
        signature,
        description,
        package: String::new(),
        example: header,
        variants: Vec::new(),
        options: Vec::new(),
        source: source_label(file_name, line),
    };
    Some((name, entry, after_body))
}

fn parse_def(
    text: &str,
    start: usize,
    after: usize,
    kind: &str,
    file_name: Option<&str>,
) -> Option<(String, Entry, usize)> {
    let bytes = text.as_bytes();
    let cursor = skip_space(bytes, after);
    let (name, mut end) = match command_name_at(text, cursor) {
        Some((name, end)) => (name, end),
        None => {
            let (name, end) = read_command_name(text, cursor)?;
            (name, end)
        }
    };
    end = skip_space(bytes, end);
    let param_start = end;
    let mut scan = end;
    while scan < bytes.len() && bytes[scan] != b'{' && bytes[scan] != b'\n' {
        scan += 1;
    }
    if bytes.get(scan) != Some(&b'{') {
        return None;
    }
    let params = &text[param_start..scan];
    let params = params.trim();
    let args = params
        .as_bytes()
        .windows(2)
        .filter(|pair| pair[0] == b'#' && (b'1'..=b'9').contains(&pair[1]))
        .map(|pair| usize::from(pair[1] - b'0'))
        .max()
        .unwrap_or(0);
    let (_, _, after_body) = group_content(text, scan, b'{')?;
    let mut signature = format!("\\{name}");
    for index in 1..=args {
        signature.push_str(&format!("{{arg{index}}}"));
    }
    let line = line_at(text, start);
    let header = definition_header(text, start, scan, "{…}");
    let description = format!(
        "Comando primitivo definito con \\{kind} (riga {line}). Argomenti: {}.",
        describe_args(0, args, None)
    );
    let entry = Entry {
        signature,
        description,
        package: String::new(),
        example: header,
        variants: Vec::new(),
        options: Vec::new(),
        source: source_label(file_name, line),
    };
    Some((name, entry, after_body))
}

fn parse_let(
    text: &str,
    start: usize,
    after: usize,
    file_name: Option<&str>,
) -> Option<(String, Entry, usize)> {
    let bytes = text.as_bytes();
    let cursor = skip_space(bytes, after);
    let (name, mut end) = match command_name_at(text, cursor) {
        Some((name, end)) => (name, end),
        None => {
            let (name, end) = read_command_name(text, cursor)?;
            (name, end)
        }
    };
    end = skip_space(bytes, end);
    if bytes.get(end) == Some(&b'=') {
        end = skip_space(bytes, end + 1);
    }
    let (source, end) = if let Some((source, source_end)) = command_name_at(text, end) {
        (format!("\\{source}"), source_end)
    } else {
        let ch = text[end..].chars().next()?;
        (ch.to_string(), end + ch.len_utf8())
    };
    let line = line_at(text, start);
    let header = definition_header(text, start, end, "");
    let description = format!("Alias definito con \\let (riga {line}): \\{name} = {source}.");
    let entry = Entry {
        signature: format!("\\{name}"),
        description,
        package: String::new(),
        example: header,
        variants: Vec::new(),
        options: Vec::new(),
        source: source_label(file_name, line),
    };
    Some((name, entry, end))
}

fn parse_environment(
    text: &str,
    start: usize,
    after: usize,
    kind: &str,
    file_name: Option<&str>,
) -> Option<(String, Entry, usize)> {
    let bytes = text.as_bytes();
    let (name, cursor) = read_braced_name(text, after)?;
    let (count, default, begin_at) = read_declared_args(text, cursor);
    if bytes.get(begin_at) != Some(&b'{') {
        return None;
    }
    let (_, _, after_begin) = group_content(text, begin_at, b'{')?;
    let end_at = skip_space(bytes, after_begin);
    if bytes.get(end_at) != Some(&b'{') {
        return None;
    }
    let (_, _, after_end) = group_content(text, end_at, b'{')?;
    let total = count.unwrap_or(0);
    let optional = usize::from(default.is_some());
    let mandatory = total.saturating_sub(optional);
    let mut tail = String::new();
    let mut next_index = 1usize;
    if optional > 0 {
        tail.push_str(&format!("[arg{next_index}]"));
        next_index += 1;
    }
    for _ in 0..mandatory {
        tail.push_str(&format!("{{arg{next_index}}}"));
        next_index += 1;
    }
    let line = line_at(text, start);
    let header = definition_header(text, start, begin_at, "{…}{…}");
    let description = format!(
        "Ambiente personalizzato definito nel documento con \\{kind} (riga {line}). Argomenti: {}.",
        describe_args(optional, mandatory, default.as_deref())
    );
    let entry = Entry {
        signature: env_signature(&name, &tail),
        description,
        package: String::new(),
        example: header,
        variants: Vec::new(),
        options: Vec::new(),
        source: source_label(file_name, line),
    };
    Some((name, entry, after_end))
}

fn parse_document_environment(
    text: &str,
    start: usize,
    after: usize,
    kind: &str,
    file_name: Option<&str>,
) -> Option<(String, Entry, usize)> {
    let bytes = text.as_bytes();
    let (name, cursor) = read_braced_name(text, after)?;
    let spec_at = skip_space(bytes, cursor);
    if bytes.get(spec_at) != Some(&b'{') {
        return None;
    }
    let (spec_start, spec_end, after_spec) = group_content(text, spec_at, b'{')?;
    let spec = &text[spec_start..spec_end];
    let begin_at = skip_space(bytes, after_spec);
    if bytes.get(begin_at) != Some(&b'{') {
        return None;
    }
    let (_, _, after_begin) = group_content(text, begin_at, b'{')?;
    let end_at = skip_space(bytes, after_begin);
    if bytes.get(end_at) != Some(&b'{') {
        return None;
    }
    let (_, _, after_end) = group_content(text, end_at, b'{')?;
    let parsed = parse_xparse_spec(spec);
    let line = line_at(text, start);
    let header = definition_header(text, start, begin_at, "{…}{…}");
    let args_text = if parsed.summary.is_empty() {
        "nessun argomento".to_string()
    } else {
        format!("argomenti: {}", parsed.summary.join(", "))
    };
    let description = format!(
        "Ambiente personalizzato definito nel documento con \\{kind} (riga {line}); specifica xparse «{}» — {args_text}.",
        spec.trim()
    );
    let entry = Entry {
        signature: env_signature(&name, &parsed.tail),
        description,
        package: String::new(),
        example: header,
        variants: Vec::new(),
        options: Vec::new(),
        source: source_label(file_name, line),
    };
    Some((name, entry, after_end))
}

fn parse_tcolorbox_environment(
    text: &str,
    start: usize,
    after: usize,
    kind: &str,
    file_name: Option<&str>,
) -> Option<(String, Entry, usize)> {
    let bytes = text.as_bytes();
    let mut cursor = skip_space(bytes, after);
    if bytes.get(cursor) == Some(&b'[')
        && let Some((_, _, after_init)) = group_content(text, cursor, b'[')
    {
        cursor = skip_space(bytes, after_init);
    }
    let (name, cursor) = read_braced_name(text, cursor)?;
    let (count, default, body_at) = read_declared_args(text, cursor);
    if bytes.get(body_at) != Some(&b'{') {
        return None;
    }
    let (_, _, after_body) = group_content(text, body_at, b'{')?;
    let total = count.unwrap_or(0);
    let optional = usize::from(default.is_some());
    let mandatory = total.saturating_sub(optional);
    let mut tail = String::new();
    let mut next_index = 1usize;
    if optional > 0 {
        tail.push_str(&format!("[arg{next_index}]"));
        next_index += 1;
    }
    for _ in 0..mandatory {
        tail.push_str(&format!("{{arg{next_index}}}"));
        next_index += 1;
    }
    let line = line_at(text, start);
    let header = definition_header(text, start, body_at, "{…}");
    let description = format!(
        "Ambiente box personalizzato definito con \\{kind} (riga {line}). Argomenti: {}.",
        describe_args(optional, mandatory, default.as_deref())
    );
    let entry = Entry {
        signature: env_signature(&name, &tail),
        description,
        package: String::new(),
        example: header,
        variants: Vec::new(),
        options: Vec::new(),
        source: source_label(file_name, line),
    };
    Some((name, entry, after_body))
}

fn parse_newtheorem(
    text: &str,
    start: usize,
    after: usize,
    star: bool,
    file_name: Option<&str>,
) -> Option<(String, Entry, usize)> {
    let bytes = text.as_bytes();
    let (name, mut cursor) = read_braced_name(text, after)?;
    cursor = skip_space(bytes, cursor);
    let mut shared: Option<String> = None;
    if bytes.get(cursor) == Some(&b'[')
        && let Some((content_start, content_end, after_option)) = group_content(text, cursor, b'[')
    {
        shared = Some(text[content_start..content_end].trim().to_string());
        cursor = skip_space(bytes, after_option);
    }
    let (title, after_title) = read_braced_name(text, cursor)?;
    cursor = skip_space(bytes, after_title);
    let mut within: Option<String> = None;
    if bytes.get(cursor) == Some(&b'[')
        && let Some((content_start, content_end, after_option)) = group_content(text, cursor, b'[')
    {
        within = Some(text[content_start..content_end].trim().to_string());
        cursor = skip_space(bytes, after_option);
    }
    let line = line_at(text, start);
    let header = definition_header(text, start, cursor, "");
    let mut description = format!(
        "Ambiente teorema definito con \\newtheorem{} (riga {line}): titolo «{title}».",
        if star { "*" } else { "" }
    );
    if let Some(shared) = shared.filter(|value| !value.is_empty()) {
        description.push_str(&format!(" Condivide il contatore con «{shared}»."));
    }
    if let Some(within) = within.filter(|value| !value.is_empty()) {
        description.push_str(&format!(" Numerato all'interno di «{within}»."));
    }
    if star {
        description.push_str(" Non numerato.");
    }
    let entry = Entry {
        signature: env_signature(&name, ""),
        description,
        package: String::new(),
        example: header,
        variants: Vec::new(),
        options: Vec::new(),
        source: source_label(file_name, line),
    };
    Some((name, entry, cursor))
}

fn parse_math_operator(
    text: &str,
    start: usize,
    after: usize,
    star: bool,
    file_name: Option<&str>,
) -> Option<(String, Entry, usize)> {
    let bytes = text.as_bytes();
    let (name, cursor) = read_command_name(text, after)?;
    let body_at = skip_space(bytes, cursor);
    if bytes.get(body_at) != Some(&b'{') {
        return None;
    }
    let (content_start, content_end, after_body) = group_content(text, body_at, b'{')?;
    let operator = text[content_start..content_end].trim();
    let line = line_at(text, start);
    let header = definition_header(text, start, after_body, "");
    let description = if star {
        format!(
            "Operatore matematico con pedici centrati definito con \\DeclareMathOperator* (riga {line}): «{operator}»."
        )
    } else {
        format!(
            "Operatore matematico definito con \\DeclareMathOperator (riga {line}): «{operator}»."
        )
    };
    let entry = Entry {
        signature: format!("\\{name}"),
        description,
        package: String::new(),
        example: header,
        variants: Vec::new(),
        options: Vec::new(),
        source: source_label(file_name, line),
    };
    Some((name, entry, after_body))
}

/// Scansiona le definizioni personalizzate del documento (commenti esclusi).
#[must_use]
pub fn scan_custom_definitions(text: &str, file_name: Option<&str>) -> CustomDefinitions {
    let masked = oxi_latex::mask_latex_comments(text);
    let bytes = masked.as_bytes();
    let mut definitions = CustomDefinitions::default();
    let mut index = 0usize;
    while index < bytes.len() {
        let Some(relative) = masked[index..].find('\\') else {
            break;
        };
        let at = index + relative;
        if is_escaped_bytes(bytes, at) {
            index = at + 1;
            continue;
        }
        let Some((name, command_end)) = command_name_at(&masked, at) else {
            index = at + 1;
            continue;
        };
        let star = bytes.get(command_end) == Some(&b'*');
        let after = command_end + usize::from(star);
        let mut next = at + 1;
        match name.as_str() {
            "newcommand" | "renewcommand" | "providecommand" | "DeclareRobustCommand" => {
                if let Some((key, entry, end)) =
                    parse_newcommand(&masked, at, after, &name, file_name)
                {
                    definitions.commands.insert(key, entry);
                    next = end;
                }
            }
            "NewDocumentCommand"
            | "RenewDocumentCommand"
            | "ProvideDocumentCommand"
            | "DeclareDocumentCommand"
            | "NewExpandableDocumentCommand" => {
                if let Some((key, entry, end)) =
                    parse_document_command(&masked, at, after, &name, file_name)
                {
                    definitions.commands.insert(key, entry);
                    next = end;
                }
            }
            "def" => {
                if let Some((key, entry, end)) = parse_def(&masked, at, after, &name, file_name) {
                    definitions.commands.insert(key, entry);
                    next = end;
                }
            }
            "let" => {
                if let Some((key, entry, end)) = parse_let(&masked, at, after, file_name) {
                    definitions.commands.insert(key, entry);
                    next = end;
                }
            }
            "newenvironment" | "renewenvironment" => {
                if let Some((key, entry, end)) =
                    parse_environment(&masked, at, after, &name, file_name)
                {
                    definitions.environments.insert(key, entry);
                    next = end;
                }
            }
            "NewDocumentEnvironment"
            | "RenewDocumentEnvironment"
            | "ProvideDocumentEnvironment"
            | "DeclareDocumentEnvironment" => {
                if let Some((key, entry, end)) =
                    parse_document_environment(&masked, at, after, &name, file_name)
                {
                    definitions.environments.insert(key, entry);
                    next = end;
                }
            }
            "newtcolorbox" | "renewtcolorbox" | "newtcblisting" | "renewtcblisting" => {
                if let Some((key, entry, end)) =
                    parse_tcolorbox_environment(&masked, at, after, &name, file_name)
                {
                    definitions.environments.insert(key, entry);
                    next = end;
                }
            }
            "newtheorem" => {
                if let Some((key, entry, end)) =
                    parse_newtheorem(&masked, at, after, star, file_name)
                {
                    definitions.environments.insert(key, entry);
                    next = end;
                }
            }
            "DeclareMathOperator" => {
                if let Some((key, entry, end)) =
                    parse_math_operator(&masked, at, after, star, file_name)
                {
                    definitions.commands.insert(key, entry);
                    next = end;
                }
            }
            _ => {}
        }
        index = next.max(at + 1);
    }
    definitions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_command_under_the_pointer() {
        let line = r"\documentclass[11pt]{article}";
        assert_eq!(command_at(line, 4).as_deref(), Some("documentclass"));
        assert_eq!(command_at(line, 1).as_deref(), Some("documentclass"));
        assert_eq!(command_at(line, 13).as_deref(), Some("documentclass"));
        assert_eq!(command_at("testo normale", 3), None);
        assert_eq!(command_at(r"a \\ b", 2), None);
        assert_eq!(
            command_at(r"\section{Titolo}", 2).as_deref(),
            Some("section")
        );
        assert_eq!(command_at(r"\section{Titolo}", 12), None);
    }

    #[test]
    fn resolves_environment_documentation_by_name() {
        let line = r"\begin{tabularx}{\textwidth}{lXr}";
        let (label, entry) = entry_at(line, 2).expect("ambiente dopo \\begin");
        assert_eq!(label, "begin{tabularx}");
        assert!(entry.signature.contains("tabularx"));
        let (label, entry) = entry_at(line, 9).expect("nome ambiente tra le graffe");
        assert_eq!(label, "begin{tabularx}");
        assert!(entry.signature.contains("tabularx"));
        let (label, entry) = entry_at(r"\end{itemize}", 7).expect("nome dopo \\end");
        assert_eq!(label, "end{itemize}");
        assert!(entry.description.contains("leftmargin"));
        // Ambiente sconosciuto: resta la documentazione generica di \begin.
        let (label, entry) = entry_at(r"\begin{inesistente}", 2).expect("fallback");
        assert_eq!(label, "begin");
        assert_eq!(entry.signature, r"\begin{ambiente}");
        // I comandi normali non cambiano.
        assert_eq!(
            entry_at(r"\frac{a}{b}", 2)
                .map(|(label, _)| label)
                .as_deref(),
            Some("frac")
        );
        assert!(entry_at("testo normale", 3).is_none());
    }

    #[test]
    fn list_and_tabularx_entries_include_more_complete_options() {
        let itemize = lookup("itemize").expect("itemize documentato");
        assert!(itemize.description.contains("leftmargin=*"));
        assert!(itemize.example.contains("[leftmargin=*, noitemsep]"));
        assert!(
            itemize
                .options
                .iter()
                .any(|option| option.name == "leftmargin")
        );
        let tabularx = lookup("tabularx").expect("tabularx documentato");
        assert!(
            tabularx
                .description
                .contains(">{\\centering\\arraybackslash}X")
        );
        assert!(!tabularx.description.contains("&gt;"));
        assert!(tabularx.example.contains("\\begin{tabularx}{\\textwidth}"));
    }

    #[test]
    fn fixture_has_every_upstream_command() {
        assert!(docs().len() >= 1000, "comandi nella fixture");
        for (command, entry) in docs() {
            assert!(!command.is_empty());
            assert!(!entry.signature.is_empty(), "{command}: firma vuota");
            assert!(
                !entry.description.is_empty(),
                "{command}: descrizione vuota"
            );
            assert!(
                !entry
                    .description
                    .chars()
                    .any(|ch| ch.is_control() && ch != '\n'),
                "{command}: carattere di controllo nella descrizione"
            );
            assert!(
                !entry.description.contains("&gt;")
                    && !entry.description.contains("&lt;")
                    && !entry.description.contains("&amp;")
                    && !entry.description.contains("<br"),
                "{command}: HTML residuo nella descrizione"
            );
        }
        assert!(
            lookup("flushleft")
                .unwrap()
                .description
                .contains(r"\raggedright")
        );
        assert!(
            lookup("nocite")
                .unwrap()
                .description
                .contains(r"\nocite{*}")
        );
        assert!(
            lookup("adjustbox")
                .unwrap()
                .description
                .contains(r"\textwidth")
        );
    }

    #[test]
    fn table_has_upstream_documentation() {
        let entry = lookup("documentclass").expect("documentclass documentato");
        assert!(entry.signature.contains("documentclass"));
        assert!(!entry.description.is_empty());
        assert_eq!(lookup("comando_inesistente"), None);
        assert!(lookup("frac").is_some_and(|entry| entry.package.contains("amsmath")));
    }

    #[test]
    fn cwl_enriches_coverage_variants_and_options() {
        let mathscr = lookup("mathscr").expect("comando dai CWL");
        assert_eq!(mathscr.package, "amssymb");
        let align = lookup("align").expect("ambiente dai CWL");
        assert!(align.signature.contains("align"));
        let graphics = lookup("includegraphics").expect("includegraphics");
        assert!(
            graphics
                .variants
                .iter()
                .any(|variant| variant.contains("includegraphics*")),
            "{:?}",
            graphics.variants
        );
        let width = graphics
            .options
            .iter()
            .find(|option| option.name == "width")
            .expect("opzione width");
        assert!(width.description.contains("larghezza"));
        let geometry = lookup("geometry").expect("geometry");
        assert!(
            geometry
                .options
                .iter()
                .any(|option| option.name == "margin")
        );
    }

    #[test]
    fn scans_custom_document_definitions() {
        let code = r#"\newtcolorbox{narratore}[1][Narratore]{
  enhanced,
  title={#1},
}
\NewDocumentCommand{\incantesimo}{m}{%
  \textbf{#1}
}
\newcommand{\foo}[2][x]{\textbf{#1 #2}}
\newenvironment{bar}[1]{A}{B}
\newtheorem{teorema}{Teorema}[section]
\DeclareMathOperator{\tr}{tr}
\def\duplicato#1#2{#1#2}
\let\endbar=\endlist
"#;
        let defs = scan_custom_definitions(code, Some("prova.tex"));
        let narratore = defs.environment("narratore").expect("narratore");
        assert!(narratore.signature.contains("\\begin{narratore}[arg1]"));
        assert!(narratore.description.contains("Narratore"));
        assert!(narratore.source.contains("prova.tex:1"));
        let incantesimo = defs.command("incantesimo").expect("incantesimo");
        assert_eq!(incantesimo.signature, "\\incantesimo{arg1}");
        assert!(incantesimo.description.contains("NewDocumentCommand"));
        assert!(incantesimo.description.contains("obbligatorio"));
        let foo = defs.command("foo").expect("foo");
        assert_eq!(foo.signature, "\\foo[arg1]{arg2}");
        assert!(foo.description.contains("predefinito: x"));
        let bar = defs.environment("bar").expect("bar");
        assert!(bar.signature.contains("\\begin{bar}{arg1}"));
        let teorema = defs.environment("teorema").expect("teorema");
        assert!(teorema.description.contains("Teorema"));
        assert!(teorema.description.contains("section"));
        let tr = defs.command("tr").expect("tr");
        assert!(tr.description.contains("Operatore matematico"));
        let duplicato = defs.command("duplicato").expect("duplicato");
        assert_eq!(duplicato.signature, "\\duplicato{arg1}{arg2}");
        let endbar = defs.command("endbar").expect("endbar");
        assert!(endbar.description.contains("\\endlist"));
    }

    #[test]
    fn option_hover_targets_enclosing_command() {
        let line = r"\includegraphics[width=0.8\textwidth, keepaspectratio]{img.pdf}";
        let defs = CustomDefinitions::default();
        let width_at = line.find("width").unwrap() + 2;
        let (label, entry, active) =
            entry_at_with_custom(line, width_at, &defs).expect("opzione width");
        assert_eq!(label, "includegraphics");
        assert_eq!(active.as_deref(), Some("width"));
        assert!(entry.options.iter().any(|option| option.name == "width"));
        let keep_at = line.find("keepaspectratio").unwrap() + 3;
        let (_, _, active) =
            entry_at_with_custom(line, keep_at, &defs).expect("opzione keepaspectratio");
        assert_eq!(active.as_deref(), Some("keepaspectratio"));
        // Dentro l'argomento `{file}` non c'è contesto d'opzione.
        let file_at = line.find("img.pdf").unwrap();
        assert!(entry_at_with_custom(line, file_at, &defs).is_none());
    }

    #[test]
    fn scans_the_obss_sample_definitions() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/OBSSv2.tex");
        let Ok(text) = std::fs::read_to_string(path) else {
            return;
        };
        let defs = scan_custom_definitions(&text, Some("OBSSv2.tex"));
        assert!(defs.environment("narratore").is_some());
        assert!(defs.environment("giocatore").is_some());
        assert!(defs.command("incantesimo").is_some());
        assert!(defs.command("obsssetcolor").is_some());
        // Definizione più in basso nel documento (dopo il preambolo).
        assert!(defs.command("featlink").is_some());
    }

    #[test]
    fn custom_definitions_work_from_hover_lookup() {
        let code = r#"\newtcolorbox{narratore}[1][Narratore]{
  enhanced,
}
\NewDocumentCommand{\incantesimo}{m}{\textbf{#1}}
\begin{narratore}[Titolo]
\incantesimo{Palla di fuoco}
\end{narratore}
"#;
        let defs = scan_custom_definitions(code, None);
        let begin_at = code.find("\\begin{narratore}").unwrap() + 2;
        let (label, entry, _) =
            entry_at_with_custom(code, begin_at, &defs).expect("tooltip narratore");
        assert_eq!(label, "begin{narratore}");
        assert!(entry.signature.contains("narratore"));
        let call_at = code.find("\\incantesimo").unwrap() + 3;
        let (label, entry, _) =
            entry_at_with_custom(code, call_at, &defs).expect("tooltip incantesimo");
        assert_eq!(label, "incantesimo");
        assert!(entry.description.contains("NewDocumentCommand"));
        // Il nome dell'ambiente tra le graffe risolve la stessa voce.
        let begin_pos = code.find("\\begin{narratore}").unwrap();
        let env_name_at = begin_pos + "\\begin{".len() + 2;
        let (label, _, _) = entry_at_with_custom(code, env_name_at, &defs).expect("nome ambiente");
        assert_eq!(label, "begin{narratore}");
    }
}
