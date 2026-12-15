//! Pulizia dei file ausiliari LaTeX, portata da
//! `core/build_manager.py` (`clean_aux_files`, `clean_stale_aux_files`,
//! `is_stale_aux_error`).

use std::path::{Path, PathBuf};

/// Ausiliari rimossi da «Pulisci file ausiliari».
pub const AUX_EXTENSIONS: &[&str] = &[
    ".aux",
    ".log",
    ".out",
    ".toc",
    ".lof",
    ".lot",
    ".bbl",
    ".blg",
    ".bcf",
    ".run.xml",
    ".synctex.gz",
    ".fls",
    ".fdb_latexmk",
    ".nav",
    ".snm",
    ".vrb",
    ".idx",
    ".ind",
    ".ilg",
    ".glo",
    ".gls",
    ".glg",
    ".acn",
    ".acr",
    ".alg",
];

/// Ausiliari che, se corrotti, giustificano un solo tentativo di ricompilazione.
pub const STALE_AUX_EXTENSIONS: &[&str] = &[".aux", ".toc", ".lot", ".lof", ".out"];

/// Rimuove gli ausiliari della build `base` (es. `/tmp/doc` per `doc.tex`).
///
/// Con `keep_synctex` il file `.synctex.gz` resta: senza, saltare da e verso
/// il PDF non funziona più. Restituisce i nomi dei file rimossi.
pub fn clean_aux_files(base: &Path, keep_synctex: bool) -> Vec<String> {
    remove_extensions(base, AUX_EXTENSIONS, |extension| {
        keep_synctex && extension == ".synctex.gz"
    })
}

/// Rimuove solo gli ausiliari che possono restare corrotti tra due build.
pub fn clean_stale_aux_files(base: &Path) -> Vec<String> {
    remove_extensions(base, STALE_AUX_EXTENSIONS, |_| false)
}

fn remove_extensions(base: &Path, extensions: &[&str], skip: impl Fn(&str) -> bool) -> Vec<String> {
    let mut removed = Vec::new();
    for extension in extensions {
        if skip(extension) {
            continue;
        }
        let name = format!(
            "{}{extension}",
            base.file_name().unwrap_or_default().to_string_lossy()
        );
        let candidate = base.with_file_name(name);
        if candidate.is_file() && std::fs::remove_file(&candidate).is_ok() {
            removed.push(
                candidate
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
            );
        }
    }
    removed
}

/// Riconosce un errore fatale causato da `.aux`/`.toc`/`.lot`/`.lof`/`.out`
/// corrotti. La firma fatale deve riguardare un ausiliario: un errore del
/// sorgente non deve provocare una pulizia inutile.
#[must_use]
pub fn is_stale_aux_error(output: &str) -> bool {
    const FATAL: &[&str] = &[
        "missing \\begin{document}",
        "extra }",
        "runaway argument",
        "emergency stop",
        "file ended while scanning use of",
    ];
    const FILES: &[&str] = &[".aux", ".toc", ".lot", ".lof", ".out"];
    const HINTS: &[&str] = &[
        ".aux",
        ".toc",
        ".lot",
        ".lof",
        ".out",
        "\\@input",
        "\\@writefile",
        "\\contentsline",
        "\\@starttoc",
        "\\addtocontents",
    ];
    let lines: Vec<&str> = output.lines().collect();
    for (index, line) in lines.iter().enumerate() {
        let lower = line.to_lowercase();
        if !FATAL.iter().any(|fatal| lower.contains(*fatal)) {
            continue;
        }
        if FILES.iter().any(|extension| lower.contains(*extension)) {
            return true;
        }
        let start = index.saturating_sub(30);
        let end = (index + 3).min(lines.len() - 1);
        let context = lines[start..=end].join("\n").to_lowercase();
        if HINTS.iter().any(|hint| context.contains(*hint)) {
            return true;
        }
    }
    false
}

/// Base dei file ausiliari: `doc.tex` → `doc`.
#[must_use]
pub fn auxiliary_base(path: &Path) -> PathBuf {
    path.with_extension("")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("oxipad-aux-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn clean_keeps_synctex_when_asked() {
        let root = temp("keep");
        let base = root.join("doc");
        for extension in [".aux", ".log", ".synctex.gz"] {
            std::fs::write(base.with_extension(&extension[1..]), "x").unwrap();
        }
        let removed = clean_aux_files(&base, true);
        assert!(removed.contains(&"doc.aux".to_string()));
        assert!(base.with_extension("synctex.gz").is_file());
        let removed = clean_aux_files(&base, false);
        assert!(removed.contains(&"doc.synctex.gz".to_string()));
        assert!(!base.with_extension("synctex.gz").exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn stale_cleanup_touches_only_toc_like_files() {
        let root = temp("stale");
        let base = root.join("doc");
        for extension in [".aux", ".toc", ".bbl", ".synctex.gz"] {
            std::fs::write(base.with_extension(&extension[1..]), "x").unwrap();
        }
        let removed = clean_stale_aux_files(&base);
        assert!(removed.contains(&"doc.aux".to_string()));
        assert!(removed.contains(&"doc.toc".to_string()));
        assert!(base.with_extension("bbl").is_file());
        assert!(base.with_extension("synctex.gz").is_file());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn recognizes_corrupted_aux_errors_only() {
        assert!(is_stale_aux_error(
            "! Missing \\begin{document}.\n<inserted text>\n<to be read again>\n./doc.aux:12:"
        ));
        assert!(is_stale_aux_error(
            "! Emergency stop.\n<argument> \\@starttoc\n"
        ));
        assert!(!is_stale_aux_error(
            "! Undefined control sequence.\nl.12 \\foo\n"
        ));
    }
}
