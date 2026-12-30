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
    let (chars, bytes) = crate::newline_offsets(text);
    let starts = |newlines: Vec<usize>| {
        std::iter::once(0)
            .chain(newlines.into_iter().map(|at| at + 1))
            .collect()
    };
    (starts(chars), starts(bytes))
}

/// One source in the snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedSource {
    pub path: Option<PathBuf>,
    /// Testo originale. [`LatexIndex::build`] lo svuota (con le mappe
    /// delle righe) a fine costruzione: dopo restano `path` e `code`.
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

    /// Byte offset in the original text for a character offset.
    pub fn byte_for_char(&self, offset: usize) -> usize {
        let line = self.line_for_offset(offset);
        let line_char = self.line_starts.get(line).copied().unwrap_or(0);
        let line_byte = self.byte_line_starts.get(line).copied().unwrap_or(0);
        let column = offset.saturating_sub(line_char);
        self.text
            .get(line_byte..)
            .and_then(|rest| rest.char_indices().nth(column))
            .map_or(self.text.len(), |(byte, _)| line_byte + byte)
    }

    /// Byte offset in the original text for a character column on a line.
    pub fn byte_for_line_col(&self, line: usize, column: usize) -> usize {
        let line_byte = self
            .byte_line_starts
            .get(line)
            .copied()
            .unwrap_or(self.text.len());
        self.text
            .get(line_byte..)
            .and_then(|rest| rest.char_indices().nth(column))
            .map_or_else(
                || self.raw_line_byte_range(line).1,
                |(byte, _)| line_byte + byte,
            )
    }

    /// `(start, end)` byte range of a line without its line ending.
    pub fn raw_line_byte_range(&self, line: usize) -> (usize, usize) {
        let Some(&start) = self.byte_line_starts.get(line) else {
            return (self.text.len(), self.text.len());
        };
        let end = self
            .byte_line_starts
            .get(line + 1)
            .copied()
            .unwrap_or(self.text.len());
        let bytes = self.text.as_bytes();
        let mut end = end.min(bytes.len());
        while end > start && matches!(bytes[end - 1], b'\n' | b'\r') {
            end -= 1;
        }
        (start.min(end), end)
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
    /// Character offsets in the source.
    pub start: usize,
    pub end: usize,
    pub command_start: usize,
    /// Byte offsets in the original text (for editor diagnostics).
    pub start_byte: usize,
    pub end_byte: usize,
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

/// A structural diagnostic produced while building the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckDiagnostic {
    pub file: Option<PathBuf>,
    pub start_byte: usize,
    pub end_byte: usize,
    pub error: bool,
    pub message: String,
}

/// A citation occurrence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitationOccurrence {
    pub key: String,
    /// Character offsets of the key in the source.
    pub start: usize,
    pub end: usize,
    /// Byte offsets of the key in the original text.
    pub start_byte: usize,
    pub end_byte: usize,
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
    /// `\index{…}` entries already used (direct or through a macro).
    pub index_entries: BTreeSet<String>,
    /// Problemi strutturali (ambienti, tabelle, TikZ) con offset byte.
    pub check_diagnostics: Vec<CheckDiagnostic>,
    /// Which command follows which in the document: `previous → next →
    /// count`, with `\begin{env}`/`\end{env}` as their own tokens.
    pub command_bigrams: HashMap<String, HashMap<String, u32>>,
}

/// Command tokens of `code` in order, as `(start, end, token)`: the name
/// with its backslash, `\begin{env}`/`\end{env}` whole.
pub fn command_tokens(code: &str) -> impl Iterator<Item = (usize, usize, &str)> {
    let bytes = code.as_bytes();
    let mut at = 0usize;
    std::iter::from_fn(move || {
        loop {
            let start = at + memchr::memchr(b'\\', bytes.get(at..)?)?;
            let mut end = start + 1;
            while end < bytes.len() && (bytes[end].is_ascii_alphabetic() || bytes[end] == b'@') {
                end += 1;
            }
            at = end.max(start + 2).min(bytes.len());
            if end == start + 1 {
                continue;
            }
            let name = &code[start..end];
            if (name == "\\begin" || name == "\\end") && bytes.get(end) == Some(&b'{') {
                let window_end = (end + 60).min(code.len());
                if let Some(close) = bytes[end..window_end].iter().position(|b| *b == b'}') {
                    let full = end + close + 1;
                    at = full;
                    return Some((start, full, &code[start..full]));
                }
            }
            return Some((start, end, name));
        }
    })
}

