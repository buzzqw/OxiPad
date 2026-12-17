//! Preset Function List per-linguaggio: pattern regex per riga che
//! estraggono simboli (funzioni, classi, titoli) per l'outline.
//!
//! Schema JSON compatibile con l'upstream (`config/function_list/*.json`
//! nel repo upstream): i file dell'utente in
//! `$OXIPAD_HOME/config/function_list/` (o `~/.config/oxipad/...`) sono
//! caricati e vincono su quelli inclusi a parità di `language`.
//! I preset inclusi in `assets/function_list/` sono quelli dell'upstream.

use std::path::Path;

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct FlPattern {
    pub regex: String,
    pub kind: String,
    #[serde(default = "default_name_group")]
    pub name_group: usize,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub level: usize,
}

fn default_name_group() -> usize {
    1
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)] // display_name/lexer_names/hierarchical: schema upstream, UI futura.
pub struct FlPreset {
    pub language: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub extensions: Vec<String>,
    #[serde(default)]
    pub lexer_names: Vec<String>,
    #[serde(default)]
    pub hierarchical: bool,
    #[serde(default)]
    pub patterns: Vec<FlPattern>,
}

/// Simbolo estratto da un preset: nome già decorato con l'icona.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetSymbol {
    pub name: String,
    pub kind: String,
    /// Riga 0-based.
    pub line: usize,
    /// Livello 1-based per l'indentazione dell'outline.
    pub level: u8,
}

const BUNDLED: &[&str] = &[
    include_str!("../../../assets/function_list/bash.json"),
    include_str!("../../../assets/function_list/c_cpp.json"),
    include_str!("../../../assets/function_list/csharp.json"),
    include_str!("../../../assets/function_list/css.json"),
    include_str!("../../../assets/function_list/go.json"),
    include_str!("../../../assets/function_list/html.json"),
    include_str!("../../../assets/function_list/java.json"),
    include_str!("../../../assets/function_list/javascript.json"),
    include_str!("../../../assets/function_list/kotlin.json"),
    include_str!("../../../assets/function_list/latex.json"),
    include_str!("../../../assets/function_list/lua.json"),
    include_str!("../../../assets/function_list/markdown.json"),
    include_str!("../../../assets/function_list/perl.json"),
    include_str!("../../../assets/function_list/php.json"),
    include_str!("../../../assets/function_list/python.json"),
    include_str!("../../../assets/function_list/r.json"),
    include_str!("../../../assets/function_list/ruby.json"),
    include_str!("../../../assets/function_list/rust.json"),
    include_str!("../../../assets/function_list/sql.json"),
    include_str!("../../../assets/function_list/swift.json"),
    include_str!("../../../assets/function_list/typescript.json"),
    include_str!("../../../assets/function_list/yaml.json"),
];

/// Preset inclusi nel binario (JSON validi per costruzione: un
/// fallimento di parse qui è un bug, si degrada a lista vuota).
///
/// Il parse dei 22 JSON avviene una sola volta: prima veniva rifatto a
/// ogni aggiornamento dell'outline.
#[must_use]
pub fn bundled_presets() -> Vec<FlPreset> {
    static PARSED: std::sync::LazyLock<Vec<FlPreset>> = std::sync::LazyLock::new(|| {
        BUNDLED
            .iter()
            .filter_map(|text| serde_json::from_str(text).ok())
            .collect()
    });
    PARSED.clone()
}

/// Preset utente da una directory `*.json` (quelli non parsabili sono
/// ignorati: un preset rotto non deve bloccare l'outline).
#[must_use]
pub fn load_preset_dir(dir: &Path) -> Vec<FlPreset> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
    files.sort();
    files
        .iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .filter_map(|path| {
            let text = std::fs::read_to_string(path).ok()?;
            serde_json::from_str(&text).ok()
        })
        .collect()
}

/// Tutti i preset applicabili: quelli utente vincono per `language`.
#[must_use]
pub fn all_presets(user_dir: &Path) -> Vec<FlPreset> {
    let mut presets = load_preset_dir(user_dir);
    let user_languages: std::collections::HashSet<String> = presets
        .iter()
        .map(|preset| preset.language.clone())
        .collect();
    presets.extend(
        bundled_presets()
            .into_iter()
            .filter(|preset| !user_languages.contains(preset.language.as_str())),
    );
    presets
}

/// Preset per estensione file (case-insensitive), se non disabilitato.
#[must_use]
pub fn preset_for_extension<'a>(
    presets: &'a [FlPreset],
    extension: &str,
    disabled: &std::collections::HashSet<String>,
) -> Option<&'a FlPreset> {
    let extension = extension.to_ascii_lowercase();
    presets
        .iter()
        .filter(|preset| !disabled.contains(&preset.language))
        .find(|preset| {
            preset
                .extensions
                .iter()
                .any(|ext| ext.eq_ignore_ascii_case(&extension))
        })
}

