//! Language metadata for the Pygments-backed languages, ported from
//! `editor/lexers.py` (`_PYGMENTS_EXT_MAP` and `get_comment_chars`).

/// One Pygments language known to the editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Language {
    /// Pygments alias (`go`, `rust`, `php`, ...).
    pub alias: &'static str,
    /// Display name stored in `editor._current_language`.
    pub display: &'static str,
    /// Extensions including the leading dot, lower-case.
    pub extensions: &'static [&'static str],
    pub line_comment: &'static str,
    /// Opening/closing block comment; the fallback is Python's `("#", "")`.
    pub block_comment: (&'static str, &'static str),
}

const fn language(
    alias: &'static str,
    display: &'static str,
    extensions: &'static [&'static str],
    line_comment: &'static str,
    block_comment: (&'static str, &'static str),
) -> Language {
    Language {
        alias,
        display,
        extensions,
        line_comment,
        block_comment,
    }
}

/// The 12 languages handled by the Pygments lexer.
pub const LANGUAGES: &[Language] = &[
    language("go", "Go", &[".go"], "//", ("/*", "*/")),
    language("rust", "Rust", &[".rs"], "//", ("/*", "*/")),
    language("php", "PHP", &[".php", ".phtml"], "//", ("/*", "*/")),
    language("swift", "Swift", &[".swift"], "//", ("/*", "*/")),
    language("kotlin", "Kotlin", &[".kt", ".kts"], "//", ("/*", "*/")),
    language("scala", "Scala", &[".scala"], "//", ("/*", "*/")),
    language("dart", "Dart", &[".dart"], "//", ("/*", "*/")),
    language("r", "R", &[".r"], "#", ("#", "")),
    language("haskell", "Haskell", &[".hs", ".lhs"], "--", ("{-", "-}")),
    language("elixir", "Elixir", &[".ex", ".exs"], "#", ("#", "")),
    language("julia", "Julia", &[".jl"], "#", ("#=", "=#")),
    language("toml", "TOML", &[".toml"], "#", ("#", "")),
];

pub fn by_alias(alias: &str) -> Option<&'static Language> {
    let alias = alias.to_lowercase();
    LANGUAGES.iter().find(|language| language.alias == alias)
}

pub fn by_extension(extension: &str) -> Option<&'static Language> {
    let extension = extension.to_lowercase();
    LANGUAGES
        .iter()
        .find(|language| language.extensions.contains(&extension.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_and_extensions_are_unique() {
        let mut aliases = std::collections::HashSet::new();
        let mut extensions = std::collections::HashSet::new();
        for language in LANGUAGES {
            assert!(aliases.insert(language.alias));
            for extension in language.extensions {
                assert!(extensions.insert(*extension), "{extension}");
            }
        }
        assert_eq!(LANGUAGES.len(), 12);
    }

    #[test]
    fn lookups_are_case_insensitive() {
        assert_eq!(by_alias("RUST").map(|l| l.display), Some("Rust"));
        assert_eq!(by_extension(".PHTML").map(|l| l.alias), Some("php"));
        assert_eq!(by_extension(".txt"), None);
    }
}
