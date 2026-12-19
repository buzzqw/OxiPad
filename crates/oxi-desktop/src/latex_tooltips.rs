//! Tooltip dei comandi LaTeX al passaggio del mouse.
//!
//! I contenuti sono la tabella dell'upstream (`editor/latex_tooltips.py`,
//! 339 comandi), estratta in `fixtures/ui/npq_latex_tooltips.json` da
//! `tools/npq_latex_tooltips.py`: firma, descrizione, pacchetto ed esempio.
//! La fixture viene arricchita con opzioni ed esempi più completi per gli
//! ambienti più usati; gli ambienti si risolvono anche da `\begin{env}` e
//! `\end{env}`.

use std::collections::HashMap;
use std::sync::OnceLock;

const FIXTURE: &str = include_str!("../../../fixtures/ui/npq_latex_tooltips.json");

/// Documentazione di un comando.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct Entry {
    pub signature: String,
    pub description: String,
    pub package: String,
    pub example: String,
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
#[must_use]
pub fn entry_at(text: &str, offset: usize) -> Option<(String, &'static Entry)> {
    if let Some((start, end)) = command_span_at(text, offset) {
        let command = &text[start..end];
        if command == "begin" || command == "end" {
            if let Some(env) = env_after(text, end)
                && let Some(entry) = lookup(env)
            {
                return Some((format!("{command}{{{env}}}"), entry));
            }
        }
        return lookup(command).map(|entry| (command.to_string(), entry));
    }
    let (env, kind) = env_name_at(text, offset)?;
    if let Some(entry) = lookup(env) {
        return Some((format!("{kind}{{{env}}}"), entry));
    }
    lookup(kind).map(|entry| (kind.to_string(), entry))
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
        assert_eq!(docs().len(), 339, "comandi nella fixture");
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
}
