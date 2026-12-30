//! LaTeX project resolution, ported from `core/latex_project.py`.
//!
//! The crate is pure Rust: root detection (`% !TEX root`, subfiles, latexmkrc,
//! `\documentclass`, ancestor `main.tex`, directory scan), include collection,
//! magic comments and output paths.  It reads files, but never touches Qt or
//! Files are decoded as UTF-8 with replacement characters. The structures
//! searched here (commands, comments and `\input` references) are ASCII, so
//! the encoding choice does not affect them.

#![forbid(unsafe_code)]

use std::borrow::Cow;
use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use oxi_latex::strip_latex_comments;
use regex::Regex;

const TEX_EXTENSIONS: [&str; 3] = ["tex", "ltx", "latex"];
const MAX_ANCESTOR_DEPTH: usize = 8;

fn root_marker() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // INVARIANT: constant pattern, exercised by the unit tests.
    RE.get_or_init(|| {
        Regex::new(
            r"(?im)^[ \t]*%[ \t]*!TEX[ \t]+root[ \t]*(?:=|:)[ \t]*(?P<path>[^%\r\n]+?)[ \t]*$",
        )
        .expect("constant regex is valid")
    })
}

fn documentclass() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)\\documentclass(?:\s*\[[^]]*\])?\s*\{").expect("constant regex is valid")
    })
}

fn subfiles_root() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)\\documentclass\s*\[\s*([^,\]]+?)\s*(?:,[^\]]*)?\]\s*\{\s*subfiles\s*\}")
            .expect("constant regex is valid")
    })
}

fn latexmk_root() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?i)(?:root_filename|default_files)\s*=\s*(?:\(\s*)?['"]([^'"(),\s]+)"#)
            .expect("constant regex is valid")
    })
}

fn include_input() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"\\(?:input|include|subfile)\*?\s*\{([^}]+)\}|\\(?:import|subimport|includefrom|subincludefrom|inputfrom|subinputfrom)\*?\s*\{([^}]*)\}\s*\{([^}]+)\}",
        )
        .expect("constant regex is valid")
    })
}

fn tex_program() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?im)^[ \t]*%[ \t]*!TEX[ \t]+(?:TS-)?program[ \t]*=[ \t]*(?P<program>[A-Za-z0-9_.-]+)[ \t]*$",
        )
        .expect("constant regex is valid")
    })
}

fn bib_program() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?im)^[ \t]*%[ \t]*!BIB[ \t]+program[ \t]*=[ \t]*(?P<program>bibtex|biber)[ \t]*$",
        )
        .expect("constant regex is valid")
    })
}

fn spellcheck() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?im)^[ \t]*%[ \t]*!TEX[ \t]+spellcheck[ \t]*=[ \t]*(?P<language>[A-Za-z][A-Za-z0-9_-]*)[ \t]*$",
        )
        .expect("constant regex is valid")
    })
}

fn tex_encoding() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)%\s*!TEX\s+encoding\s*=\s*([-\w.]+)").expect("constant regex is valid")
    })
}

fn coding_marker() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"coding[:=]\s*([-\w.]+)").expect("constant regex is valid"))
}

