//! BibTeX formatting, sorting and duplicate detection.
//!
//! Ported from `core/bibtex_format.py`. The functions are deliberately
//! conservative: field values are preserved verbatim, only
//! indentation/alignment and entry order change. Non-entry text (comments,
//! `@string`, `@preamble`) is not discarded.
//!
//! Like the Python source, [`BibEntry::start`]/[`BibEntry::end`] are **character**
//! indices (Python `str` indices), not byte offsets: callers that slice the
//! original text must convert them first.

use crate::{collect, find_end, find_header, is_ignored, split_items, to_chars};

/// One ordinary BibTeX entry with its source span.
///
/// `fields` keeps the original order and duplicates, exactly like the Python
/// list of `(name, value)` tuples.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BibEntry {
    pub kind: String,
    pub key: String,
    pub fields: Vec<(String, String)>,
    /// Character index of the `@` that opens the entry.
    pub start: usize,
    /// Character index just after the closing delimiter.
    pub end: usize,
}

/// Return the ordinary entries with their source spans.
///
/// Metadata blocks (`@comment`, `@preamble`, `@string`) are skipped, and a
/// malformed header is stepped over instead of aborting the scan.
pub fn parse_bib_entries(text: &str) -> Vec<BibEntry> {
    // Commenti `%` fuori dai valori: spazi al posto dei caratteri, così
    // gli span in caratteri restano quelli del testo originale.
    let masked = crate::table::blank_bib_comments(text);
    let chars = to_chars(&masked);
    let mut entries: Vec<BibEntry> = Vec::new();
    let mut position = 0usize;
    while let Some(header) = find_header(&chars, position) {
        let Some(end) = find_end(&chars, header.end - 1, header.opening) else {
            position = header.end;
            continue;
        };
        let kind = collect(&header.entry_type).to_lowercase();
        if !is_ignored(&kind) {
            let parts = split_items(&chars[header.end..end]);
            if !parts.is_empty() && !parts[0].trim().is_empty() {
                let mut fields: Vec<(String, String)> = Vec::new();
                for part in &parts[1..] {
                    let Some((name, value)) = part.split_once('=') else {
                        continue;
                    };
                    let name = name.trim();
                    if !name.is_empty() {
                        fields.push((name.to_string(), value.trim().to_string()));
                    }
                }
                entries.push(BibEntry {
                    kind,
                    key: parts[0].trim().to_string(),
                    fields,
                    start: header.start,
                    end: end + 1,
                });
            }
        }
        position = end + 1;
    }
    entries
}

/// Reformat a single entry, preserving field values verbatim.
///
/// `indent` is the per-field indentation, `align` pads field names to the
/// widest one, and `trailing_comma` keeps a comma after the last field.
pub fn format_entry(entry: &BibEntry, indent: &str, align: bool, trailing_comma: bool) -> String {
    if entry.fields.is_empty() {
        return format!("@{}{{{}}}", entry.kind, entry.key);
    }
    let width = entry
        .fields
        .iter()
        .map(|(name, _)| name.chars().count())
        .max()
        .unwrap_or(0);
    let mut lines = vec![format!("@{}{{{},", entry.kind, entry.key)];
    let last = entry.fields.len() - 1;
    for (index, (name, value)) in entry.fields.iter().enumerate() {
        let padding = if align {
            " ".repeat(width - name.chars().count())
        } else {
            String::new()
        };
        let comma = if trailing_comma || index < last {
            ","
        } else {
            ""
        };
        lines.push(format!("{indent}{name}{padding} = {value}{comma}"));
    }
    lines.push("}".to_string());
    lines.join("\n")
}

/// Format all ordinary entries in place, preserving everything else.
///
/// Entries are replaced from the end so earlier character spans stay valid.
pub fn format_bibtex(text: &str, indent: &str, align: bool, trailing_comma: bool) -> String {
    let entries = parse_bib_entries(text);
    if entries.is_empty() {
        return text.to_string();
    }
    // Un solo passaggio con span in byte: prima si convertiva tutto il
    // documento in Vec<char> e si faceva splice per voce (O(voci × testo)).
    let mut positions = Vec::with_capacity(entries.len() * 2);
    for entry in &entries {
        positions.push(entry.start);
        positions.push(entry.end);
    }
    let mut byte_of = Vec::with_capacity(positions.len());
    let mut pointer = 0usize;
    let mut char_index = 0usize;
    for (byte, _) in text.char_indices() {
        while pointer < positions.len() && positions[pointer] == char_index {
            byte_of.push(byte);
            pointer += 1;
        }
        char_index += 1;
    }
    while pointer < positions.len() && positions[pointer] == char_index {
        byte_of.push(text.len());
        pointer += 1;
    }
    let mut out = String::with_capacity(text.len());
    let mut last = 0usize;
    for (index, entry) in entries.iter().enumerate() {
        let start = byte_of[index * 2];
        let end = byte_of[index * 2 + 1];
        if start < last || end < start || end > text.len() {
            continue;
        }
        out.push_str(&text[last..start]);
        out.push_str(&format_entry(entry, indent, align, trailing_comma));
        last = end;
    }
    out.push_str(&text[last..]);
    out
}