/// Successions of commands closer than `MAX_GAP` bytes.
fn command_bigrams(code: &str, bigrams: &mut HashMap<String, HashMap<String, u32>>) {
    const MAX_GAP: usize = 400;
    // Conta sulle fette del testo: le coppie distinte sono poche migliaia,
    // le occorrenze centinaia di migliaia.
    let mut counts: HashMap<(&str, &str), u32> = HashMap::new();
    let mut previous: Option<(usize, &str)> = None;
    for (start, end, token) in command_tokens(code) {
        if let Some((previous_end, previous_token)) = previous
            && start.saturating_sub(previous_end) <= MAX_GAP
        {
            *counts.entry((previous_token, token)).or_insert(0) += 1;
        }
        previous = Some((end, token));
    }
    for ((previous, next), count) in counts {
        *bigrams
            .entry(previous.to_string())
            .or_default()
            .entry(next.to_string())
            .or_insert(0) += count;
    }
}

/// What a user macro does with its first argument, read from its body:
/// `\hypertarget{#1}`, `\label{#1}`, `\index[…]{#1}`.
#[derive(Debug, Clone, Default)]
struct MacroEffects {
    target: bool,
    label: bool,
    index: bool,
}

fn macro_effects(body: &str) -> MacroEffects {
    let uses = |command: &str| {
        body.match_indices(command).any(|(at, _)| {
            let rest = &body[at + command.len()..];
            let rest = match rest.strip_prefix('[') {
                Some(inner) => inner.find(']').map_or(rest, |close| &inner[close + 1..]),
                None => rest,
            };
            rest.trim_start().starts_with("{#1}")
        })
    };
    MacroEffects {
        target: uses("\\hypertarget"),
        label: uses("\\label"),
        index: uses("\\index"),
    }
}

/// First mandatory argument of every `\name{…}` / `\name[…]{…}` in `code`
/// for all maker names in one pass, as
/// `(command byte start, content byte start, content byte end, maker index)`.
/// Args with nested braces, `#` or line breaks are skipped.
fn maker_arguments(
    code: &str,
    makers: &[(String, MacroEffects)],
) -> Vec<(usize, usize, usize, usize)> {
    let by_name: HashMap<&str, usize> = makers
        .iter()
        .enumerate()
        .map(|(index, (name, _))| (name.strip_prefix('\\').unwrap_or(name), index))
        .collect();
    let bytes = code.as_bytes();
    let mut out = Vec::new();
    let mut from = 0usize;
    while let Some(offset) = memchr::memchr(b'\\', &bytes[from..]) {
        let at = from + offset;
        from = at + 1;
        if crate::escaped_at_byte(bytes, at) {
            continue;
        }
        let Some((end, name)) = crate::command_name(code, at) else {
            continue;
        };
        let Some(&maker_index) = by_name.get(name) else {
            continue;
        };
        let mut cursor = end;
        if bytes.get(cursor) == Some(&b'*') {
            cursor += 1;
        }
        if bytes.get(cursor) == Some(&b'[') {
            match code[cursor..].find(']') {
                Some(close) if close < 200 => cursor += close + 1,
                _ => continue,
            }
        }
        if bytes.get(cursor) != Some(&b'{') {
            continue;
        }
        let start = cursor + 1;
        let Some(len) = code[start..].find(['}', '{', '#', '\n']) else {
            continue;
        };
        if bytes[start + len] == b'}' && len > 0 && len <= 120 {
            out.push((at, start, start + len, maker_index));
        }
    }
    out
}

