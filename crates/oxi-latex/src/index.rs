//! Shared LaTeX analysis snapshot, ported from `core/latex_index.py`.
//!
//! The index is pure Rust: the caller supplies sources (path + text), and the
//! crate scans them with `annotations`, `tokenizer`, `labels` and
//! `environment_balance`.  There is no cache here; the caller owns revision
//! keys and invalidation.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;

use crate::annotations::{Token, scan_annotations};
use crate::labels::{LabelDefinition, LabelSource, label_contexts};
use crate::mask_latex_comments;
use crate::tokenizer::{scan_bib_entries, scan_bibitems, scan_document};

fn word_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[\p{L}\p{N}_\\]{2,}").expect("constant regex is valid"))
}

fn line_starts(text: &str) -> (Vec<usize>, Vec<usize>) {
    let mut char_starts = vec![0usize];
    let mut byte_starts = vec![0usize];
    for (char_index, (byte_index, character)) in text.char_indices().enumerate() {
        if character == '\n' {
            char_starts.push(char_index + 1);
            byte_starts.push(byte_index + 1);
        }
    }
    (char_starts, byte_starts)
}

/// One source in the snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedSource {
    pub path: Option<PathBuf>,
    pub text: String,
    /// Comments masked with spaces, so offsets match the editor buffer.
    pub code: String,
    /// Character offsets of line starts.
    pub line_starts: Vec<usize>,
    /// Byte offsets of line starts, for fast line slicing.
    pub byte_line_starts: Vec<usize>,
}

impl IndexedSource {
    pub fn new(path: Option<PathBuf>, text: impl Into<String>) -> Self {
        let text = text.into();
        let (line_starts, byte_line_starts) = line_starts(&text);
        Self {
            path,
            code: mask_latex_comments(&text),
            line_starts,
            byte_line_starts,
            text,
        }
    }

    /// Zero-based line containing a character offset.
    pub fn line_for_offset(&self, offset: usize) -> usize {
        self.line_starts
            .partition_point(|&start| start <= offset)
            .saturating_sub(1)
    }

    /// Text of a zero-based line, without its line ending.
    pub fn line_text(&self, line: usize) -> &str {
        let Some(&start) = self.byte_line_starts.get(line) else {
            return "";
        };
        let end = self
            .byte_line_starts
            .get(line + 1)
            .copied()
            .unwrap_or(self.text.len());
        self.text[start..end]
            .trim_end_matches('\n')
            .trim_end_matches('\r')
    }
}

/// A label or reference occurrence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnotationItem {
    pub kind: String,
    pub key: String,
    pub start: usize,
    pub end: usize,
    pub command_start: usize,
    pub line: usize,
    pub file: Option<PathBuf>,
}

/// A sectioning command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub kind: String,
    pub name: String,
    /// Riga di inizio (0-based).
    pub line: usize,
    /// Fine esclusiva del sottoalbero (0-based): prossima sezione a
    /// livello ≤ questa, o fine file.
    pub end_line: usize,
    /// Offset in caratteri del `\` iniziale nella sorgente.
    pub start_offset: usize,
    pub level: u8,
    pub signature: String,
    pub icon: &'static str,
    pub file: Option<PathBuf>,
}

/// A custom command or environment declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomDeclaration {
    pub name: String,
    pub kind: &'static str,
    pub line: usize,
    pub file: Option<PathBuf>,
    pub signature: String,
}

/// A citation occurrence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitationOccurrence {
    pub key: String,
    pub line: usize,
    pub column: usize,
    pub file: Option<PathBuf>,
}

fn section_level(kind: &str) -> u8 {
    match kind {
        "part" => 1,
        "chapter" => 2,
        "section" => 3,
        "subsection" => 4,
        "subsubsection" => 5,
        "paragraph" => 6,
        "subparagraph" => 7,
        _ => 3,
    }
}

fn section_icon(kind: &str) -> &'static str {
    match kind {
        "part" => "📚",
        "chapter" => "📖",
        _ => "§",
    }
}

fn signature(source: &IndexedSource, line: usize) -> String {
    source.line_text(line).trim().chars().take(80).collect()
}

