//! Fogli di lavoro: elenco dei fogli e lettura di uno (XLSX/XLS/ODS con
//! `calamine`), scrittura in CSV/TSV, XLSX (`rust_xlsxwriter`, con le
//! formule come formule) e ODS (scritto a mano: `content.xml` in uno zip).
//! Esportazione in Markdown e `tabularx`, come `SpreadsheetWidget` di
//! NotePadPQ.

use std::io::Write as _;
use std::path::Path;

use crate::formula::{self, Engine, Token, Value};
use crate::{SpreadsheetError, Table};

/// Un foglio da salvare: nome, intestazione e righe dei dati.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sheet {
    pub name: String,
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

fn workbook_error(error: impl std::fmt::Display) -> SpreadsheetError {
    SpreadsheetError::Workbook(error.to_string())
}

/// Nomi dei fogli di un file XLSX/XLS/ODS.
pub fn sheet_names(path: &Path) -> Result<Vec<String>, SpreadsheetError> {
    use calamine::{Reader, open_workbook_auto};
    let workbook = open_workbook_auto(path).map_err(workbook_error)?;
    Ok(workbook.sheet_names().clone())
}

/// Data di Excel (giorni dal 30/12/1899) in `AAAA-MM-GG[ hh:mm[:ss]]`.
fn excel_date(serial: f64) -> String {
    let days = serial.floor() as i64 - 25_569; // 1970-01-01
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let seconds = ((serial - serial.floor()) * 86_400.0).round() as i64;
    let date = format!("{y:04}-{m:02}-{d:02}");
    match seconds {
        0 => date,
        s if s % 60 == 0 => format!("{date} {:02}:{:02}", s / 3600, s / 60 % 60),
        s => format!("{date} {:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60),
    }
}

fn cell_text(cell: &calamine::Data) -> String {
    use calamine::Data;
    match cell {
        Data::Empty => String::new(),
        Data::DateTime(date) => excel_date(date.as_f64()),
        Data::Bool(true) => "VERO".into(),
        Data::Bool(false) => "FALSO".into(),
        other => other.to_string(),
    }
}

/// Legge un foglio (il primo se `sheet` è `None`): i **valori** salvati,
/// come upstream (`data_only=True`).
pub fn read_sheet(path: &Path, sheet: Option<&str>) -> Result<Table, SpreadsheetError> {
    use calamine::{Reader, open_workbook_auto};
    let mut workbook = open_workbook_auto(path).map_err(workbook_error)?;
    let name = match sheet {
        Some(name) => name.to_string(),
        None => workbook
            .sheet_names()
            .first()
            .cloned()
            .ok_or_else(|| workbook_error("nessun foglio trovato"))?,
    };
    let range = workbook.worksheet_range(&name).map_err(workbook_error)?;
    // Le righe partono dalla prima usata: si conservano le righe vuote in
    // testa come upstream solo se il foglio inizia dalla riga 1.
    let rows = range
        .rows()
        .map(|row| row.iter().map(cell_text).collect())
        .collect();
    Ok(Table {
        delimiter: ',',
        rows,
    })
}

/// Formula del foglio in OpenFormula (ODS): `SUM(A1:B2)` → `of:=SUM([.A1:.B2])`.
fn open_formula(formula: &str) -> Option<String> {
    let tokens = formula::tokenize(formula).ok()?;
    let mut out = String::from("of:=");
    let mut i = 0;
    while i < tokens.len() {
        match &tokens[i] {
            Token::Cell(first) => {
                if tokens.get(i + 1) == Some(&Token::Punct(':'))
                    && let Some(Token::Cell(last)) = tokens.get(i + 2)
                {
                    out.push_str(&format!("[.{first}:.{last}]"));
                    i += 3;
                    continue;
                }
                out.push_str(&format!("[.{first}]"));
            }
            Token::Num(n) => out.push_str(&formula::format(&Value::Num(*n))),
            Token::Str(s) => out.push_str(&format!("\"{}\"", s.replace('"', "\"\""))),
            Token::Ident(name) => out.push_str(match name.as_str() {
                "VERO" => "TRUE()",
                "FALSO" => "FALSE()",
                other => other,
            }),
            Token::Op(op) => out.push_str(op),
            Token::Punct(',') => out.push(';'),
            Token::Punct(c) => out.push(*c),
        }
        i += 1;
    }
    Some(out)
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Intestazione + dati in una tabella sola, per i salvataggi.
fn all_rows<'a>(
    header: &'a [String],
    data: &'a [Vec<String>],
) -> impl Iterator<Item = &'a [String]> {
    std::iter::once(header).chain(data.iter().map(Vec::as_slice))
}

