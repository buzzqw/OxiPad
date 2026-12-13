//! CSV/TSV in Rust puro.
//!
//! Supporta virgolette doppie con escape `""`, newline dentro i campi,
//! CRLF, BOM e rilevamento del delimitatore (`,`, `;`, tab). Non è un motore
//! spreadsheet completo: è la base per anteprima e conversione dei dati.

#![forbid(unsafe_code)]

pub mod book;
pub mod chart;
pub mod formula;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    pub delimiter: char,
    pub rows: Vec<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpreadsheetError {
    UnclosedQuote,
    Workbook(String),
}

impl std::fmt::Display for SpreadsheetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnclosedQuote => f.write_str("virgolette non chiuse"),
            Self::Workbook(error) => write!(f, "foglio elettronico: {error}"),
        }
    }
}

impl std::error::Error for SpreadsheetError {}

impl Table {
    pub fn column_count(&self) -> usize {
        self.rows.iter().map(Vec::len).max().unwrap_or(0)
    }

    /// Serializza con il delimitatore della tabella.
    pub fn to_delimited(&self) -> String {
        self.render(self.delimiter)
    }

    pub fn to_csv(&self) -> String {
        self.render(',')
    }

    pub fn to_tsv(&self) -> String {
        self.render('\t')
    }

    fn render(&self, delimiter: char) -> String {
        let mut out = String::new();
        for row in &self.rows {
            for (index, field) in row.iter().enumerate() {
                if index > 0 {
                    out.push(delimiter);
                }
                let needs_quotes = field.contains(delimiter)
                    || field.contains('"')
                    || field.contains('\n')
                    || field.contains('\r');
                if needs_quotes {
                    out.push('"');
                    out.push_str(&field.replace('"', "\"\""));
                    out.push('"');
                } else {
                    out.push_str(field);
                }
            }
            out.push('\n');
        }
        out
    }

    /// Tabella allineata in testo, per il pannello Plugins.
    pub fn to_text(&self) -> String {
        if self.rows.is_empty() {
            return String::new();
        }
        let columns = self.column_count();
        let mut widths = vec![0usize; columns];
        for row in &self.rows {
            for (index, field) in row.iter().enumerate() {
                widths[index] = widths[index].max(field.chars().count());
            }
        }
        let mut out = String::new();
        for row in &self.rows {
            for (index, width) in widths.iter().enumerate() {
                let field = row.get(index).map(String::as_str).unwrap_or("");
                out.push_str(field);
                if index + 1 < columns {
                    let padding = width.saturating_sub(field.chars().count()) + 2;
                    out.extend(std::iter::repeat_n(' ', padding));
                }
            }
            out.push('\n');
        }
        out
    }
}

/// Rileva il delimitatore dalla prima riga logica, ignorando le virgolette.
pub fn detect_delimiter(text: &str) -> char {
    let mut counts = [0usize; 3];
    let delimiters = [',', ';', '\t'];
    let mut in_quotes = false;
    for character in text.chars() {
        match character {
            '"' => in_quotes = !in_quotes,
            '\n' if !in_quotes => break,
            _ if !in_quotes => {
                if let Some(index) = delimiters.iter().position(|d| *d == character) {
                    counts[index] += 1;
                }
            }
            _ => {}
        }
    }
    let best = counts
        .iter()
        .enumerate()
        .max_by_key(|(_, count)| **count)
        .map(|(index, _)| index)
        .unwrap_or(0);
    delimiters[best]
}

pub fn parse(text: &str) -> Result<Table, SpreadsheetError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let delimiter = detect_delimiter(text);
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        if in_quotes {
            match character {
                '"' if chars.peek() == Some(&'"') => {
                    field.push('"');
                    chars.next();
                }
                '"' => in_quotes = false,
                _ => field.push(character),
            }
        } else {
            match character {
                '"' if field.is_empty() => in_quotes = true,
                c if c == delimiter => {
                    row.push(std::mem::take(&mut field));
                }
                '\n' => {
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                }
                '\r' => {}
                _ => field.push(character),
            }
        }
    }
    if in_quotes {
        return Err(SpreadsheetError::UnclosedQuote);
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    while rows
        .last()
        .is_some_and(|row| row.len() == 1 && row[0].is_empty())
    {
        rows.pop();
    }
    Ok(Table { delimiter, rows })
}

/// Legge il primo foglio di un file XLS/XLSX/ODS e ne estrae i **valori**
/// (le formule non vengono valutate: calamine restituisce il valore salvato).
pub fn parse_workbook(path: impl AsRef<std::path::Path>) -> Result<Table, SpreadsheetError> {
    use calamine::{Reader, open_workbook_auto};
    let mut workbook = open_workbook_auto(path.as_ref())
        .map_err(|error| SpreadsheetError::Workbook(error.to_string()))?;
    let sheet = workbook
        .sheet_names()
        .first()
        .cloned()
        .ok_or_else(|| SpreadsheetError::Workbook("nessun foglio".into()))?;
    let range = workbook
        .worksheet_range(&sheet)
        .map_err(|error| SpreadsheetError::Workbook(error.to_string()))?;
    let rows = range
        .rows()
        .map(|row| row.iter().map(ToString::to_string).collect())
        .collect();
    Ok(Table {
        delimiter: ',',
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quoted_fields_and_embedded_newlines() {
        let table = parse("nome;nota\n\"Rossi; Mario\";\"riga1\nriga2\"\n").unwrap();
        assert_eq!(table.delimiter, ';');
        assert_eq!(table.rows[1], vec!["Rossi; Mario", "riga1\nriga2"]);
        assert_eq!(table.column_count(), 2);
    }

    #[test]
    fn detects_tab_and_round_trips() {
        let table = parse("a\tb\n1\t2\n").unwrap();
        assert_eq!(table.delimiter, '\t');
        assert_eq!(table.to_tsv(), "a\tb\n1\t2\n");
        assert_eq!(table.to_csv(), "a,b\n1,2\n");
        assert_eq!(table.to_delimited(), "a\tb\n1\t2\n");
    }

    #[test]
    fn quotes_fields_that_need_it() {
        let table = Table {
            delimiter: ',',
            rows: vec![vec!["a,b".into(), "x\"y".into(), "ok".into()]],
        };
        assert_eq!(table.to_csv(), "\"a,b\",\"x\"\"y\",ok\n");
    }

    #[test]
    fn reads_values_from_an_xlsx_fixture() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/spreadsheet/minimal.xlsx");
        let table = parse_workbook(path).unwrap();
        assert_eq!(table.rows[0], vec!["nome", "voto"]);
        assert_eq!(table.rows[1], vec!["Anna", "28"]);
    }

    #[test]
    fn unclosed_quote_is_an_error() {
        assert_eq!(parse("a,\"b\n"), Err(SpreadsheetError::UnclosedQuote));
    }

    #[test]
    fn aligned_text_has_columns() {
        let table = parse("nome,valore\nA,1\nlungo,22\n").unwrap();
        let text = table.to_text();
        assert!(text.contains("nome"));
        assert!(text.lines().all(|line| line.contains("  ")));
    }
}