/// First 4096 bytes of `text` without splitting a UTF-8 character.
fn head(text: &str) -> &str {
    let mut end = text.len().min(4096);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

fn lexical_normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() && !path.is_absolute() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Absolute path with `.`/`..` collapsed; symlinks are resolved when the path
/// exists, like Python's `Path.resolve()`.
pub fn resolved(path: &Path) -> PathBuf {
    if let Ok(canonical) = fs::canonicalize(path) {
        return canonical;
    }
    if path.is_absolute() {
        lexical_normalize(path)
    } else {
        let Ok(cwd) = std::env::current_dir() else {
            return lexical_normalize(path);
        };
        lexical_normalize(&cwd.join(path))
    }
}

fn expand_user(reference: &Path) -> PathBuf {
    let Some(raw) = reference.to_str() else {
        return reference.to_path_buf();
    };
    if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\"))
        && let Some(home) = home_dir()
    {
        return home.join(rest);
    }
    if raw == "~"
        && let Some(home) = home_dir()
    {
        return home;
    }
    reference.to_path_buf()
}

/// Resolve `reference` against `base_dir` (a directory, not a file).
pub fn resolve_relative_path(base_dir: &Path, reference: &Path) -> PathBuf {
    let reference = expand_user(reference);
    if reference.is_absolute() {
        resolved(&reference)
    } else {
        resolved(&base_dir.join(reference))
    }
}

const MAX_PROJECT_READ_BYTES: u64 = 16 * 1024 * 1024;

fn read_text_limited(path: &Path, limit: u64) -> String {
    use std::io::Read;
    let Ok(file) = fs::File::open(path) else {
        return String::new();
    };
    let mut bytes = Vec::new();
    if file.take(limit).read_to_end(&mut bytes).is_err() {
        return String::new();
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn read_text(path: &Path) -> String {
    read_text_limited(path, MAX_PROJECT_READ_BYTES)
}

fn read_stripped(path: &Path) -> String {
    strip_latex_comments(&read_text(path))
}

/// Solo i primi 256 KB decodificati: `\documentclass` sta nel
/// preambolo, e su un candidato da GB la lettura integrale (fatta a
/// ogni calcolo del contesto menu) era l'ennesima copia del file.
fn read_stripped_head(path: &Path) -> String {
    use std::io::Read;
    let mut bytes = Vec::new();
    if let Ok(mut file) = fs::File::open(path) {
        let _ = file.by_ref().take(256 * 1024).read_to_end(&mut bytes);
    }
    strip_latex_comments(&String::from_utf8_lossy(&bytes))
}

fn has_tex_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            TEX_EXTENSIONS
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

/// Existing candidate for a TeX reference, trying the TeX extensions.
pub fn tex_candidate(base_dir: &Path, reference: &str) -> PathBuf {
    let path = resolve_relative_path(base_dir, Path::new(reference));
    let extensions: &[&str] = if has_tex_extension(&path) {
        &[]
    } else {
        &TEX_EXTENSIONS
    };
    if path.is_file() {
        return path;
    }
    for extension in extensions {
        let mut candidate = path.clone().into_os_string();
        candidate.push(".");
        candidate.push(extension);
        let candidate = PathBuf::from(candidate);
        if candidate.is_file() {
            return resolved(&candidate);
        }
    }
    if path.extension().is_none() {
        return path.with_extension("tex");
    }
    path
}

/// `directory` and its ancestors, stopping at home or after `MAX_ANCESTOR_DEPTH`.
fn ancestors_bounded(directory: &Path) -> Vec<PathBuf> {
    let home = home_dir();
    let mut out = Vec::new();
    let mut current = directory.to_path_buf();
    let mut depth = 0;
    loop {
        out.push(current.clone());
        if home.as_deref() == Some(current.as_path())
            || current.parent() == Some(current.as_path())
            || depth >= MAX_ANCESTOR_DEPTH
        {
            break;
        }
        let Some(parent) = current.parent() else {
            break;
        };
        current = parent.to_path_buf();
        depth += 1;
    }
    out
}

fn is_document_root(path: &Path) -> bool {
    let stripped = read_stripped_head(path);
    documentclass().is_match(&stripped)
}

fn scan_root(current: &Path) -> Option<PathBuf> {
    let start_dir = current.parent()?;
    for directory in ancestors_bounded(start_dir) {
        let mut candidates: Vec<PathBuf> = Vec::new();
        for extension in TEX_EXTENSIONS {
            let Ok(entries) = fs::read_dir(&directory) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path
                    .extension()
                    .and_then(|value| value.to_str())
                    .is_some_and(|value| value.eq_ignore_ascii_case(extension))
                    && path.is_file()
                {
                    candidates.push(path);
                }
            }
        }
        candidates.sort_by_key(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().to_lowercase())
                .unwrap_or_default()
        });
        candidates.dedup();
        let roots: Vec<PathBuf> = candidates
            .into_iter()
            .filter(|p| is_document_root(p))
            .collect();
        if roots.is_empty() {
            continue;
        }
        if directory == start_dir {
            return roots.first().map(|path| resolved(path));
        }
        for candidate in roots {
            if collect_included_files(&candidate, 5)
                .iter()
                .any(|included| resolved(included) == current)
            {
                return Some(resolved(&candidate));
            }
        }
    }
    None
}