/// Estrae i simboli del testo con i pattern del preset, riga per
/// riga (come upstream): ordinati per (riga, ordine del pattern).
/// Regex compilata una volta per sorgente e riusata tra i refresh
/// dell'outline (i pattern dei preset inclusi sono costanti).
fn compiled_preset_regex(pattern: &str) -> Option<std::sync::Arc<fancy_regex::Regex>> {
    static CACHE: std::sync::LazyLock<
        std::sync::Mutex<
            std::collections::HashMap<String, Option<std::sync::Arc<fancy_regex::Regex>>>,
        >,
    > = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let mut cache = CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(entry) = cache.get(pattern) {
        return entry.clone();
    }
    let compiled = fancy_regex::Regex::new(pattern)
        .ok()
        .map(std::sync::Arc::new);
    cache.insert(pattern.to_string(), compiled.clone());
    compiled
}

#[must_use]
pub fn preset_symbols(text: &str, preset: &FlPreset) -> Vec<PresetSymbol> {
    let compiled: Vec<Option<std::sync::Arc<fancy_regex::Regex>>> = preset
        .patterns
        .iter()
        .map(|pattern| compiled_preset_regex(&pattern.regex))
        .collect();
    let mut symbols = Vec::new();
    for (line_index, line) in text.lines().enumerate() {
        for (pattern, regex) in preset.patterns.iter().zip(compiled.iter()) {
            let Some(regex) = regex else { continue };
            let Ok(Some(captures)) = regex.captures(line) else {
                continue;
            };
            let Some(name_match) = captures.get(pattern.name_group) else {
                continue;
            };
            let name = name_match.as_str().trim();
            if name.is_empty() {
                continue;
            }
            let display = if pattern.icon.is_empty() {
                name.to_string()
            } else {
                format!("{} {name}", pattern.icon)
            };
            symbols.push(PresetSymbol {
                name: display,
                kind: pattern.kind.clone(),
                line: line_index,
                level: pattern.level.min(9) as u8,
            });
            // Come upstream: il primo pattern che corrisponde chiude la riga.
            break;
        }
    }
    symbols
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_upstream_preset_compiles() {
        let presets = bundled_presets();
        assert_eq!(presets.len(), 22);
        for preset in &presets {
            for pattern in &preset.patterns {
                assert!(
                    fancy_regex::Regex::new(&pattern.regex).is_ok(),
                    "{}: {}",
                    preset.language,
                    pattern.regex
                );
            }
        }
    }

    #[test]
    fn bundled_presets_parse_and_extract() {
        let presets = bundled_presets();
        assert!(presets.len() >= 6, "preset inclusi: {}", presets.len());
        let no_disabled = std::collections::HashSet::new();
        let python = preset_for_extension(&presets, "py", &no_disabled).expect("preset python");
        let symbols = preset_symbols(
            "def foo():\n    pass\nclass Bar:\n    def m(self):\n",
            python,
        );
        assert_eq!(symbols.len(), 3);
        assert_eq!(symbols[0].kind, "function");
        assert_eq!(symbols[0].line, 0);

        let md = preset_for_extension(&presets, "md", &no_disabled).expect("preset markdown");
        let symbols = preset_symbols("# Titolo\ntesto\n### Sotto\n", md);
        assert_eq!(symbols.len(), 2);
        assert_eq!(symbols[0].level, 1);
        assert_eq!(symbols[1].level, 3);
    }

    #[test]
    fn code_presets_extract_impl_traits_and_generics() {
        let presets = bundled_presets();
        let no_disabled = std::collections::HashSet::new();
        let rust = preset_for_extension(&presets, "rs", &no_disabled).expect("preset rust");
        let symbols = preset_symbols(
            "pub struct Foo;\nimpl Foo {\n    pub fn bar(&self) {}\n}\nmacro_rules! m {}\n",
            rust,
        );
        let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
        assert!(names.iter().any(|name| name.contains("Foo")), "{names:?}");
        assert!(names.iter().any(|name| name.contains("bar")), "{names:?}");
        assert!(names.iter().any(|name| name.contains('m')), "{names:?}");

        let ts = preset_for_extension(&presets, "ts", &no_disabled).expect("preset ts");
        let symbols = preset_symbols(
            "export interface User {}\nexport class Service {\n  run() {}\n}\nconst load = async () => {};\n",
            ts,
        );
        let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
        assert!(names.iter().any(|name| name.contains("User")), "{names:?}");
        assert!(
            names.iter().any(|name| name.contains("Service")),
            "{names:?}"
        );
        assert!(names.iter().any(|name| name.contains("run")), "{names:?}");
        assert!(names.iter().any(|name| name.contains("load")), "{names:?}");

        let go = preset_for_extension(&presets, "go", &no_disabled).expect("preset go");
        let symbols = preset_symbols(
            "func (s *Service) Run[T any](x T) {}\nfunc Map[T any](xs []T) {}\n",
            go,
        );
        let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
        assert!(names.iter().any(|name| name.contains("Run")), "{names:?}");
        assert!(names.iter().any(|name| name.contains("Map")), "{names:?}");
    }

    #[test]
    fn disabled_preset_is_skipped() {
        let presets = bundled_presets();
        let disabled: std::collections::HashSet<String> =
            ["python".to_string()].into_iter().collect();
        assert!(preset_for_extension(&presets, "py", &disabled).is_none());
    }
}
