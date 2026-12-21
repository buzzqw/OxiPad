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

/// The languages handled by the Pygments lexer.  The first 12 are the ones
/// ported from upstream 2.3.0; the others are the file types exposed by
/// Documento › Linguaggio.
pub const LANGUAGES: &[Language] = &[
    language("go", "Go", &[".go"], "//", ("/*", "*/")),
    language("rust", "Rust", &[".rs"], "//", ("/*", "*/")),
    language("php", "PHP", &[".php", ".phtml"], "//", ("/*", "*/")),
    language("swift", "Swift", &[".swift"], "//", ("/*", "*/")),
    language("kotlin", "Kotlin", &[".kt", ".kts"], "//", ("/*", "*/")),
    language("scala", "Scala", &[".scala"], "//", ("/*", "*/")),
    language("dart", "Dart", &[".dart"], "//", ("/*", "*/")),
    language("r", "R", &[".r"], "#", ("#", "")),
    language(
        "ruby",
        "Ruby",
        &[".rb", ".rbw", ".rake", ".gemspec", ".rbx", ".duby"],
        "#",
        ("=begin", "=end"),
    ),
    language("haskell", "Haskell", &[".hs", ".lhs"], "--", ("{-", "-}")),
    language("elixir", "Elixir", &[".ex", ".exs"], "#", ("#", "")),
    language("julia", "Julia", &[".jl"], "#", ("#=", "=#")),
    language("toml", "TOML", &[".toml"], "#", ("#", "")),
    language(
        "bash",
        "Bash",
        &[".sh", ".bash", ".zsh", ".ksh", ".ebuild", ".eclass"],
        "#",
        ("#", ""),
    ),
    language("csharp", "C#", &[".cs"], "//", ("/*", "*/")),
    language(
        "cpp",
        "C++",
        &[
            ".c", ".cc", ".cp", ".cpp", ".cxx", ".c++", ".h", ".hh", ".hpp", ".hxx", ".h++",
            ".inl", ".ipp", ".tpp", ".cppm", ".ixx", ".mxx",
        ],
        "//",
        ("/*", "*/"),
    ),
    language("cmake", "CMake", &[".cmake"], "#", ("#[[", "]]")),
    language("css", "CSS", &[".css"], "", ("/*", "*/")),
    language("diff", "Diff", &[".diff", ".patch"], "", ("", "")),
    language(
        "html",
        "HTML",
        &[".html", ".htm", ".xhtml", ".xslt"],
        "",
        ("<!--", "-->"),
    ),
    language("ini", "INI", &[".ini", ".cfg", ".inf"], ";", (";", "")),
    language(
        "json",
        "JSON",
        &[".json", ".jsonl", ".ndjson", ".module", ".xc"],
        "",
        ("", ""),
    ),
    language("java", "Java", &[".java"], "//", ("/*", "*/")),
    language(
        "javascript",
        "JavaScript",
        &[".js", ".jsm", ".mjs", ".cjs", ".jsx"],
        "//",
        ("/*", "*/"),
    ),
    language("lua", "Lua", &[".lua", ".wlua"], "--", ("--[[", "]]")),
    language("make", "Makefile", &[".mk", ".mak"], "#", ("#", "")),
    language(
        "python",
        "Python",
        &[
            ".py", ".pyw", ".pyi", ".jy", ".sage", ".sc", ".bzl", ".tac", ".pye",
        ],
        "#",
        ("#", ""),
    ),
    language("sql", "SQL", &[".sql"], "--", ("/*", "*/")),
    language(
        "typescript",
        "TypeScript",
        &[".ts", ".tsx", ".mts", ".cts"],
        "//",
        ("/*", "*/"),
    ),
    language(
        "xml",
        "XML",
        &[
            ".xml", ".xsl", ".rss", ".xsd", ".wsdl", ".wsf", ".xbrl", ".pom", ".svg", ".lyx",
        ],
        "",
        ("<!--", "-->"),
    ),
    language("yaml", "YAML", &[".yaml", ".yml"], "#", ("#", "")),
    language("rst", "reStructuredText", &[".rst", ".rest"], "", ("", "")),
];

/// Cerca per alias; i linguaggi dell'utente ([`crate::user`]) prima.
pub fn by_alias(alias: &str) -> Option<&'static Language> {
    crate::user::by_alias(alias).or_else(|| {
        LANGUAGES
            .iter()
            .find(|language| language.alias.eq_ignore_ascii_case(alias))
    })
}

/// Cerca per estensione (con il punto); un linguaggio dell'utente vince
/// su quello predefinito con la stessa estensione.
pub fn by_extension(extension: &str) -> Option<&'static Language> {
    if let Some(language) = crate::user::by_extension(extension) {
        return Some(language);
    }
    LANGUAGES.iter().find(|language| {
        language
            .extensions
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(extension))
    })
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
        assert_eq!(LANGUAGES.len(), 32);
    }

    #[test]
    fn lookups_are_case_insensitive() {
        assert_eq!(by_alias("RUST").map(|l| l.display), Some("Rust"));
        assert_eq!(by_extension(".PHTML").map(|l| l.alias), Some("php"));
        assert_eq!(by_extension(".TXT"), None);
        assert_eq!(by_alias("python").map(|l| l.display), Some("Python"));
        assert_eq!(by_alias("ruby").map(|l| l.display), Some("Ruby"));
        assert_eq!(by_extension(".YML").map(|l| l.alias), Some("yaml"));
        assert_eq!(by_extension(".rb").map(|l| l.alias), Some("ruby"));
        assert_eq!(by_extension(".jsx").map(|l| l.alias), Some("javascript"));
        assert_eq!(by_extension(".tsx").map(|l| l.alias), Some("typescript"));
        assert_eq!(by_extension(".mts").map(|l| l.alias), Some("typescript"));
        assert_eq!(by_extension(".cts").map(|l| l.alias), Some("typescript"));
    }
}
