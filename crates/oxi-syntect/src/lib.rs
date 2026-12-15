//! Spike: syntect come backend di sintassi alternativo.
//!
//! `default-fancy` usa `fancy-regex` (Rust puro), non Oniguruma. Le grammatiche
//! sono quelle Sublime/TextMate incluse in syntect, non Pygments: i confini dei
//! token cambiano per costruzione.
//!
//! Questo crate **non è cablato** in OxiPad: serve a misurare copertura e
//! prestazioni prima di decidere se sostituire o affiancare `oxi-syntax`.

#![forbid(unsafe_code)]

use syntect::easy::ScopeRegionIterator;
use syntect::parsing::{ParseState, ScopeStack, SyntaxSet};

/// Stile ridotto, allineato ai 17 stili di `oxi_syntax::Style`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Style {
    #[default]
    Default,
    Keyword,
    KeywordType,
    Builtin,
    Comment,
    DocString,
    String,
    Number,
    Operator,
    Function,
    Class,
    Decorator,
    Namespace,
    Preprocessor,
    Escape,
    Error,
    CommentLine,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyntectError {
    UnknownLanguage(String),
    Parse(String),
}

impl std::fmt::Display for SyntectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownLanguage(alias) => write!(f, "linguaggio syntect sconosciuto: {alias}"),
            Self::Parse(error) => write!(f, "syntect: {error}"),
        }
    }
}

impl std::error::Error for SyntectError {}

fn extension(alias: &str) -> Option<&'static str> {
    Some(match alias {
        "go" => "go",
        "rust" => "rs",
        "php" => "php",
        "swift" => "swift",
        "kotlin" => "kt",
        "scala" => "scala",
        "dart" => "dart",
        "r" => "r",
        "haskell" => "hs",
        "elixir" => "ex",
        "julia" => "jl",
        "toml" => "toml",
        _ => return None,
    })
}

/// Syntax set predefinito, caricato una volta sola (decompressione e
/// parsing costano decine di ms e diversi MB a ogni caricamento).
fn syntax_set() -> &'static SyntaxSet {
    static SET: std::sync::OnceLock<SyntaxSet> = std::sync::OnceLock::new();
    SET.get_or_init(SyntaxSet::load_defaults_newlines)
}

/// Linguaggi della 2.3.0 effettivamente presenti nel syntax set di syntect.
pub fn available_languages() -> Vec<&'static str> {
    let set = syntax_set();
    [
        "go", "rust", "php", "swift", "kotlin", "scala", "dart", "r", "haskell", "elixir", "julia",
        "toml",
    ]
    .into_iter()
    .filter(|alias| {
        extension(alias)
            .and_then(|extension| set.find_syntax_by_extension(extension))
            .is_some()
    })
    .collect()
}

fn classify(scope: &str) -> Style {
    if scope.contains("comment") {
        if scope.contains("line") {
            Style::CommentLine
        } else if scope.contains("doc") {
            Style::DocString
        } else {
            Style::Comment
        }
    } else if scope.contains("string.escape") || scope.contains("constant.character.escape") {
        Style::Escape
    } else if scope.contains("string") {
        Style::String
    } else if scope.contains("constant.numeric") {
        Style::Number
    } else if scope.contains("constant") {
        Style::Builtin
    } else if scope.contains("keyword.type") || scope.contains("storage.type") {
        Style::KeywordType
    } else if scope.contains("keyword") || scope.contains("storage") {
        Style::Keyword
    } else if scope.contains("preprocessor") {
        Style::Preprocessor
    } else if scope.contains("entity.name.function") {
        Style::Function
    } else if scope.contains("entity.name.class")
        || scope.contains("entity.name.type")
        || scope.contains("entity.name.struct")
    {
        Style::Class
    } else if scope.contains("entity.name.namespace") || scope.contains("entity.name.module") {
        Style::Namespace
    } else if scope.contains("entity.name.decorator") {
        Style::Decorator
    } else if scope.contains("support") || scope.contains("variable.language") {
        Style::Builtin
    } else if scope.contains("invalid") {
        Style::Error
    } else if scope.contains("operator") {
        Style::Operator
    } else {
        Style::Default
    }
}

/// Evidenzia `text` restituendo un byte di stile per byte UTF-8.
pub fn style_bytes(alias: &str, text: &str) -> Result<Vec<u8>, SyntectError> {
    let extension =
        extension(alias).ok_or_else(|| SyntectError::UnknownLanguage(alias.to_string()))?;
    let set = syntax_set();
    let syntax = set
        .find_syntax_by_extension(extension)
        .ok_or_else(|| SyntectError::UnknownLanguage(alias.to_string()))?;
    let mut state = ParseState::new(syntax);
    let mut stack = ScopeStack::new();
    let mut styles = vec![Style::Default as u8; text.len()];
    let mut line_start = 0usize;
    for line in text.split_inclusive('\n') {
        let ops = state
            .parse_line(line, &set)
            .map_err(|error| SyntectError::Parse(error.to_string()))?;
        for (region, operation) in ScopeRegionIterator::new(&ops, line) {
            stack
                .apply(operation)
                .map_err(|error| SyntectError::Parse(error.to_string()))?;
            let scope = stack
                .as_slice()
                .last()
                .map(ToString::to_string)
                .unwrap_or_default();
            let style = classify(&scope);
            let start = line_start + line[..].find(region).unwrap_or(0);
            let end = (start + region.len()).min(text.len());
            if start < end {
                styles[start..end].fill(style as u8);
            }
        }
        line_start += line.len();
    }
    Ok(styles)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_tokens_get_semantic_styles() {
        let code = "// nota\nfn main() { let x = 42; let s = \"ciao\"; }\n";
        let styles = style_bytes("rust", code).unwrap();
        assert_eq!(styles.len(), code.len());
        assert!(
            styles.contains(&(Style::CommentLine as u8))
                || styles.contains(&(Style::Comment as u8))
        );
        assert!(styles.contains(&(Style::Keyword as u8)));
        assert!(styles.contains(&(Style::Number as u8)));
        assert!(styles.contains(&(Style::String as u8)));
    }

    #[test]
    fn coverage_and_unknown_languages() {
        let available = available_languages();
        assert!(available.contains(&"rust"));
        assert!(!available.is_empty());
        assert!(matches!(
            style_bytes("cobol", "x"),
            Err(SyntectError::UnknownLanguage(_))
        ));
    }
}