/// Determine the project root, with the same priority as the Python oracle.
pub fn resolve_project_root(current_file: &Path, content: Option<&str>) -> PathBuf {
    let current = resolved(current_file);
    // Mai copiare il contenuto: su un documento mappato da GB questa
    // funzione gira anche per-frame (contesto menu) e la copia era
    // l'intero file a ogni tick.
    let source: Cow<str> = match content {
        Some(text) => Cow::Borrowed(text),
        // Solo testa: root marker, subfiles e \documentclass stanno nel
        // preambolo; leggere un file da GB qui bloccava la UI.
        None => Cow::Owned(read_text_limited(&current, 256 * 1024)),
    };

    if let Some(marker) = root_marker().captures(head(&source))
        && let Some(reference) = marker.name("path")
    {
        let candidate = tex_candidate(
            current.parent().unwrap_or(Path::new("")),
            reference.as_str().trim(),
        );
        if candidate.is_file() {
            return resolved(&candidate);
        }
    }

    for directory in ancestors_bounded(current.parent().unwrap_or(Path::new(""))) {
        let latexmkrc = directory.join(".latexmkrc");
        if !latexmkrc.is_file() {
            continue;
        }
        if let Some(found) = latexmk_root().captures(&read_text(&latexmkrc))
            && let Some(reference) = found.get(1)
        {
            let candidate = tex_candidate(&directory, reference.as_str());
            if candidate.is_file() {
                return resolved(&candidate);
            }
        }
        break;
    }

    // `\documentclass`/`subfiles` sono direttive di preambolo: basta
    // la testa (256 KB), niente copia ripulita dell'intero documento.
    let mut scan_end = source.len().min(256 * 1024);
    while !source.is_char_boundary(scan_end) {
        scan_end -= 1;
    }
    let stripped = strip_latex_comments(&source[..scan_end]);

    if let Some(found) = subfiles_root().captures(&stripped)
        && let Some(reference) = found.get(1)
    {
        let candidate = tex_candidate(
            current.parent().unwrap_or(Path::new("")),
            reference.as_str().trim(),
        );
        if candidate.is_file() {
            return resolved(&candidate);
        }
    }

    if documentclass().is_match(&stripped) {
        return current;
    }

    for directory in ancestors_bounded(current.parent().unwrap_or(Path::new(""))) {
        for extension in TEX_EXTENSIONS {
            let main = directory.join(format!("main.{extension}"));
            if main.is_file() {
                return resolved(&main);
            }
        }
    }

    scan_root(&current).unwrap_or(current)
}

