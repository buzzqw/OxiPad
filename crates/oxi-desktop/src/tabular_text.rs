//! «Converti in tabella» del menu contestuale di NotePadPQ
//! (`editor/editor_widget.py`): riconosce il separatore e genera Markdown o
//! `tabularx`, con o senza riga d'intestazione.

use std::sync::LazyLock;

static GAP: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"  +").expect("regex"));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Delimiter {
    Tab,
    Char(char),
    Spaces,
}

fn delimiter(lines: &[&str]) -> Option<Delimiter> {
    let tabbed: Vec<&&str> = lines.iter().filter(|l| l.contains('\t')).collect();
    let cells = |l: &str| l.split('\t').filter(|p| !p.trim().is_empty()).count();
    if tabbed.len() >= 2 && tabbed.iter().all(|l| cells(l) >= 2) {
        return Some(Delimiter::Tab);
    }
    let minimum = 2.max(lines.len() / 3);
    // Conteggi non nulli, purché presenti su abbastanza righe.
    let regular = |counts: Vec<usize>, spread: usize| {
        let found: Vec<usize> = counts.into_iter().filter(|&c| c > 0).collect();
        found.len() >= minimum
            && found.iter().max().unwrap_or(&0) - found.iter().min().unwrap_or(&0) <= spread
    };
    for c in ['|', ';', ','] {
        if regular(lines.iter().map(|l| l.matches(c).count()).collect(), 0) {
            return Some(Delimiter::Char(c));
        }
    }
    let gaps = lines.iter().map(|l| GAP.find_iter(l.trim_end()).count());
    regular(gaps.collect(), 1).then_some(Delimiter::Spaces)
}

fn by_spaces(line: &str) -> Vec<String> {
    GAP.split(line.trim())
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect()
}

fn split(line: &str, delimiter: Delimiter) -> Vec<String> {
    let whole = || vec![line.trim().to_string()];
    match delimiter {
        Delimiter::Tab => {
            let parts: Vec<String> = line
                .split('\t')
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(str::to_string)
                .collect();
            if parts.len() >= 2 {
                return parts;
            }
            // Righe allineate con spazi invece che con tabulazioni.
            let spaced = by_spaces(line);
            if spaced.len() >= 2 { spaced } else { whole() }
        }
        Delimiter::Spaces => {
            let parts = by_spaces(line);
            if parts.is_empty() { whole() } else { parts }
        }
        Delimiter::Char(c) => line
            .split(c)
            .map(|p| p.trim().to_string())
            .filter(|p| c != '|' || !p.is_empty())
            .collect(),
    }
}

/// Righe della tabella (tutte della stessa lunghezza); `None` se il testo
/// non è tabulare.
pub(crate) fn parse(text: &str) -> Option<Vec<Vec<String>>> {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.len() < 2 {
        return None;
    }
    let delimiter = delimiter(&lines)?;
    let rule = |c: &String| {
        !c.is_empty()
            && c.chars()
                .all(|c| matches!(c, '-' | ':' | '=' | '|') || c.is_whitespace())
    };
    let mut rows: Vec<Vec<String>> = lines
        .iter()
        .map(|line| split(line, delimiter))
        .filter(|row| !row.iter().all(rule))
        .collect();
    let columns = rows.iter().map(Vec::len).max()?;
    if columns < 2 {
        return None;
    }
    for row in &mut rows {
        row.resize(columns, String::new());
    }
    Some(rows)
}

fn markdown(headers: &[String], data: &[Vec<String>]) -> String {
    let escape = |s: &String| s.replace('|', "\\|").replace('\n', " ");
    let mut widths: Vec<usize> = headers
        .iter()
        .map(|h| escape(h).chars().count().max(3))
        .collect();
    for row in data {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(escape(cell).chars().count());
        }
    }
    let line = |row: &[String]| {
        let cells: Vec<String> = widths
            .iter()
            .zip(row)
            .map(|(&w, cell)| format!("{:<w$}", escape(cell)))
            .collect();
        format!("| {} |", cells.join(" | "))
    };
    let rule: Vec<String> = widths.iter().map(|w| "-".repeat(w + 2)).collect();
    let mut out = vec![line(headers), format!("|{}|", rule.join("|"))];
    out.extend(data.iter().map(|row| line(row)));
    out.join("\n")
}

fn escape_latex(cell: &str) -> String {
    let mut out = String::with_capacity(cell.len());
    for c in cell.chars() {
        match c {
            '&' | '%' | '$' | '#' | '_' | '{' | '}' => {
                out.push('\\');
                out.push(c);
            }
            '~' => out.push_str("\\textasciitilde{}"),
            '^' => out.push_str("\\textasciicircum{}"),
            '\\' => out.push_str("\\textbackslash{}"),
            _ => out.push(c),
        }
    }
    out
}

fn tabularx(headers: &[String], data: &[Vec<String>]) -> String {
    let row = |cells: &[String], bold: bool| {
        let cells: Vec<String> = cells
            .iter()
            .map(|cell| {
                let cell = escape_latex(cell);
                if bold {
                    format!("\\textbf{{{cell}}}")
                } else {
                    cell
                }
            })
            .collect();
        format!("{} \\\\", cells.join(" & "))
    };
    let mut out = vec![
        "% Richiede: \\usepackage{tabularx,booktabs}".to_string(),
        "\\begin{table}[htbp]".into(),
        "\\centering".into(),
        format!(
            "\\begin{{tabularx}}{{\\textwidth}}{{{}}}",
            "X".repeat(headers.len().max(1))
        ),
        "\\toprule".into(),
        row(headers, true),
        "\\midrule".into(),
    ];
    out.extend(data.iter().map(|cells| row(cells, false)));
    out.extend(
        [
            "\\bottomrule",
            "\\end{tabularx}",
            "\\caption{}",
            "\\label{tab:}",
            "\\end{table}",
        ]
        .map(str::to_string),
    );
    out.join("\n")
}

/// La tabella in Markdown (`latex = false`) o `tabularx`.
pub(crate) fn build(rows: &[Vec<String>], header: bool, latex: bool) -> String {
    let numbered: Vec<String>;
    let (headers, data) = if header && !rows.is_empty() {
        (&rows[0], &rows[1..])
    } else {
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        numbered = (1..=columns).map(|i| i.to_string()).collect();
        (&numbered, rows)
    };
    if latex {
        tabularx(headers, data)
    } else {
        markdown(headers, data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_notepadpq_on_every_case() {
        let cases: serde_json::Value =
            serde_json::from_str(include_str!("../../../fixtures/ui/npq_tables.json")).unwrap();
        let cases = cases.as_array().unwrap();
        assert_eq!(cases.len(), 11);
        for case in cases {
            let text = case["text"].as_str().unwrap();
            let results = case["results"].as_object().unwrap();
            let rows = parse(text);
            assert_eq!(rows.is_some(), !results.is_empty(), "{text:?}");
            let Some(rows) = rows else { continue };
            for (key, expected) in results {
                let (format, kind) = key.split_once('_').unwrap();
                let got = build(&rows, kind == "header", format == "tex");
                assert_eq!(got, expected.as_str().unwrap(), "{key} di {text:?}");
            }
        }
    }
}