/// Immutable analysis snapshot shared by the LaTeX services.
#[derive(Debug, Clone, Default)]
pub struct LatexIndex {
    pub sources: Vec<IndexedSource>,
    pub definitions: Vec<AnnotationItem>,
    pub references: Vec<AnnotationItem>,
    pub sections: Vec<Section>,
    pub packages: BTreeSet<String>,
    pub custom_environments: BTreeSet<String>,
    pub custom_commands: Vec<String>,
    pub custom_command_completions: Vec<String>,
    pub custom_declarations: Vec<CustomDeclaration>,
    pub hypertargets: BTreeSet<String>,
    pub citation_references: BTreeSet<String>,
    pub citation_occurrences: Vec<CitationOccurrence>,
    pub bibtex_keys: BTreeSet<String>,
    /// Dettaglio compatto `autore anno` per chiave (popup citazioni).
    pub bibtex_details: std::collections::HashMap<String, String>,
    pub duplicates: Vec<AnnotationItem>,
    pub unused: Vec<AnnotationItem>,
    pub undefined: Vec<AnnotationItem>,
    pub labels: BTreeSet<String>,
    pub label_contexts: Vec<(String, String)>,
}

impl LatexIndex {
    /// Build the index from the given sources; later sources may be `.bib`.
    pub fn build(sources: Vec<IndexedSource>, current_path: Option<PathBuf>) -> Self {
        let mut index = LatexIndex {
            sources,
            ..LatexIndex::default()
        };
        let mut completions: BTreeSet<String> = BTreeSet::new();

        for source in &index.sources {
            let annotations = scan_annotations(&source.code, true, true);
            for Token {
                kind,
                key,
                start,
                end,
                command_start,
            } in annotations.tokens
            {
                let item = AnnotationItem {
                    kind: kind.to_string(),
                    key,
                    start,
                    end,
                    command_start,
                    line: source.line_for_offset(command_start),
                    file: source.path.clone(),
                };
                if kind == "label" {
                    index.definitions.push(item);
                } else {
                    index.references.push(item);
                }
            }

            let spans = scan_document(&source.code);
            let first_section = index.sections.len();
            for section in spans.sections {
                let line = source.line_for_offset(section.offset);
                index.sections.push(Section {
                    level: section_level(&section.kind),
                    icon: section_icon(&section.kind),
                    signature: signature(source, line),
                    kind: section.kind,
                    name: section.name,
                    line,
                    end_line: usize::MAX,
                    start_offset: section.offset,
                    file: source.path.clone(),
                });
            }
            // Post-pass per sorgente: fine del sottoalbero di ogni
            // sezione = prossima sezione a livello ≤, o fine file.
            let total_lines = if source.text.ends_with('\n') && !source.text.is_empty() {
                source.byte_line_starts.len() - 1
            } else {
                source.byte_line_starts.len()
            };
            for i in first_section..index.sections.len() {
                let level = index.sections[i].level;
                let mut end = total_lines;
                for next in &index.sections[i + 1..] {
                    if next.level <= level {
                        end = next.line;
                        break;
                    }
                }
                index.sections[i].end_line = end;
            }
            index.packages.extend(spans.packages);
            index
                .custom_environments
                .extend(spans.custom_environments.iter().map(|env| env.name.clone()));
            index.hypertargets.extend(spans.hypertargets);

            for occurrence in annotations.citations {
                if occurrence.key.is_empty() || occurrence.key == "*" {
                    continue;
                }
                index.citation_references.insert(occurrence.key.clone());
                index.citation_occurrences.push(CitationOccurrence {
                    key: occurrence.key,
                    line: source.line_for_offset(occurrence.start),
                    column: occurrence.column,
                    file: source.path.clone(),
                });
            }

            for definition in spans.custom_commands {
                let line = source.line_for_offset(definition.offset);
                index.custom_declarations.push(CustomDeclaration {
                    name: definition.name.clone(),
                    kind: "command",
                    line,
                    file: source.path.clone(),
                    signature: signature(source, line),
                });
                if let Some(arguments) = definition.arguments {
                    let mut completion = definition.name.clone();
                    if definition.has_default {
                        completion.push_str("[]");
                    }
                    for _ in 0..(arguments - usize::from(definition.has_default)) {
                        completion.push_str("{}");
                    }
                    completion.push_str("?1");
                    completions.insert(completion);
                } else {
                    completions.insert(definition.name);
                }
            }
            for environment in spans.custom_environments {
                let line = source.line_for_offset(environment.offset);
                index.custom_declarations.push(CustomDeclaration {
                    name: environment.name,
                    kind: "environment",
                    line,
                    file: source.path.clone(),
                    signature: signature(source, line),
                });
            }

            index.bibtex_keys.extend(scan_bib_entries(&source.code));
            index.bibtex_keys.extend(scan_bibitems(&source.code));
            bib_details(&source.code, &mut index.bibtex_details);
            if !spans.bibliography_references.is_empty() {
                if let Some(path) = &source.path {
                    load_bibliographies(
                        &mut index.bibtex_keys,
                        &mut index.bibtex_details,
                        path,
                        &spans.bibliography_references,
                    );
                }
            }
        }

        index.custom_commands = completions.iter().cloned().collect();
        index.custom_command_completions = index.custom_commands.clone();

        let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
        let mut group_by_key: HashMap<String, usize> = HashMap::new();
        for (position, definition) in index.definitions.iter().enumerate() {
            match group_by_key.get(&definition.key) {
                Some(group) => groups[*group].1.push(position),
                None => {
                    group_by_key.insert(definition.key.clone(), groups.len());
                    groups.push((definition.key.clone(), vec![position]));
                }
            }
        }
        let defined: HashSet<&str> = groups.iter().map(|(key, _)| key.as_str()).collect();
        let referenced: HashSet<&str> = index
            .references
            .iter()
            .map(|item| item.key.as_str())
            .collect();
        for (_, positions) in &groups {
            for position in positions.iter().skip(1) {
                index.duplicates.push(index.definitions[*position].clone());
            }
        }
        for (key, positions) in &groups {
            if !referenced.contains(key.as_str()) {
                index.unused.push(index.definitions[positions[0]].clone());
            }
        }
        for reference in &index.references {
            if !defined.contains(reference.key.as_str()) {
                index.undefined.push(reference.clone());
            }
        }
        index.labels = groups.iter().map(|(key, _)| key.clone()).collect();

        let definitions: Vec<LabelDefinition<'_>> = index
            .definitions
            .iter()
            .map(|item| LabelDefinition {
                key: &item.key,
                file: item.file.as_deref(),
                command_start: item.command_start,
            })
            .collect();
        let sources: Vec<LabelSource<'_>> = index
            .sources
            .iter()
            .map(|source| LabelSource {
                path: source.path.as_deref(),
                text: &source.text,
            })
            .collect();
        index.label_contexts = label_contexts(&definitions, &sources);

        let _ = current_path;
        index
    }