/// `root_file` followed by every included source, in visit order.
pub fn collect_included_files(root_file: &Path, max_depth: usize) -> Vec<PathBuf> {
    let root = resolved(root_file);
    if !root.is_file() {
        return Vec::new();
    }

    let root_dir = root.parent().map(resolved);
    fn resolve_include(
        base_dir: &Path,
        reference: &str,
        root_dir: Option<&Path>,
    ) -> Option<PathBuf> {
        let reference = reference.trim();
        if reference.is_empty() {
            return None;
        }
        let candidate = base_dir.join(reference);
        let mut options = vec![candidate.clone()];
        if candidate.extension().is_none() {
            for extension in TEX_EXTENSIONS {
                options.push(candidate.with_extension(extension));
            }
        }
        options.into_iter().find_map(|option| {
            let resolved = resolved(&option);
            if !resolved.is_file() {
                return None;
            }
            // Nessun include fuori dalla cartella del progetto (es.
            // `\input{/etc/passwd}` o `../../../segreto`).
            if let Some(root_dir) = root_dir
                && !resolved.starts_with(root_dir)
            {
                return None;
            }
            Some(resolved)
        })
    }

    fn collect(
        path: &Path,
        depth: usize,
        max_depth: usize,
        root_dir: Option<&Path>,
        visited: &mut HashSet<PathBuf>,
        result: &mut Vec<PathBuf>,
    ) {
        if depth > max_depth || !visited.insert(path.to_path_buf()) {
            return;
        }
        result.push(path.to_path_buf());
        let stripped = read_stripped(path);
        for found in include_input().captures_iter(&stripped) {
            let (directory, reference) = if let Some(simple) = found.get(1) {
                (
                    path.parent().unwrap_or(Path::new("")).to_path_buf(),
                    simple.as_str(),
                )
            } else {
                let Some(directory) = found.get(2) else {
                    continue;
                };
                let Some(reference) = found.get(3) else {
                    continue;
                };
                (
                    path.parent()
                        .unwrap_or(Path::new(""))
                        .join(directory.as_str().trim()),
                    reference.as_str(),
                )
            };
            if let Some(included) = resolve_include(&directory, reference, root_dir) {
                collect(&included, depth + 1, max_depth, root_dir, visited, result);
            }
        }
    }

    let mut visited = HashSet::new();
    let mut result = Vec::new();
    collect(
        &root,
        0,
        max_depth,
        root_dir.as_deref(),
        &mut visited,
        &mut result,
    );
    result
}

fn fontspec_package() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"\\(?:usepackage|RequirePackage)(?:\s*\[[^\]]*\])?\s*\{[^}]*\bfontspec\b[^}]*\}",
        )
        .expect("constant regex is valid")
    })
}

/// True se il preambolo carica `fontspec`: pdfLaTeX si rifiuta con un
/// errore fatale, serve XeLaTeX/LuaLaTeX. Scansione limitata ai primi
/// 64 KiB (il preambolo sta in testa al documento).
pub fn document_needs_unicode_engine(content: &str) -> bool {
    let mut end = content.len().min(65_536);
    while !content.is_char_boundary(end) {
        end -= 1;
    }
    fontspec_package().is_match(&content[..end])
}

/// `% !TeX program = ...` / `% !TeX TS-program = ...`, normalized.
pub fn detect_latex_program(content: Option<&str>) -> Option<String> {
    let content = content?;
    let found = tex_program().captures(head(content))?;
    let program = found.name("program")?.as_str().trim().to_lowercase();
    let program = program.strip_suffix(".exe").unwrap_or(&program);
    (!program.is_empty()).then(|| program.to_string())
}

/// `% !BIB program = bibtex|biber`.
pub fn detect_bibliography_program(content: Option<&str>) -> Option<String> {
    let content = content?;
    let found = bib_program().captures(head(content))?;
    Some(found.name("program")?.as_str().trim().to_lowercase())
}

/// `% !TEX spellcheck = it_IT` reduced to the base language (`it`).
pub fn detect_spellcheck_language(content: Option<&str>) -> Option<String> {
    let content = content?;
    let found = spellcheck().captures(head(content))?;
    let language = found.name("language")?.as_str().trim().to_lowercase();
    let base = language.split(['_', '-']).next().unwrap_or("");
    (!base.is_empty()).then(|| base.to_string())
}

