//! Strumenti LaTeX senza interfaccia: tabelle, citazioni, BibTeX, ricette e
//! toolchain.
//!
//! Le operazioni sulle tabelle lavorano su una singola regione del documento e
//! restituiscono un [`TableEdit`] (un passo di annullamento), come le
//! operazioni di `textops`. Il parser riconosce `&`, `\\`, `\hline`,
//! `\midrule` e `\multicolumn`.
//!
//! I comandi esterni (ChkTeX, lacheck, latexindent, tex-fmt) girano su un file
//! temporaneo e non leggono mai dati utente.

use std::path::{Path, PathBuf};

/// Ambienti tabella riconosciuti (come `editor/table_editor.py`).
pub const TABULAR_ENVS: &[&str] = &[
    "tabular",
    "tabular*",
    "tabularx",
    "tabulary",
    "array",
    "longtable",
    "supertabular",
    "xltabular",
    "tblr",
    "longtblr",
    "talltblr",
];

const COL_CHARS: &[u8] = b"lcrpmbLCRXJQYS";
const TBLR_ENVS: &[&str] = &["tblr", "longtblr", "talltblr"];

/// Operazione richiesta dal menu «Modifica tabelle».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableOp {
    /// Apre il dialog di modifica visiva (gestito dal desktop, non da `table_edit`).
    Dialog,
    RowAbove,
    RowBelow,
    ColumnLeft,
    ColumnRight,
    DeleteRow,
    DeleteColumn,
}

impl TableOp {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Dialog => "Modifica tabella (dialog)…",
            Self::RowAbove => "Inserisci riga sopra",
            Self::RowBelow => "Inserisci riga sotto",
            Self::ColumnLeft => "Inserisci colonna a sinistra",
            Self::ColumnRight => "Inserisci colonna a destra",
            Self::DeleteRow => "Elimina riga",
            Self::DeleteColumn => "Elimina colonna",
        }
    }
}

/// Strumento ausiliario di indici e glossari.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuxTool {
    MakeIndex,
    MakeGlossaries,
    Nomencl,
}

impl AuxTool {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::MakeIndex => "Esegui makeindex",
            Self::MakeGlossaries => "Esegui makeglossaries",
            Self::Nomencl => "Esegui nomencl",
        }
    }

    /// Programma realmente eseguito. La nomenclatura non ha un eseguibile
    /// `nomencl`: si processa con `makeindex -s nomencl.ist`, come fa anche
    /// la pipeline automatica e upstream (`nomencl_command`).
    #[must_use]
    pub fn program(self) -> &'static str {
        match self {
            Self::MakeIndex | Self::Nomencl => "makeindex",
            Self::MakeGlossaries => "makeglossaries",
        }
    }
}

/// Tabella riconosciuta attorno al cursore.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableInfo {
    pub begin_line: usize,
    pub end_line: usize,
    pub env: String,
    pub col_spec: String,
    /// Offset di byte della specifica dentro la riga `\begin`.
    pub spec_start: usize,
    pub spec_end: usize,
    pub col_count: usize,
    pub cursor_line: usize,
    pub cursor_col: usize,
}

/// Sostituzione di un'intera tabella (un solo passo di annullamento).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableEdit {
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub selection: (usize, usize),
}

fn line_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0usize];
    for (index, byte) in text.bytes().enumerate() {
        if byte == b'\n' {
            starts.push(index + 1);
        }
    }
    starts
}

fn lines_of(text: &str) -> Vec<&str> {
    text.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect()
}

fn line_of_offset(text: &str, offset: usize) -> usize {
    let starts = line_starts(text);
    starts
        .partition_point(|&start| start <= offset)
        .saturating_sub(1)
}

fn group_end(text: &str, start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    if bytes.get(start) != Some(&b'{') {
        return None;
    }
    let mut depth = 1usize;
    let mut index = start + 1;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 2,
            b'{' => {
                depth += 1;
                index += 1;
            }
            b'}' => {
                depth -= 1;
                index += 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => index += 1,
        }
    }
    None
}

fn group_at(text: &str, start: usize) -> Option<(String, usize)> {
    let end = group_end(text, start)?;
    Some((text[start + 1..end - 1].to_string(), end))
}

fn environment_name(line: &str, command: &str) -> Option<String> {
    let found = line.find(command)?;
    let rest = &line[found + command.len()..];
    let rest = rest.trim_start();
    let rest = rest.strip_prefix('{')?;
    let end = rest.find('}')?;
    Some(rest[..end].to_string())
}

fn column_token_starts(spec: &str) -> Vec<usize> {
    // Oltre il massimo del dialogo basta sapere che sono troppe: niente
    // amplificazione `*{999999999}{c}` (OOM) né ricorsione infinita.
    const MAX_STARTS: usize = 256;
    const MAX_DEPTH: usize = 16;
    fn inner(spec: &str, depth: usize) -> Vec<usize> {
        if depth > MAX_DEPTH {
            return Vec::new();
        }
        let bytes = spec.as_bytes();
        let mut out = Vec::new();
        let mut index = 0usize;
        while index < bytes.len() {
            if out.len() >= MAX_STARTS {
                break;
            }
            match bytes[index] {
                b'\\' => {
                    index += 1;
                    while index < bytes.len()
                        && (bytes[index].is_ascii_alphabetic() || bytes[index] == b'@')
                    {
                        index += 1;
                    }
                }
                b'*' => {
                    let mut cursor = index + 1;
                    while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                        cursor += 1;
                    }
                    let Some((number, after_number)) = group_at(spec, cursor) else {
                        index += 1;
                        continue;
                    };
                    let mut next = after_number;
                    while next < bytes.len() && bytes[next].is_ascii_whitespace() {
                        next += 1;
                    }
                    if let Some((repeated, after_repeated)) = group_at(spec, next) {
                        let repeat = number.trim().parse::<usize>().unwrap_or(0).min(MAX_STARTS);
                        let inner_starts = inner(&repeated, depth + 1);
                        'repeat: for _ in 0..repeat {
                            for position in &inner_starts {
                                if out.len() >= MAX_STARTS {
                                    break 'repeat;
                                }
                                out.push(index + 1 + position);
                            }
                        }
                        index = after_repeated;
                    } else {
                        index = after_number;
                    }
                }
                byte if COL_CHARS.contains(&byte) => {
                    out.push(index);
                    index += 1;
                    if matches!(byte, b'p' | b'm' | b'b') && bytes.get(index) == Some(&b'{') {
                        index = group_end(spec, index).unwrap_or(index);
                    } else if bytes.get(index) == Some(&b'[')
                        && let Some(close) = spec[index..].find(']')
                    {
                        index += close + 1;
                    }
                }
                b'>' | b'<' | b'!' | b'@' if bytes.get(index + 1) == Some(&b'{') => {
                    index = group_end(spec, index + 1).unwrap_or(index + 1);
                }
                _ => index += 1,
            }
        }
        out
    }
    inner(spec, 0)
}

fn column_token_end(spec: &str, index: usize) -> usize {
    let bytes = spec.as_bytes();
    let mut end = index + 1;
    if matches!(bytes[index], b'p' | b'm' | b'b') && bytes.get(end) == Some(&b'{') {
        end = group_end(spec, end).unwrap_or(end);
    }
    if bytes.get(end) == Some(&b'[')
        && let Some(close) = spec[end..].find(']')
    {
        end += close + 1;
    }
    end
}

fn top_level_ampersands(row: &str) -> Vec<usize> {
    let bytes = row.as_bytes();
    let mut positions = Vec::new();
    let mut depth = 0usize;
    let mut index = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 2,
            b'{' => {
                depth += 1;
                index += 1;
            }
            b'}' => {
                depth = depth.saturating_sub(1);
                index += 1;
            }
            b'&' if depth == 0 => {
                positions.push(index);
                index += 1;
            }
            _ => index += 1,
        }
    }
    positions
}

fn split_cells(content: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut previous = 0usize;
    for position in top_level_ampersands(content) {
        cells.push(content[previous..position].to_string());
        previous = position + 1;
    }
    cells.push(content[previous..].to_string());
    cells
}

fn row_terminator(row: &str) -> Option<usize> {
    let bytes = row.as_bytes();
    let mut depth = 0usize;
    let mut index = 0usize;
    while index + 1 < bytes.len() {
        match bytes[index] {
            b'\\' => {
                if bytes[index + 1] == b'\\' && depth == 0 {
                    return Some(index);
                }
                index += 2;
            }
            b'{' => {
                depth += 1;
                index += 1;
            }
            b'}' => {
                depth = depth.saturating_sub(1);
                index += 1;
            }
            _ => index += 1,
        }
    }
    None
}

fn split_row(row: &str) -> (&str, &str) {
    match row_terminator(row) {
        Some(index) => (&row[..index], &row[index..]),
        None => (row, ""),
    }
}

fn is_rule(line: &str) -> bool {
    let trimmed = line.trim_start();
    const RULES: &[&str] = &[
        "\\hline",
        "\\toprule",
        "\\midrule",
        "\\bottomrule",
        "\\cline",
        "\\cmidrule",
        "\\addlinespace",
    ];
    RULES.iter().any(|rule| trimmed.starts_with(rule))
}

fn is_data_row(line: &str) -> bool {
    let trimmed = line.trim();
    !trimmed.is_empty()
        && !trimmed.starts_with('%')
        && !is_rule(trimmed)
        && !trimmed.starts_with("\\begin{")
        && !trimmed.starts_with("\\end{")
}

/// Trova la tabular attorno al cursore (offset di byte).
#[must_use]
pub fn detect_table(text: &str, cursor: usize) -> Option<TableInfo> {
    let lines = lines_of(text);
    if lines.is_empty() {
        return None;
    }
    let starts = line_starts(text);
    let cursor_line = line_of_offset(text, cursor).min(lines.len() - 1);

    let mut begin = None;
    for (row, line) in lines.iter().enumerate().take(cursor_line + 1).rev() {
        if let Some(env) = environment_name(line, "\\begin")
            && TABULAR_ENVS.contains(&env.as_str())
        {
            begin = Some((row, env));
            break;
        }
        if row < cursor_line
            && environment_name(line, "\\end")
                .is_some_and(|env| TABULAR_ENVS.contains(&env.as_str()))
        {
            return None;
        }
    }
    let (begin_line, env) = begin?;

    let mut end_line = None;
    for (row, line) in lines.iter().enumerate().skip(cursor_line) {
        if environment_name(line, "\\end").as_deref() == Some(env.as_str()) {
            end_line = Some(row);
            break;
        }
    }
    let end_line = end_line?;

    let (col_spec, spec_start, spec_end) = extract_col_spec(lines[begin_line], &env)?;
    let col_count = oxi_latex::tabular::count_tabular_cols(&col_spec);
    let prefix = &lines[cursor_line][..cursor
        .saturating_sub(starts[cursor_line])
        .min(lines[cursor_line].len())];
    let prefix_chars = prefix.chars().count();
    let separators = oxi_latex::tabular::separator_positions(prefix);
    let cursor_col = separators
        .iter()
        .filter(|&&position| position < prefix_chars)
        .count()
        .min(col_count.saturating_sub(1));

    Some(TableInfo {
        begin_line,
        end_line,
        env,
        col_spec,
        spec_start,
        spec_end,
        col_count,
        cursor_line,
        cursor_col,
    })
}