pub fn write_delimited(
    path: &Path,
    header: &[String],
    data: &[Vec<String>],
    delimiter: char,
) -> Result<(), SpreadsheetError> {
    let table = Table {
        delimiter,
        rows: all_rows(header, data).map(<[String]>::to_vec).collect(),
    };
    std::fs::write(path, table.to_delimited()).map_err(workbook_error)
}

/// XLSX con **tutti** i fogli (upstream salvava solo quello aperto e
/// perdeva gli altri); le formule restano formule.
pub fn write_xlsx(path: &Path, sheets: &[Sheet]) -> Result<(), SpreadsheetError> {
    use rust_xlsxwriter::{Format, Formula, Workbook};
    let mut workbook = Workbook::new();
    let bold = Format::new().set_bold();
    for sheet in sheets {
        let worksheet = workbook.add_worksheet();
        if !sheet.name.is_empty() {
            worksheet.set_name(&sheet.name).map_err(workbook_error)?;
        }
        for (col, name) in sheet.header.iter().enumerate() {
            worksheet
                .write_string_with_format(0, col as u16, name, &bold)
                .map_err(workbook_error)?;
        }
        for (r, row) in sheet.rows.iter().enumerate() {
            let r = r as u32 + 1;
            for (c, cell) in row.iter().enumerate() {
                let c = c as u16;
                if cell.is_empty() {
                    continue;
                }
                // Le formule si riferiscono alle righe dei dati: nel file
                // la riga 1 è l'intestazione, quindi A1 diventa A2.
                if let Some(formula) = cell.strip_prefix('=') {
                    let shifted = shift_rows(formula, 1).unwrap_or_else(|| formula.to_string());
                    worksheet
                        .write_formula(r, c, Formula::new(format!("={shifted}")))
                        .map_err(workbook_error)?;
                } else if let Some(n) = formula::number(cell).filter(|_| !cell.contains(',')) {
                    worksheet.write_number(r, c, n).map_err(workbook_error)?;
                } else {
                    worksheet.write_string(r, c, cell).map_err(workbook_error)?;
                }
            }
        }
    }
    workbook.save(path).map_err(workbook_error)
}

/// Sposta di `by` righe i riferimenti di una formula.
pub fn shift_rows(formula: &str, by: usize) -> Option<String> {
    let tokens = formula::tokenize(formula).ok()?;
    let mut out = String::new();
    for token in tokens {
        match token {
            Token::Cell(cell) => {
                let (row, col) = formula::parse_cell(&cell)?;
                out.push_str(&format!("{}{}", formula::column_name(col), row + 1 + by));
            }
            Token::Num(n) => out.push_str(&formula::format(&Value::Num(n))),
            Token::Str(s) => out.push_str(&format!("\"{}\"", s.replace('"', "\"\""))),
            Token::Ident(name) => out.push_str(&name),
            Token::Op(op) => out.push_str(op),
            Token::Punct(c) => out.push(c),
        }
    }
    Some(out)
}

/// ODS con tutti i fogli; le formule in OpenFormula con il valore calcolato.
pub fn write_ods(path: &Path, sheets: &[Sheet]) -> Result<(), SpreadsheetError> {
    let mut tables = String::new();
    for (index, sheet) in sheets.iter().enumerate() {
        let engine = Engine::new(&sheet.rows);
        let mut body = String::new();
        for (r, row) in all_rows(&sheet.header, &sheet.rows).enumerate() {
            body.push_str("<table:table-row>");
            for (c, cell) in row.iter().enumerate() {
                if cell.is_empty() {
                    body.push_str("<table:table-cell/>");
                    continue;
                }
                let formula = (r > 0)
                    .then(|| cell.strip_prefix('='))
                    .flatten()
                    .and_then(|f| open_formula(&shift_rows(f, 1)?));
                let value = if formula.is_some() {
                    engine.value(r - 1, c)
                } else if r > 0 {
                    formula::number(cell)
                        .filter(|_| !cell.contains(','))
                        .map_or_else(|| Value::Text(cell.clone()), Value::Num)
                } else {
                    Value::Text(cell.clone())
                };
                let shown = xml(&formula::format(&value));
                let formula_attr = formula
                    .map(|f| format!(" table:formula=\"{}\"", xml(&f)))
                    .unwrap_or_default();
                match value {
                    Value::Num(n) => body.push_str(&format!(
                        "<table:table-cell office:value-type=\"float\" office:value=\"{n}\"{formula_attr}><text:p>{shown}</text:p></table:table-cell>"
                    )),
                    _ => body.push_str(&format!(
                        "<table:table-cell office:value-type=\"string\"{formula_attr}><text:p>{shown}</text:p></table:table-cell>"
                    )),
                }
            }
            body.push_str("</table:table-row>");
        }
        let name = if sheet.name.is_empty() {
            format!("Foglio{}", index + 1)
        } else {
            sheet.name.clone()
        };
        tables.push_str(&format!(
            "<table:table table:name=\"{}\">{body}</table:table>",
            xml(&name)
        ));
    }
    let content = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<office:document-content \
xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" \
xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" \
xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" \
xmlns:of=\"urn:oasis:names:tc:opendocument:xmlns:of:1.2\" office:version=\"1.2\">\
<office:body><office:spreadsheet>{tables}</office:spreadsheet></office:body></office:document-content>"
    );
    let manifest = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<manifest:manifest \
xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.2\">\
<manifest:file-entry manifest:full-path=\"/\" manifest:version=\"1.2\" \
manifest:media-type=\"application/vnd.oasis.opendocument.spreadsheet\"/>\
<manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/>\
</manifest:manifest>";
    let file = std::fs::File::create(path).map_err(workbook_error)?;
    let mut zip = zip::ZipWriter::new(file);
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let deflated = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("mimetype", stored).map_err(workbook_error)?;
    zip.write_all(b"application/vnd.oasis.opendocument.spreadsheet")
        .map_err(workbook_error)?;
    zip.start_file("META-INF/manifest.xml", deflated)
        .map_err(workbook_error)?;
    zip.write_all(manifest.as_bytes()).map_err(workbook_error)?;
    zip.start_file("content.xml", deflated)
        .map_err(workbook_error)?;
    zip.write_all(content.as_bytes()).map_err(workbook_error)?;
    zip.finish().map_err(workbook_error)?;
    Ok(())
}

/// Tabella Markdown allineata (come `_build_markdown_table`).
pub fn to_markdown(header: &[String], data: &[Vec<String>]) -> String {
    let esc = |s: &str| s.replace('|', "\\|").replace('\n', " ");
    let mut widths: Vec<usize> = header
        .iter()
        .map(|h| esc(h).chars().count().max(3))
        .collect();
    for row in data {
        for (i, width) in widths.iter_mut().enumerate() {
            let len = row.get(i).map_or(0, |c| esc(c).chars().count());
            *width = (*width).max(len);
        }
    }
    let line = |cells: Vec<String>| {
        let padded: Vec<String> = cells
            .iter()
            .zip(&widths)
            .map(|(c, w)| format!("{c:<w$}", w = *w))
            .collect();
        format!("| {} |", padded.join(" | "))
    };
    let mut out = vec![line(header.iter().map(|h| esc(h)).collect())];
    out.push(format!(
        "|{}|",
        widths
            .iter()
            .map(|w| "-".repeat(w + 2))
            .collect::<Vec<_>>()
            .join("|")
    ));
    for row in data {
        out.push(line(
            (0..header.len())
                .map(|i| esc(row.get(i).map_or("", String::as_str)))
                .collect(),
        ));
    }
    out.join("\n")
}

/// Ambiente `tabularx` con booktabs (come `_build_tabularx_table`).
pub fn to_tabularx(header: &[String], data: &[Vec<String>], caption: &str) -> String {
    let esc = |s: &str| {
        let mut out = String::new();
        for c in s.chars() {
            match c {
                '&' | '%' | '$' | '#' | '_' | '{' | '}' => {
                    out.push('\\');
                    out.push(c);
                }
                '~' => out.push_str("\\textasciitilde{}"),
                '^' => out.push_str("\\textasciicircum{}"),
                '\\' => out.push_str("\\textbackslash{}"),
                other => out.push(other),
            }
        }
        out
    };
    let n = header.len();
    let spec = "X".repeat(n.max(1));
    let head = header
        .iter()
        .map(|h| format!("\\textbf{{{}}}", esc(h)))
        .collect::<Vec<_>>()
        .join(" & ")
        + " \\\\";
    let mut out = vec![
        "% Richiede: \\usepackage{tabularx,booktabs}".to_string(),
        "\\begin{table}[htbp]".into(),
        "\\centering".into(),
        format!("\\begin{{tabularx}}{{\\textwidth}}{{{spec}}}"),
        "\\toprule".into(),
        head,
        "\\midrule".into(),
    ];
    for row in data {
        out.push(
            (0..n)
                .map(|i| esc(row.get(i).map_or("", String::as_str)))
                .collect::<Vec<_>>()
                .join(" & ")
                + " \\\\",
        );
    }
    out.extend([
        "\\bottomrule".to_string(),
        "\\end{tabularx}".into(),
        format!("\\caption{{{}}}", esc(caption)),
        "\\label{tab:}".into(),
        "\\end{table}".into(),
    ]);
    out.join("\n")
}

