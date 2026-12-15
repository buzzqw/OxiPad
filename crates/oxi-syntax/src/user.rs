//! Linguaggi definiti dall'utente (punto 9 di oxi-note, come le UDL di
//! Notepad++): un file TOML in `<config>/languages/` descrive parole
//! chiave, commenti, stringhe e operatori; qui diventa una tabella di
//! regole nello stesso formato di `fixtures/syntax/lexers.json`, compilata
//! dallo stesso motore dei linguaggi predefiniti.
//!
//! ```toml
//! name = "Il mio linguaggio"
//! extensions = ["mio", "mio2"]
//! line_comment = "//"
//! block_comment = ["/*", "*/"]
//! keywords = ["se", "altrimenti", "finché"]
//! types = ["intero", "testo"]
//! builtins = ["stampa"]
//! strings = ["\"", "'"]
//! operators = "+-*/=<>!&|"
//! case_insensitive = false
//! ```
//!
//! Un linguaggio dell'utente vince su quello predefinito con la stessa
//! estensione. Il registro vive per tutto il processo: ricaricare i file
//! sostituisce le voci (le vecchie restano in memoria, poche centinaia di
//! byte per linguaggio, perché i documenti aperti ne tengono il nome).

use std::sync::RwLock;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::languages::Language;

/// Descrizione TOML di un linguaggio dell'utente.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct UserLanguageSpec {
    pub name: String,
    pub extensions: Vec<String>,
    #[serde(default)]
    pub line_comment: String,
    #[serde(default)]
    pub block_comment: Option<[String; 2]>,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub types: Vec<String>,
    #[serde(default)]
    pub builtins: Vec<String>,
    #[serde(default = "default_strings")]
    pub strings: Vec<String>,
    #[serde(default)]
    pub operators: String,
    #[serde(default)]
    pub case_insensitive: bool,
}

fn default_strings() -> Vec<String> {
    vec!["\"".to_string(), "'".to_string()]
}

/// Modello scritto da «Definisci linguaggio utente…».
pub const TEMPLATE: &str = r#"# Linguaggio definito dall'utente per OxiPad.
# Salvando questo file il linguaggio viene ricaricato e applicato ai
# documenti aperti con una delle estensioni elencate.

name = "Il mio linguaggio"
# Estensioni senza punto.
extensions = ["mio"]

line_comment = "//"
block_comment = ["/*", "*/"]

keywords = ["se", "altrimenti", "mentre", "funzione", "ritorna"]
types = ["intero", "testo", "booleano"]
builtins = ["stampa", "leggi"]

# Delimitatori di stringa (un carattere o più).
strings = ["\"", "'"]
# Caratteri da colorare come operatori.
operators = "+-*/=<>!&|%"
case_insensitive = false
"#;

impl UserLanguageSpec {
    /// Legge e controlla una descrizione TOML.
    pub fn parse(text: &str) -> Result<Self, String> {
        let spec: Self = toml::from_str(text).map_err(|error| error.to_string())?;
        if spec.name.trim().is_empty() {
            return Err("name vuoto".to_string());
        }
        if spec.extensions.iter().all(|ext| ext.trim().is_empty()) {
            return Err("nessuna estensione".to_string());
        }
        if let Some([open, close]) = &spec.block_comment
            && (open.is_empty() || close.is_empty())
        {
            return Err("block_comment richiede apertura e chiusura".to_string());
        }
        if spec.strings.iter().any(String::is_empty) {
            return Err("delimitatore di stringa vuoto".to_string());
        }
        Ok(spec)
    }

    /// Alias interno, unico e stabile: `user-<nome in minuscolo>`.
    #[must_use]
    pub fn alias(&self) -> String {
        let slug: String = self
            .name
            .trim()
            .to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect();
        format!("user-{slug}")
    }