fn extract_col_spec(line: &str, env: &str) -> Option<(String, usize, usize)> {
    if TBLR_ENVS.contains(&env) {
        let found = line.find("colspec")?;
        let after = &line[found + "colspec".len()..];
        let equals = after.find('=')?;
        let mut start = found + "colspec".len() + equals + 1;
        let bytes = line.as_bytes();
        while start < bytes.len() && bytes[start].is_ascii_whitespace() {
            start += 1;
        }
        let end = group_end(line, start)?;
        return Some((line[start + 1..end - 1].to_string(), start + 1, end - 1));
    }

    let bytes = line.as_bytes();
    let mut index = 0usize;
    let mut candidates = Vec::new();
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 2,
            b'{' => {
                let Some(end) = group_end(line, index) else {
                    break;
                };
                let content = &line[index + 1..end - 1];
                if content.bytes().any(|byte| COL_CHARS.contains(&byte))
                    && !oxi_latex::tabular::looks_like_length(content)
                {
                    candidates.push((content.to_string(), index + 1, end - 1));
                }
                index = end;
            }
            _ => index += 1,
        }
    }
    candidates.pop()
}

fn table_region(text: &str, info: &TableInfo) -> (usize, usize, Vec<String>, String) {
    let starts = line_starts(text);
    let lines = lines_of(text);
    let start = starts[info.begin_line];
    let end = if info.end_line + 1 < starts.len() {
        starts[info.end_line + 1]
    } else {
        text.len()
    };
    let region = &text[start..end];
    let newline = if region.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let body = lines[info.begin_line..=info.end_line]
        .iter()
        .map(|line| (*line).to_string())
        .collect();
    (start, end, body, newline.to_string())
}

/// Applica una modifica alla tabella attorno al cursore.
///
/// Restituisce `Err` con il messaggio da mostrare nella statusbar quando il
/// cursore non è in una tabella o l'operazione non è possibile (riga di
/// separazione, ultima colonna).
pub fn table_edit(text: &str, cursor: usize, op: TableOp) -> Result<TableEdit, String> {
    let info = detect_table(text, cursor)
        .ok_or_else(|| "Posiziona il cursore all'interno di una tabella".to_string())?;
    let not_possible = || "Operazione non possibile su questa tabella".to_string();
    let (start, end, mut body, newline) = table_region(text, &info);
    let local_cursor = info.cursor_line - info.begin_line;

    match op {
        TableOp::Dialog => {
            return Err("Usa il dialog Modifica tabella".to_string());
        }
        TableOp::RowAbove | TableOp::RowBelow => {
            let target = if is_data_row(&body[local_cursor]) {
                local_cursor
            } else {
                (0..body.len())
                    .filter(|&row| is_data_row(&body[row]))
                    .min_by_key(|&row| {
                        if op == TableOp::RowBelow {
                            row.saturating_sub(local_cursor)
                        } else {
                            local_cursor.saturating_sub(row)
                        }
                    })
                    .ok_or_else(not_possible)?
            };
            let indent: String = body[target]
                .chars()
                .take_while(|c| c.is_whitespace())
                .collect();
            let cells = vec![""; info.col_count].join(" & ");
            let new_row = format!("{indent}{cells} \\\\");
            let at = if op == TableOp::RowBelow {
                target + 1
            } else {
                target
            };
            body.insert(at, new_row);
        }
        TableOp::DeleteRow => {
            if !is_data_row(&body[local_cursor]) {
                return Err(not_possible());
            }
            body.remove(local_cursor);
        }
        TableOp::ColumnLeft | TableOp::ColumnRight | TableOp::DeleteColumn => {
            let insert_pos = match op {
                TableOp::ColumnLeft => info.cursor_col,
                TableOp::ColumnRight => info.cursor_col + 1,
                _ => info.cursor_col,
            };
            if op == TableOp::DeleteColumn && info.col_count <= 1 {
                return Err("Impossibile eliminare l'unica colonna".to_string());
            }
            let begin = &body[0];
            let new_spec = if op == TableOp::DeleteColumn {
                remove_column(&info.col_spec, insert_pos)
            } else {
                insert_column(&info.col_spec, insert_pos)
            };
            body[0] = format!(
                "{}{}{}",
                &begin[..info.spec_start],
                new_spec,
                &begin[info.spec_end..]
            );
            for row in 1..body.len().saturating_sub(1) {
                if !is_data_row(&body[row]) {
                    continue;
                }
                let (content, suffix) = split_row(&body[row]);
                let mut cells = split_cells(content);
                match op {
                    TableOp::DeleteColumn => delete_cell(&mut cells, insert_pos),
                    _ => insert_cell(&mut cells, insert_pos),
                }
                body[row] = format!("{}{suffix}", cells.join("&"));
            }
        }
    }

    let mut replacement = body.join(&newline);
    if text[start..end].ends_with('\n') {
        replacement.push_str(&newline);
    }
    Ok(TableEdit {
        start,
        end,
        text: replacement,
        selection: (start, start),
    })
}

/// Righe del corpo di una tabella per il dialog di modifica visiva.
/// Le righe `Rule`/`Raw` viaggiano verbatim (round-trip), solo le
/// `Data` sono editabili in griglia.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableRow {
    /// Riga regola (`\hline`, `\toprule`, `\cline{..}`, ...).
    Rule(String),
    /// Riga dati su una singola riga fisica: indentazione originale
    /// e celle con trim esterno (`\multicolumn` esclusa dal parse).
    Data { indent: String, cells: Vec<String> },
    /// Riga non-dati (commenti, vuote, continuazioni di riga,
    /// suffissi esotici dopo `\\`): verbatim, non editabile.
    Raw(String),
}

/// Modello di una tabella esistente per il dialog di modifica.
/// `generate_table(parse(x))` è idempotente sul whitespace
/// normalizzato e identico a `x` per tabelle in forma canonica.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableModel {
    pub env: String,
    /// Specifica colonne (contenuto tra graffe, o valore `colspec=` per tblr).
    pub spec: String,
    /// Intervallo della specifica dentro `begin_line` (byte).
    pub spec_start: usize,
    pub spec_end: usize,
    pub begin_line: String,
    pub end_line: String,
    pub newline: String,
    pub trailing_newline: bool,
    pub rows: Vec<TableRow>,
}

/// Limiti del dialog (oltre: rifiuto con messaggio, come `spreadsheet_view`).
pub const TABLE_DIALOG_MAX_ROWS: usize = 200;
pub const TABLE_DIALOG_MAX_COLS: usize = 32;

impl TableModel {
    #[must_use]
    pub fn col_count(&self) -> usize {
        column_token_starts(&self.spec).len()
    }

    /// Indici in `rows` delle righe dati, in ordine.
    #[must_use]
    pub fn data_row_indices(&self) -> Vec<usize> {
        self.rows
            .iter()
            .enumerate()
            .filter_map(|(index, row)| matches!(row, TableRow::Data { .. }).then_some(index))
            .collect()
    }

