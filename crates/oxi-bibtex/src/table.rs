//! Tabular BibTeX editing (NotePadPQ 2.3.1 `ui/bibtex_editor_dialog.py` +
//! `parse_bibtex_entries_full`/`replace_bib_entries`).
//!
//! Entries are shown as eight columns (key, type, author, title, year,
//! venue, DOI, URL). Unlike upstream, saving rewrites **only the entries
//! that changed**: untouched entries keep their exact text, and inside a
//! changed entry the fields that were not edited keep their raw value
//! (macros such as `month = jan`, `{{Case}}` protection, `#`
//! concatenations). Spans are character indices, like the rest of the
//! crate.

use crate::format::parse_bib_entries;

/// Column names, in display order.
pub const COLUMNS: [&str; 8] = [
    "key", "type", "author", "title", "year", "venue", "doi", "url",
];
/// Fields shown in the «venue» column, first non-empty wins.
pub const VENUES: [&str; 3] = ["journal", "booktitle", "publisher"];

/// One entry of the table: raw fields plus the span it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableEntry {
    pub key: String,
    pub kind: String,
    /// Raw `(name, value)` pairs in source order.
    pub fields: Vec<(String, String)>,
    /// Character span in the source text; `None` for a new entry.
    pub span: Option<(usize, usize)>,
}

/// Replace `%` comments outside values with spaces, keeping every
/// character position (so spans stay valid in the original text).
pub fn blank_bib_comments(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let (mut depth, mut in_quote, mut index) = (0usize, false, 0usize);
    while index < chars.len() {
        let c = chars[index];
        if c == '\\' && index + 1 < chars.len() {
            out.push(c);
            out.push(chars[index + 1]);
            index += 2;
            continue;
        }
        if c == '"' && depth == 0 {
            in_quote = !in_quote;
        } else if !in_quote {
            if c == '{' {
                depth += 1;
            } else if c == '}' && depth > 0 {
                depth -= 1;
            } else if c == '%' && depth == 0 {
                while index < chars.len() && chars[index] != '\n' {
                    out.push(' ');
                    index += 1;
                }
                continue;
            }
        }
        out.push(c);
        index += 1;
    }
    out
}

/// The ordinary entries of `text` (comments, `@string`, `@preamble` and
/// `@comment` skipped).
pub fn load(text: &str) -> Vec<TableEntry> {
    parse_bib_entries(&blank_bib_comments(text))
        .into_iter()
        .map(|e| TableEntry {
            key: e.key,
            kind: e.kind,
            fields: e.fields,
            span: Some((e.start, e.end)),
        })
        .collect()
}

/// Whether `value` is one `{…}` group or one `"…"` string as a whole.
fn single_group(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() < 2 {
        return false;
    }
    match (bytes[0], bytes[bytes.len() - 1]) {
        (b'{', b'}') => {
            let mut depth = 0i32;
            for (i, c) in value.char_indices() {
                match c {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 && i != value.len() - 1 {
                            return false;
                        }
                    }
                    _ => {}
                }
            }
            depth == 0
        }
        (b'"', b'"') => !value[1..value.len() - 1].contains('"'),
        _ => false,
    }
}