    /// Tabella del motore (`{"lexers": [...]}`) per questo linguaggio.
    #[must_use]
    pub fn tables_json(&self) -> String {
        let token = |kind: &str| json!({"kind": "token", "token": kind});
        let rule = |pattern: String, kind: &str| json!({"kind": "match", "pattern": pattern, "action": token(kind), "new_state": null});
        let mut root: Vec<Value> = vec![rule(r"\s+".to_string(), "Token.Text.Whitespace")];
        if let Some([open, close]) = &self.block_comment {
            let (open, close) = (regex::escape(open), regex::escape(close));
            root.push(rule(
                format!("{open}[\\s\\S]*?{close}"),
                "Token.Comment.Multiline",
            ));
            // Non chiuso: fino alla fine del testo.
            root.push(rule(format!("{open}[\\s\\S]*"), "Token.Comment.Multiline"));
        }
        if !self.line_comment.is_empty() {
            root.push(rule(
                format!("{}.*", regex::escape(&self.line_comment)),
                "Token.Comment.Single",
            ));
        }
        for delimiter in &self.strings {
            let d = regex::escape(delimiter);
            let mut chars = delimiter.chars();
            // Escape con barra rovescia; una stringa non chiusa finisce a
            // fine riga.
            let pattern = match (chars.next(), chars.next()) {
                (Some(c), None) => {
                    let c = regex::escape(&c.to_string());
                    format!("{d}(?:\\\\.|[^\\\\{c}\\n])*{d}?")
                }
                _ => format!("{d}.*?(?:{d}|$)"),
            };
            root.push(rule(pattern, "Token.Literal.String"));
        }
        root.push(rule(
            r"\b(?:0[xX][0-9a-fA-F]+|[0-9]+(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?)\b".to_string(),
            "Token.Literal.Number",
        ));
        for (words, kind) in [
            (&self.keywords, "Token.Keyword"),
            (&self.types, "Token.Keyword.Type"),
            (&self.builtins, "Token.Name.Builtin"),
        ] {
            if let Some(pattern) = words_pattern(words, self.case_insensitive) {
                root.push(rule(pattern, kind));
            }
        }
        if !self.operators.is_empty() {
            let class: String = self
                .operators
                .chars()
                .filter(|c| !c.is_whitespace())
                .map(|c| regex::escape(&c.to_string()))
                .collect();
            if !class.is_empty() {
                root.push(rule(format!("[{class}]+"), "Token.Operator"));
            }
        }
        root.push(rule(r"\w+".to_string(), "Token.Name"));
        root.push(rule(r"[\s\S]".to_string(), "Token.Text"));
        json!({"lexers": [{
            "alias": self.alias(),
            "flags_value": 8,
            "initial_stack": ["root"],
            "states": {"root": root},
        }]})
        .to_string()
    }

    fn language(&self) -> &'static Language {
        let leak = |text: String| -> &'static str { Box::leak(text.into_boxed_str()) };
        let extensions: Vec<&'static str> = self
            .extensions
            .iter()
            .map(|ext| ext.trim().trim_start_matches('.').to_lowercase())
            .filter(|ext| !ext.is_empty())
            .map(|ext| leak(format!(".{ext}")))
            .collect();
        let (open, close) = self
            .block_comment
            .clone()
            .map_or((String::new(), String::new()), |[open, close]| {
                (open, close)
            });
        Box::leak(Box::new(Language {
            alias: leak(self.alias()),
            display: leak(self.name.trim().to_string()),
            extensions: Box::leak(extensions.into_boxed_slice()),
            line_comment: leak(self.line_comment.clone()),
            block_comment: (leak(open), leak(close)),
        }))
    }
}

/// Alternanza di parole con confini di parola dove hanno senso (una
/// parola come `#include` non ha un confine prima del `#`).
fn words_pattern(words: &[String], case_insensitive: bool) -> Option<String> {
    let mut words: Vec<&str> = words
        .iter()
        .map(|w| w.trim())
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() {
        return None;
    }
    // Le più lunghe prima: `else if` prima di `else`.
    words.sort_by_key(|w| std::cmp::Reverse(w.len()));
    words.dedup();
    let word_char = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let alternatives: Vec<String> = words
        .iter()
        .map(|w| {
            let start = if word_char(w.chars().next()) {
                r"\b"
            } else {
                ""
            };
            let end = if word_char(w.chars().last()) {
                r"\b"
            } else {
                ""
            };
            format!("{start}{}{end}", regex::escape(w))
        })
        .collect();
    let flag = if case_insensitive { "(?i)" } else { "" };
    Some(format!("{flag}(?:{})", alternatives.join("|")))
}

struct Entry {
    language: &'static Language,
    json: String,
}

static REGISTRY: RwLock<Vec<Entry>> = RwLock::new(Vec::new());

/// Sostituisce tutti i linguaggi dell'utente; restituisce quelli caricati.
pub fn replace_all(specs: &[UserLanguageSpec]) -> Vec<&'static Language> {
    let mut entries: Vec<Entry> = Vec::new();
    for spec in specs {
        let alias = spec.alias();
        // Stesso nome due volte: vince l'ultimo file.
        entries.retain(|entry| entry.language.alias != alias);
        entries.push(Entry {
            language: spec.language(),
            json: spec.tables_json(),
        });
    }
    let loaded = entries.iter().map(|entry| entry.language).collect();
    if let Ok(mut registry) = REGISTRY.write() {
        *registry = entries;
    }
    loaded
}

/// Linguaggi dell'utente registrati, nell'ordine dei file.
pub fn languages() -> Vec<&'static Language> {
    REGISTRY
        .read()
        .map(|registry| registry.iter().map(|entry| entry.language).collect())
        .unwrap_or_default()
}

/// Tabella del motore per un alias dell'utente.
pub fn tables_json(alias: &str) -> Option<String> {
    REGISTRY.read().ok()?.iter().find_map(|entry| {
        entry
            .language
            .alias
            .eq_ignore_ascii_case(alias)
            .then(|| entry.json.clone())
    })
}

