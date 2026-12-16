//! OpenDocument in Rust puro.
//!
//! - **ODT** viene estratto come Markdown: titoli, paragrafi, liste, tabelle,
//!   tabulazioni e interruzioni di riga. La formattazione fine non è replicata.
//! - **ODS** viene letto dal primo foglio come tabella di valori (calamine);
//!   le formule non vengono valutate.

#![forbid(unsafe_code)]

use std::fs::File;
use std::io::Read;

use quick_xml::Reader;
use quick_xml::events::Event;

#[derive(Debug)]
pub enum OdfError {
    Io(String),
    Zip(String),
    Xml(String),
    Sheet(String),
}

impl std::fmt::Display for OdfError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "I/O: {error}"),
            Self::Zip(error) => write!(f, "ODF: {error}"),
            Self::Xml(error) => write!(f, "XML ODF: {error}"),
            Self::Sheet(error) => write!(f, "foglio ODS: {error}"),
        }
    }
}

impl std::error::Error for OdfError {}

/// Tetto del `content.xml` decompresso: un ODT ostile può essere uno zip
/// bomb e far esaurire la memoria aprendo il file.
const MAX_CONTENT_XML_BYTES: u64 = 64 * 1024 * 1024;
/// Tetto al numero di spazi di un singolo `<text:s text:c="...">`: prima
/// un attributo enorme allocava subito molti gigabyte.
const MAX_EXPANDED_SPACES: usize = 100_000;
/// Tetto complessivo dei byte generati (testo + spazi espansi): più
/// elementi `<text:s text:c="100000"/>` non devono produrre gigabyte.
const MAX_OUTPUT_BYTES: usize = 32 * 1024 * 1024;
/// Profondità massima di elenchi annidati nell'indentazione Markdown.
const MAX_LIST_DEPTH: usize = 64;

/// Legge il testo di un ODT e lo converte in Markdown.
pub fn read_odt(path: impl AsRef<std::path::Path>) -> Result<String, OdfError> {
    let file = File::open(path.as_ref()).map_err(|error| OdfError::Io(error.to_string()))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|error| OdfError::Zip(error.to_string()))?;
    let mut content = String::new();
    let entry = archive
        .by_name("content.xml")
        .map_err(|error| OdfError::Zip(error.to_string()))?;
    entry
        .take(MAX_CONTENT_XML_BYTES + 1)
        .read_to_string(&mut content)
        .map_err(|error| OdfError::Io(error.to_string()))?;
    if content.len() as u64 > MAX_CONTENT_XML_BYTES {
        return Err(OdfError::Zip(format!(
            "content.xml oltre {} MiB",
            MAX_CONTENT_XML_BYTES / (1024 * 1024)
        )));
    }
    parse_odt_content(&content)
}