/// Display form of a raw value: one outer `{}`/`""` removed, spaces
/// collapsed. Inner braces (case protection) stay, so editing keeps them.
pub fn clean_value(raw: &str) -> String {
    let raw = raw.trim();
    let inner = if single_group(raw) {
        &raw[1..raw.len() - 1]
    } else {
        raw
    };
    inner.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl TableEntry {
    /// A new entry with the given key.
    pub fn new(key: &str) -> Self {
        Self {
            key: key.to_string(),
            kind: "article".to_string(),
            fields: Vec::new(),
            span: None,
        }
    }

    fn field(&self, name: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(n, v)| n.eq_ignore_ascii_case(name) && !v.trim().is_empty())
            .map(|(_, v)| v.as_str())
    }

    /// Field that the «venue» column edits for this entry.
    fn venue_field(&self) -> &'static str {
        if let Some(name) = VENUES
            .iter()
            .find(|n| self.field(n).is_some_and(|v| !clean_value(v).is_empty()))
        {
            return name;
        }
        match self.kind.as_str() {
            "inproceedings" | "incollection" | "conference" => "booktitle",
            "book" | "inbook" | "proceedings" | "booklet" => "publisher",
            _ => "journal",
        }
    }

    /// Display value of column `col` (see [`COLUMNS`]).
    pub fn cell(&self, col: usize) -> String {
        match col {
            0 => self.key.clone(),
            1 => self.kind.clone(),
            5 => self
                .field(self.venue_field())
                .map(clean_value)
                .unwrap_or_default(),
            _ => COLUMNS
                .get(col)
                .and_then(|name| self.field(name))
                .map(clean_value)
                .unwrap_or_default(),
        }
    }

    /// The eight display values.
    pub fn cells(&self) -> [String; 8] {
        std::array::from_fn(|col| self.cell(col))
    }

    /// Set column `col` from its display value. An empty key or type keeps
    /// the old one (as upstream); an empty field is removed.
    pub fn set_cell(&mut self, col: usize, value: &str) {
        let value = value.trim();
        match col {
            0 => {
                if !value.is_empty() {
                    self.key = value.to_string();
                }
            }
            1 => {
                if !value.is_empty() {
                    self.kind = value.to_lowercase();
                }
            }
            _ => {
                let name = if col == 5 {
                    self.venue_field()
                } else {
                    COLUMNS[col.min(7)]
                };
                if value.is_empty() {
                    self.fields.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
                    return;
                }
                let raw = format!("{{{value}}}");
                match self
                    .fields
                    .iter_mut()
                    .find(|(n, _)| n.eq_ignore_ascii_case(name))
                {
                    Some(slot) => slot.1 = raw,
                    None => self.fields.push((name.to_string(), raw)),
                }
            }
        }
    }

    /// Entry text, two-space indented with a trailing comma.
    pub fn serialize(&self) -> String {
        self.serialize_with("  ", None, true)
    }

    /// Entry text in the style of `original` (the entry as it was):
    /// same indentation, `=` alignment and final comma.
    pub fn serialize_like(&self, original: &str) -> String {
        let lines: Vec<&str> = original
            .lines()
            .skip(1)
            .filter(|l| l.contains('='))
            .collect();
        let Some(first) = lines.first() else {
            return self.serialize();
        };
        let indent: String = first
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .collect();
        let indent = if indent.is_empty() {
            "  ".to_string()
        } else {
            indent
        };
        let columns: Vec<usize> = lines.iter().filter_map(|l| l.find('=')).collect();
        let padded = lines.iter().any(|l| {
            l.split_once('=').is_some_and(|(name, _)| {
                name.trim_start().ends_with("  ") || name.trim_start().ends_with('\t')
            })
        });
        let aligned = lines.len() > 1 && padded && columns.windows(2).all(|w| w[0] == w[1]);
        // Colonna dei nomi dell'originale (larghezza prima di « =»).
        let width = if aligned {
            Some(
                lines[0]
                    .split_once('=')
                    .map_or(0, |(name, _)| name.trim_start().trim_end().len())
                    .max(
                        lines[0]
                            .find('=')
                            .unwrap_or(0)
                            .saturating_sub(indent.len() + 1),
                    ),
            )
        } else {
            None
        };
        let trailing = lines.last().is_none_or(|l| l.trim_end().ends_with(','));
        self.serialize_with(&indent, width, trailing)
    }

    /// `width`: names padded to at least this many characters.
    fn serialize_with(&self, indent: &str, width: Option<usize>, trailing_comma: bool) -> String {
        if self.fields.is_empty() {
            return format!("@{}{{{},\n}}", self.kind, self.key);
        }
        let widest = self
            .fields
            .iter()
            .map(|(n, _)| n.chars().count())
            .max()
            .unwrap_or(0);
        let mut out = format!("@{}{{{},", self.kind, self.key);
        let last = self.fields.len() - 1;
        for (i, (name, value)) in self.fields.iter().enumerate() {
            let pad = width.map_or(0, |w| w.max(widest) - name.chars().count());
            let comma = if trailing_comma || i < last { "," } else { "" };
            out.push_str(&format!(
                "\n{indent}{name}{} = {value}{comma}",
                " ".repeat(pad)
            ));
        }
        out.push_str("\n}");
        out
    }
}