    fn default_indent(&self) -> String {
        self.rows
            .iter()
            .find_map(|row| match row {
                TableRow::Data { indent, .. } => Some(indent.clone()),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// Inserisce una riga dati vuota dopo la riga dati `data_index`.
    pub fn insert_row(&mut self, data_index: usize) -> bool {
        let indices = self.data_row_indices();
        if indices.len() >= TABLE_DIALOG_MAX_ROWS || data_index >= indices.len() {
            return false;
        }
        let indent = self.default_indent();
        let cols = self.col_count();
        self.rows.insert(
            indices[data_index] + 1,
            TableRow::Data {
                indent,
                cells: vec![String::new(); cols],
            },
        );
        true
    }

    /// Elimina la riga dati `data_index` (ne resta almeno una).
    pub fn delete_row(&mut self, data_index: usize) -> bool {
        let indices = self.data_row_indices();
        if indices.len() <= 1 || data_index >= indices.len() {
            return false;
        }
        self.rows.remove(indices[data_index]);
        true
    }

    /// Inserisce una colonna vuota in posizione `col` (spec `c`).
    /// Rifiutato per spec con ripetizione `*{n}{...}` in v1.
    pub fn insert_column(&mut self, col: usize) -> bool {
        if self.spec.contains('*')
            || self.col_count() >= TABLE_DIALOG_MAX_COLS
            || col > self.col_count()
        {
            return false;
        }
        self.spec = insert_column(&self.spec, col);
        self.mutate_data_cells(|cells| {
            while cells.len() < col {
                cells.push(String::new());
            }
            cells.insert(col, String::new());
        });
        true
    }

    /// Elimina la colonna `col` (spec e celle; resta almeno una colonna).
    pub fn delete_column(&mut self, col: usize) -> bool {
        if self.spec.contains('*') || self.col_count() <= 1 || col >= self.col_count() {
            return false;
        }
        self.spec = remove_column(&self.spec, col);
        self.mutate_data_cells(|cells| {
            if col < cells.len() {
                cells.remove(col);
            }
        });
        true
    }

    fn mutate_data_cells(&mut self, mut op: impl FnMut(&mut Vec<String>)) {
        for row in &mut self.rows {
            if let TableRow::Data { cells, .. } = row {
                op(cells);
            }
        }
    }

    /// Imposta l'allineamento `l`/`c`/`r` della colonna `col`, solo per
    /// token semplici (niente `p{..}`, `X[..]`, `>{..}p{..}`): altrove
    /// la spec resta intatta e il dialog disabilita la scelta.
    pub fn set_alignment(&mut self, col: usize, align: u8) -> bool {
        if !matches!(align, b'l' | b'c' | b'r') {
            return false;
        }
        let starts = column_token_starts(&self.spec);
        let Some(&at) = starts.get(col) else {
            return false;
        };
        if column_token_end(&self.spec, at) != at + 1
            || !matches!(self.spec.as_bytes()[at], b'l' | b'c' | b'r')
        {
            return false;
        }
        self.spec
            .replace_range(at..at + 1, &(align as char).to_string());
        true
    }
}

/// Tabella parsata attorno al cursore, pronta per il dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedTable {
    pub info: TableInfo,
    pub model: TableModel,
    pub start: usize,
    pub end: usize,
}

/// Parsa la tabella al cursore in un [`TableModel`] editabile.
///
/// Rifiuti con messaggio (mai corruzione silenziosa): nessuna tabella,
/// `\multicolumn` su una riga dati (restano le operazioni testuali del
/// menu), righe con più celle della specifica, oltre i limiti dialog.
pub fn parse_table_model(text: &str, cursor: usize) -> Result<ParsedTable, String> {
    let info = detect_table(text, cursor)
        .ok_or_else(|| "Posiziona il cursore all'interno di una tabella".to_string())?;
    if info.col_count == 0 || info.col_count > TABLE_DIALOG_MAX_COLS {
        return Err("Tabella fuori dai limiti del dialog (colonne)".to_string());
    }
    let (start, end, body, newline) = table_region(text, &info);
    if info.begin_line == info.end_line || body.len() < 2 {
        return Err(
            "Tabella su una sola riga: usa le operazioni testuali dal menu Modifica tabelle"
                .to_string(),
        );
    }
    let trailing_newline = text[start..end].ends_with('\n');

    let mut rows: Vec<TableRow> = Vec::new();
    let mut data_rows = 0usize;
    let mut index = 1usize;
    while index + 1 < body.len() {
        let line = &body[index];
        if is_rule(line) {
            rows.push(TableRow::Rule(line.clone()));
            index += 1;
            continue;
        }
        if !is_data_row(line) {
            rows.push(TableRow::Raw(line.clone()));
            index += 1;
            continue;
        }
        // Grappolo di righe dati consecutive: se una riga senza `\\`
        // è seguita da un'altra riga dati è una continuation su più
        // righe fisiche -> verbatim Raw, non editabile.
        let mut cluster_end = index;
        while cluster_end + 1 < body.len() && is_data_row(&body[cluster_end + 1]) {
            cluster_end += 1;
        }
        // Continuation: una riga del grappolo senza terminatore prima
        // dell'ultima riga dati -> riga LaTeX spezzata su piu' righe
        // fisiche, verbatim Raw per tutto il grappolo.
        let continuation = (index..cluster_end).any(|at| split_row(&body[at]).1.is_empty());
        for raw in &body[index..=cluster_end] {
            let (content, suffix) = split_row(raw);
            let suffix_ok = suffix == "\\\\" || suffix.is_empty();
            if continuation || !suffix_ok {
                rows.push(TableRow::Raw(raw.clone()));
                continue;
            }
            if content.contains("\\multicolumn") {
                return Err(
                    "Tabella con \\multicolumn: usa le operazioni testuali dal menu Modifica tabelle"
                        .to_string(),
                );
            }
            let mut cells: Vec<String> = split_cells(content)
                .iter()
                .map(|cell| cell.trim().to_string())
                .collect();
            if cells.len() > info.col_count {
                return Err(
                    "Riga con più colonne della specifica: dialog non disponibile".to_string(),
                );
            }
            while cells.len() < info.col_count {
                cells.push(String::new());
            }
            data_rows += 1;
            if data_rows > TABLE_DIALOG_MAX_ROWS {
                return Err("Tabella fuori dai limiti del dialog (righe)".to_string());
            }
            let indent: String = raw.chars().take_while(|c| c.is_whitespace()).collect();
            rows.push(TableRow::Data { indent, cells });
        }
        index = cluster_end + 1;
    }

    let model = TableModel {
        env: info.env.clone(),
        spec: info.col_spec.clone(),
        spec_start: info.spec_start,
        spec_end: info.spec_end,
        begin_line: body.first().cloned().unwrap_or_default(),
        end_line: body.last().cloned().unwrap_or_default(),
        newline,
        trailing_newline,
        rows,
    };
    Ok(ParsedTable {
        info,
        model,
        start,
        end,
    })
}

/// Rigenera il testo della regione tabella dal modello: righe
/// `Rule`/`Raw` verbatim, dati come `indent + celle.join(" & ") + " \\\\"`.
#[must_use]
pub fn generate_table(model: &TableModel) -> String {
    let mut out = String::new();
    out.push_str(&model.begin_line[..model.spec_start]);
    out.push_str(&model.spec);
    out.push_str(&model.begin_line[model.spec_end..]);
    out.push_str(&model.newline);
    for row in &model.rows {
        match row {
            TableRow::Rule(line) | TableRow::Raw(line) => {
                out.push_str(line);
                out.push_str(&model.newline);
            }
            TableRow::Data { indent, cells } => {
                out.push_str(indent);
                out.push_str(&cells.join(" & "));
                out.push_str(" \\\\");
                out.push_str(&model.newline);
            }
        }
    }
    out.push_str(&model.end_line);
    if model.trailing_newline {
        out.push_str(&model.newline);
    }
    out
}

fn insert_column(spec: &str, position: usize) -> String {
    let starts = column_token_starts(spec);
    let at = starts.get(position).copied().unwrap_or(spec.len());
    format!("{}c{}", &spec[..at], &spec[at..])
}

fn remove_column(spec: &str, position: usize) -> String {
    let starts = column_token_starts(spec);
    let Some(&at) = starts.get(position) else {
        return spec.to_string();
    };
    let token_end = column_token_end(spec, at);
    let mut out = format!("{}{}", &spec[..at], &spec[token_end..]);
    if let Some(byte) = out.as_bytes().get(at) {
        if *byte == b'|' {
            out.remove(at);
        } else if at > 0 && out.as_bytes().get(at - 1) == Some(&b'|') {
            out.remove(at - 1);
        }
    }
    out
}

struct Multicolumn {
    count: usize,
    start: usize,
    count_start: usize,
    count_end: usize,
    content_start: usize,
    content_end: usize,
}

fn multicolumn(cell: &str) -> Option<Multicolumn> {
    let found = cell.find("\\multicolumn")?;
    let mut cursor = found + "\\multicolumn".len();
    let bytes = cell.as_bytes();
    while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
        cursor += 1;
    }
    let (number, after_number) = group_at(cell, cursor)?;
    let count = number.trim().parse::<usize>().ok()?;
    let mut next = after_number;
    while next < bytes.len() && bytes[next].is_ascii_whitespace() {
        next += 1;
    }
    let (_, after_align) = group_at(cell, next)?;
    let mut content = after_align;
    while content < bytes.len() && bytes[content].is_ascii_whitespace() {
        content += 1;
    }
    let (_, after_content) = group_at(cell, content)?;
    Some(Multicolumn {
        count,
        start: found,
        count_start: cursor + 1,
        count_end: after_number - 1,
        content_start: content + 1,
        content_end: after_content - 1,
    })
}

fn set_multicolumn_count(cell: &str, column: &Multicolumn, count: usize) -> String {
    format!(
        "{}{}{}",
        &cell[..column.count_start],
        count,
        &cell[column.count_end..]
    )
}

fn insert_cell(cells: &mut Vec<String>, position: usize) {
    let mut visual = 0usize;
    for index in 0..cells.len() {
        let span = multicolumn(&cells[index]).map_or(1, |column| column.count);
        if position < visual + span {
            if span > 1 {
                let column = multicolumn(&cells[index]).expect("span > 1");
                cells[index] = set_multicolumn_count(&cells[index], &column, span + 1);
            } else {
                cells.insert(index, " ".to_string());
            }
            return;
        }
        visual += span;
    }
    cells.push(" ".to_string());
}

fn delete_cell(cells: &mut Vec<String>, position: usize) {
    let mut visual = 0usize;
    for index in 0..cells.len() {
        let Some(column) = multicolumn(&cells[index]) else {
            if position == visual {
                cells.remove(index);
                return;
            }
            visual += 1;
            continue;
        };
        let span = column.count;
        if position < visual + span {
            if span > 1 {
                if span == 2 {
                    cells[index] = format!(
                        "{}{}{}",
                        &cells[index][..column.start],
                        &cells[index][column.content_start..column.content_end],
                        &cells[index][column.content_end + 1..]
                    );
                } else {
                    cells[index] = set_multicolumn_count(&cells[index], &column, span - 1);
                }
            } else {
                cells.remove(index);
            }
            return;
        }
        visual += span;
    }
}

/// Riferimenti `.bib` dichiarati nel documento (`\bibliography`, `\addbibresource`).
#[must_use]
pub fn bibliography_references(tex: &str) -> Vec<String> {
    let masked = oxi_latex::mask_latex_comments(tex);
    oxi_latex::tokenizer::scan_document(&masked).bibliography_references
}

/// File `.bib` esistenti per un progetto, partendo dai suoi sorgenti.
///
/// `sources` contiene `(percorso, testo)` di ogni sorgente LaTeX; se non ci
/// sono riferimenti espliciti si cercano i `.bib` nella cartella del primo
/// sorgente.
#[must_use]
pub fn bib_files_from_sources(
    sources: &[(PathBuf, String)],
    fallback_dir: Option<&Path>,
) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for (path, text) in sources {
        let directory = path.parent().unwrap_or_else(|| Path::new("."));
        for reference in bibliography_references(text) {
            let candidate = directory.join(&reference);
            let candidates = [
                candidate.clone(),
                if candidate.extension().is_some() {
                    candidate.clone()
                } else {
                    candidate.with_extension("bib")
                },
                directory.join(format!("{reference}.bib")),
            ];
            if let Some(found) = candidates.into_iter().find(|path| path.is_file()) {
                let canonical = found.canonicalize().unwrap_or(found);
                if !files.contains(&canonical) {
                    files.push(canonical);
                }
            }
        }
    }
    if files.is_empty()
        && let Some(directory) = fallback_dir
        && let Ok(read) = std::fs::read_dir(directory)
    {
        let mut found: Vec<PathBuf> = read
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("bib"))
            })
            .collect();
        found.sort();
        files.extend(found);
    }
    files
}

/// Voce mostrata dal selettore «Scegli citazione».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitationEntry {
    pub key: String,
    pub author: String,
    pub year: String,
    pub title: String,
}

impl CitationEntry {
    #[must_use]
    pub fn label(&self) -> String {
        let annotation = [self.author.as_str(), self.year.as_str()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if annotation.is_empty() {
            self.key.clone()
        } else {
            format!("{}  [{annotation}]", self.key)
        }
    }
}

/// Chiavi e metadati di una bibliografia BibTeX.
#[must_use]
pub fn citations_from_bib(text: &str) -> Vec<CitationEntry> {
    let uncommented = oxi_bibtex::strip_bib_comments(text);
    let mut entries: Vec<CitationEntry> = oxi_bibtex::parse_bibtex_entries(&uncommented)
        .into_iter()
        .map(|(key, entry)| CitationEntry {
            key,
            author: entry.author,
            year: entry.year,
            title: entry.title,
        })
        .collect();
    entries.sort_by_key(|a| a.key.to_lowercase());
    entries
}

fn command_name_at(text: &str, at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    if bytes.get(at) != Some(&b'\\') {
        return None;
    }
    let mut end = at + 1;
    if !(bytes
        .get(end)
        .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'@'))
    {
        return None;
    }
    while bytes
        .get(end)
        .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'@')
    {
        end += 1;
    }
    Some(end)
}

fn skip_spaces_only(bytes: &[u8], mut at: usize) -> usize {
    while at < bytes.len() && matches!(bytes[at], b' ' | b'\t' | b'\r' | b'\n') {
        at += 1;
    }
    at
}

