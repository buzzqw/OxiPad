//! Esportazione documento in DOCX/ODT/HTML/TeX.
//!
//! Port di `MainWindow._export_text_as` / `action_export_as`
//! (NotePadPQ 2.3.0): HTML con wrap del testo (il percorso con
//! `markdown`+`htmldocx` di upstream non ha equivalente Rust e ricade
//! su pandoc), gli altri formati via subprocess `pandoc` con timeout
//! di 30 s. Estensioni fuori dall'elenco del dialogo NotePadPQ
//! scrivono il testo grezzo (compatibilità con i vecchi salvataggi).

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::process::CancelHandle;

/// Formato di input pandoc per estensione sorgente (con punto,
/// minuscola), come `_PANDOC_IN` upstream; default `markdown`.
#[must_use]
pub fn pandoc_input_format(src_ext: &str) -> &'static str {
    match src_ext.to_ascii_lowercase().as_str() {
        ".md" | ".markdown" => "markdown",
        ".html" | ".htm" => "html",
        ".rst" => "rst",
        ".tex" | ".latex" => "latex",
        ".org" => "org",
        ".textile" => "textile",
        _ => "markdown",
    }
}

fn escape_html(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            _ => escaped.push(character),
        }
    }
    escaped
}

/// Converte `content` (letto come `fmt_in`) nel formato suggerito
/// dall'estensione di `dest`. Errori in italiano pronti per la statusbar.
pub fn export_text_as(content: &str, fmt_in: &str, dest: &Path) -> Result<(), String> {
    export_text_as_cancellable(content, fmt_in, dest, &CancelHandle::new())
}

/// Come [`export_text_as`]; `cancel` uccide pandoc.
pub fn export_text_as_cancellable(
    content: &str,
    fmt_in: &str,
    dest: &Path,
    cancel: &CancelHandle,
) -> Result<(), String> {
    let ext = dest
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "html" | "htm" => {
            let full = format!(
                "<!DOCTYPE html><html><head><meta charset='utf-8'>\
                 <style>body{{font-family:serif;font-size:12pt;line-height:1.5;\
                 max-width:860px;margin:40px auto;padding:0 20px}}</style>\
                 </head><body><pre>{}</pre></body></html>",
                escape_html(content)
            );
            fs::write(dest, full).map_err(|error| error.to_string())
        }
        "docx" | "odt" | "tex" => export_via_pandoc(content, fmt_in, dest, &ext, cancel),
        _ => fs::write(dest, content).map_err(|error| error.to_string()),
    }
}

fn export_via_pandoc(
    content: &str,
    fmt_in: &str,
    dest: &Path,
    ext: &str,
    cancel: &CancelHandle,
) -> Result<(), String> {
    let suffix = if fmt_in == "markdown" { ".md" } else { ".txt" };
    // Nome unico: due esportazioni nello stesso processo (test in parallelo,
    // o una nuova dopo un annullamento) non devono cancellarsi il file.
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.subsec_nanos());
    let tmp_path = std::env::temp_dir().join(format!(
        "oxipad-export-{}-{sequence}-{nanos}{suffix}",
        std::process::id()
    ));
    let write_result = fs::write(&tmp_path, content);
    if let Err(error) = write_result {
        return Err(error.to_string());
    }
    let fmt_out = if ext == "tex" { "latex" } else { ext };
    let args = [
        "-f".to_string(),
        fmt_in.to_string(),
        "-t".to_string(),
        fmt_out.to_string(),
        tmp_path.to_string_lossy().into_owned(),
        "-o".to_string(),
        dest.to_string_lossy().into_owned(),
    ];
    let result =
        crate::process::run_cancellable("pandoc", &args, None, Duration::from_secs(30), cancel);
    let _ = fs::remove_file(&tmp_path);
    match result {
        Ok(output) if output.success() => Ok(()),
        Ok(output) => {
            let message = output.stderr.trim();
            Err(if message.is_empty() {
                format!("pandoc uscita {:?}", output.status)
            } else {
                message.to_string()
            })
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            // Come upstream (markdown + htmldocx), senza pandoc il Markdown
            // viene convertito in Rust puro. Gli altri formati di ingresso
            // non hanno un ripiego strutturale e restano un errore chiaro.
            if fmt_in == "markdown" {
                match ext {
                    "docx" => return crate::markdown_doc::write_docx(content, dest),
                    "odt" => return crate::markdown_doc::write_odt(content, dest),
                    "tex" => return crate::markdown_doc::write_latex(content, dest),
                    _ => {}
                }
            }
            Err(
                "Pandoc non trovato. Installalo per abilitare la conversione documenti."
                    .to_string(),
            )
        }
        Err(error) => Err(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp(tag: &str, name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("oxipad-export-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    #[test]
    fn input_format_mapping_matches_notepadpq() {
        assert_eq!(pandoc_input_format(".md"), "markdown");
        assert_eq!(pandoc_input_format(".TEX"), "latex");
        assert_eq!(pandoc_input_format(".html"), "html");
        assert_eq!(pandoc_input_format(".py"), "markdown");
        assert_eq!(pandoc_input_format(""), "markdown");
    }

    #[test]
    fn html_export_wraps_and_escapes() {
        let dest = temp("html", "out.html");
        export_text_as("<b>ciao</b> & <x>", "markdown", &dest).unwrap();
        let body = fs::read_to_string(&dest).unwrap();
        assert!(body.contains("<pre>&lt;b&gt;ciao&lt;/b&gt; &amp; &lt;x&gt;</pre>"));
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
    }

    #[test]
    fn tex_export_converts_with_pandoc_or_reports_it_missing() {
        let dest = temp("tex", "out.tex");
        match export_text_as("# Ciao\n", "markdown", &dest) {
            Ok(()) => {
                let body = fs::read_to_string(&dest).unwrap();
                assert!(body.contains("Ciao"), "output pandoc: {body}");
            }
            Err(message) => {
                assert!(message.contains("Pandoc"), "errore atteso: {message}");
            }
        }
        fs::remove_dir_all(dest.parent().unwrap()).unwrap();
    }
}