/// Problem with a key or type that would produce an unreadable file.
pub fn invalid(entry: &TableEntry) -> Option<String> {
    let bad_key = |c: char| {
        c.is_whitespace()
            || matches!(
                c,
                ',' | '{' | '}' | '(' | ')' | '"' | '#' | '%' | '\'' | '='
            )
    };
    if entry.key.is_empty() || entry.key.chars().any(bad_key) {
        return Some(format!("chiave non valida: «{}»", entry.key));
    }
    if entry.kind.is_empty()
        || !entry
            .kind
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Some(format!(
            "tipo non valido per {}: «{}»",
            entry.key, entry.kind
        ));
    }
    None
}

/// One change to the source text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Replace the entry at this character span.
    Replace(usize, usize, String),
    /// Remove the entry at this character span (and the line break after it).
    Delete(usize, usize),
    /// Add an entry at the end.
    Append(String),
}

/// Apply `changes` to `text`; everything outside the touched spans is
/// kept as it is.
pub fn apply(text: &str, changes: &[Change]) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    let mut spans: Vec<(usize, usize, &str)> = changes
        .iter()
        .filter_map(|change| match change {
            Change::Replace(s, e, t) => Some((*s, *e, t.as_str())),
            Change::Delete(s, e) => Some((*s, *e, "")),
            Change::Append(_) => None,
        })
        .collect();
    spans.sort_by_key(|span| std::cmp::Reverse(span.0));
    for (start, end, replacement) in spans {
        let start = start.min(chars.len());
        let mut end = end.clamp(start, chars.len());
        if replacement.is_empty() {
            // Via anche il resto della riga e le righe vuote che seguono.
            loop {
                let mut at = end;
                while matches!(chars.get(at), Some(' ' | '\t' | '\r')) {
                    at += 1;
                }
                if chars.get(at) == Some(&'\n') {
                    end = at + 1;
                } else {
                    break;
                }
            }
        }
        chars.splice(start..end, replacement.chars());
    }
    let mut out: String = chars.into_iter().collect();
    for change in changes {
        if let Change::Append(entry) = change {
            // Una riga vuota fra l'ultima voce e la nuova.
            let kept = out.trim_end_matches(['\n', '\r', ' ', '\t']).len();
            out.truncate(kept);
            if !out.is_empty() {
                out.push_str("\n\n");
            }
            out.push_str(entry);
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "% commento iniziale\n@string{pub = \"Publisher\"}\n\n@book{knuth84,\n  author = {Donald E. Knuth},\n  title = {The {TeX}book},\n  publisher = pub,\n  month = jan,\n  year = 1984,\n}\n\n% @misc{finta, title={no}}\n@misc{site,\n  title = {50% coverage},\n  url = {https://example.com},\n}\n% coda\n";

    #[test]
    fn loads_entries_skipping_comments_and_strings() {
        let entries = load(SAMPLE);
        let keys: Vec<&str> = entries.iter().map(|e| e.key.as_str()).collect();
        assert_eq!(keys, ["knuth84", "site"]);
        assert_eq!(
            entries[0].cell(3),
            "The {TeX}book",
            "protezione delle maiuscole visibile"
        );
        assert_eq!(entries[0].cell(5), "pub", "macro mostrata com'è");
        assert_eq!(entries[0].cell(4), "1984");
        assert_eq!(entries[1].cell(3), "50% coverage");
        assert_eq!(entries[1].cell(7), "https://example.com");
        assert_eq!(clean_value("{a} # {b}"), "{a} # {b}");
        assert_eq!(clean_value("\"x  y\""), "x y");
    }

    #[test]
    fn saving_touches_only_changed_entries_and_fields() {
        let mut entries = load(SAMPLE);
        let mut knuth = entries.remove(0);
        knuth.set_cell(4, "1986");
        let (s, e) = knuth.span.unwrap();
        let out = apply(SAMPLE, &[Change::Replace(s, e, knuth.serialize())]);
        assert!(out.contains("  year = {1986},"), "{out}");
        assert!(out.contains("  publisher = pub,"), "macro intatta");
        assert!(out.contains("  month = jan,"));
        assert!(out.contains("title = {The {TeX}book}"));
        assert!(out.contains("% commento iniziale\n@string{pub = \"Publisher\"}"));
        assert!(out.contains("% @misc{finta, title={no}}"));
        assert!(out.ends_with("}\n% coda\n"));
        // La voce non toccata è identica.
        assert!(
            out.contains(
                "@misc{site,\n  title = {50% coverage},\n  url = {https://example.com},\n}"
            )
        );
        assert_eq!(load(&out).len(), 2);
    }

    #[test]
    fn rewritten_entry_keeps_its_style() {
        let text = "@book{k,\n    author    = {A},\n    year      = 1984\n}\n\n@misc{last,\n  title = {x},\n}\n";
        let mut entries = load(text);
        let mut k = entries.remove(0);
        k.set_cell(3, "Titolo");
        let (s, e) = k.span.unwrap();
        let original: String = text.chars().skip(s).take(e - s).collect();
        assert_eq!(
            k.serialize_like(&original),
            "@book{k,\n    author    = {A},\n    year      = 1984,\n    title     = {Titolo}\n}"
        );
        let (s2, e2) = entries[0].span.unwrap();
        let out = apply(
            text,
            &[
                Change::Delete(s2, e2),
                Change::Append(TableEntry::new("n").serialize()),
            ],
        );
        assert!(
            out.ends_with("year      = 1984\n}\n\n@article{n,\n}\n"),
            "{out:?}"
        );
    }

    #[test]
    fn venue_delete_append_and_validation() {
        let entries = load(SAMPLE);
        let mut site = entries[1].clone();
        site.set_cell(5, "Rivista");
        assert!(site.serialize().contains("journal = {Rivista}"));
        let mut proc_ = TableEntry::new("conf1");
        proc_.set_cell(1, "InProceedings");
        proc_.set_cell(5, "Atti");
        proc_.set_cell(2, "Rossi, Mario");
        assert_eq!(
            proc_.serialize(),
            "@inproceedings{conf1,\n  booktitle = {Atti},\n  author = {Rossi, Mario},\n}"
        );
        let (s, e) = entries[0].span.unwrap();
        let out = apply(
            SAMPLE,
            &[Change::Delete(s, e), Change::Append(proc_.serialize())],
        );
        assert!(!out.contains("knuth84"));
        assert!(out.ends_with("% coda\n\n@inproceedings{conf1,\n  booktitle = {Atti},\n  author = {Rossi, Mario},\n}\n"), "{out}");
        let keys: Vec<String> = load(&out).into_iter().map(|e| e.key).collect();
        assert_eq!(keys, ["site", "conf1"]);
        // Campo svuotato: tolto.
        let mut site = entries[1].clone();
        site.set_cell(7, "");
        assert!(!site.serialize().contains("url"));
        assert!(invalid(&TableEntry::new("ok:1")).is_none());
        assert!(invalid(&TableEntry::new("con spazio")).is_some());
        // Testo con lettere accentate: gli span sono in caratteri.
        let text = "% àèì\n@article{a,\n  title = {Città},\n}\n";
        let mut a = load(text).remove(0);
        a.set_cell(3, "Paese");
        let (s, e) = a.span.unwrap();
        assert_eq!(
            apply(text, &[Change::Replace(s, e, a.serialize())]),
            "% àèì\n@article{a,\n  title = {Paese},\n}\n"
        );
    }
}