fn bracket_end(text: &str, at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    if bytes.get(at) != Some(&b'[') {
        return None;
    }
    let mut depth = 0i32;
    let mut index = at;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' if index + 1 < bytes.len() => index += 2,
            b'[' => {
                depth += 1;
                index += 1;
            }
            b']' => {
                depth -= 1;
                index += 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => index += 1,
        }
    }
    None
}

/// Fine del gruppo `{...}` che inizia a `at` (byte), con graffe annidate.
fn brace_end(text: &str, at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    if bytes.get(at) != Some(&b'{') {
        return None;
    }
    let mut depth = 0i32;
    let mut index = at;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' if index + 1 < bytes.len() => index += 2,
            b'%' => {
                index = bytes[index..]
                    .iter()
                    .position(|&b| b == b'\n')
                    .map_or(bytes.len(), |offset| index + offset + 1);
            }
            b'{' => {
                depth += 1;
                index += 1;
            }
            b'}' => {
                depth -= 1;
                index += 1;
                if depth == 0 {
                    return Some(index - 1);
                }
            }
            _ => index += 1,
        }
    }
    None
}

/// Trova il comando citazione il cui argomento `{...}` contiene `offset`.
/// Restituisce `(open_brace, close_brace)`.
fn citation_group_at(text: &str, offset: usize) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    if oxi_latex::is_latex_literal(text, offset.min(bytes.len().saturating_sub(1))) {
        return None;
    }
    let mut search = offset.min(bytes.len());
    while let Some(relative) = text[..search].rfind('\\') {
        let at = relative;
        let escaped = text.as_bytes()[..at]
            .iter()
            .rev()
            .take_while(|&&b| b == b'\\')
            .count()
            % 2
            == 1;
        if escaped {
            search = at;
            continue;
        }
        let Some(name_end) = command_name_at(text, at) else {
            search = at;
            continue;
        };
        let name = &text[at + 1..name_end];
        if !oxi_latex::annotations::is_citation_command_name(name) {
            search = at;
            continue;
        }
        let mut cursor = name_end;
        if bytes.get(cursor) == Some(&b'*') {
            cursor += 1;
        }
        cursor = skip_spaces_only(bytes, cursor);
        while bytes.get(cursor) == Some(&b'[') {
            let Some(end) = bracket_end(text, cursor) else {
                break;
            };
            cursor = skip_spaces_only(bytes, end);
        }
        if bytes.get(cursor) == Some(&b'{')
            && let Some(close) = brace_end(text, cursor)
            && offset >= cursor
            && offset <= close
        {
            return Some((cursor, close));
        }
        search = at;
    }
    None
}

/// Inserisce `\cite{key}` alla selezione o completa l'argomento di un
/// comando citazione esistente senza perdere le chiavi già presenti.
#[must_use]
pub fn citation_edit(text: &str, selection: (usize, usize), key: &str) -> TableEdit {
    let (anchor, head) = (selection.0.min(selection.1), selection.0.max(selection.1));
    let anchor = anchor.min(text.len());
    let head = head.min(text.len());
    if let Some((open, close)) = citation_group_at(text, anchor) {
        // Selezione non vuota dentro l'argomento: si sostituisce solo la
        // parte selezionata, preservando le altre chiavi.
        if head > anchor && anchor > open && head <= close {
            return TableEdit {
                start: anchor,
                end: head,
                text: key.to_string(),
                selection: (anchor + key.len(), anchor + key.len()),
            };
        }
        let content = &text[open + 1..close];
        let trimmed = content.trim();
        if trimmed.is_empty() {
            return TableEdit {
                start: open + 1,
                end: close,
                text: key.to_string(),
                selection: (open + 1 + key.len(), open + 1 + key.len()),
            };
        }
        if trimmed.contains(',') {
            // Più chiavi: si aggiunge in coda invece di azzerare l'elenco.
            let body_trimmed = content.trim_end();
            let trailing = &content[body_trimmed.len()..];
            let separator = if body_trimmed.ends_with(',') {
                " "
            } else {
                ", "
            };
            let replacement = format!("{body_trimmed}{separator}{key}{trailing}");
            let caret = open + 1 + body_trimmed.len() + separator.len() + key.len();
            return TableEdit {
                start: open + 1,
                end: close,
                text: replacement,
                selection: (caret, caret),
            };
        }
        // Una sola chiave (anche parziale): si sostituisce l'intero contenuto.
        return TableEdit {
            start: open + 1,
            end: close,
            text: key.to_string(),
            selection: (open + 1 + key.len(), open + 1 + key.len()),
        };
    }
    let citation = format!("\\cite{{{key}}}");
    TableEdit {
        start: anchor,
        end: head,
        text: citation.clone(),
        selection: (anchor + citation.len(), anchor + citation.len()),
    }
}

/// Tipi di voce del BibTeX Wizard (campi obbligatori come l'upstream).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BibType {
    pub kind: &'static str,
    pub label: &'static str,
    pub required: &'static [&'static str],
}

/// Tipi di voce proposti dal wizard.
pub const BIB_TYPES: &[BibType] = &[
    BibType {
        kind: "article",
        label: "Article — rivista scientifica",
        required: &["author", "title", "journal", "year"],
    },
    BibType {
        kind: "book",
        label: "Book — libro",
        required: &["author", "title", "publisher", "year"],
    },
    BibType {
        kind: "inproceedings",
        label: "InProceedings — conferenza",
        required: &["author", "title", "booktitle", "year"],
    },
    BibType {
        kind: "incollection",
        label: "InCollection — capitolo in libro",
        required: &["author", "title", "booktitle", "publisher", "year"],
    },
    BibType {
        kind: "inbook",
        label: "InBook — sezione di libro",
        required: &["author", "title", "chapter", "publisher", "year"],
    },
    BibType {
        kind: "proceedings",
        label: "Proceedings — atti",
        required: &["title", "year"],
    },
    BibType {
        kind: "phdthesis",
        label: "PhD Thesis — tesi di dottorato",
        required: &["author", "title", "school", "year"],
    },
    BibType {
        kind: "mastersthesis",
        label: "Masters Thesis — tesi magistrale",
        required: &["author", "title", "school", "year"],
    },
    BibType {
        kind: "techreport",
        label: "Tech Report — rapporto tecnico",
        required: &["author", "title", "institution", "year"],
    },
    BibType {
        kind: "misc",
        label: "Misc — generico",
        required: &[],
    },
    BibType {
        kind: "unpublished",
        label: "Unpublished — non pubblicato",
        required: &["author", "title", "note"],
    },
    BibType {
        kind: "manual",
        label: "Manual — manuale tecnico",
        required: &["title"],
    },
    BibType {
        kind: "online",
        label: "Online — risorsa web (biblatex)",
        required: &["author", "title", "url", "urldate"],
    },
];

/// Campi raccolti dal wizard, in ordine di richiesta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BibWizardDraft {
    pub kind: &'static str,
    pub fields: Vec<&'static str>,
    pub values: Vec<String>,
    pub index: usize,
}

impl BibWizardDraft {
    #[must_use]
    pub fn new(kind: &'static str, required: &'static [&'static str]) -> Self {
        let mut fields = vec!["key"];
        fields.extend_from_slice(required);
        Self {
            kind,
            values: vec![String::new(); fields.len()],
            fields,
            index: 0,
        }
    }

    #[must_use]
    pub fn current(&self) -> Option<&'static str> {
        self.fields.get(self.index).copied()
    }

    pub fn take_value(&mut self, value: String) {
        if let Some(slot) = self.values.get_mut(self.index) {
            *slot = value.trim().to_string();
        }
        self.index += 1;
    }

    #[must_use]
    pub fn done(&self) -> bool {
        self.index >= self.fields.len()
    }

    /// Rendering BibTeX, con i campi vuoti omessi.
    #[must_use]
    pub fn render(&self) -> String {
        let key = self
            .values
            .first()
            .filter(|key| !key.is_empty())
            .cloned()
            .unwrap_or_else(|| format!("{}Key", self.kind));
        let mut lines = vec![format!("@{}{{{key},", self.kind)];
        for (field, value) in self.fields.iter().zip(&self.values).skip(1) {
            if value.is_empty() {
                continue;
            }
            lines.push(format!(
                "  {field:<14} = {{{}}},",
                escape_bib_value(&escape_latex(value))
            ));
        }
        lines.push("}".to_string());
        lines.join("\n")
    }
}

/// Escape minimo dei valori BibTeX: protegge le graffe non bilanciate.
#[must_use]
pub fn escape_bib_value(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut depth = 0i32;
    for character in value.chars() {
        match character {
            '{' => {
                depth += 1;
                out.push(character);
            }
            '}' if depth > 0 => {
                depth -= 1;
                out.push(character);
            }
            '}' => out.push_str("\\}"),
            _ => out.push(character),
        }
    }
    for _ in 0..depth.max(0) {
        out.push('}');
    }
    out
}

/// Escape dei caratteri speciali LaTeX (per testo proveniente dall'utente).
#[must_use]
pub fn escape_latex(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("\\&"),
            '%' => out.push_str("\\%"),
            '$' => out.push_str("\\$"),
            '#' => out.push_str("\\#"),
            '_' => out.push_str("\\_"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '~' => out.push_str("\\textasciitilde{}"),
            '^' => out.push_str("\\textasciicircum{}"),
            '\\' => out.push_str("\\textbackslash{}"),
            _ => out.push(character),
        }
    }
    out
}