    /// Words (2+ word characters or backslashes), sorted case-insensitively.
    pub fn document_words(&self) -> Vec<String> {
        let mut words: BTreeSet<String> = BTreeSet::new();
        for source in &self.sources {
            if source
                .path
                .as_ref()
                .and_then(|path| path.extension())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("bib"))
            {
                continue;
            }
            for found in word_re().find_iter(&source.code) {
                words.insert(found.as_str().to_string());
            }
        }
        let mut words: Vec<String> = words.into_iter().collect();
        words.sort_by_key(|word| word.to_lowercase());
        words
    }

    /// Words of the current source (all sources when `current` is `None`).
    pub fn current_document_words(&self, current: Option<&Path>) -> Vec<String> {
        for source in &self.sources {
            let matches = match (current, source.path.as_deref()) {
                (Some(current), Some(path)) => path == current,
                (None, None) => true,
                _ => false,
            };
            if !matches {
                continue;
            }
            if source
                .path
                .as_ref()
                .and_then(|path| path.extension())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("bib"))
            {
                continue;
            }
            let mut words: Vec<String> = word_re()
                .find_iter(&source.code)
                .map(|found| found.as_str().to_string())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            words.sort_by_key(|word| word.to_lowercase());
            return words;
        }
        Vec::new()
    }

    /// Balance problems, in source order.
    pub fn balance_issues(&self) -> Vec<crate::checks::BalanceIssue> {
        let mut issues = Vec::new();
        for source in &self.sources {
            issues.extend(crate::checks::environment_balance(&source.code));
        }
        issues
    }
}