/// Encoding requested by a BOM or an in-file coding marker.
pub fn detect_source_encoding(path: &Path) -> String {
    use std::io::Read;
    let Ok(mut file) = fs::File::open(path) else {
        return "utf-8".to_string();
    };
    let mut bytes = Vec::with_capacity(4096);
    if file.by_ref().take(4096).read_to_end(&mut bytes).is_err() {
        return "utf-8".to_string();
    }
    let prefix = &bytes[..bytes.len().min(4096)];
    if prefix.starts_with(b"\xef\xbb\xbf") {
        return "utf-8-sig".to_string();
    }
    if prefix.starts_with(b"\xff\xfe") || prefix.starts_with(b"\xfe\xff") {
        return "utf-16".to_string();
    }
    let ascii: String = prefix
        .iter()
        .map(|&byte| {
            if byte.is_ascii() {
                byte as char
            } else {
                '\u{fffd}'
            }
        })
        .collect();
    let Some(found) = tex_encoding()
        .captures(&ascii)
        .or_else(|| coding_marker().captures(&ascii))
    else {
        return "utf-8".to_string();
    };
    let name = found
        .get(1)
        .map(|value| value.as_str().trim().to_lowercase());
    match name.as_deref() {
        Some("utf8") => "utf-8".to_string(),
        Some("latin1" | "iso8859-1" | "iso-8859-1") => "latin-1".to_string(),
        Some("ansi") => "cp1252".to_string(),
        Some(other) if !other.is_empty() => other.to_string(),
        _ => "utf-8".to_string(),
    }
}

/// Directory of the build artifacts; a relative override is resolved against
/// the root's directory.
pub fn get_output_directory(root_file: &Path, output_dir: Option<&Path>) -> PathBuf {
    let root = resolved(root_file);
    match output_dir {
        None => root.parent().unwrap_or(Path::new("")).to_path_buf(),
        Some(output) => resolve_relative_path(root.parent().unwrap_or(Path::new("")), output),
    }
}

/// PDF path produced by the root document.
pub fn expected_pdf_path(root_file: &Path, output_dir: Option<&Path>) -> PathBuf {
    let root = resolved(root_file);
    let stem = root
        .file_stem()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_default();
    get_output_directory(&root, output_dir).join(format!("{stem}.pdf"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magic_comments_are_normalized() {
        assert_eq!(
            detect_latex_program(Some("% !TeX program = XeLaTeX.EXE\n")),
            Some("xelatex".to_string())
        );
        assert_eq!(
            detect_latex_program(Some("% !TEX TS-program = lualatex\n")),
            Some("lualatex".to_string())
        );
        assert_eq!(
            detect_latex_program(Some("\\documentclass{article}\n")),
            None
        );
        assert_eq!(
            detect_bibliography_program(Some("% !BIB program = Biber\n")),
            Some("biber".to_string())
        );
        assert_eq!(
            detect_bibliography_program(Some("% !BIB program = bibtex8\n")),
            None
        );
        assert_eq!(
            detect_spellcheck_language(Some("% !TEX spellcheck = it_IT\n")),
            Some("it".to_string())
        );
        assert_eq!(
            detect_spellcheck_language(Some("% !TEX spellcheck = en-GB\n")),
            Some("en".to_string())
        );
        assert!(document_needs_unicode_engine(
            "\\usepackage{fontspec}\n\\setmainfont{Atkinson}\n"
        ));
        assert!(document_needs_unicode_engine(
            "\\usepackage[no-math]{fontspec,unicode-math}\n"
        ));
        assert!(!document_needs_unicode_engine(
            "\\usepackage{geometry}\n% richiede fontspec più sotto\n"
        ));
        assert!(!document_needs_unicode_engine("\\documentclass{article}\n"));
    }

    #[test]
    fn output_paths_follow_the_root() {
        let root = Path::new("/tmp/project/main.tex");
        assert_eq!(
            expected_pdf_path(root, None),
            PathBuf::from("/tmp/project/main.pdf")
        );
        assert_eq!(
            get_output_directory(root, Some(Path::new("build"))),
            PathBuf::from("/tmp/project/build")
        );
    }

    #[test]
    fn relative_references_are_joined_and_normalized() {
        let base = Path::new("/tmp/project/chapters");
        assert_eq!(
            resolve_relative_path(base, Path::new("../main.tex")),
            PathBuf::from("/tmp/project/main.tex")
        );
        assert_eq!(
            resolve_relative_path(base, Path::new("section.tex")),
            PathBuf::from("/tmp/project/chapters/section.tex")
        );
    }
}