/// Snippet dell'assistente tabelle/equazioni/ambienti.
pub const WIZARD_TEMPLATES: &[(&str, &str, usize)] = &[
    (
        "Tabella 3×3 con booktabs",
        "\\begin{table}[htbp]\n    \\centering\n    \\caption{}\n    \\label{tab:}\n    \\begin{tabular}{lll}\n        \\toprule\n        Intestazione 1 & Intestazione 2 & Intestazione 3 \\\\\n        \\midrule\n         &  &  \\\\\n         &  &  \\\\\n        \\bottomrule\n    \\end{tabular}\n\\end{table}",
        "\\begin{table}[htbp]\n    \\centering\n    \\caption{".len(),
    ),
    (
        "Equazione numerata con etichetta",
        "\\begin{equation}\n    \\label{eq:}\n    E = mc^2\n\\end{equation}",
        "\\begin{equation}\n    \\label{eq:".len(),
    ),
    (
        "Equazione su più righe (align)",
        "\\begin{align}\n    a &= b + c \\\\\n    d &= e - f\n\\end{align}",
        "\\begin{align}\n    ".len(),
    ),
    (
        "Figura con didascalia",
        "\\begin{figure}[htbp]\n    \\centering\n    \\includegraphics[width=0.8\\linewidth]{}\n    \\caption{}\n    \\label{fig:}\n\\end{figure}",
        "\\begin{figure}[htbp]\n    \\centering\n    \\includegraphics[width=0.8\\linewidth]{"
            .len(),
    ),
    (
        "Elenco puntato",
        "\\begin{itemize}\n    \\item \n\\end{itemize}",
        "\\begin{itemize}\n    \\item ".len(),
    ),
    (
        "Ambiente abstract",
        "\\begin{abstract}\n    \n\\end{abstract}",
        "\\begin{abstract}\n    ".len(),
    ),
    (
        "Due colonne (multicols)",
        "\\begin{multicols}{2}\n    \n\\end{multicols}",
        "\\begin{multicols}{2}\n    ".len(),
    ),
    (
        "Matrice 3×3 (pmatrix)",
        "\\begin{equation}\n    \\begin{pmatrix}\n        a & b & c \\\\\n        d & e & f \\\\\n        g & h & i\n    \\end{pmatrix}\n\\end{equation}",
        "\\begin{equation}\n    \\begin{pmatrix}\n        ".len(),
    ),
    (
        "Sistema di casi (cases)",
        "\\begin{equation}\n    f(x) = \\begin{cases}\n        a & x > 0 \\\\\n        b & x \\leq 0\n    \\end{cases}\n\\end{equation}",
        "\\begin{equation}\n    f(x) = \\begin{cases}\n        ".len(),
    ),
    ("Frazione", "\\frac{}{}", "\\frac{".len()),
    ("Radice quadrata", "\\sqrt{}", "\\sqrt{".len()),
    ("Radice ennesima", "\\sqrt[n]{}", "\\sqrt[n]{".len()),
    (
        "Integrale definito",
        "\\int_{a}^{b} f(x) \\, dx",
        "\\int_{".len(),
    ),
    (
        "Sommatoria con limiti",
        "\\sum_{i=1}^{n} a_i",
        "\\sum_{i=".len(),
    ),
    ("Limite", "\\lim_{x \\to \\infty} f(x)", "\\lim_{".len()),
    (
        "Vettore colonna",
        "\\begin{equation}\n    \\begin{pmatrix}\n        x_1 \\\\\n        x_2\n    \\end{pmatrix}\n\\end{equation}",
        "\\begin{equation}\n    \\begin{pmatrix}\n        ".len(),
    ),
    (
        "Ambiente teorema",
        "\\begin{theorem}\n    \n\\end{theorem}",
        "\\begin{theorem}\n    ".len(),
    ),
];

/// Simboli della palette (categoria, comando), come l'upstream.
pub const SYMBOLS: &[(&str, &str)] = &[
    ("Greek", "\\alpha"),
    ("Greek", "\\beta"),
    ("Greek", "\\gamma"),
    ("Greek", "\\delta"),
    ("Greek", "\\epsilon"),
    ("Greek", "\\varepsilon"),
    ("Greek", "\\zeta"),
    ("Greek", "\\eta"),
    ("Greek", "\\theta"),
    ("Greek", "\\vartheta"),
    ("Greek", "\\iota"),
    ("Greek", "\\kappa"),
    ("Greek", "\\lambda"),
    ("Greek", "\\mu"),
    ("Greek", "\\nu"),
    ("Greek", "\\xi"),
    ("Greek", "\\pi"),
    ("Greek", "\\varpi"),
    ("Greek", "\\rho"),
    ("Greek", "\\varrho"),
    ("Greek", "\\sigma"),
    ("Greek", "\\varsigma"),
    ("Greek", "\\tau"),
    ("Greek", "\\upsilon"),
    ("Greek", "\\phi"),
    ("Greek", "\\varphi"),
    ("Greek", "\\chi"),
    ("Greek", "\\psi"),
    ("Greek", "\\omega"),
    ("Uppercase Greek", "\\Gamma"),
    ("Uppercase Greek", "\\Delta"),
    ("Uppercase Greek", "\\Theta"),
    ("Uppercase Greek", "\\Lambda"),
    ("Uppercase Greek", "\\Xi"),
    ("Uppercase Greek", "\\Pi"),
    ("Uppercase Greek", "\\Sigma"),
    ("Uppercase Greek", "\\Upsilon"),
    ("Uppercase Greek", "\\Phi"),
    ("Uppercase Greek", "\\Psi"),
    ("Uppercase Greek", "\\Omega"),
    ("Operators", "\\sum"),
    ("Operators", "\\prod"),
    ("Operators", "\\coprod"),
    ("Operators", "\\int"),
    ("Operators", "\\iint"),
    ("Operators", "\\iiint"),
    ("Operators", "\\oint"),
    ("Operators", "\\bigcap"),
    ("Operators", "\\bigcup"),
    ("Operators", "\\bigvee"),
    ("Operators", "\\bigwedge"),
    ("Operators", "\\bigoplus"),
    ("Operators", "\\bigotimes"),
    ("Operators", "\\bigodot"),
    ("Operators", "\\pm"),
    ("Operators", "\\mp"),
    ("Operators", "\\times"),
    ("Operators", "\\div"),
    ("Operators", "\\cdot"),
    ("Operators", "\\ast"),
    ("Operators", "\\star"),
    ("Operators", "\\circ"),
    ("Operators", "\\bullet"),
    ("Operators", "\\oplus"),
    ("Operators", "\\ominus"),
    ("Operators", "\\otimes"),
    ("Operators", "\\oslash"),
    ("Operators", "\\odot"),
    ("Operators", "\\sqrt{}"),
    ("Operators", "\\frac{}{}"),
    ("Operators", "\\lim"),
    ("Operators", "\\inf"),
    ("Operators", "\\sup"),
    ("Operators", "\\max"),
    ("Operators", "\\min"),
    ("Operators", "\\infty"),
    ("Operators", "\\partial"),
    ("Operators", "\\nabla"),
    ("Operators", "\\forall"),
    ("Operators", "\\exists"),
    ("Operators", "\\nexists"),
    ("Operators", "\\neg"),
    ("Operators", "\\wedge"),
    ("Operators", "\\vee"),
    ("Operators", "\\cap"),
    ("Operators", "\\cup"),
    ("Operators", "\\setminus"),
    ("Operators", "\\emptyset"),
    ("Operators", "\\varnothing"),
    ("Relations", "\\leq"),
    ("Relations", "\\geq"),
    ("Relations", "\\neq"),
    ("Relations", "\\approx"),
    ("Relations", "\\equiv"),
    ("Relations", "\\sim"),
    ("Relations", "\\simeq"),
    ("Relations", "\\cong"),
    ("Relations", "\\propto"),
    ("Relations", "\\subset"),
    ("Relations", "\\subseteq"),
    ("Relations", "\\supset"),
    ("Relations", "\\supseteq"),
    ("Relations", "\\in"),
    ("Relations", "\\ni"),
    ("Relations", "\\notin"),
    ("Relations", "\\parallel"),
    ("Relations", "\\perp"),
    ("Relations", "\\mid"),
    ("Relations", "\\models"),
    ("Relations", "\\vdash"),
    ("Relations", "\\dashv"),
    ("Relations", "\\prec"),
    ("Relations", "\\succ"),
    ("Relations", "\\preceq"),
    ("Relations", "\\succeq"),
    ("Relations", "\\ll"),
    ("Relations", "\\gg"),
    ("Arrows", "\\to"),
    ("Arrows", "\\leftarrow"),
    ("Arrows", "\\rightarrow"),
    ("Arrows", "\\leftrightarrow"),
    ("Arrows", "\\Rightarrow"),
    ("Arrows", "\\Leftarrow"),
    ("Arrows", "\\Leftrightarrow"),
    ("Arrows", "\\mapsto"),
    ("Arrows", "\\longmapsto"),
    ("Arrows", "\\longrightarrow"),
    ("Arrows", "\\longleftarrow"),
    ("Arrows", "\\Longrightarrow"),
    ("Arrows", "\\Longleftarrow"),
    ("Arrows", "\\iff"),
    ("Arrows", "\\implies"),
    ("Arrows", "\\uparrow"),
    ("Arrows", "\\downarrow"),
    ("Arrows", "\\updownarrow"),
    ("Arrows", "\\nearrow"),
    ("Arrows", "\\searrow"),
    ("Arrows", "\\swarrow"),
    ("Arrows", "\\nwarrow"),
    ("Arrows", "\\hookrightarrow"),
    ("Arrows", "\\hookleftarrow"),
    ("Delimiters", "\\left( \\right)"),
    ("Delimiters", "\\left[ \\right]"),
    ("Delimiters", "\\left\\{ \\right\\}"),
    ("Delimiters", "\\left| \\right|"),
    ("Delimiters", "\\langle \\rangle"),
    ("Delimiters", "\\lfloor \\rfloor"),
    ("Delimiters", "\\lceil \\rceil"),
    ("Delimiters", "\\lvert \\rvert"),
    ("Misc", "\\ldots"),
    ("Misc", "\\cdots"),
    ("Misc", "\\vdots"),
    ("Misc", "\\ddots"),
    ("Misc", "\\aleph"),
    ("Misc", "\\hbar"),
    ("Misc", "\\ell"),
    ("Misc", "\\wp"),
    ("Misc", "\\Re"),
    ("Misc", "\\Im"),
    ("Misc", "\\angle"),
    ("Misc", "\\triangle"),
    ("Misc", "\\square"),
    ("Misc", "\\diamond"),
    ("Misc", "\\clubsuit"),
    ("Misc", "\\spadesuit"),
    ("Misc", "\\heartsuit"),
    ("Misc", "\\diamondsuit"),
    ("Misc", "\\top"),
    ("Misc", "\\bot"),
    ("Misc", "\\prime"),
    ("Misc", "\\degree"),
    ("Misc", "\\imath"),
    ("Misc", "\\jmath"),
    ("Fonts", "\\mathbf{}"),
    ("Fonts", "\\mathrm{}"),
    ("Fonts", "\\mathit{}"),
    ("Fonts", "\\mathcal{}"),
    ("Fonts", "\\mathbb{}"),
    ("Fonts", "\\mathfrak{}"),
    ("Fonts", "\\mathsf{}"),
    ("Fonts", "\\mathtt{}"),
    ("Fonts", "\\text{}"),
    ("Fonts", "\\boldsymbol{}"),
];

/// Inserisce un comando lasciando il cursore dentro le prime graffe.
#[must_use]
pub fn insert_command_edit(text: &str, selection: (usize, usize), command: &str) -> TableEdit {
    let limit = text.len();
    let (anchor, head) = (
        selection.0.min(selection.1).min(limit),
        selection.0.max(selection.1).min(limit),
    );
    let caret = command.find('{').map_or(command.len(), |brace| brace + 1);
    TableEdit {
        start: anchor,
        end: head,
        text: command.to_string(),
        selection: (anchor + caret, anchor + caret),
    }
}

/// Strumenti esterni riconosciuti dal menu.
pub const EXTERNAL_TOOLS: &[(&str, &str)] = &[
    ("chktex", "ChkTeX — diagnostica"),
    ("lacheck", "lacheck — diagnostica"),
    ("latexindent", "latexindent — formattazione"),
    ("tex-fmt", "tex-fmt — formattazione"),
];

