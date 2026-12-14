//! Tooltip dei comandi LaTeX al passaggio del mouse.
//!
//! I contenuti sono la tabella dell'upstream (`editor/latex_tooltips.py`,
//! 339 comandi), estratta in `fixtures/ui/npq_latex_tooltips.json` da
//! `tools/npq_latex_tooltips.py`: firma, descrizione, pacchetto ed esempio.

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

/// Nome del comando LaTeX sotto `offset` (byte), senza la barra.
///
/// Accetta il puntatore sia sul nome sia sulla barra rovesciata; una
/// doppia barra (`\\`, a capo) non è un comando.
#[must_use]
pub fn command_at(text: &str, offset: usize) -> Option<String> {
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
        return Some(text[offset + 1..end].to_string());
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
    Some(text[start..end].to_string())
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
    fn fixture_has_every_upstream_command() {
        assert_eq!(docs().len(), 339, "comandi nella fixture");
        for (command, entry) in docs() {
            assert!(!command.is_empty());
            assert!(!entry.signature.is_empty(), "{command}: firma vuota");
            assert!(
                !entry.description.is_empty(),
                "{command}: descrizione vuota"
            );
        }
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
