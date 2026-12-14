//! Struttura del documento LaTeX nell'anteprima quando non c'è il PDF,
//! come `_populate_structure_tree` di `ui/preview_panel.py`: sezioni
//! annidate, `\label` sotto la sezione che le contiene, conteggio di
//! figure e tabelle per file e un gruppo per file nei progetti a più
//! file.

use std::path::{Path, PathBuf};

use oxi_latex::index::LatexIndex;

/// Voci oltre le quali upstream tronca l'albero (`_MAX_TREE_ITEMS`).
pub const MAX_ITEMS: usize = 4_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    File,
    Section,
    Label,
    Count,
    Truncated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub depth: u8,
    pub kind: Kind,
    pub text: String,
    /// File e riga (0-based) a cui porta il clic.
    pub target: Option<(PathBuf, u64)>,
}

/// Righe dell'albero. `fallback` è il percorso del documento attivo, per
/// le voci della sorgente senza percorso (documento senza nome).
pub fn rows(index: &LatexIndex, fallback: Option<&Path>) -> Vec<Row> {
    let mut out = Vec::new();
    let multi = index.sources.len() > 1;
    let base = index
        .sources
        .first()
        .and_then(|source| source.path.as_deref())
        .and_then(Path::parent)
        .map(Path::to_path_buf);
    let min_level = index.sections.iter().map(|s| s.level).min().unwrap_or(0);
    let mut count = 0usize;
    for (position, source) in index.sources.iter().enumerate() {
        let path = source
            .path
            .clone()
            .or_else(|| fallback.map(Path::to_path_buf))
            .unwrap_or_default();
        let is_this = |file: &Option<PathBuf>| match file {
            Some(file) => same_file(file, &path),
            // Senza percorso: della sorgente principale.
            None => position == 0,
        };
        let top = if multi {
            let label = base
                .as_deref()
                .and_then(|base| path.strip_prefix(base).ok())
                .map_or_else(
                    || path.file_name().map(|n| n.to_string_lossy().into_owned()),
                    |relative| Some(relative.to_string_lossy().into_owned()),
                )
                .unwrap_or_default();
            out.push(Row {
                depth: 0,
                kind: Kind::File,
                text: label,
                target: Some((path.clone(), 0)),
            });
            1
        } else {
            0
        };
        // Sezioni ed etichette del file, in ordine di riga.
        let mut entries: Vec<(usize, Option<u8>, String)> = index
            .sections
            .iter()
            .filter(|section| is_this(&section.file))
            .map(|section| {
                (
                    section.line,
                    Some(section.level),
                    format!("{} {}", section.icon, section.name),
                )
            })
            .chain(
                index
                    .definitions
                    .iter()
                    .filter(|item| item.kind == "label" && is_this(&item.file))
                    .map(|item| (item.line, None, item.key.clone())),
            )
            .collect();
        entries.sort_by_key(|entry| (entry.0, entry.1.is_none()));
        let mut current: Option<u8> = None;
        for (line, level, text) in entries {
            if count >= MAX_ITEMS {
                out.push(Row {
                    depth: 0,
                    kind: Kind::Truncated,
                    text: format!("… (prime {MAX_ITEMS} voci)"),
                    target: None,
                });
                return out;
            }
            count += 1;
            let (depth, kind, text) = match level {
                Some(level) => {
                    let depth = top + level.saturating_sub(min_level);
                    current = Some(depth);
                    (depth, Kind::Section, text)
                }
                None => (
                    current.map_or(top, |depth| depth + 1),
                    Kind::Label,
                    format!("\\label{{{text}}}"),
                ),
            };
            out.push(Row {
                depth,
                kind,
                text,
                target: Some((path.clone(), line as u64)),
            });
        }
        // Commenti esclusi (`code` li maschera): meglio di upstream, che
        // contava anche le figure commentate.
        for (name, environment) in [("Figure", "figure"), ("Tabelle", "table")] {
            let found = source
                .code
                .matches(&format!("\\begin{{{environment}}}"))
                .count();
            if found > 0 {
                out.push(Row {
                    depth: top,
                    kind: Kind::Count,
                    text: format!("{name} ({found})"),
                    target: None,
                });
            }
        }
    }
    out
}

fn same_file(a: &Path, b: &Path) -> bool {
    a == b
        || match (a.canonicalize(), b.canonicalize()) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxi_latex::index::IndexedSource;

    #[test]
    fn sections_labels_and_counts_like_upstream() {
        let text = "\\section{Uno}\nCiao\n\\label{sec:uno}\n\\subsection{Due}\n\
                    \\begin{figure}x\\end{figure}\n% \\begin{figure} commentata\n\
                    \\begin{table}t\\end{table}\n\\section{Tre}\n\\label{sec:tre}\n";
        let index = LatexIndex::build(vec![IndexedSource::new(None, text)], None);
        let rows = rows(&index, Some(Path::new("/tmp/prova.tex")));
        let shown: Vec<(u8, &str)> = rows.iter().map(|r| (r.depth, r.text.as_str())).collect();
        assert_eq!(shown.len(), 7, "{shown:?}");
        assert!(shown[0].1.ends_with("Uno") && shown[0].0 == 0, "{shown:?}");
        assert_eq!(shown[1], (1, "\\label{sec:uno}"));
        assert!(shown[2].1.ends_with("Due") && shown[2].0 == 1, "{shown:?}");
        assert!(shown[3].1.ends_with("Tre") && shown[3].0 == 0, "{shown:?}");
        assert_eq!(shown[4], (1, "\\label{sec:tre}"));
        assert_eq!(
            shown[5],
            (0, "Figure (1)"),
            "la figura commentata non conta"
        );
        assert_eq!(shown[6], (0, "Tabelle (1)"));
        assert_eq!(
            rows[1].target,
            Some((PathBuf::from("/tmp/prova.tex"), 2)),
            "il clic porta alla riga dell'etichetta"
        );
    }

    #[test]
    fn project_files_are_grouped() {
        let main = IndexedSource::new(
            Some(PathBuf::from("/p/main.tex")),
            "\\section{Intro}\n\\input{cap1}\n",
        );
        let chapter = IndexedSource::new(
            Some(PathBuf::from("/p/cap/cap1.tex")),
            "\\section{Capitolo}\n\\label{cap}\n",
        );
        let index = LatexIndex::build(vec![main, chapter], Some(PathBuf::from("/p/main.tex")));
        let rows = rows(&index, None);
        let shown: Vec<(u8, &str)> = rows.iter().map(|r| (r.depth, r.text.as_str())).collect();
        assert_eq!(shown[0], (0, "main.tex"), "{shown:?}");
        assert!(
            shown[1].1.ends_with("Intro") && shown[1].0 == 1,
            "{shown:?}"
        );
        assert_eq!(shown[2], (0, "cap/cap1.tex"), "{shown:?}");
        assert!(
            shown[3].1.ends_with("Capitolo") && shown[3].0 == 1,
            "{shown:?}"
        );
        assert_eq!(shown[4], (2, "\\label{cap}"));
    }
}