/// Strumenti della toolchain LaTeX.
pub const TOOLCHAIN: &[&str] = &[
    "pdflatex",
    "xelatex",
    "lualatex",
    "latexmk",
    "tectonic",
    "arara",
    "bibtex",
    "biber",
    "synctex",
    "texdoc",
    "chktex",
    "lacheck",
    "latexindent",
    "tex-fmt",
    "makeindex",
    "makeglossaries",
    "nomencl",
];

/// Disponibilità di un programma esterno.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolStatus {
    pub name: String,
    pub available: bool,
    pub version: String,
    /// Percorso risolto nel `PATH`, se presente.
    pub path: Option<PathBuf>,
}

/// Cerca un eseguibile nelle directory del `PATH`.
#[must_use]
pub fn resolve_in_path(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths).find_map(|dir| {
            let candidate = dir.join(name);
            candidate.is_file().then_some(candidate)
        })
    })
}

/// Interroga un programma senza shell (`--version`; `makeindex` senza argomenti).
#[must_use]
pub fn probe_tool(name: &str) -> ToolStatus {
    let args = if name == "makeindex" {
        Vec::new()
    } else {
        vec!["--version".to_string()]
    };
    match oxi_build::process::run(name, &args, None, std::time::Duration::from_secs(10)) {
        Ok(output) if !output.timed_out && !output.cancelled => {
            let version = output
                .stdout
                .lines()
                .chain(output.stderr.lines())
                .map(str::trim)
                .find(|line| !line.is_empty())
                .unwrap_or("")
                .to_string();
            ToolStatus {
                name: name.to_string(),
                available: true,
                version,
                path: resolve_in_path(name),
            }
        }
        _ => ToolStatus {
            name: name.to_string(),
            available: false,
            version: String::new(),
            path: None,
        },
    }
}

/// Riquadro «Verifica toolchain».
#[must_use]
pub fn toolchain_report() -> String {
    // Probe in parallelo: ogni strumento risponde da solo e una
    // versione lenta non deve ritardare le altre righe.
    let statuses: Vec<ToolStatus> = std::thread::scope(|scope| {
        let handles: Vec<_> = TOOLCHAIN
            .iter()
            .map(|name| scope.spawn(move || probe_tool(name)))
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap_or_else(|_| probe_tool("")))
            .collect()
    });
    let mut lines = vec!["Programma              Stato       Versione · Percorso".to_string()];
    for status in &statuses {
        let detail = match (&status.version.is_empty(), &status.path) {
            (false, Some(path)) => format!("{} · {}", status.version, path.display()),
            (false, None) => status.version.clone(),
            (true, Some(path)) => path.display().to_string(),
            (true, None) => String::new(),
        };
        lines.push(format!(
            "{:<22} {:<11} {}",
            status.name,
            if status.available {
                "presente"
            } else {
                "assente"
            },
            detail
        ));
    }
    lines.join("\n")
}

/// Panoramica per la Dashboard progetto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectOverview {
    pub root: Option<PathBuf>,
    pub sources: usize,
    pub output_dir: Option<PathBuf>,
    pub pdf: Option<PathBuf>,
    pub engine: String,
    pub bibliography: bool,
    pub index: bool,
    pub glossary: bool,
    pub nomenclature: bool,
    pub sections: usize,
    pub labels: usize,
    pub file_names: Vec<String>,
}

/// Riquadro «Dashboard progetto».
#[must_use]
pub fn dashboard_report(overview: &ProjectOverview) -> String {
    let path = |path: &Option<PathBuf>| {
        path.as_ref()
            .map_or_else(|| "—".to_string(), |path| path.display().to_string())
    };
    let yes_no = |value: bool| if value { "sì" } else { "no" };
    let mut lines = vec![
        "Progetto LaTeX".to_string(),
        format!("Cartella:      {}", path(&overview.root)),
        format!("Sorgenti:      {}", overview.sources),
        format!("Output:        {}", path(&overview.output_dir)),
        format!("PDF:           {}", path(&overview.pdf)),
        format!("Motore:        {}", overview.engine),
        format!("Sezioni:       {}", overview.sections),
        format!("Etichette:     {}", overview.labels),
        String::new(),
        "Strumenti ausiliari richiesti".to_string(),
        format!("Bibliografia:  {}", yes_no(overview.bibliography)),
        format!("Indice:        {}", yes_no(overview.index)),
        format!("Glossario:     {}", yes_no(overview.glossary)),
        format!("Nomenclatura:  {}", yes_no(overview.nomenclature)),
        String::new(),
        "Toolchain".to_string(),
    ];
    if !overview.file_names.is_empty() {
        let shown_count = overview.file_names.len().min(12);
        let mut joined = overview.file_names[..shown_count].join(", ");
        if overview.file_names.len() > shown_count {
            joined.push_str(&format!("… (+{})", overview.file_names.len() - shown_count));
        }
        lines.splice(3..3, [format!("File:          {joined}")]);
    }
    let names = [
        "latexmk",
        "pdflatex",
        "biber",
        "bibtex",
        "chktex",
        "makeindex",
        "makeglossaries",
        "nomencl",
    ];
    let statuses: Vec<ToolStatus> = std::thread::scope(|scope| {
        let handles: Vec<_> = names
            .iter()
            .map(|name| scope.spawn(move || probe_tool(name)))
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap_or_else(|_| probe_tool("")))
            .collect()
    });
    for (name, status) in names.iter().zip(statuses) {
        lines.push(format!(
            "{:<16} {}",
            name,
            if status.available {
                if status.version.is_empty() {
                    "presente".to_string()
                } else {
                    status.version
                }
            } else {
                "assente".to_string()
            }
        ));
    }
    lines.join("\n")
}

/// Esito di uno strumento esterno.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolRun {
    pub output: String,
    /// Testo formattato da applicare al documento (solo formattatori).
    pub formatted: Option<String>,
}

/// Converte il sottoinsieme normalizzato di LaTeX-math in math Typst
/// per l'anteprima formule (fedeltà lossy dichiarata, come upstream:
/// comandi sconosciuti diventano identificatori). Gestione esplicita
/// per `\frac`/`\sqrt`/`\text`/famiglie mathrm/accents comuni,
/// `\left`/`\right` rimossi, `{...}` di gruppo -> `(...)`.
#[must_use]
pub fn latex_math_to_typst(formula: &str) -> String {
    fn group(chars: &[char], mut index: usize) -> (String, usize) {
        while index < chars.len() && chars[index].is_whitespace() {
            index += 1;
        }
        if chars.get(index) != Some(&'{') {
            return (String::new(), index);
        }
        let mut depth = 0usize;
        let start = index + 1;
        while index < chars.len() {
            match chars[index] {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return (chars[start..index].iter().collect(), index + 1);
                    }
                }
                _ => {}
            }
            index += 1;
        }
        (chars[start..].iter().collect(), chars.len())
    }

    fn convert(text: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::new();
        let mut i = 0usize;
        while i < chars.len() {
            let c = chars[i];
            if c != '\\' {
                match c {
                    '{' => out.push('('),
                    '}' => out.push(')'),
                    '_' | '^' => {
                        out.push(c);
                        if chars.get(i + 1) == Some(&'{') {
                            out.push('(');
                            i += 1;
                        }
                        i += 1;
                        continue;
                    }
                    _ => out.push(c),
                }
                i += 1;
                continue;
            }
            // Comando: nome alfabetico o singolo carattere.
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_ascii_alphabetic() {
                j += 1;
            }
            if j == i + 1 {
                // Comando a un carattere (o backslash finale).
                match chars.get(i + 1) {
                    Some('%') => out.push('%'),
                    Some('|') => out.push('‖'),
                    Some(' ') | Some(',') | Some(':') => out.push(' '),
                    _ => {}
                }
                i = (i + 2).min(chars.len());
                continue;
            }
            let name: String = chars[i + 1..j].iter().collect();
            i = j;
            match name.as_str() {
                "frac" | "dfrac" | "tfrac" => {
                    let (num, after_num) = group(&chars, i);
                    let (den, after_den) = group(&chars, after_num);
                    out.push_str(&format!("({})/({})", convert(&num), convert(&den)));
                    i = after_den;
                }
                "sqrt" => {
                    let mut root_index: Option<String> = None;
                    if chars.get(i) == Some(&'[') {
                        let mut k = i + 1;
                        let start = k;
                        while k < chars.len() && chars[k] != ']' {
                            k += 1;
                        }
                        root_index = Some(chars[start..k].iter().collect());
                        i = (k + 1).min(chars.len());
                    }
                    let (arg, after) = group(&chars, i);
                    match root_index {
                        Some(n) => {
                            out.push_str(&format!("({})^(1/({}))", convert(&arg), convert(&n)));
                        }
                        None => out.push_str(&format!("sqrt({})", convert(&arg))),
                    }
                    i = after;
                }
                "text" | "textrm" | "textnormal" => {
                    let (arg, after) = group(&chars, i);
                    out.push('"');
                    out.push_str(&arg.replace('\\', "\\\\").replace('"', "\\\""));
                    out.push('"');
                    i = after;
                }
                "mathrm" | "mathbf" | "mathit" | "mathsf" | "mathcal" | "mathbb" | "mathfrak" => {
                    let func = match name.as_str() {
                        "mathrm" => "upright",
                        "mathbf" => "bold",
                        "mathit" => "italic",
                        "mathsf" => "sans",
                        "mathcal" => "cal",
                        "mathbb" => "bb",
                        _ => "serif",
                    };
                    let (arg, after) = group(&chars, i);
                    out.push_str(&format!("{func}({})", convert(&arg)));
                    i = after;
                }
                "hat" | "tilde" | "bar" | "dot" | "ddot" | "vec" | "overline" | "underline"
                | "widehat" | "widetilde" | "check" | "breve" | "acute" | "grave" => {
                    let func = match name.as_str() {
                        "widehat" => "hat",
                        "widetilde" => "tilde",
                        _ => name.as_str(),
                    };
                    let (arg, after) = group(&chars, i);
                    if arg.is_empty() && after == i {
                        out.push_str(func);
                    } else {
                        out.push_str(&format!("{func}({})", convert(&arg)));
                        i = after;
                    }
                }
                "left" | "right" => {
                    // Il delimitatore che segue resta nel flusso.
                }
                "cdot" => out.push_str("dot.c"),
                "leq" | "le" => out.push_str("<="),
                "geq" | "ge" => out.push_str(">="),
                "neq" | "ne" => out.push_str("!="),
                "infty" => out.push_str("infinity"),
                _ => out.push_str(&name),
            }
        }
        out
    }

    convert(formula)
}