pub(crate) fn by_alias(alias: &str) -> Option<&'static Language> {
    REGISTRY.read().ok()?.iter().find_map(|entry| {
        entry
            .language
            .alias
            .eq_ignore_ascii_case(alias)
            .then_some(entry.language)
    })
}

pub(crate) fn by_extension(extension: &str) -> Option<&'static Language> {
    REGISTRY.read().ok()?.iter().rev().find_map(|entry| {
        entry
            .language
            .extensions
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(extension))
            .then_some(entry.language)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Style;
    use crate::engine::Lexer;
    use crate::style::style_bytes;

    fn styles_of(spec: &UserLanguageSpec, text: &str) -> Vec<u8> {
        let lexer = Lexer::from_tables(&spec.tables_json(), &spec.alias()).expect("lexer");
        style_bytes(text, text.len(), &lexer)
    }

    fn style_at(styles: &[u8], text: &str, needle: &str) -> Style {
        let at = text.find(needle).expect("needle");
        Style::from_id(styles[at]).unwrap()
    }

    #[test]
    fn template_parses_and_colours_every_category() {
        let spec = UserLanguageSpec::parse(TEMPLATE).expect("modello valido");
        let text = "se x = 10 /* blocco */ stampa(\"ciao\") // nota\nintero y\n";
        let styles = styles_of(&spec, text);
        assert_eq!(style_at(&styles, text, "se "), Style::Keyword);
        assert_eq!(style_at(&styles, text, "10"), Style::Number);
        assert_eq!(style_at(&styles, text, "/* blocco"), Style::Comment);
        assert_eq!(style_at(&styles, text, "stampa"), Style::Builtin);
        assert_eq!(style_at(&styles, text, "\"ciao"), Style::String);
        assert_eq!(style_at(&styles, text, "// nota"), Style::CommentLine);
        assert_eq!(style_at(&styles, text, "intero"), Style::KeywordType);
        assert_eq!(style_at(&styles, text, "= 10"), Style::Operator);
        assert_eq!(style_at(&styles, text, "x ="), Style::Default);
    }

    #[test]
    fn keywords_respect_word_boundaries_and_case_option() {
        let mut spec = UserLanguageSpec::parse(TEMPLATE).unwrap();
        let text = "sempre SE se #include\n";
        spec.keywords = vec!["se".into(), "#include".into()];
        let styles = styles_of(&spec, text);
        assert_eq!(style_at(&styles, text, "sempre"), Style::Default);
        assert_eq!(style_at(&styles, text, "SE"), Style::Default);
        assert_eq!(style_at(&styles, text, "se #"), Style::Keyword);
        assert_eq!(style_at(&styles, text, "#include"), Style::Keyword);
        spec.case_insensitive = true;
        let styles = styles_of(&spec, text);
        assert_eq!(style_at(&styles, text, "SE"), Style::Keyword);
    }

    #[test]
    fn unterminated_string_and_comment_do_not_swallow_too_much() {
        let spec = UserLanguageSpec::parse(TEMPLATE).unwrap();
        let text = "\"aperta\nse\n";
        let styles = styles_of(&spec, text);
        assert_eq!(style_at(&styles, text, "se"), Style::Keyword);
        let text = "x /* mai chiuso\nse\n";
        let styles = styles_of(&spec, text);
        assert_eq!(style_at(&styles, text, "se\n"), Style::Comment);
    }

    #[test]
    fn invalid_specs_are_rejected_with_a_reason() {
        assert!(UserLanguageSpec::parse("name = \"\"\nextensions = [\"x\"]").is_err());
        assert!(UserLanguageSpec::parse("name = \"A\"\nextensions = []").is_err());
        assert!(
            UserLanguageSpec::parse("name = \"A\"\nextensions = [\"a\"]\nkeyword = []").is_err()
        );
        assert!(
            UserLanguageSpec::parse(
                "name = \"A\"\nextensions = [\"a\"]\nblock_comment = [\"/*\", \"\"]"
            )
            .is_err()
        );
    }

    #[test]
    fn registry_overrides_builtin_extensions() {
        let mut spec = UserLanguageSpec::parse(TEMPLATE).unwrap();
        spec.name = "Rust mio".into();
        spec.extensions = vec!["rs".into(), ".MIO".into()];
        replace_all(&[spec]);
        assert_eq!(
            crate::languages::by_extension(".rs").map(|l| l.alias),
            Some("user-rust-mio")
        );
        assert_eq!(
            crate::languages::by_extension(".mio").map(|l| l.display),
            Some("Rust mio")
        );
        assert!(tables_json("user-rust-mio").is_some());
        replace_all(&[]);
        assert_eq!(
            crate::languages::by_extension(".rs").map(|l| l.alias),
            Some("rust")
        );
    }
}