/// Value of the first field named `name` (case-insensitive), cleaned like the
/// Python `_field` helper: outer braces/quotes are stripped.
fn field(entry: &BibEntry, name: &str) -> String {
    for (field_name, value) in &entry.fields {
        if field_name.to_lowercase() == name {
            return value
                .trim()
                .trim_matches(['{', '}'])
                .trim_matches('"')
                .trim()
                .to_string();
        }
    }
    String::new()
}

/// First run of four digits in `text`, mirroring Python's `\d{4}` search.
///
/// Only ASCII digits are recognised: BibTeX years are ASCII, and the crate has
/// no regex/Unicode-property dependency to match Python's Unicode `\d`.
fn first_four_digits(text: &str) -> String {
    let chars = to_chars(text);
    let mut run_start = 0usize;
    let mut run = 0usize;
    for (index, &c) in chars.iter().enumerate() {
        if c.is_ascii_digit() {
            if run == 0 {
                run_start = index;
            }
            run += 1;
            if run == 4 {
                return collect(&chars[run_start..run_start + 4]);
            }
        } else {
            run = 0;
        }
    }
    String::new()
}

/// Year from the `year` field, falling back to `date`.
fn entry_year(entry: &BibEntry) -> String {
    let year = field(entry, "year");
    if !year.is_empty() {
        return first_four_digits(&year);
    }
    first_four_digits(&field(entry, "date"))
}

/// First author, up to the first ` and `, case-folded.
fn entry_author(entry: &BibEntry) -> String {
    let author = field(entry, "author");
    author.split(" and ").next().unwrap_or("").to_lowercase()
}

/// Sort rank for the `year`/`year-desc` orderings: descending year, entries
/// without a year last (`9999`).
fn year_rank(entry: &BibEntry) -> i64 {
    let year = entry_year(entry);
    if !year.is_empty() && year.chars().all(|c| c.is_ascii_digit()) {
        match year.parse::<i64>() {
            Ok(value) => -value,
            Err(_) => 9999,
        }
    } else {
        9999
    }
}

/// Collapse runs of three or more newlines into two (Python `\n{3,}` -> `\n\n`).
fn collapse_newlines(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut run = 0usize;
    for c in text.chars() {
        if c == '\n' {
            run += 1;
            continue;
        }
        for _ in 0..run.min(2) {
            out.push('\n');
        }
        run = 0;
        out.push(c);
    }
    for _ in 0..run.min(2) {
        out.push('\n');
    }
    out
}