impl LatexIndex {
    /// Build the index from the given sources; later sources may be `.bib`.
    pub fn build(sources: Vec<IndexedSource>, current_path: Option<PathBuf>) -> Self {
        let mut index = LatexIndex {
            sources,
            ..LatexIndex::default()
        };
        let mut completions: BTreeSet<String> = BTreeSet::new();
        let mut makers: Vec<(String, MacroEffects)> = Vec::new();

        for source in &index.sources {
            let is_bib = source
                .path
                .as_ref()
                .and_then(|path| path.extension())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("bib"));
            if !is_bib {
                collect_check_diagnostics(source, &mut index.check_diagnostics);
            }
            let annotations = scan_annotations(&source.code, true, true);
            for Token {
                kind,
                key,
                start,
                end,
                command_start,
                ..
            } in annotations.tokens
            {
                let item = AnnotationItem {
                    kind: kind.to_string(),
                    key,
                    start,
                    end,
                    command_start,
                    start_byte: source.byte_for_char(start),
                    end_byte: source.byte_for_char(end),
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
            // Stack monotono: la fine di ogni sezione è la prossima a
            // livello <= (prima O(numero sezioni²)).
            let mut open: Vec<usize> = Vec::new();
            for i in first_section..index.sections.len() {
                let level = index.sections[i].level;
                let line = index.sections[i].line;
                while let Some(&previous) = open.last() {
                    if index.sections[previous].level >= level {
                        index.sections[previous].end_line = line;
                        open.pop();
                    } else {
                        break;
                    }
                }
                open.push(i);
            }
            for previous in open {
                index.sections[previous].end_line = total_lines;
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
                    start: occurrence.start,
                    end: occurrence.end,
                    start_byte: source.byte_for_char(occurrence.start),
                    end_byte: source.byte_for_char(occurrence.end),
                    line: source.line_for_offset(occurrence.start),
                    column: occurrence.column,
                    file: source.path.clone(),
                });
            }

            for definition in spans.custom_commands {
                if let Some((start, end)) = definition.body
                    && let Some(body) = source.code.get(start..end)
                {
                    let effects = macro_effects(body);
                    if effects.target || effects.label || effects.index {
                        makers.push((definition.name.clone(), effects));
                    }
                }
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
            if !spans.bibliography_references.is_empty()
                && let Some(path) = &source.path
            {
                load_bibliographies(
                    &mut index.bibtex_keys,
                    &mut index.bibtex_details,
                    path,
                    &spans.bibliography_references,
                );
            }
        }

        // Targets, labels and index entries created by user macros
        // (`\NewDocumentCommand{\mostro}{m}{\hypertarget{#1}{}\label{#1}…}`),
        // and the direct `\index{…}` entries.
        makers.push((
            "\\index".to_string(),
            MacroEffects {
                index: true,
                ..MacroEffects::default()
            },
        ));
        let mut macro_labels: Vec<AnnotationItem> = Vec::new();
        for source in &index.sources {
            // Un solo passaggio sui comandi per sorgente, invece di una
            // scansione completa per ogni macro definita nel documento.
            let code = &source.code;
            let mut counted_byte = 0usize;
            let mut counted_chars = 0usize;
            let mut char_at = |byte: usize| {
                counted_chars += code[counted_byte..byte].chars().count();
                counted_byte = byte;
                counted_chars
            };
            for (command_at, start, end, maker_index) in maker_arguments(code, &makers) {
                let effects = &makers[maker_index].1;
                let key = code[start..end].trim();
                if key.is_empty() {
                    continue;
                }
                if effects.target {
                    index.hypertargets.insert(key.to_string());
                }
                if effects.index {
                    index.index_entries.insert(key.to_string());
                }
                if effects.label {
                    let command_start = char_at(command_at);
                    let key_start = char_at(start);
                    let key_end = char_at(end);
                    macro_labels.push(AnnotationItem {
                        kind: "label".to_string(),
                        key: key.to_string(),
                        start: key_start,
                        end: key_end,
                        command_start,
                        start_byte: source.byte_for_char(key_start),
                        end_byte: source.byte_for_char(key_end),
                        line: source.line_for_offset(command_start),
                        file: source.path.clone(),
                    });
                }
            }
        }
        index.definitions.extend(macro_labels);
        for source in &index.sources {
            command_bigrams(&source.code, &mut index.command_bigrams);
        }
        // Placeholders from macro bodies are not real keys.
        index.hypertargets.retain(|key| !key.contains('#'));
        index.definitions.retain(|item| !item.key.contains('#'));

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

        // Dopo il build servono solo `path` e `code`: il testo originale e
        // le mappe delle righe erano una seconda copia del documento (più
        // ~1 MB di offset su 3 MB) tenuta finché l'indice resta in cache.
        for source in &mut index.sources {
            source.text = String::new();
            source.line_starts = Vec::new();
            source.byte_line_starts = Vec::new();
        }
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

/// Command length in characters for `\begin{env}`/`\end{env}` at a char offset.
fn begin_end_char_len(code: &str, start_char: usize) -> usize {
    let mut chars = code.chars().skip(start_char);
    let mut len = 0usize;
    for ch in chars.by_ref() {
        len += 1;
        if ch == '}' {
            break;
        }
        if len > 128 || ch == '\n' {
            break;
        }
    }
    len.max(1)
}

fn collect_check_diagnostics(source: &IndexedSource, out: &mut Vec<CheckDiagnostic>) {
    let file = source.path.clone();
    for issue in crate::checks::environment_balance(&source.code) {
        let len = begin_end_char_len(&source.code, issue.offset);
        let message = match issue.kind {
            "unmatched_end" => format!(
                "\\end{{{}}} senza un \\begin corrispondente",
                issue.environment
            ),
            "mismatch" => format!(
                "\\end{{{}}} mentre l'ambiente aperto è {}",
                issue.environment,
                issue.open_environment.as_deref().unwrap_or("sconosciuto")
            ),
            _ => format!("Ambiente {} non chiuso", issue.environment),
        };
        out.push(CheckDiagnostic {
            file: file.clone(),
            start_byte: source.byte_for_char(issue.offset),
            end_byte: source.byte_for_char(issue.offset + len),
            error: true,
            message,
        });
    }
    for issue in crate::tabular::tabular_column_issues(&source.code, true) {
        let (line, start_col, end_col, message) = match issue {
            crate::tabular::TabularIssue::Row {
                line,
                col_line,
                col_start,
                col_end,
                msg,
                highlight_start,
                highlight_end,
            } => {
                if highlight_start >= 0 {
                    (
                        line,
                        highlight_start as usize,
                        highlight_end.max(highlight_start) as usize,
                        msg,
                    )
                } else {
                    (col_line, col_start, col_end, msg)
                }
            }
            crate::tabular::TabularIssue::Spec {
                col_line,
                col_start,
                col_end,
                msg,
                ..
            } => (col_line, col_start, col_end, msg),
        };
        let start = source.byte_for_line_col(line, start_col);
        let end = source.byte_for_line_col(line, end_col).max(start);
        out.push(CheckDiagnostic {
            file: file.clone(),
            start_byte: start,
            end_byte: end,
            error: false,
            message,
        });
    }
    for issue in crate::tikz::tikz_semicolon_issues(&source.code, true) {
        let (start, end) = source.raw_line_byte_range(issue.line);
        out.push(CheckDiagnostic {
            file: file.clone(),
            start_byte: start,
            end_byte: end.max(start),
            error: false,
            message: issue.msg,
        });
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
    let base_canonical = base.canonicalize().ok();
    for name in references {
        // Rifiuta percorsi assoluti (es. \bibliography{/etc/passwd}) e
        // limita la lettura dei .bib a 16 MiB.
        if Path::new(name).is_absolute() {
            continue;
        }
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
            // Confina i .bib sotto la cartella del sorgente (niente
            // `../segreto.bib` come per gli include).
            if let (Some(base), Ok(full)) = (&base_canonical, path.canonicalize())
                && !full.starts_with(base)
            {
                continue;
            }
            const MAX_BIB_BYTES: u64 = 16 * 1024 * 1024;
            if fs::metadata(&path).is_ok_and(|meta| meta.len() > MAX_BIB_BYTES) {
                break;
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
    fn macros_that_create_targets_labels_and_index_entries() {
        // Come OBSSv2: macro xparse che creano ancora, etichetta e voce
        // d'indice dal primo argomento.
        let text = "\\NewDocumentCommand{\\mostro}{m}{\n\\index[Mostri]{#1}\n\\hypertarget{#1}{}\\label{#1}\n}\n\\newcommand{\\feat}[1]{\\hypertarget{#1}{}}\n\\mostro{Drago Rosso}\n\\feat{Allerta}\n\\index{Movimento}\nVedi \\hyperlink{Drago Rosso}{qui} e p.~\\pageref{Drago Rosso}.\n";
        let index = LatexIndex::build(vec![source(text)], None);
        assert!(
            index.custom_commands.iter().any(|c| c == "\\mostro{}?1"),
            "{:?}",
            index.custom_commands
        );
        assert_eq!(
            index.hypertargets.iter().collect::<Vec<_>>(),
            ["Allerta", "Drago Rosso"]
        );
        assert_eq!(
            index.index_entries.iter().collect::<Vec<_>>(),
            ["Drago Rosso", "Movimento"]
        );
        assert!(index.labels.contains("Drago Rosso"));
        assert!(!index.labels.iter().any(|key| key.contains('#')));
        assert!(index.undefined.is_empty(), "{:?}", index.undefined);
        let label = index
            .definitions
            .iter()
            .find(|d| d.key == "Drago Rosso")
            .unwrap();
        assert_eq!(label.line, 5);
    }

    #[test]
    fn command_bigrams_follow_the_document() {
        let text =
            "\\begin{description}\n\\item \\textbf{A} x\n\\item \\textbf{B}\n\\end{description}\n";
        let index = LatexIndex::build(vec![source(text)], None);
        let after = |token: &str| {
            index
                .command_bigrams
                .get(token)
                .cloned()
                .unwrap_or_default()
        };
        assert_eq!(after("\\begin{description}").get("\\item"), Some(&1));
        assert_eq!(after("\\item").get("\\textbf"), Some(&2));
        assert_eq!(after("\\textbf").get("\\item"), Some(&1));
        assert_eq!(after("\\textbf").get("\\end{description}"), Some(&1));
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
    fn unicode_diagnostics_keep_byte_offsets_and_checks_are_collected() {
        let text = "àè \\ref{manca}\n\\begin{itemize}\n\\begin{tabular}{cc}\nA & B & C \\\\\n\\end{tabular}\n\\begin{tikzpicture}\n\\draw (0,0) -- (1,1)\n\\end{tikzpicture}\n";
        let index = LatexIndex::build(vec![IndexedSource::new(None, text)], None);
        let missing = &index.undefined[0];
        assert_eq!(missing.key, "manca");
        assert_eq!(missing.start_byte, text.find("manca").unwrap());
        assert_eq!(
            missing.start,
            text[..text.find("manca").unwrap()].chars().count()
        );
        assert!(
            index
                .check_diagnostics
                .iter()
                .any(|d| d.message.contains("non chiuso"))
        );
        assert!(
            index
                .check_diagnostics
                .iter()
                .any(|d| d.message.contains("Colonne"))
        );
        assert!(
            index
                .check_diagnostics
                .iter()
                .any(|d| d.message.contains("TikZ"))
        );
        for diagnostic in &index.check_diagnostics {
            assert!(diagnostic.start_byte <= diagnostic.end_byte);
            assert!(text.is_char_boundary(diagnostic.start_byte));
            assert!(text.is_char_boundary(diagnostic.end_byte));
        }
    }

    #[test]
    fn commented_and_verbatim_sections_are_ignored() {
        let text = "% \\section{commentata}\n\\begin{verbatim}\n\\section{verbatim}\n\\label{finto}\n\\end{verbatim}\n\\section{vera}\n\\label{vera}\n";
        let index = LatexIndex::build(vec![IndexedSource::new(None, text)], None);
        assert_eq!(
            index
                .sections
                .iter()
                .map(|s| s.name.as_str())
                .collect::<Vec<_>>(),
            ["vera"]
        );
        assert_eq!(index.definitions.len(), 1);
        assert_eq!(index.definitions[0].key, "vera");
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