/// Renderizza una formula (già normalizzata) in PNG via CLI `typst`
/// su snippet temporaneo. Errore con coda dello stderr se il binario
/// manca o il rendering fallisce (fallback UI: testo sorgente).
pub fn render_math_png_typst(formula: &str) -> Result<Vec<u8>, String> {
    let converted = latex_math_to_typst(formula);
    let dir = oxi_build::temp::TempDir::new("oxipad-math").map_err(|e| e.to_string())?;
    let input = dir
        .write_file(
            "math.typ",
            format!("#set page(width: auto, height: auto, margin: 4pt)\n$ {converted} $\n"),
        )
        .map_err(|e| e.to_string())?;
    let output = dir.path().join("math.png");
    (|| {
        let run = oxi_build::process::run(
            "typst",
            &[
                "compile".to_string(),
                "--format".to_string(),
                "png".to_string(),
                "--ppi".to_string(),
                "200".to_string(),
                input.to_string_lossy().into_owned(),
                output.to_string_lossy().into_owned(),
            ],
            Some(dir.path()),
            std::time::Duration::from_secs(20),
        )
        .map_err(|e| format!("typst non avviabile: {e}"))?;
        if run.timed_out {
            return Err("typst: tempo scaduto".to_string());
        }
        if !run.success() {
            let tail: String = run
                .stderr
                .chars()
                .rev()
                .take(400)
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            return Err(format!(
                "typst: {}",
                if tail.is_empty() { run.stdout } else { tail }
            ));
        }
        std::fs::read(&output).map_err(|e| e.to_string())
    })()
}

/// Limite per ChkTeX/lacheck/latexindent/tex-fmt: girano su un worker,
/// ma un processo appeso non deve restare vivo per sempre.
const EXTERNAL_TOOL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

/// Esegue ChkTeX/lacheck/latexindent/tex-fmt sul testo dato.
///
/// Il file temporaneo viene sempre rimosso. I formattatori restituiscono il
/// nuovo testo in [`ToolRun::formatted`] solo se il comando è riuscito.
pub fn run_external_tool(tool: &str, text: &str) -> Result<ToolRun, String> {
    // Directory privata (0700) e file creato in esclusiva (0600): niente
    // nomi prevedibili in /tmp da intercettare con un link simbolico.
    let work = oxi_build::temp::TempDir::new("oxipad-latex")
        .map_err(|error| format!("File temporaneo: {error}"))?;
    let source = work
        .write_file("source.tex", text)
        .map_err(|error| format!("File temporaneo: {error}"))?;
    let source_arg = source.to_string_lossy().into_owned();
    let work_dir = work.path().to_path_buf();
    let run = |args: Vec<String>| -> Result<oxi_build::process::ProcessOutput, String> {
        // `latexindent` scrive `indent.log` nella cwd: restare nella
        // cartella temporanea evita file spuri nel progetto dell'utente.
        let output = oxi_build::process::run(tool, &args, Some(&work_dir), EXTERNAL_TOOL_TIMEOUT)
            .map_err(|error| format!("{tool}: {error}"))?;
        if output.timed_out {
            let secs = EXTERNAL_TOOL_TIMEOUT.as_secs();
            return Err(format!("{tool}: tempo scaduto ({secs} s)"));
        }
        Ok(output)
    };
    (|| match tool {
        "chktex" | "lacheck" => {
            let mut args = Vec::new();
            if tool == "chktex" {
                args.push("-q".to_string());
            }
            args.push(source_arg.clone());
            let output = run(args)?;
            Ok(ToolRun {
                output: output.combined(),
                formatted: None,
            })
        }
        "latexindent" => {
            let target = source.with_extension("indent.tex");
            let output = run(vec![
                "-o".to_string(),
                target.to_string_lossy().into_owned(),
                source_arg.clone(),
            ])?;
            if !output.success() {
                let _ = std::fs::remove_file(&target);
                return Err(output.combined());
            }
            let formatted =
                std::fs::read_to_string(&target).map_err(|error| format!("{tool}: {error}"))?;
            let _ = std::fs::remove_file(&target);
            Ok(ToolRun {
                output: output.combined(),
                formatted: Some(formatted),
            })
        }
        "tex-fmt" => {
            let output = run(vec![source_arg.clone()])?;
            if !output.success() {
                return Err(output.combined());
            }
            let formatted =
                std::fs::read_to_string(&source).map_err(|error| format!("{tool}: {error}"))?;
            Ok(ToolRun {
                output: output.combined(),
                formatted: Some(formatted),
            })
        }
        other => Err(format!("Strumento sconosciuto: {other}")),
    })()
}