fn parse_odt_content(xml: &str) -> Result<String, OdfError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut out = String::new();
    let mut paragraph = String::new();
    let mut heading_level: Option<usize> = None;
    let mut in_paragraph = false;
    let mut list_depth = 0usize;
    let mut in_list_item = false;
    let mut space_budget = MAX_OUTPUT_BYTES;

    let mut in_table = false;
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut in_cell = false;
    let mut rows: Vec<Vec<String>> = Vec::new();

    loop {
        let event = reader
            .read_event()
            .map_err(|error| OdfError::Xml(error.to_string()))?;
        match event {
            Event::Start(element) | Event::Empty(element) => {
                let name = element.local_name();
                match name.as_ref() {
                    "h" => {
                        in_paragraph = true;
                        paragraph.clear();
                        heading_level = element
                            .try_get_attribute("outline-level")
                            .ok()
                            .flatten()
                            .and_then(|attribute| attribute.value.parse::<usize>().ok());
                    }
                    "p" => {
                        if !in_paragraph {
                            in_paragraph = true;
                            paragraph.clear();
                        }
                    }
                    "list" => list_depth = (list_depth + 1).min(MAX_LIST_DEPTH),
                    "list-item" => in_list_item = true,
                    "tab" => paragraph.push('\t'),
                    "line-break" => paragraph.push('\n'),
                    "s" => {
                        let count = element
                            .try_get_attribute("c")
                            .ok()
                            .flatten()
                            .and_then(|attribute| attribute.value.parse::<usize>().ok())
                            .unwrap_or(1)
                            .min(MAX_EXPANDED_SPACES)
                            .min(space_budget);
                        space_budget -= count;
                        paragraph.extend(std::iter::repeat_n(' ', count));
                    }
                    "table" => {
                        in_table = true;
                        rows.clear();
                    }
                    "table-row" => row.clear(),
                    "table-cell" => {
                        in_cell = true;
                        cell.clear();
                    }
                    _ => {}
                }
            }
            Event::Text(text) => {
                let value = text.xml10_content();
                if in_cell {
                    cell.push_str(&value);
                } else if in_paragraph {
                    paragraph.push_str(&value);
                }
                if out.len() + paragraph.len() + cell.len() > MAX_OUTPUT_BYTES {
                    return Err(OdfError::Xml("contenuto ODT troppo grande".into()));
                }
            }
            Event::End(element) => {
                let name = element.local_name();
                match name.as_ref() {
                    "h" => {
                        let text = paragraph.trim();
                        if !text.is_empty() {
                            let level = heading_level.unwrap_or(1).clamp(1, 6);
                            out.push_str(&"#".repeat(level));
                            out.push(' ');
                            out.push_str(text);
                            out.push_str("\n\n");
                        }
                        paragraph.clear();
                        in_paragraph = false;
                        heading_level = None;
                    }
                    "p" => {
                        let text = paragraph.trim();
                        if in_cell {
                            if !cell.ends_with(' ') && !cell.is_empty() {
                                cell.push(' ');
                            }
                            cell.push_str(text);
                        } else if !text.is_empty() {
                            if in_list_item {
                                out.push_str(&"  ".repeat(list_depth.saturating_sub(1)));
                                out.push_str("- ");
                            }
                            out.push_str(text);
                            out.push_str("\n\n");
                        }
                        paragraph.clear();
                        in_paragraph = false;
                    }
                    "list-item" => in_list_item = false,
                    "list" => list_depth = list_depth.saturating_sub(1),
                    "table-cell" => {
                        row.push(cell.trim().to_string());
                        cell.clear();
                        in_cell = false;
                    }
                    "table-row" => rows.push(std::mem::take(&mut row)),
                    "table" => {
                        flush_table(&mut out, &rows);
                        in_table = false;
                        rows.clear();
                    }
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if in_table {
        flush_table(&mut out, &rows);
    }
    Ok(out.trim_end().to_string())
}

fn flush_table(out: &mut String, rows: &[Vec<String>]) {
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    if width == 0 {
        return;
    }
    for (index, row) in rows.iter().enumerate() {
        out.push('|');
        for column in 0..width {
            out.push(' ');
            out.push_str(row.get(column).map(String::as_str).unwrap_or(""));
            out.push_str(" |");
        }
        out.push('\n');
        if index == 0 {
            out.push('|');
            for _ in 0..width {
                out.push_str(" --- |");
            }
            out.push('\n');
        }
    }
    out.push('\n');
}

/// Tabella di valori dal primo foglio ODS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sheet {
    pub rows: Vec<Vec<String>>,
}

pub fn read_ods(path: impl AsRef<std::path::Path>) -> Result<Sheet, OdfError> {
    use calamine::{Reader as _, open_workbook_auto};
    let mut workbook =
        open_workbook_auto(path.as_ref()).map_err(|error| OdfError::Sheet(error.to_string()))?;
    let sheet = workbook
        .sheet_names()
        .first()
        .cloned()
        .ok_or_else(|| OdfError::Sheet("nessun foglio".into()))?;
    let range = workbook
        .worksheet_range(&sheet)
        .map_err(|error| OdfError::Sheet(error.to_string()))?;
    Ok(Sheet {
        rows: range
            .rows()
            .map(|row| row.iter().map(ToString::to_string).collect())
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn reads_odt_as_markdown() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/odf/minimal.odt");
        let text = read_odt(path).unwrap();
        assert!(text.contains("# Titolo"));
        assert!(text.contains("Paragrafo"));
        assert!(text.contains("- uno"));
        assert!(text.contains("| A | B |"));
    }

    #[test]
    fn hostile_space_count_is_capped() {
        let xml = "<office:text><text:p>a<text:s text:c=\"999999999\"/>b</text:p></office:text>";
        let text = parse_odt_content(xml).unwrap();
        assert!(text.len() <= MAX_EXPANDED_SPACES + 16, "len {}", text.len());
    }

    #[test]
    fn reads_ods_values() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/odf/minimal.ods");
        let sheet = read_ods(path).unwrap();
        assert_eq!(sheet.rows[0], vec!["nome", "voto"]);
        assert_eq!(sheet.rows[1], vec!["Anna", "28"]);
    }
}