/// Reorder entries by `key`, `year-desc` or `author`.
///
/// Non-entry text (comments, `@string`, `@preamble`) is kept at the top in its
/// original order; entries are separated by a blank line. With fewer than two
/// entries the text is returned unchanged.
pub fn sort_bibtex(text: &str, by: &str) -> String {
    let entries = parse_bib_entries(text);
    if entries.len() < 2 {
        return text.to_string();
    }
    let chars = to_chars(text);
    let mut items: Vec<(&BibEntry, String)> = Vec::with_capacity(entries.len());
    let mut preamble = String::new();
    let mut position = 0usize;
    for (index, entry) in entries.iter().enumerate() {
        let chunk = collect(&chars[position..entry.start]);
        position = entry.end;
        if index == 0 {
            preamble = collapse_newlines(&chunk).trim().to_string();
            items.push((entry, String::new()));
        } else {
            items.push((entry, chunk.trim().to_string()));
        }
    }
    let tail = collect(&chars[position..]).trim().to_string();
    let year_key = |entry: &BibEntry| -> (bool, i64) {
        let rank = year_rank(entry);
        if rank == 9999 {
            (true, 0)
        } else {
            (false, -rank)
        }
    };
    match by {
        "year" => items.sort_by(|(a, _), (b, _)| {
            let (am, ay) = year_key(a);
            let (bm, by_) = year_key(b);
            am.cmp(&bm)
                .then_with(|| ay.cmp(&by_))
                .then_with(|| a.key.to_lowercase().cmp(&b.key.to_lowercase()))
        }),
        "year-desc" => items.sort_by(|(a, _), (b, _)| {
            let (am, ay) = year_key(a);
            let (bm, by_) = year_key(b);
            am.cmp(&bm)
                .then_with(|| by_.cmp(&ay))
                .then_with(|| a.key.to_lowercase().cmp(&b.key.to_lowercase()))
        }),
        "author" => items.sort_by(|(a, _), (b, _)| {
            entry_author(a)
                .cmp(&entry_author(b))
                .then_with(|| entry_year(a).cmp(&entry_year(b)))
                .then_with(|| a.key.to_lowercase().cmp(&b.key.to_lowercase()))
        }),
        _ => items.sort_by_key(|(entry, _)| entry.key.to_lowercase()),
    }
    let body = items
        .iter()
        .map(|(entry, chunk)| {
            let entry_text = collect(&chars[entry.start..entry.end]).trim().to_string();
            if chunk.is_empty() {
                entry_text
            } else {
                format!("{chunk}\n{entry_text}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    let mut out = String::new();
    if !preamble.is_empty() {
        out.push_str(&preamble);
        out.push_str("\n\n");
    }
    out.push_str(&body);
    out.push('\n');
    if !tail.is_empty() {
        out.push('\n');
        out.push_str(&tail);
        out.push('\n');
    }
    out
}

/// Return `(key, count)` for keys defined more than once, in first-seen order.
pub fn find_duplicate_keys(text: &str) -> Vec<(String, usize)> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for entry in parse_bib_entries(text) {
        match counts.iter_mut().find(|(key, _)| *key == entry.key) {
            Some(slot) => slot.1 += 1,
            None => counts.push((entry.key, 1)),
        }
    }
    counts.into_iter().filter(|(_, count)| *count > 1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn format(text: &str) -> String {
        format_bibtex(text, "  ", true, true)
    }

    #[test]
    fn commented_entries_are_not_formatted_sorted_or_counted() {
        let text = "% @article{old, title={vecchia}}\n@article{live, title={viva}}\n@book{live, title={dup}}\n";
        let formatted = format_bibtex(text, "  ", true, true);
        assert!(
            formatted.contains("% @article{old, title={vecchia}}"),
            "{formatted}"
        );
        assert_eq!(
            formatted.lines().next(),
            Some("% @article{old, title={vecchia}}"),
            "commento riformattato"
        );
        assert_eq!(formatted.matches("@article{old").count(), 1);
        let entries = parse_bib_entries(text);
        assert_eq!(entries.len(), 2, "{entries:?}");
        let sorted = sort_bibtex(text, "key");
        assert!(
            sorted.contains("@article{old, title={vecchia}}") || sorted.contains("@article{old")
        );
        assert_eq!(find_duplicate_keys(text), vec![("live".to_string(), 2)]);
    }

    #[test]
    fn balanced_parentheses_inside_braced_values_do_not_split_fields() {
        let entries = parse_bib_entries(
            "@article{a, title={Una funzione (senza chiusura}, note={x}, year={2020}}",
        );
        assert_eq!(entries.len(), 1);
        let names: Vec<&str> = entries[0].fields.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"title"), "{names:?}");
        assert!(names.contains(&"note"), "{names:?}");
        assert!(names.contains(&"year"), "{names:?}");
    }

    #[test]
    fn parses_entries_and_skips_metadata_blocks() {
        let text = "@string{jan = {January}}\n\
                    @comment{ignored @article{fake, title={x}}}\n\
                    @article{a, author={A}, title={T}}\n\
                    @book(b, author={B}, year={2020})\n";
        let entries = parse_bib_entries(text);
        let keys: Vec<&str> = entries.iter().map(|e| e.key.as_str()).collect();
        assert_eq!(keys, vec!["a", "b"]);
        assert_eq!(entries[1].kind, "book");
        assert_eq!(
            entries[1].fields,
            vec![
                ("author".to_string(), "{B}".to_string()),
                ("year".to_string(), "{2020}".to_string()),
            ]
        );
    }

    #[test]
    fn ignores_nested_at_sign_in_values() {
        let text = "@misc{a, note={contact @foo bar}, title={T}}\n";
        let entries = parse_bib_entries(text);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].key, "a");
    }

    #[test]
    fn spans_are_character_indices() {
        // The emoji before the entry is one Python character but four UTF-8
        // bytes: the span must count characters.
        let text = "😀 @misc{a, title={T}}\n";
        let entries = parse_bib_entries(text);
        assert_eq!(entries[0].start, 2);
        assert_eq!(entries[0].end, text.chars().count() - 1);
    }

    #[test]
    fn aligns_fields_and_adds_trailing_comma() {
        let text = "@article{a,author={A},title={T},year={2020}}\n";
        assert_eq!(
            format(text),
            "@article{a,\n\
             \x20 author = {A},\n\
             \x20 title  = {T},\n\
             \x20 year   = {2020},\n\
             }\n"
        );
    }

    #[test]
    fn format_is_idempotent() {
        let text = "@article{a,author={A},title={T}}\n";
        let once = format(text);
        assert_eq!(format(&once), once);
    }

    #[test]
    fn preserves_comments_strings_and_nested_values() {
        let text = "% keep me\n\
                    @string{jan = {January}}\n\
                    @article{a, title={A {Nested}, title}, year={2020}}\n";
        let formatted = format(text);
        assert!(formatted.contains("% keep me"));
        assert!(formatted.contains("@string{jan = {January}}"));
        assert!(formatted.contains("title = {A {Nested}, title}"));
    }

    #[test]
    fn parenthesized_entry_becomes_braced() {
        let text = "@book(key, author={A})\n";
        assert_eq!(format(text), "@book{key,\n  author = {A},\n}\n");
    }

    #[test]
    fn entry_without_fields() {
        assert_eq!(format("@misc{a}\n"), "@misc{a}\n");
    }

    #[test]
    fn no_entries_returns_text_unchanged() {
        assert_eq!(format("% only a comment\n"), "% only a comment\n");
    }

    #[test]
    fn no_alignment_and_no_trailing_comma() {
        let text = "@misc{k, a={1}, longer={2}}\n";
        assert_eq!(
            format_bibtex(text, "\t", false, false),
            "@misc{k,\n\ta = {1},\n\tlonger = {2}\n}\n"
        );
    }

    const SORT_TEXT: &str = "% header\n\
        @string{jan = {January}}\n\
        \n\
        @article{b, author={Beta}, year={2020}}\n\
        \n\
        @article{a, author={Alpha}, year={2019}}\n\
        \n\
        @article{c, author={Gamma}}\n";

    #[test]
    fn sort_by_key_keeps_preamble_at_top() {
        let ordered = sort_bibtex(SORT_TEXT, "key");
        assert!(ordered.starts_with("% header\n@string{jan = {January}}"));
        let positions: Vec<usize> = ["a", "b", "c"]
            .iter()
            .map(|key| ordered.find(&format!("@article{{{key}")).unwrap())
            .collect();
        let mut sorted = positions.clone();
        sorted.sort_unstable();
        assert_eq!(positions, sorted);
    }

    #[test]
    fn sort_keeps_comments_attached_to_entries() {
        let text = "% nota per alfa\n@article{alfa, author={A}}\n% nota per zeta\n@article{zeta, author={Z}}\n";
        let ordered = sort_bibtex(text, "key");
        let comment = ordered.find("% nota per zeta").unwrap();
        let zeta = ordered.find("@article{zeta").unwrap();
        assert_eq!(comment, zeta.saturating_sub("% nota per zeta\n".len()));
        assert!(ordered.starts_with("% nota per alfa\n\n@article{alfa"));
    }

    #[test]
    fn sort_by_year_descending_puts_missing_year_last() {
        let ordered = sort_bibtex(SORT_TEXT, "year-desc");
        let b = ordered.find("@article{b").unwrap();
        let a = ordered.find("@article{a").unwrap();
        let c = ordered.find("@article{c").unwrap();
        assert!(b < a);
        assert!(a < c);
    }

    #[test]
    fn sort_by_author() {
        let ordered = sort_bibtex(SORT_TEXT, "author");
        let a = ordered.find("@article{a").unwrap();
        let b = ordered.find("@article{b").unwrap();
        assert!(a < b);
    }

    #[test]
    fn single_entry_is_unchanged() {
        let text = "@misc{a, title={T}}\n";
        assert_eq!(sort_bibtex(text, "key"), text);
    }

    #[test]
    fn duplicate_keys() {
        let text = "@misc{a, title={One}}\n\
                    @misc{b, title={Two}}\n\
                    @misc{a, title={Three}}\n";
        assert_eq!(find_duplicate_keys(text), vec![("a".to_string(), 2)]);
        assert!(find_duplicate_keys("@misc{a}\n@misc{b}\n").is_empty());
    }

    #[test]
    fn year_sort_uses_date_fallback_and_ignores_non_year_values() {
        let text = "@misc{old, date={2018-05}}\n\
                    @misc{new, year={2021}}\n\
                    @misc{unknown, year={no year here}}\n";
        let ordered = sort_bibtex(text, "year-desc");
        let new = ordered.find("@misc{new").unwrap();
        let old = ordered.find("@misc{old").unwrap();
        let unknown = ordered.find("@misc{unknown").unwrap();
        assert!(new < old);
        assert!(old < unknown);
    }
}