/// True se almeno uno strumento esterno è installato.
#[must_use]
pub fn any_external_tool() -> bool {
    // Ricerca nel PATH, senza avviare processi nel thread della UI.
    EXTERNAL_TOOLS
        .iter()
        .any(|(tool, _)| resolve_in_path(tool).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "\\begin{tabular}{|l|c|}\n\\hline\nA & B \\\\\n\\midrule\nC & D \\\\\n\\hline\n\\end{tabular}\n";

    fn cursor_at(text: &str, needle: &str) -> usize {
        text.find(needle).unwrap()
    }

    #[test]
    fn detects_table_and_columns() {
        let info = detect_table(TABLE, cursor_at(TABLE, "C & D")).unwrap();
        assert_eq!(info.env, "tabular");
        assert_eq!(info.col_spec, "|l|c|");
        assert_eq!(info.col_count, 2);
        assert_eq!(info.begin_line, 0);
        assert_eq!(info.end_line, 6);
        assert_eq!(info.cursor_col, 0);
        let none = detect_table("testo\n", 0);
        assert!(none.is_none());
    }

    #[test]
    fn counts_columns_with_p_and_x_specs() {
        let text = "\\begin{tabularx}{\\textwidth}{p{2cm}X[c]}\na & b \\\\\n\\end{tabularx}\n";
        let info = detect_table(text, cursor_at(text, "a & b")).unwrap();
        assert_eq!(info.col_count, 2);
        assert_eq!(info.col_spec, "p{2cm}X[c]");
    }

    #[test]
    fn insert_row_above_and_below_preserve_rules() {
        let cursor = cursor_at(TABLE, "C & D");
        let above = table_edit(TABLE, cursor, TableOp::RowAbove).unwrap();
        assert!(above.text.contains("\\midrule\n &  \\\\\nC & D"));
        let below = table_edit(TABLE, cursor, TableOp::RowBelow).unwrap();
        assert!(below.text.contains("C & D \\\\\n &  \\\\\n\\hline"));
    }

    #[test]
    fn insert_columns_updates_spec_and_rows() {
        let cursor = cursor_at(TABLE, "C & D");
        let right = table_edit(TABLE, cursor, TableOp::ColumnRight).unwrap();
        assert_eq!(
            detect_table(&right.text, cursor_at(&right.text, "C"))
                .unwrap()
                .col_count,
            3
        );
        assert_eq!(right.text.matches('&').count(), 4, "{:?}", right.text);
        let left = table_edit(TABLE, cursor, TableOp::ColumnLeft).unwrap();
        assert_eq!(
            detect_table(&left.text, cursor_at(&left.text, "C"))
                .unwrap()
                .col_count,
            3
        );
        assert_eq!(left.text.matches('&').count(), 4, "{:?}", left.text);
    }

    #[test]
    fn delete_row_and_column_keep_rules() {
        let cursor = cursor_at(TABLE, "C & D");
        let row = table_edit(TABLE, cursor, TableOp::DeleteRow).unwrap();
        assert!(!row.text.contains("C & D"));
        assert!(row.text.contains("\\midrule"));
        assert!(row.text.contains("\\hline"));
        let column = table_edit(TABLE, cursor, TableOp::DeleteColumn).unwrap();
        assert!(column.text.contains("\\begin{tabular}{|c|}"));
        assert!(!column.text.contains("C & D"));
        assert!(column.text.contains("D \\\\"));
    }

    #[test]
    fn ignores_ampersands_and_row_breaks_inside_braces() {
        let text = "\\begin{tabular}{cc}\n{a & b} & c \\\\\n\\end{tabular}\n";
        let info = detect_table(text, cursor_at(text, "{a & b}")).unwrap();
        assert_eq!(info.cursor_col, 0);
        let edit = table_edit(text, cursor_at(text, "{a & b}"), TableOp::ColumnRight).unwrap();
        assert!(edit.text.contains("{a & b} & & c"), "{:?}", edit.text);
    }

    #[test]
    fn multicolumn_is_counted_and_expanded() {
        let text = "\\begin{tabular}{ccc}\n\\multicolumn{2}{c}{A} & B \\\\\nC & D & E \\\\\n\\end{tabular}\n";
        let cursor = cursor_at(text, "\\multicolumn");
        let edit = table_edit(text, cursor, TableOp::ColumnRight).unwrap();
        assert!(edit.text.contains("\\multicolumn{3}{c}{A} & B"));
        let delete = table_edit(text, cursor, TableOp::DeleteColumn).unwrap();
        assert!(delete.text.contains("A & B"));
        let row = table_edit(text, cursor, TableOp::DeleteRow).unwrap();
        assert!(!row.text.contains("multicolumn"));
    }

    #[test]
    fn rejects_rules_and_single_column_deletion() {
        let rule = cursor_at(TABLE, "\\midrule");
        assert!(table_edit(TABLE, rule, TableOp::DeleteRow).is_err());
        let one = "\\begin{tabular}{c}\nA \\\\\n\\end{tabular}\n";
        assert!(table_edit(one, cursor_at(one, "A"), TableOp::DeleteColumn).is_err());
    }

    #[test]
    fn table_model_round_trip_canonico() {
        let parsed = parse_table_model(TABLE, cursor_at(TABLE, "C & D")).unwrap();
        assert_eq!(parsed.model.env, "tabular");
        assert_eq!(parsed.model.rows.len(), 5);
        assert_eq!(
            generate_table(&parsed.model),
            TABLE,
            "generate(parse(x)) identico per la forma canonica"
        );
        // Idempotenza: riparsare il generato lascia il modello invariato.
        let again = parse_table_model(&generate_table(&parsed.model), 10).unwrap();
        assert_eq!(again.model, parsed.model);
    }

    #[test]
    fn table_model_round_trip_booktabs_e_tabularx() {
        let booktabs = "\\begin{tabular}{lcr}\n\\toprule\nA & B & C \\\\\n\\midrule\n1 & 2 & 3 \\\\\n\\bottomrule\n\\end{tabular}\n";
        let parsed = parse_table_model(booktabs, cursor_at(booktabs, "1 & 2")).unwrap();
        assert_eq!(generate_table(&parsed.model), booktabs);

        let tabularx = "\\begin{tabularx}{\\textwidth}{p{2cm}X[c]}\na & b \\\\\n\\end{tabularx}\n";
        let parsed = parse_table_model(tabularx, cursor_at(tabularx, "a & b")).unwrap();
        assert_eq!(generate_table(&parsed.model), tabularx);
        assert_eq!(parsed.model.col_count(), 2);
    }

    #[test]
    fn table_model_preserva_raw_e_rifiuta_multicolumn() {
        // Commento, riga vuota e continuation multi-riga restano verbatim.
        let text = "\\begin{tabular}{cc}\n% intestazione\n\nA & B \\\\\nriga lunga\ncontinuazione \\\\\nC & D \\\\\n\\end{tabular}\n";
        let parsed = parse_table_model(text, cursor_at(text, "A & B")).unwrap();
        assert_eq!(generate_table(&parsed.model), text);
        assert!(matches!(parsed.model.rows[0], TableRow::Raw(_)));
        assert!(matches!(parsed.model.rows[3], TableRow::Raw(_)));

        let multi = "\\begin{tabular}{ccc}\n\\multicolumn{2}{c}{A} & B \\\\\n\\end{tabular}\n";
        let err = parse_table_model(multi, cursor_at(multi, "multicolumn")).unwrap_err();
        assert!(err.contains("multicolumn"), "{err}");

        // Tabella su una sola riga: il dialog rifiuta invece di duplicarla.
        let inline = "\\begin{tabular}{cc} A & B \\\\ \\end{tabular}\n";
        let err = parse_table_model(inline, 20).unwrap_err();
        assert!(err.contains("una sola riga"), "{err}");
    }

    #[test]
    fn table_model_mutazioni_e_allineamenti() {
        let mut parsed = parse_table_model(TABLE, cursor_at(TABLE, "C & D")).unwrap();
        // Aggiungi riga dopo la prima dati, colonna a destra, allinea col 0 a centro.
        assert!(parsed.model.insert_row(0));
        assert!(parsed.model.insert_column(2));
        assert!(parsed.model.set_alignment(0, b'c'));
        let text = generate_table(&parsed.model);
        assert!(text.contains("\\begin{tabular}{|c|c|c}"), "{text}");
        assert!(text.contains(r"A & B &  \\"), "{text}");
        assert_eq!(parsed.model.data_row_indices().len(), 3);
        // Elimina riga e colonna.
        assert!(parsed.model.delete_row(1));
        assert!(parsed.model.delete_column(2));
        let text = generate_table(&parsed.model);
        assert!(text.contains("\\begin{tabular}{|c|c|}"), "{text}");
        // Allineamento su token non semplice (p{..}): rifiuto senza danni.
        let mut px = parse_table_model(
            "\\begin{tabularx}{\\textwidth}{p{2cm}X[c]}\na & b \\\\\n\\end{tabularx}\n",
            30,
        )
        .unwrap();
        assert!(!px.model.set_alignment(0, b'r'));
        assert!(!px.model.set_alignment(1, b'r'));
        // Colonna unica non eliminabile.
        let mut one =
            parse_table_model("\\begin{tabular}{c}\nA \\\\\n\\end{tabular}\n", 25).unwrap();
        assert!(!one.model.delete_column(0));
        assert!(!one.model.delete_row(0));
    }

    #[test]
    fn parses_bibliography_references() {
        assert_eq!(
            bibliography_references("\\bibliography{refs, extra}\n\\addbibresource{lib.bib}"),
            vec!["refs", "extra", "lib.bib"]
        );
        assert_eq!(
            bibliography_references(
                "\\addbibresource[location=local]{lib.bib}\n% \\addbibresource{commentato.bib}\n"
            ),
            vec!["lib.bib"]
        );
    }

    #[test]
    fn extracts_citation_metadata() {
        let entries = citations_from_bib(
            "@book{zeta, author={Rossi, Mario and Bianchi}, title={Z}, year={1990}}\n@article{alfa, author={Verdi, Anna}, title={A}, year={2020}}\n",
        );
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].key, "alfa");
        assert_eq!(entries[0].author, "Verdi");
        assert_eq!(entries[0].year, "2020");
        assert_eq!(entries[1].key, "zeta");
        assert_eq!(entries[1].author, "Rossi");
    }

    #[test]
    fn completes_partial_citation_without_corrupting_braces() {
        let apply = |text: &str, selection: (usize, usize), key: &str| {
            let edit = citation_edit(text, selection, key);
            format!("{}{}{}", &text[..edit.start], edit.text, &text[edit.end..])
        };
        assert_eq!(
            apply("Vedi \\cite{z}", (11, 11), "rossi2020"),
            "Vedi \\cite{rossi2020}"
        );
        assert_eq!(
            apply("Vedi \\cite{}", (11, 11), "rossi2020"),
            "Vedi \\cite{rossi2020}"
        );
        assert_eq!(
            apply("Vedi \\cite{a,b}", (12, 12), "c"),
            "Vedi \\cite{a,b, c}"
        );
        // Selezione dentro una chiave esistente: sostituisce solo quella.
        let text = "Vedi \\cite{alpha,beta}";
        let start = text.find("alpha").unwrap();
        assert_eq!(
            apply(text, (start, start + 5), "gamma"),
            "Vedi \\cite{gamma,beta}"
        );
        // Comando non citazione e `\nocite` restano validi.
        assert_eq!(apply("Vedi \\nocite{x}", (13, 13), "y"), "Vedi \\nocite{y}");
        // Un `\cite` dentro un commento non viene scambiato per un
        // argomento da completare: si ripiega sull'inserimento al cursore.
        let text = "% \\cite{old}\n";
        let edit = citation_edit(text, (10, 10), "new");
        assert_eq!(edit.start, 10);
        assert_eq!(edit.text, "\\cite{new}");
        let plain = citation_edit("testo", (5, 5), "key");
        assert_eq!(plain.text, "\\cite{key}");
    }

    #[test]
    fn bib_wizard_renders_valid_entry() {
        let mut draft = BibWizardDraft::new("article", &["author", "title", "year"]);
        for value in ["einstein1905", "Einstein", "Sulla elettrodinamica", "1905"] {
            draft.take_value(value.to_string());
        }
        assert!(draft.done());
        let rendered = draft.render();
        assert!(rendered.starts_with("@article{einstein1905,"));
        assert!(rendered.contains("author         = {Einstein},"));
        assert!(rendered.contains("title          = {Sulla elettrodinamica},"));
        assert!(rendered.ends_with('}'));
    }

    #[test]
    fn escaping_protects_latex_and_bibtex() {
        assert_eq!(escape_latex("50% & #1_x"), "50\\% \\& \\#1\\_x");
        assert_eq!(escape_bib_value("a } b"), "a \\} b");
        assert_eq!(escape_bib_value("{ok}"), "{ok}");
    }

    #[test]
    fn recipes_and_reports_are_real() {
        let overview = ProjectOverview {
            root: Some(PathBuf::from("/tmp/progetto")),
            sources: 3,
            output_dir: Some(PathBuf::from("/tmp/progetto")),
            pdf: Some(PathBuf::from("/tmp/progetto/doc.pdf")),
            engine: "latexmk".to_string(),
            bibliography: true,
            index: false,
            glossary: false,
            nomenclature: false,
            sections: 4,
            labels: 7,
            file_names: vec!["main.tex".to_string(), "capitolo.tex".to_string()],
        };
        let dashboard = dashboard_report(&overview);
        assert!(dashboard.contains("Sorgenti:      3"));
        assert!(dashboard.contains("Bibliografia:  sì"));
        assert!(dashboard.contains("Toolchain"));
    }

    #[test]
    fn missing_tools_are_reported_not_panicking() {
        let status = probe_tool("oxipad-programma-inesistente");
        assert!(!status.available);
        assert!(run_external_tool("oxipad-programma-inesistente", "x").is_err());
    }

    #[test]
    fn external_checker_runs_when_installed() {
        if !probe_tool("chktex").available {
            return;
        }
        // `\\LaTeX` seguito da spazio: avviso 1 di ChkTeX alla riga 3.
        let text =
            "\\documentclass{article}\n\\begin{document}\n\\LaTeX is nice.\n\\end{document}\n";
        let run = run_external_tool("chktex", text).expect("chktex");
        assert!(run.formatted.is_none());
        let diagnostics =
            oxi_build::diagnostics::parse_latex_diagnostics(&run.output, "chktex", None);
        assert!(
            diagnostics.iter().any(|d| d.line == Some(3)),
            "nessun avviso alla riga 3: {}",
            run.output
        );
    }

    #[test]
    fn latexindent_formats_or_explains_why_not() {
        if !probe_tool("latexindent").available {
            return;
        }
        let text = "\\documentclass{article}\n\\begin{document}\n\\begin{itemize}\n\\item uno\n\\end{itemize}\n\\end{document}\n";
        match run_external_tool("latexindent", text) {
            Ok(run) => {
                let formatted = run.formatted.expect("testo formattato");
                assert!(formatted.contains("\\item uno"), "{formatted}");
            }
            // Installazione rotta (es. modulo Perl mancante): l'errore deve
            // dire perché, non essere vuoto.
            Err(message) => assert!(message.trim().len() > 10, "errore vuoto"),
        }
    }
    #[test]
    fn latex_math_convertito_per_typst() {
        assert_eq!(latex_math_to_typst("\\frac{x+1}{2}"), "(x+1)/(2)");
        assert_eq!(latex_math_to_typst("\\alpha + \\beta"), "alpha + beta");
        assert_eq!(latex_math_to_typst("x_{i}^{2}"), "x_(i)^(2)");
        assert_eq!(latex_math_to_typst("\\sqrt{x}"), "sqrt(x)");
        assert_eq!(
            latex_math_to_typst("\\left(\\frac{a}{b}\\right)"),
            "((a)/(b))"
        );
        assert_eq!(latex_math_to_typst("\\text{se x}"), "\"se x\"");
        assert_eq!(latex_math_to_typst("\\mathrm{rank}(A)"), "upright(rank)(A)");
        assert_eq!(latex_math_to_typst("a \\cdot b \\leq c"), "a dot.c b <= c");
        assert_eq!(
            latex_math_to_typst("\\hat{x} + \\vec{v}"),
            "hat(x) + vec(v)"
        );
        assert_eq!(latex_math_to_typst("\\sum_{i=0}^{n} i"), "sum_(i=0)^(n) i");
    }

    #[test]
    fn math_preview_renderizza_con_typst_se_presente() {
        if !probe_tool("typst").available {
            return;
        }
        let png = render_math_png_typst("\\frac{x+1}{2}").expect("render typst");
        assert!(
            png.starts_with(b"\x89PNG"),
            "non e' un PNG: {} byte",
            png.len()
        );
    }

    #[test]
    fn symbol_palette_and_math_templates_are_rich() {
        assert!(SYMBOLS.len() >= 150);
        let categories: std::collections::BTreeSet<_> = SYMBOLS.iter().map(|(c, _)| *c).collect();
        for name in [
            "Greek",
            "Operators",
            "Relations",
            "Arrows",
            "Delimiters",
            "Misc",
            "Fonts",
        ] {
            assert!(categories.contains(name), "categoria mancante: {name}");
        }
        assert!(SYMBOLS.iter().any(|(_, c)| *c == "\\frac{}{}"));
        let labels: Vec<_> = WIZARD_TEMPLATES.iter().map(|(l, _, _)| *l).collect();
        assert!(labels.iter().any(|l| l.contains("Matrice")));
        assert!(labels.iter().any(|l| l.contains("cases")));
        assert!(labels.iter().any(|l| l.contains("Integrale")));
    }
}