/// Dettagli `autore anno` dalle voci BibTeX (popup citazioni upstream).
fn bib_details(text: &str, details: &mut std::collections::HashMap<String, String>) {
    for (key, entry) in oxi_bibtex::parse_bibtex_entries(text) {
        let author = entry.author.split(" and ").next().unwrap_or("");
        let author = author.split_whitespace().collect::<Vec<_>>().join(" ");
        let label = [author.as_str(), entry.year.trim()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if !label.is_empty() {
            details.insert(key, label);
        }
    }
}

fn load_bibliographies(
    keys: &mut BTreeSet<String>,
    details: &mut std::collections::HashMap<String, String>,
    source_path: &Path,
    references: &[String],
) {
    let Some(base) = source_path.parent() else {
        return;
    };
    for name in references {
        let candidate = base.join(name);
        let mut candidates = vec![candidate.clone()];
        if candidate
            .extension()
            .is_none_or(|extension| !extension.eq_ignore_ascii_case("bib"))
        {
            candidates.push(PathBuf::from(format!("{}.bib", candidate.display())));
            candidates.push(candidate.with_extension("bib"));
        }
        for path in candidates {
            if !path.is_file() {
                continue;
            }
            if let Ok(bytes) = fs::read(&path) {
                let text = String::from_utf8_lossy(&bytes);
                keys.extend(scan_bib_entries(&text));
                bib_details(&text, details);
            }
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn bibitem_keys_are_citable() {
        let keys = crate::tokenizer::scan_bibitems(
            "\\begin{thebibliography}{9}\n\\bibitem{knuth84} Knuth.\n\\bibitem[Lam{\\'e}94]{ lamport94 } Lamport.\n\\setlength{\\bibitemsep}{0pt}\n\\end{thebibliography}",
        );
        assert_eq!(
            keys.into_iter().collect::<Vec<_>>(),
            ["knuth84", "lamport94"]
        );
    }

    use super::*;

    fn source(text: &str) -> IndexedSource {
        IndexedSource::new(None, text)
    }

    #[test]
    fn sections_and_labels_are_located_by_line() {
        let index = LatexIndex::build(
            vec![source(
                "\\section{Intro}\n\\label{sec:intro}\n\\section{Next}\n\\ref{sec:intro}\n",
            )],
            None,
        );
        assert_eq!(index.sections.len(), 2);
        assert_eq!(index.sections[0].line, 0);
        assert_eq!(index.sections[1].line, 2);
        assert_eq!(index.sections[0].end_line, 2);
        assert_eq!(index.sections[1].end_line, 4);
        assert_eq!(index.sections[0].start_offset, 0);
        assert_eq!(index.definitions.len(), 1);
        assert_eq!(index.definitions[0].line, 1);
        assert_eq!(index.references.len(), 1);
        assert!(index.unused.is_empty());
        assert!(index.undefined.is_empty());
        assert_eq!(
            index.label_contexts,
            vec![("sec:intro".to_string(), "sezione".to_string())]
        );
    }

    #[test]
    fn duplicates_unused_and_undefined_follow_python_order() {
        let index = LatexIndex::build(
            vec![source("\\label{a}\\label{a}\\label{b}\n\\ref{b}\\ref{c}\n")],
            None,
        );
        assert_eq!(index.duplicates.len(), 1);
        assert_eq!(index.duplicates[0].key, "a");
        assert_eq!(index.unused.len(), 1);
        assert_eq!(index.unused[0].key, "a");
        assert_eq!(index.undefined.len(), 1);
        assert_eq!(index.undefined[0].key, "c");
    }

    #[test]
    fn custom_commands_build_completions() {
        let index = LatexIndex::build(
            vec![source(
                "\\newcommand{\\foo}[2][x]{#1}\n\\newenvironment{bar}{}{}\n",
            )],
            None,
        );
        assert!(index.custom_commands.contains(&"\\foo[]{}?1".to_string()));
        assert!(index.custom_environments.contains("bar"));
        assert_eq!(index.custom_declarations.len(), 2);
    }

    #[test]
    fn document_words_skip_bib_sources() {
        let index = LatexIndex::build(
            vec![
                source("alfa beta alfa\n"),
                IndexedSource::new(Some(PathBuf::from("refs.bib")), "@book{x, title={zzz}}\n"),
            ],
            None,
        );
        assert_eq!(
            index.document_words(),
            vec!["alfa".to_string(), "beta".to_string()]
        );
    }
}