/// Ordina le righe per più colonne (`(colonna, crescente)` in ordine di
/// priorità): i numeri prima dei testi e in ordine numerico, i testi senza
/// maiuscole/minuscole, come `sort_multi` di upstream. Restituisce l'ordine.
pub fn sort_order(rows: &[Vec<String>], keys: &[(usize, bool)]) -> Vec<usize> {
    let engine = Engine::new(rows);
    let keyed: Vec<Vec<(u8, f64, String)>> = (0..rows.len())
        .map(|row| {
            keys.iter()
                .map(|&(col, _)| match engine.value(row, col) {
                    Value::Num(n) => (0, n, String::new()),
                    Value::Bool(b) => (0, f64::from(u8::from(b)), String::new()),
                    other => (1, 0.0, formula::format(&other).to_lowercase()),
                })
                .collect()
        })
        .collect();
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by(|&a, &b| {
        for (k, &(_, ascending)) in keys.iter().enumerate() {
            let (ka, kb) = (&keyed[a][k], &keyed[b][k]);
            let ordering =
                ka.0.cmp(&kb.0)
                    .then(ka.1.total_cmp(&kb.1))
                    .then_with(|| ka.2.cmp(&kb.2));
            let ordering = if ascending {
                ordering
            } else {
                ordering.reverse()
            };
            if ordering.is_ne() {
                return ordering;
            }
        }
        std::cmp::Ordering::Equal
    });
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("oxi-sheet-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    #[test]
    fn xlsx_and_ods_round_trip_with_formulas() {
        let header = strings(&["nome", "voto"]);
        let data = vec![
            strings(&["Anna", "28"]),
            strings(&["Bruno", "30"]),
            strings(&["Media", "=AVERAGE(B1:B2)"]),
        ];
        for ext in ["xlsx", "ods"] {
            let path = temp(&format!("prova.{ext}"));
            let sheets = [
                Sheet {
                    name: "Voti".into(),
                    header: header.clone(),
                    rows: data.clone(),
                },
                Sheet {
                    name: "Altro".into(),
                    header: strings(&["x"]),
                    rows: vec![strings(&["1"])],
                },
            ];
            if ext == "xlsx" {
                write_xlsx(&path, &sheets).unwrap();
            } else {
                write_ods(&path, &sheets).unwrap();
            }
            assert_eq!(sheet_names(&path).unwrap(), vec!["Voti", "Altro"]);
            assert_eq!(
                read_sheet(&path, Some("Altro")).unwrap().rows[1],
                strings(&["1"])
            );
            let table = read_sheet(&path, Some("Voti")).unwrap();
            assert_eq!(table.rows[0], header, "{ext}");
            assert_eq!(table.rows[1], strings(&["Anna", "28"]), "{ext}");
            if ext == "ods" {
                // ODS conserva anche il valore calcolato della formula.
                assert_eq!(table.rows[3], strings(&["Media", "29"]));
                let bytes = std::fs::read(&path).unwrap();
                let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
                let mut content = String::new();
                std::io::Read::read_to_string(
                    &mut zip.by_name("content.xml").unwrap(),
                    &mut content,
                )
                .unwrap();
                assert!(content.contains("of:=AVERAGE([.B2:.B3])"), "{content}");
            }
            let _ = std::fs::remove_file(path);
        }
    }

    #[test]
    fn dates_and_formula_shift() {
        assert_eq!(excel_date(45_000.0), "2023-03-15");
        assert_eq!(excel_date(45_000.5), "2023-03-15 12:00");
        assert_eq!(shift_rows("SUM(A1:B2)*$C3", 1).unwrap(), "SUM(A2:B3)*C4");
        assert_eq!(
            open_formula("IF(A1>1,\"a\",VERO)").unwrap(),
            "of:=IF([.A1]>1;\"a\";TRUE())"
        );
    }

    #[test]
    fn markdown_and_tabularx_like_upstream() {
        let header = strings(&["a", "b|c"]);
        let data = vec![strings(&["1", "x_y"])];
        assert_eq!(
            to_markdown(&header, &data),
            "| a   | b\\|c |\n|-----|------|\n| 1   | x_y  |"
        );
        let tex = to_tabularx(&header, &data, "T&C");
        assert!(tex.contains("\\begin{tabularx}{\\textwidth}{XX}"));
        assert!(tex.contains("\\textbf{a} & \\textbf{b|c} \\\\"));
        assert!(tex.contains("1 & x\\_y \\\\"));
        assert!(tex.contains("\\caption{T\\&C}"));
    }

    #[test]
    fn multi_key_sort_numbers_before_text() {
        let rows = vec![
            strings(&["b", "10"]),
            strings(&["a", "9"]),
            strings(&["a", "x"]),
            strings(&["a", "=1+1"]),
        ];
        assert_eq!(sort_order(&rows, &[(1, true)]), vec![3, 1, 0, 2]);
        assert_eq!(
            sort_order(&rows, &[(0, true), (1, false)]),
            vec![2, 1, 3, 0]
        );
    }
}
