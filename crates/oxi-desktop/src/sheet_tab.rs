//! Foglio di calcolo in una scheda (P-15), come `SpreadsheetWidget` di
//! upstream: CSV/TSV/XLSX/XLS/ODS in una griglia; «+ Riga», «+ Colonna»,
//! «− Colonna sel.», «− Righe sel.», «Filtro», «Salva», «Esporta/Salva
//! come…», «→ PDF», «→ Markdown», «→ tabularx», «Grafico»; barra della
//! formula con «fx ▾» e indirizzo della cella; clic sull'intestazione
//! ordina (crescente, decrescente, nessuno), Maiuscolo+clic aggiunge la
//! colonna all'ordinamento; tasto destro sull'intestazione «Rinomina
//! colonna…» / «Elimina colonna»; barra dei fogli; stato «Selezione: …
//! Somma … Media … Min … Max … Num …». Gli `.xls` sono in sola lettura.
//!
//! Meglio di upstream: annulla/ripeti (Ctrl+Z / Ctrl+Y), copia e incolla
//! di intervalli come TSV (compatibili con LibreOffice/Excel), Canc svuota
//! le celle, si scrive direttamente nella cella selezionata; il salvataggio
//! XLSX/ODS conserva **tutti** i fogli (upstream scriveva solo quello
//! aperto); griglia virtualizzata (righe illimitate senza rallentare);
//! grafici in SVG salvabili anche in PNG.

use std::collections::HashMap;

use iced::widget::{column, row, svg};
use oxi_spreadsheet::book::{self, Sheet};
use oxi_spreadsheet::chart;
use oxi_spreadsheet::formula::{self, Engine};

use super::*;

pub const GRID_ID: &str = "oxipad-sheet-grid";
pub const BAR_ID: &str = "oxipad-sheet-bar";
const ROW_H: f32 = 22.0;
/// Sopra questa dimensione il foglio si carica in un thread.
const SYNC_SHEET_BYTES: u64 = 2 * 1024 * 1024;
const HEAD_H: f32 = 34.0;
const NUM_W: f32 = 52.0;
const UNDO_LIMIT: usize = 50;
/// Oltre questa dimensione (celle) niente annulla: copiare tutto a ogni
/// modifica costerebbe troppo.
const UNDO_CELLS: usize = 2_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Delimited,
    Xlsx,
    Xls,
    Ods,
}

impl Format {
    pub fn of(path: &Path) -> Self {
        match path
            .extension()
            .and_then(OsStr::to_str)
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "xlsx" | "xlsm" | "xlsb" => Self::Xlsx,
            "xls" => Self::Xls,
            "ods" => Self::Ods,
            _ => Self::Delimited,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Export {
    Pdf,
    Markdown,
    Tabularx,
}

#[derive(Debug, Clone)]
pub struct ExportAsk {
    pub kind: Export,
    pub first_n: bool,
    pub n: String,
    pub all_sheets: bool,
}

/// Trascinamento della maniglia di riempimento: intervallo sorgente e
/// cella sotto il puntatore.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FillDrag {
    pub source: ((usize, usize), (usize, usize)),
    pub target: (usize, usize),
}

#[derive(Debug, Clone)]
pub struct SheetTab {
    pub path: PathBuf,
    pub format: Format,
    pub read_only: bool,
    pub delimiter: char,
    pub has_header: bool,
    /// Testo originale del CSV, per cambiare separatore o intestazione.
    source: Option<String>,
    pub sheets: Vec<String>,
    pub sheet: usize,
    /// Fogli già letti (modificati o no), per salvarli tutti.
    book: Vec<Option<Sheet>>,
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
    shown: HashMap<(usize, usize), String>,
    pub widths: Vec<f32>,
    pub visible: Vec<usize>,
    pub sort: Vec<(usize, bool)>,
    pub filter_open: bool,
    pub filter_col: Option<usize>,
    pub filter_text: String,
    /// Ricerca nel foglio (Ctrl+F): tutte le celle visibili.
    pub search_open: bool,
    pub search_text: String,
    /// Cella corrente e capo della selezione: (riga visibile, colonna).
    pub cursor: (usize, usize),
    pub anchor: (usize, usize),
    pub fill_drag: Option<FillDrag>,
    pub bar: String,
    pub bar_active: bool,
    undo: Vec<(Vec<String>, Vec<Vec<String>>)>,
    redo: Vec<(Vec<String>, Vec<Vec<String>>)>,
    pub modified: bool,
    pub status: String,
    pub scroll: (f32, f32),
    pub view: (f32, f32),
    pub rename: Option<(usize, String)>,
    pub chart: Option<chart::Kind>,
    pub export: Option<ExportAsk>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice(pub Option<usize>, pub String);

impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&crate::i18n::tr(self.1.as_str()))
    }
}

#[derive(Debug, Clone)]
pub enum Edit {
    Click(usize, usize),
    Open(usize, usize),
    CellMenu(usize, usize),
    FillStart(usize, usize),
    FillHover(usize, usize),
    FillEnd,
    RowClick(usize),
    HeaderClick(usize),
    HeaderMenu(usize),
    Bar(String),
    BarSubmit,
    Fx,
    FxInsert(&'static str),
    AddRow,
    AddColumn,
    DeleteColumns,
    DeleteColumn(usize),
    DeleteRows,
    FilterToggle,
    FilterColumn(Choice),
    FilterText(String),
    FilterClear,
    SearchToggle,
    SearchText(String),
    SearchNext,
    SearchPrevious,
    SearchClose,
    Delimiter(char),
    Header(bool),
    Save,
    SaveAs,
    SaveAsPicked(Option<PathBuf>),
    Saved(Result<String, String>),
    ExportAsk(Export),
    ExportFirst(bool),
    ExportN(String),
    ExportAll(bool),
    ExportOk,
    ExportCancel,
    PdfPicked(Option<PathBuf>, usize),
    Chart,
    ChartKind(chart::Kind),
    ChartSave,
    ChartSaved(Option<PathBuf>),
    ChartClose,
    Sheet(usize),
    RenameStart(usize),
    RenameInput(String),
    RenameOk,
    RenameCancel,
    Undo,
    Redo,
    Copy,
    Paste,
    Pasted(Option<String>),
    Clear,
    Scrolled(f32, f32, f32, f32),
}

fn width_for(text: &str) -> f32 {
    (text.chars().count() as f32 * 7.2 + 18.0).clamp(64.0, 320.0)
}

impl SheetTab {
    fn empty(path: PathBuf) -> Self {
        let format = Format::of(&path);
        Self {
            path,
            format,
            read_only: format == Format::Xls,
            delimiter: ',',
            has_header: true,
            source: None,
            sheets: Vec::new(),
            sheet: 0,
            book: Vec::new(),
            header: Vec::new(),
            rows: Vec::new(),
            shown: HashMap::new(),
            widths: Vec::new(),
            visible: Vec::new(),
            sort: Vec::new(),
            filter_open: false,
            filter_col: None,
            filter_text: String::new(),
            search_open: false,
            search_text: String::new(),
            cursor: (0, 0),
            anchor: (0, 0),
            fill_drag: None,
            bar: String::new(),
            bar_active: false,
            undo: Vec::new(),
            redo: Vec::new(),
            modified: false,
            status: "Pronto".into(),
            scroll: (0.0, 0.0),
            view: (800.0, 400.0),
            rename: None,
            chart: None,
            export: None,
        }
    }

    /// Apre un file come foglio.
    pub fn open(path: PathBuf) -> Result<Self, String> {
        let mut sheet = Self::empty(path.clone());
        if sheet.format == Format::Delimited {
            let bytes = fs::read(&path).map_err(|e| e.to_string())?;
            let text = match String::from_utf8(bytes) {
                Ok(text) => text,
                Err(error) => {
                    sheet.status = "File non UTF-8: letto come Latin-1".into();
                    error.as_bytes().iter().map(|&b| char::from(b)).collect()
                }
            };
            sheet.load_text(text)?;
        } else {
            sheet.sheets = book::sheet_names(&path).map_err(|e| e.to_string())?;
            if sheet.sheets.is_empty() {
                return Err("Nessun foglio trovato".into());
            }
            sheet.book = vec![None; sheet.sheets.len()];
            sheet.load_sheet(0)?;
            if sheet.read_only {
                sheet.status = "Sola lettura (.xls): usa «Esporta/Salva come…»".into();
            }
        }
        Ok(sheet)
    }

    /// Foglio da un testo CSV/TSV già in memoria (una scheda di testo).
    pub fn from_csv(path: PathBuf, text: String) -> Result<Self, String> {
        let mut sheet = Self::empty(path);
        sheet.load_text(text)?;
        Ok(sheet)
    }

    /// Griglia vuota per «Nuovo foglio…»: intestazioni A…H e 20 righe
    /// modificabili, così non serve un file di partenza.
    pub fn blank() -> Self {
        let mut sheet = Self::empty(PathBuf::new());
        let columns = 8usize;
        let header: Vec<String> = (0..columns).map(formula::column_name).collect();
        let mut all = vec![header];
        all.extend((0..20).map(|_| vec![String::new(); columns]));
        sheet.set_table(all);
        sheet.status = "Nuovo foglio: scrivi nelle celle, poi «Salva come…»".into();
        sheet
    }

    fn load_text(&mut self, text: String) -> Result<(), String> {
        let text = text
            .strip_prefix('\u{feff}')
            .map(str::to_string)
            .unwrap_or(text);
        let mut table = oxi_spreadsheet::parse(&text).map_err(|e| e.to_string())?;
        if self.path.extension().and_then(OsStr::to_str) == Some("tsv") {
            table.delimiter = '\t';
            table = parse_with(&text, '\t');
        }
        self.delimiter = table.delimiter;
        self.source = Some(text);
        self.set_table(table.rows);
        Ok(())
    }

    fn set_table(&mut self, mut rows: Vec<Vec<String>>) {
        let width = rows.iter().map(Vec::len).max().unwrap_or(0).max(1);
        for row in &mut rows {
            row.resize(width, String::new());
        }
        self.header = if self.has_header && !rows.is_empty() {
            rows.remove(0)
        } else {
            (0..width).map(formula::column_name).collect()
        };
        self.rows = rows;
        self.sort.clear();
        self.cursor = (0, 0);
        self.anchor = (0, 0);
        self.fill_drag = None;
        self.widths = (0..width)
            .map(|c| {
                self.rows
                    .iter()
                    .take(200)
                    .map(|r| width_for(r[c].lines().next().unwrap_or("")))
                    .fold(width_for(&self.header[c]) + 22.0, f32::max)
            })
            .collect();
        self.recompute();
        self.sync_bar();
    }

    fn load_sheet(&mut self, index: usize) -> Result<(), String> {
        let data = match self.book.get(index).cloned().flatten() {
            Some(sheet) => sheet,
            None => {
                let table = book::read_sheet(&self.path, Some(&self.sheets[index]))
                    .map_err(|e| e.to_string())?;
                let mut rows = table.rows;
                let header = if rows.is_empty() {
                    Vec::new()
                } else {
                    rows.remove(0)
                };
                Sheet {
                    name: self.sheets[index].clone(),
                    header,
                    rows,
                }
            }
        };
        self.sheet = index;
        let mut all = vec![data.header];
        all.extend(data.rows);
        self.has_header = true;
        self.set_table(all);
        self.book[index] = Some(self.current());
        Ok(())
    }

    fn current(&self) -> Sheet {
        Sheet {
            name: self.sheets.get(self.sheet).cloned().unwrap_or_default(),
            header: self.header.clone(),
            rows: self.rows.clone(),
        }
    }

    /// Testo CSV/TSV dello stato corrente, per sessione e recovery.
    pub fn recovery_text(&self) -> String {
        let delimiter = if self.path.extension().and_then(OsStr::to_str) == Some("tsv") {
            '\t'
        } else if self.format == Format::Delimited {
            self.delimiter
        } else {
            ','
        };
        let mut rows = Vec::with_capacity(self.rows.len() + 1);
        rows.push(self.header.clone());
        rows.extend(self.rows.clone());
        oxi_spreadsheet::Table { delimiter, rows }.to_delimited()
    }

    /// Ricalcola formule e righe visibili (filtro).
    fn recompute(&mut self) {
        let engine = Engine::new(&self.rows);
        self.shown.clear();
        for (r, row) in self.rows.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                if cell.starts_with('=') {
                    self.shown.insert((r, c), engine.display(r, c));
                }
            }
        }
        if let Some(book) = self.book.get_mut(self.sheet) {
            *book = Some(Sheet {
                name: self.sheets[self.sheet].clone(),
                header: self.header.clone(),
                rows: self.rows.clone(),
            });
        }
        self.recompute_filter();
    }

    /// Aggiorna solo il filtro e le righe visibili: il filtro testo non
    /// deve ricalcolare tutte le formule né clonare l'intero foglio a
    /// ogni tasto premuto.
    fn recompute_filter(&mut self) {
        let needle = self.filter_text.trim().to_lowercase();
        self.visible = (0..self.rows.len())
            .filter(|&r| {
                if needle.is_empty() {
                    return true;
                }
                let matches = |c: usize| self.display(r, c).to_lowercase().contains(&needle);
                match self.filter_col {
                    Some(c) => matches(c),
                    None => (0..self.header.len()).any(matches),
                }
            })
            .collect();
        let rows = self.visible.len().max(1) - 1;
        let cols = self.header.len().max(1) - 1;
        self.cursor = (self.cursor.0.min(rows), self.cursor.1.min(cols));
        self.anchor = (self.anchor.0.min(rows), self.anchor.1.min(cols));
    }

    /// Celle visibili che contengono il testo di ricerca (case-insensitive).
    pub fn search_matches(&self) -> Vec<(usize, usize)> {
        let needle = self.search_text.trim().to_lowercase();
        if needle.is_empty() {
            return Vec::new();
        }
        let mut matches = Vec::new();
        for (vrow, &row) in self.visible.iter().enumerate() {
            for col in 0..self.header.len() {
                if self.display(row, col).to_lowercase().contains(&needle) {
                    matches.push((vrow, col));
                }
            }
        }
        matches
    }

    /// Seleziona la prossima (o precedente) cella corrispondente,
    /// scorrendo in ordine riga/colonna e ricominciando dall'inizio.
    fn select_search_match(&mut self, forward: bool) -> Option<(usize, usize, usize)> {
        let matches = self.search_matches();
        if matches.is_empty() {
            self.status = if self.search_text.trim().is_empty() {
                "Premi Ctrl+F per cercare".into()
            } else {
                "Nessuna occorrenza".into()
            };
            return None;
        }
        let current = self.cursor;
        let position = matches.iter().position(|&cell| cell == current);
        let index = match position {
            Some(index) if forward => (index + 1) % matches.len(),
            Some(index) => (index + matches.len() - 1) % matches.len(),
            None if forward => matches.iter().position(|&cell| cell > current).unwrap_or(0),
            None => matches
                .iter()
                .rposition(|&cell| cell < current)
                .unwrap_or(matches.len() - 1),
        };
        let (vrow, col) = matches[index];
        self.cursor = (vrow, col);
        self.anchor = (vrow, col);
        self.sync_bar();
        self.status = format!("Cerca: {} di {} occorrenze", index + 1, matches.len());
        Some((vrow, col, matches.len()))
    }

    pub fn display(&self, row: usize, col: usize) -> String {
        match self.shown.get(&(row, col)) {
            Some(value) => value.clone(),
            None => self
                .rows
                .get(row)
                .and_then(|r| r.get(col))
                .cloned()
                .unwrap_or_default(),
        }
    }

    fn raw(&self, vrow: usize, col: usize) -> String {
        self.visible
            .get(vrow)
            .and_then(|&r| self.rows.get(r))
            .and_then(|r| r.get(col))
            .cloned()
            .unwrap_or_default()
    }

    /// Rettangolo selezionato: righe visibili e colonne, estremi inclusi.
    pub fn selection(&self) -> ((usize, usize), (usize, usize)) {
        let (r0, r1) = (
            self.cursor.0.min(self.anchor.0),
            self.cursor.0.max(self.anchor.0),
        );
        let (c0, c1) = (
            self.cursor.1.min(self.anchor.1),
            self.cursor.1.max(self.anchor.1),
        );
        ((r0, r1), (c0, c1))
    }

    fn selected(&self, vrow: usize, col: usize) -> bool {
        let ((r0, r1), (c0, c1)) = self.selection();
        (r0..=r1).contains(&vrow) && (c0..=c1).contains(&col)
    }

    fn checkpoint(&mut self) {
        if self.rows.len() * self.header.len().max(1) > UNDO_CELLS {
            self.undo.clear();
            return;
        }
        self.undo.push((self.header.clone(), self.rows.clone()));
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn changed(&mut self) {
        self.modified = true;
        self.recompute();
        self.sync_bar();
    }

    fn sync_bar(&mut self) {
        self.bar = self.raw(self.cursor.0, self.cursor.1);
        self.bar_active = false;
    }

    fn set_cell(&mut self, vrow: usize, col: usize, value: String) {
        let Some(&row) = self.visible.get(vrow) else {
            return;
        };
        if let Some(cell) = self.rows.get_mut(row).and_then(|r| r.get_mut(col)) {
            *cell = value;
        }
    }

    fn width(&self, col: usize) -> f32 {
        self.widths.get(col).copied().unwrap_or(120.0)
    }

    /// Statistiche della selezione, come `_on_selection_changed`.
    pub fn stats(&self) -> String {
        let ((r0, r1), (c0, c1)) = self.selection();
        if self.visible.is_empty() {
            return self.status.clone();
        }
        let cells = (r1 - r0 + 1) * (c1 - c0 + 1);
        let nums: Vec<f64> = (r0..=r1)
            .flat_map(|r| (c0..=c1).map(move |c| (r, c)))
            .filter_map(|(r, c)| formula::number(&self.display(self.visible[r], c)))
            .collect();
        let mut parts = vec![format!(
            "Selezione: {}r × {}c ({cells} celle)",
            r1 - r0 + 1,
            c1 - c0 + 1
        )];
        if !nums.is_empty() {
            let sum: f64 = nums.iter().sum();
            // Sei cifre significative, come `{:.6g}` di upstream.
            let g = |n: f64| {
                let digits = if n == 0.0 {
                    0
                } else {
                    6 - (n.abs().log10().floor() as i32 + 1)
                };
                let factor = 10f64.powi(digits.clamp(0, 12));
                formula::format(&formula::Value::Num((n * factor).round() / factor))
            };
            parts.push(format!("Somma: {}", g(sum)));
            parts.push(format!("Media: {}", g(sum / nums.len() as f64)));
            parts.push(format!(
                "Min: {}",
                g(nums.iter().copied().fold(f64::INFINITY, f64::min))
            ));
            parts.push(format!(
                "Max: {}",
                g(nums.iter().copied().fold(f64::NEG_INFINITY, f64::max))
            ));
            parts.push(format!("Num: {}", nums.len()));
        }
        parts.join("   |   ")
    }

    /// Selezione come tabella (valori mostrati) per grafico ed esportazioni.
    fn selection_table(&self) -> (Vec<String>, Vec<Vec<String>>) {
        let ((r0, r1), (c0, c1)) = self.selection();
        // Una sola cella: tutto il foglio, come usare il grafico senza selezione.
        let (rows, cols) = if r0 == r1 && c0 == c1 {
            (0..self.visible.len(), 0..self.header.len())
        } else {
            (r0..r1 + 1, c0..c1 + 1)
        };
        let header = cols.clone().map(|c| self.header[c].clone()).collect();
        let data = rows
            .map(|r| {
                cols.clone()
                    .map(|c| self.display(self.visible[r], c))
                    .collect()
            })
            .collect();
        (header, data)
    }

    fn shown_rows(&self) -> Vec<Vec<String>> {
        self.visible
            .iter()
            .map(|&r| (0..self.header.len()).map(|c| self.display(r, c)).collect())
            .collect()
    }

    /// Indirizzo A1 della cella attiva.
    pub fn ai_address(&self) -> String {
        let row = self
            .visible
            .get(self.cursor.0)
            .copied()
            .unwrap_or(self.cursor.0);
        format!(
            "{}{}",
            formula::column_name(self.cursor.1),
            row.saturating_add(1)
        )
    }

    /// Vero se la selezione contiene più di una cella.
    pub fn has_multi_selection(&self) -> bool {
        let ((r0, r1), (c0, c1)) = self.selection();
        r0 != r1 || c0 != c1
    }

    /// Tabella CSV grezza (formule incluse) per il contesto AI.
    /// Restituisce `(testo, troncato)`.
    pub fn ai_csv(&self, selection_first: bool, limit: usize) -> (String, bool) {
        let ((r0, r1), (c0, c1)) = self.selection();
        let use_selection = selection_first && (r0 != r1 || c0 != c1);
        let cols: Vec<usize> = if use_selection {
            (c0..=c1).collect()
        } else {
            (0..self.header.len()).collect()
        };
        let data_rows: Vec<usize> = if use_selection {
            (r0..=r1)
                .filter_map(|v| self.visible.get(v).copied())
                .collect()
        } else {
            (0..self.rows.len()).collect()
        };
        let mut rows = Vec::with_capacity(data_rows.len() + 1);
        rows.push(
            cols.iter()
                .map(|&c| self.header.get(c).cloned().unwrap_or_default())
                .collect(),
        );
        for row in data_rows {
            rows.push(
                cols.iter()
                    .map(|&c| {
                        self.rows
                            .get(row)
                            .and_then(|r| r.get(c))
                            .cloned()
                            .unwrap_or_default()
                    })
                    .collect(),
            );
        }
        let text = oxi_spreadsheet::Table {
            delimiter: ',',
            rows,
        }
        .to_csv();
        if text.chars().count() <= limit {
            return (text, false);
        }
        let mut cut = String::new();
        let mut used = 0usize;
        for line in text.split_inclusive('\n') {
            let length = line.chars().count();
            if used + length > limit {
                break;
            }
            cut.push_str(line);
            used += length;
        }
        if cut.is_empty() {
            cut = text.chars().take(limit).collect();
        }
        (cut, true)
    }

    /// Sostituisce il contenuto con una tabella CSV/TSV/Markdown proposta
    /// dall'AI (annullabile con Ctrl+Z).
    pub fn apply_ai_csv(&mut self, text: &str) -> Result<usize, String> {
        if self.read_only {
            return Err("Foglio in sola lettura".into());
        }
        let rows = parse_ai_table(text)?;
        if rows.is_empty() {
            return Err("Nessuna tabella CSV valida nella risposta".into());
        }
        self.checkpoint();
        self.set_table(rows);
        self.modified = true;
        self.changed();
        Ok(self.header.len() * self.rows.len())
    }

    fn filled_rect(&self) -> Option<((usize, usize), (usize, usize))> {
        let drag = self.fill_drag?;
        let ((r0, r1), (c0, c1)) = drag.source;
        Some((
            (r0.min(drag.target.0), r1.max(drag.target.0)),
            (c0.min(drag.target.1), c1.max(drag.target.1)),
        ))
    }

    fn fill_preview_contains(&self, vrow: usize, col: usize) -> bool {
        let Some(((r0, r1), (c0, c1))) = self.filled_rect() else {
            return false;
        };
        (r0..=r1).contains(&vrow) && (c0..=c1).contains(&col) && !self.selected(vrow, col)
    }

    /// Copia la selezione sorgente nell'area trascinata, spostando i
    /// riferimenti relativi delle formule e ripetendo il motivo.
    fn fill_from_drag(&mut self, drag: FillDrag) -> usize {
        if self.visible.is_empty() {
            return 0;
        }
        let ((r0, r1), (c0, c1)) = drag.source;
        let (tr, tc) = drag.target;
        if (r0..=r1).contains(&tr) && (c0..=c1).contains(&tc) {
            return 0;
        }
        let nr0 = r0.min(tr).min(self.visible.len().saturating_sub(1));
        let nr1 = r1.max(tr).min(self.visible.len().saturating_sub(1));
        let max_col = self.header.len().saturating_sub(1);
        let nc0 = c0.min(tc).min(max_col);
        let nc1 = c1.max(tc).min(max_col);
        let src_h = r1 - r0 + 1;
        let src_w = c1 - c0 + 1;
        let mut changes = Vec::new();
        for vrow in nr0..=nr1 {
            for col in nc0..=nc1 {
                if (r0..=r1).contains(&vrow) && (c0..=c1).contains(&col) {
                    continue;
                }
                let source_row = if vrow < r0 {
                    r1 - (r1 - vrow) % src_h
                } else if vrow > r1 {
                    r0 + (vrow - r0) % src_h
                } else {
                    vrow
                };
                let source_col = if col < c0 {
                    c1 - (c1 - col) % src_w
                } else if col > c1 {
                    c0 + (col - c0) % src_w
                } else {
                    col
                };
                let source = self.raw(source_row, source_col);
                let value = if source.starts_with('=') {
                    let dest_data = self.visible.get(vrow).copied().unwrap_or(vrow);
                    let src_data = self.visible.get(source_row).copied().unwrap_or(source_row);
                    formula::shift_formula(
                        &source,
                        dest_data as i32 - src_data as i32,
                        col as i32 - source_col as i32,
                    )
                } else {
                    source
                };
                changes.push((vrow, col, value));
            }
        }
        if changes.is_empty() {
            return 0;
        }
        self.checkpoint();
        let count = changes.len();
        for (vrow, col, value) in changes {
            self.set_cell(vrow, col, value);
        }
        self.changed();
        count
    }
}

fn markdown_separator(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.starts_with('|')
        && trimmed
            .chars()
            .all(|ch| matches!(ch, '|' | '-' | ':' | ' ' | '\t'))
}

fn split_markdown_row(line: &str) -> Vec<String> {
    let trimmed = line.trim();
    let body = trimmed.strip_prefix('|').unwrap_or(trimmed);
    let body = body.strip_suffix('|').unwrap_or(body);
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut chars = body.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' && chars.peek() == Some(&'|') {
            current.push('|');
            chars.next();
        } else if ch == '|' {
            cells.push(current.trim().to_string());
            current.clear();
        } else {
            current.push(ch);
        }
    }
    cells.push(current.trim().to_string());
    cells
}

/// Legge una tabella CSV/TSV o Markdown proposta dall'AI.
fn parse_ai_table(text: &str) -> Result<Vec<Vec<String>>, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("Nessuna tabella CSV nella risposta".into());
    }
    let lines: Vec<&str> = trimmed.lines().collect();
    let markdown = lines
        .first()
        .is_some_and(|line| line.trim_start().starts_with('|'))
        && lines.get(1).is_some_and(|line| markdown_separator(line));
    if markdown {
        return Ok(lines
            .iter()
            .enumerate()
            .filter(|(index, line)| !(*index == 1 && markdown_separator(line)))
            .map(|(_, line)| split_markdown_row(line))
            .collect());
    }
    oxi_spreadsheet::parse(trimmed)
        .map(|table| table.rows)
        .map_err(|error| format!("Tabella non valida: {error}"))
}

fn parse_with(text: &str, delimiter: char) -> oxi_spreadsheet::Table {
    // Il parser rileva da solo il separatore: con uno imposto si riscrive
    // il testo portando quel separatore in testa al rilevamento.
    let probe = oxi_spreadsheet::parse(text).ok();
    if let Some(table) = probe.filter(|t| t.delimiter == delimiter) {
        return table;
    }
    let mut rows = Vec::new();
    for line in text.lines() {
        rows.push(split_line(line, delimiter));
    }
    oxi_spreadsheet::Table { delimiter, rows }
}

fn split_line(line: &str, delimiter: char) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                fields.last_mut().expect("campo").push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            c if c == delimiter && !quoted => fields.push(String::new()),
            c => fields.last_mut().expect("campo").push(c),
        }
    }
    fields
}

/// Apre un file come foglio in una nuova scheda (o riattiva la sua).
pub fn open_path(state: &mut State, path: PathBuf) {
    state.sheet_requests.insert(path.clone());
    let events = state.model.apply(Command::OpenPaths(vec![path]));
    state.handle_events(events);
}

/// Il caricamento di una scheda: se va aperta come foglio la prepara.
/// Restituisce `true` se la scheda è un foglio.
pub fn load(state: &mut State, tab: TabId, path: &Path) -> bool {
    let format = Format::of(path);
    let csv = matches!(
        path.extension()
            .and_then(OsStr::to_str)
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("csv" | "tsv")
    );
    let mut wanted = format != Format::Delimited || state.sheet_requests.remove(path);
    if !wanted && csv && !state.quiet_open {
        match state.settings.get_string("spreadsheet/csv_open").as_str() {
            "sheet" => wanted = true,
            "text" => {}
            // Come upstream: si chiede, la scheda intanto si apre come testo.
            _ => state.csv_ask = Some((tab, path.to_path_buf(), false)),
        }
    }
    if !wanted {
        return false;
    }
    let large = fs::metadata(path).is_ok_and(|meta| meta.len() > SYNC_SHEET_BYTES);
    if large {
        let mut placeholder = SheetTab::empty(path.to_path_buf());
        placeholder.status = "Caricamento foglio…".into();
        state.sheet_tabs.insert(tab, placeholder);
        let target = path.to_path_buf();
        let (sender, receiver) = futures::channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = sender.send(SheetTab::open(target));
        });
        let path_for_msg = path.to_path_buf();
        state
            .background
            .push(Task::perform(receiver, move |result| {
                Msg::SheetLoaded(
                    tab,
                    path_for_msg.clone(),
                    Box::new(result.unwrap_or_else(|_| Err("caricamento interrotto".into()))),
                )
            }));
        return true;
    }
    match SheetTab::open(path.to_path_buf()) {
        Ok(sheet) => {
            state.doc_stats.insert(tab, (sheet.rows.len() as u64, 0));
            state.sheet_tabs.insert(tab, sheet);
        }
        Err(error) => {
            let mut sheet = SheetTab::empty(path.to_path_buf());
            sheet.status = format!("Errore caricamento foglio: {error}");
            state.sheet_tabs.insert(tab, sheet);
            state.status = format!("Impossibile aprire il file: {error}");
        }
    }
    true
}

/// «Apri come foglio» per una scheda di testo CSV già aperta.
pub fn convert(state: &mut State, tab: TabId) {
    let Some(path) = state
        .model
        .snapshot()
        .tabs
        .iter()
        .find(|t| t.id == tab)
        .and_then(|t| t.path.clone())
    else {
        return;
    };
    let Some(text) = state.documents.get(&tab).map(|e| e.text().to_string()) else {
        return;
    };
    match SheetTab::from_csv(path, text) {
        Ok(sheet) => {
            state.documents.remove(&tab);
            state.sheet_tabs.insert(tab, sheet);
        }
        Err(error) => state.status = format!("Impossibile aprire il foglio: {error}"),
    }
}

/// Risposta a «Apri file CSV»: 0 foglio, 1 testo, 2 annulla.
pub fn csv_answer(state: &mut State, choice: u8) -> Task<Msg> {
    let Some((tab, _, remember)) = state.csv_ask.take() else {
        return Task::none();
    };
    if remember && choice < 2 {
        let value = if choice == 0 { "sheet" } else { "text" };
        state.settings.set_string("spreadsheet/csv_open", value);
    }
    match choice {
        0 => convert(state, tab),
        2 => {
            let events = state.model.apply(Command::CloseTab {
                tab,
                unsaved: UnsavedPolicy::Discard,
            });
            state.handle_events(events);
        }
        _ => {}
    }
    Task::none()
}

pub fn csv_overlay(state: &State) -> Element<'_, Msg> {
    let Some((_, path, remember)) = &state.csv_ask else {
        return Space::new().into();
    };
    let c = chrome(state);
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let form = column![
        text("Apri file CSV").size(16).color(c.text),
        text(format!("Come vuoi aprire «{name}»?"))
            .size(13)
            .color(c.text),
        iced::widget::checkbox(*remember)
            .label(crate::i18n::tr("Ricorda la scelta"))
            .on_toggle(Msg::CsvRemember)
            .size(14)
            .text_size(12),
        row![
            settings_button(c, "Usa plugin foglio di calcolo", Msg::CsvOpen(0)),
            settings_button(c, "Apri come testo semplice", Msg::CsvOpen(1)),
            Space::new().width(Length::Fill),
            settings_button(c, "Annulla", Msg::CsvOpen(2)),
        ]
        .spacing(8),
    ]
    .spacing(12);
    dialog(
        c,
        state.settings.is_dark(),
        form.into(),
        Msg::CsvOpen(1),
        560.0,
    )
}

fn scroll_into_view(sheet: &SheetTab) -> Task<Msg> {
    let (vrow, col) = sheet.cursor;
    let top = vrow as f32 * ROW_H;
    let bottom = top + ROW_H + HEAD_H;
    let mut y = sheet.scroll.1;
    if top < y {
        y = top;
    } else if bottom > y + sheet.view.1 {
        y = bottom - sheet.view.1;
    }
    let left: f32 = NUM_W + (0..col).map(|c| sheet.width(c)).sum::<f32>();
    let right = left + sheet.width(col);
    let mut x = sheet.scroll.0;
    if left - NUM_W < x {
        x = (left - NUM_W).max(0.0);
    } else if right > x + sheet.view.0 {
        x = right - sheet.view.0;
    }
    if (x, y) == sheet.scroll {
        return Task::none();
    }
    operation::scroll_to(
        GRID_ID,
        iced::widget::scrollable::AbsoluteOffset {
            x: Some(x),
            y: Some(y),
        },
    )
}

/// Tasti della scheda foglio (prima delle scorciatoie dell'editor).
#[cfg(test)]
fn key_hook(
    state: &mut State,
    pressed: &keyboard::Key,
    modifiers: keyboard::Modifiers,
) -> Option<Task<Msg>> {
    key(state, pressed, modifiers)
}

pub fn key(
    state: &mut State,
    key: &keyboard::Key,
    modifiers: keyboard::Modifiers,
) -> Option<Task<Msg>> {
    let tab = state.active()?;
    if state.sheet_tabs.contains_key(&tab)
        && modifiers.control()
        && let keyboard::Key::Character(ch) = key
        && ch.eq_ignore_ascii_case("f")
    {
        return Some(open_search(state, tab));
    }
    let sheet = state.sheet_tabs.get_mut(&tab)?;
    if sheet.fill_drag.is_some() && matches!(key, keyboard::Key::Named(Named::Escape)) {
        sheet.fill_drag = None;
        return Some(Task::none());
    }
    if sheet.rename.is_some() || sheet.export.is_some() || sheet.chart.is_some() {
        if matches!(key, keyboard::Key::Named(Named::Escape)) {
            sheet.rename = None;
            sheet.export = None;
            sheet.chart = None;
            return Some(Task::none());
        }
        return None;
    }
    let rows = sheet.visible.len().max(1) - 1;
    let cols = sheet.header.len().max(1) - 1;
    let page = ((sheet.view.1 - HEAD_H) / ROW_H).max(1.0) as usize;
    let (r, c) = sheet.cursor;
    let target = match key {
        keyboard::Key::Character(ch) if modifiers.control() => {
            let edit = match ch.to_lowercase().as_str() {
                "z" if modifiers.shift() => Edit::Redo,
                "z" => Edit::Undo,
                "y" => Edit::Redo,
                "c" => Edit::Copy,
                "x" => {
                    let copy = update(state, tab, Edit::Copy);
                    let clear = update(state, tab, Edit::Clear);
                    return Some(Task::batch([copy, clear]));
                }
                "v" => Edit::Paste,
                "s" => Edit::Save,
                "f" => return None,
                "a" => {
                    sheet.anchor = (0, 0);
                    sheet.cursor = (rows, cols);
                    return Some(Task::none());
                }
                _ => return None,
            };
            return Some(update(state, tab, edit));
        }
        keyboard::Key::Named(named) if !modifiers.alt() => match named {
            Named::ArrowUp => (r.saturating_sub(1), c),
            Named::ArrowDown => ((r + 1).min(rows), c),
            Named::ArrowLeft => (r, c.saturating_sub(1)),
            Named::ArrowRight => (r, (c + 1).min(cols)),
            Named::PageUp => (r.saturating_sub(page), c),
            Named::PageDown => ((r + page).min(rows), c),
            Named::Home if modifiers.control() => (0, 0),
            Named::End if modifiers.control() => (rows, cols),
            Named::Home => (r, 0),
            Named::End => (r, cols),
            Named::Tab if modifiers.shift() => (r, c.saturating_sub(1)),
            Named::Tab => (r, (c + 1).min(cols)),
            Named::Enter | Named::F2 => {
                if sheet.read_only {
                    return Some(Task::none());
                }
                sheet.bar_active = true;
                state.set_editor_keyboard(false);
                return Some(operation::focus(BAR_ID));
            }
            Named::Delete | Named::Backspace => return Some(update(state, tab, Edit::Clear)),
            Named::Escape => {
                if sheet.search_open {
                    sheet.search_open = false;
                    sheet.search_text.clear();
                    state.set_editor_keyboard(true);
                    return Some(operation::focus(NO_FOCUS));
                }
                sheet.anchor = sheet.cursor;
                return Some(Task::none());
            }
            _ => return None,
        },
        keyboard::Key::Character(ch) if !modifiers.control() && !modifiers.alt() => {
            if sheet.read_only {
                return Some(Task::none());
            }
            // Si scrive direttamente nella cella: il testo va nella barra.
            sheet.bar = ch.to_string();
            sheet.bar_active = true;
            state.set_editor_keyboard(false);
            return Some(Task::batch([
                operation::focus(BAR_ID),
                operation::move_cursor_to_end(BAR_ID),
            ]));
        }
        _ => return None,
    };
    sheet.cursor = target;
    let extend = modifiers.shift() && !matches!(key, keyboard::Key::Named(Named::Tab));
    if !extend {
        sheet.anchor = target;
    }
    sheet.sync_bar();
    Some(scroll_into_view(sheet))
}

pub const FILTER_ID: &str = "oxipad-sheet-filter";
pub const SEARCH_ID: &str = "oxipad-sheet-search";

/// Apre la barra di ricerca del foglio e le dà il fuoco.
pub fn open_search(state: &mut State, tab: TabId) -> Task<Msg> {
    let Some(sheet) = state.sheet_tabs.get_mut(&tab) else {
        return Task::none();
    };
    sheet.search_open = true;
    state.set_editor_keyboard(false);
    Task::batch([
        operation::focus(SEARCH_ID),
        operation::move_cursor_to_end(SEARCH_ID),
    ])
}

fn insert_column_letters(sheet: &mut SheetTab, vrow: usize, col: usize) -> bool {
    if sheet.bar_active && sheet.bar.starts_with('=') {
        let row = sheet.visible.get(vrow).copied().unwrap_or(vrow);
        sheet
            .bar
            .push_str(&format!("{}{}", formula::column_name(col), row + 1));
        return true;
    }
    false
}

fn save_sheets(sheet: &SheetTab) -> Result<Vec<Sheet>, String> {
    let mut sheets = Vec::new();
    for (i, name) in sheet.sheets.iter().enumerate() {
        match sheet.book.get(i).cloned().flatten() {
            Some(data) => sheets.push(data),
            None => {
                let table = book::read_sheet(&sheet.path, Some(name)).map_err(|e| e.to_string())?;
                let mut rows = table.rows;
                let header = if rows.is_empty() {
                    Vec::new()
                } else {
                    rows.remove(0)
                };
                sheets.push(Sheet {
                    name: name.clone(),
                    header,
                    rows,
                });
            }
        }
    }
    if sheets.is_empty() {
        sheets.push(sheet.current());
    }
    Ok(sheets)
}

/// Esporta il foglio (tutti i suoi fogli) in XLSX.
pub(crate) fn write_xlsx(sheet: &SheetTab, path: &Path) -> Result<(), String> {
    write(sheet, path).map(|_| ())
}

/// Scrive il foglio in `path`, nel formato della sua estensione.
fn write(sheet: &SheetTab, path: &Path) -> Result<String, String> {
    let current = sheet.current();
    let result = match Format::of(path) {
        Format::Delimited => {
            let tsv = path.extension().and_then(OsStr::to_str) == Some("tsv");
            let delimiter = if tsv { '\t' } else { sheet.delimiter };
            book::write_delimited(path, &current.header, &current.rows, delimiter)
        }
        Format::Xlsx => book::write_xlsx(path, &save_sheets(sheet)?),
        Format::Ods => book::write_ods(path, &save_sheets(sheet)?),
        Format::Xls => return Err("Il formato .xls non è scrivibile: scegli .xlsx".into()),
    };
    result.map_err(|e| e.to_string())?;
    Ok(format!("Salvato: {}", path.display()))
}

async fn save_dialog(name: String) -> Option<PathBuf> {
    #[cfg(test)]
    return menu_audit::dialog_save(&name);
    #[cfg(not(test))]
    rfd::AsyncFileDialog::new()
        .add_filter("Excel (*.xlsx)", &["xlsx"])
        .add_filter("LibreOffice (*.ods)", &["ods"])
        .add_filter("CSV (*.csv)", &["csv"])
        .add_filter("TSV (*.tsv)", &["tsv"])
        .set_file_name(name)
        .save_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

async fn file_dialog(name: String, label: &'static str, ext: &'static str) -> Option<PathBuf> {
    #[cfg(test)]
    let _ = (label, ext);
    #[cfg(test)]
    return menu_audit::dialog_save(&name);
    #[cfg(not(test))]
    rfd::AsyncFileDialog::new()
        .add_filter(label, &[ext])
        .set_file_name(name)
        .save_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

fn open_text(state: &mut State, text: &str, mode: HighlightMode) {
    state.model.apply(Command::NewUntitled);
    state.insert_empty_tab();
    if let Some(tab) = state.active()
        && let Some(editor) = state.documents.get_mut(&tab)
    {
        editor.insert(text);
        editor.set_highlight_mode(mode);
    }
}

pub fn update(state: &mut State, tab: TabId, edit: Edit) -> Task<Msg> {
    let Some(sheet) = state.sheet_tabs.get_mut(&tab) else {
        return Task::none();
    };
    let editable = !sheet.read_only;
    let mut saved_baseline: Option<PathBuf> = None;
    match edit {
        Edit::Click(vrow, col) => {
            if insert_column_letters(sheet, vrow, col) {
                return operation::focus(BAR_ID);
            }
            if state.key_modifiers.shift() {
                sheet.cursor = (vrow, col);
            } else {
                sheet.cursor = (vrow, col);
                sheet.anchor = (vrow, col);
            }
            sheet.sync_bar();
            state.set_editor_keyboard(true);
            return operation::focus(NO_FOCUS);
        }
        Edit::Open(vrow, col) => {
            sheet.cursor = (vrow, col);
            sheet.anchor = (vrow, col);
            sheet.sync_bar();
            if editable {
                sheet.bar_active = true;
                state.set_editor_keyboard(false);
                return Task::batch([
                    operation::focus(BAR_ID),
                    operation::move_cursor_to_end(BAR_ID),
                ]);
            }
        }
        Edit::FillStart(vrow, col) => {
            if editable {
                sheet.fill_drag = Some(FillDrag {
                    source: sheet.selection(),
                    target: (vrow, col),
                });
            }
            return Task::none();
        }
        Edit::FillHover(vrow, col) => {
            let Some(drag) = &mut sheet.fill_drag else {
                return Task::none();
            };
            drag.target = (
                vrow.min(sheet.visible.len().saturating_sub(1)),
                col.min(sheet.header.len().saturating_sub(1)),
            );
            return Task::none();
        }
        Edit::FillEnd => {
            let Some(drag) = sheet.fill_drag.take() else {
                return Task::none();
            };
            let cells = sheet.fill_from_drag(drag);
            if cells > 0 {
                let ((r0, _), (c0, _)) = drag.source;
                sheet.anchor = (r0, c0);
                sheet.cursor = (
                    drag.target.0.min(sheet.visible.len().saturating_sub(1)),
                    drag.target.1.min(sheet.header.len().saturating_sub(1)),
                );
                sheet.sync_bar();
                sheet.status = format!("Riempite {cells} celle");
                state.status = sheet.status.clone();
                state.set_editor_keyboard(true);
            }
        }
        Edit::CellMenu(vrow, col) => {
            if !sheet.selected(vrow, col) {
                sheet.cursor = (vrow, col);
                sheet.anchor = (vrow, col);
                sheet.sync_bar();
            }
            let item =
                |label: &str, edit: Edit| PopupItem::Item(label.into(), Msg::Sheet(tab, edit));
            let mut items = vec![item("Copia", Edit::Copy)];
            if editable {
                items.extend([
                    item("Incolla", Edit::Paste),
                    item("Svuota celle", Edit::Clear),
                    PopupItem::Sep,
                    item("Inserisci riga sotto", Edit::AddRow),
                    item("Elimina righe selezionate", Edit::DeleteRows),
                    item("Elimina colonne selezionate", Edit::DeleteColumns),
                ]);
            }
            items.extend([PopupItem::Sep, item("Grafico dalla selezione", Edit::Chart)]);
            return crate::update(state, Msg::PopupOpen(items));
        }
        Edit::RowClick(vrow) => {
            sheet.anchor = if state.key_modifiers.shift() {
                (sheet.anchor.0, 0)
            } else {
                (vrow, 0)
            };
            sheet.cursor = (vrow, sheet.header.len().max(1) - 1);
            sheet.sync_bar();
        }
        Edit::HeaderClick(col) => {
            if state.key_modifiers.shift() {
                // Maiuscolo: aggiunge la colonna o ne inverte l'ordine.
                match sheet.sort.iter_mut().find(|(c, _)| *c == col) {
                    Some(key) => key.1 = !key.1,
                    None => sheet.sort.push((col, true)),
                }
            } else if sheet.sort.len() == 1 && sheet.sort[0].0 == col {
                if sheet.sort[0].1 {
                    sheet.sort = vec![(col, false)];
                } else {
                    sheet.sort.clear();
                    return Task::none();
                }
            } else {
                sheet.sort = vec![(col, true)];
            }
            sheet.checkpoint();
            let order = book::sort_order(&sheet.rows, &sheet.sort);
            let mut rows = std::mem::take(&mut sheet.rows);
            let mut sorted = Vec::with_capacity(rows.len());
            let mut taken: Vec<Option<Vec<String>>> = rows.drain(..).map(Some).collect();
            for i in order {
                sorted.push(taken[i].take().expect("riga"));
            }
            sheet.rows = sorted;
            sheet.changed();
        }
        Edit::HeaderMenu(col) => {
            if !editable {
                return Task::none();
            }
            return crate::update(
                state,
                Msg::PopupOpen(vec![
                    PopupItem::Item(
                        "Rinomina colonna…".into(),
                        Msg::Sheet(tab, Edit::RenameStart(col)),
                    ),
                    PopupItem::Item(
                        "Elimina colonna".into(),
                        Msg::Sheet(tab, Edit::DeleteColumn(col)),
                    ),
                ]),
            );
        }
        Edit::Bar(value) => {
            sheet.bar = value;
            sheet.bar_active = true;
        }
        Edit::BarSubmit => {
            if !editable {
                return Task::none();
            }
            let (r, c) = sheet.cursor;
            let value = sheet.bar.clone();
            if sheet.visible.is_empty() {
                sheet.checkpoint();
                sheet
                    .rows
                    .push(vec![String::new(); sheet.header.len().max(1)]);
                sheet.recompute();
            }
            if sheet.raw(r, c) != value {
                sheet.checkpoint();
                sheet.set_cell(r, c, value);
                sheet.changed();
            }
            // Invio scende di una riga, come nei fogli di calcolo.
            sheet.cursor = ((r + 1).min(sheet.visible.len().max(1) - 1), c);
            sheet.anchor = sheet.cursor;
            sheet.sync_bar();
            let scroll = scroll_into_view(sheet);
            let modified = sheet.modified;
            state.set_editor_keyboard(true);
            state.model.apply(Command::SetModified { tab, modified });
            return Task::batch([operation::focus(NO_FOCUS), scroll]);
        }
        Edit::Fx => {
            let mut items = Vec::new();
            for (category, functions) in formula::MENU {
                items.push(PopupItem::Item(format!("— {category} —"), Msg::PanelPress));
                for (label, template, _) in functions {
                    items.push(PopupItem::Item(
                        (*label).to_string(),
                        Msg::Sheet(tab, Edit::FxInsert(template)),
                    ));
                }
            }
            return crate::update(state, Msg::PopupOpen(items));
        }
        Edit::FxInsert(template) => {
            if sheet.bar.is_empty() || !sheet.bar_active {
                sheet.bar = template.to_string();
            } else {
                sheet.bar.push_str(template.trim_start_matches('='));
            }
            sheet.bar_active = true;
            state.set_editor_keyboard(false);
            return Task::batch([
                operation::focus(BAR_ID),
                operation::move_cursor_to_end(BAR_ID),
            ]);
        }
        Edit::AddRow => {
            sheet.checkpoint();
            let ((_, r1), _) = sheet.selection();
            let at = sheet.visible.get(r1).map_or(sheet.rows.len(), |&r| r + 1);
            sheet
                .rows
                .insert(at, vec![String::new(); sheet.header.len().max(1)]);
            sheet.changed();
            if let Some(v) = sheet.visible.iter().position(|&r| r == at) {
                sheet.cursor = (v, sheet.cursor.1);
                sheet.anchor = sheet.cursor;
                sheet.sync_bar();
            }
            return scroll_into_view(sheet);
        }
        Edit::AddColumn => {
            sheet.checkpoint();
            let name = formula::column_name(sheet.header.len());
            sheet.header.push(name);
            sheet.widths.push(100.0);
            for row in &mut sheet.rows {
                row.push(String::new());
            }
            sheet.changed();
        }
        Edit::DeleteColumns | Edit::DeleteColumn(_) => {
            let (c0, c1) = match edit {
                Edit::DeleteColumn(c) => (c, c),
                _ => sheet.selection().1,
            };
            if sheet.header.len() <= c1 - c0 + 1 {
                sheet.status = "Il foglio deve avere almeno una colonna".into();
                return Task::none();
            }
            sheet.checkpoint();
            sheet.header.drain(c0..=c1);
            sheet
                .widths
                .drain(c0..=c1.min(sheet.widths.len().saturating_sub(1)));
            for row in &mut sheet.rows {
                row.drain(c0..=c1.min(row.len().saturating_sub(1)));
            }
            sheet.sort.clear();
            sheet.filter_col = None;
            sheet.changed();
        }
        Edit::DeleteRows => {
            let ((r0, r1), _) = sheet.selection();
            let mut doomed: Vec<usize> = (r0..=r1)
                .filter_map(|v| sheet.visible.get(v).copied())
                .collect();
            if doomed.is_empty() {
                return Task::none();
            }
            sheet.checkpoint();
            doomed.sort_unstable();
            for row in doomed.into_iter().rev() {
                sheet.rows.remove(row);
            }
            sheet.anchor = sheet.cursor;
            sheet.changed();
        }
        Edit::FilterToggle => {
            sheet.filter_open = !sheet.filter_open;
            if sheet.filter_open {
                return operation::focus(FILTER_ID);
            }
            sheet.filter_text.clear();
            sheet.recompute_filter();
        }
        Edit::FilterColumn(Choice(col, _)) => {
            sheet.filter_col = col;
            sheet.recompute_filter();
        }
        Edit::FilterText(text) => {
            sheet.filter_text = text;
            sheet.recompute_filter();
            sheet.sync_bar();
        }
        Edit::FilterClear => {
            sheet.filter_text.clear();
            sheet.filter_col = None;
            sheet.recompute_filter();
        }
        Edit::SearchToggle => {
            if sheet.search_open {
                sheet.search_open = false;
                sheet.search_text.clear();
                state.set_editor_keyboard(true);
                return operation::focus(NO_FOCUS);
            }
            sheet.search_open = true;
            state.set_editor_keyboard(false);
            return Task::batch([
                operation::focus(SEARCH_ID),
                operation::move_cursor_to_end(SEARCH_ID),
            ]);
        }
        Edit::SearchText(text) => {
            sheet.search_text = text;
            sheet.search_open = true;
            let matches = sheet.search_matches();
            if !matches.is_empty() && !matches.contains(&sheet.cursor) {
                let _ = sheet.select_search_match(true);
            } else if matches.is_empty() {
                sheet.status = if sheet.search_text.trim().is_empty() {
                    "Premi Ctrl+F per cercare".into()
                } else {
                    "Nessuna occorrenza".into()
                };
            } else {
                sheet.status = format!("{} occorrenze", matches.len());
            }
            return scroll_into_view(sheet);
        }
        Edit::SearchNext | Edit::SearchPrevious => {
            sheet.search_open = true;
            let forward = matches!(edit, Edit::SearchNext);
            if sheet.select_search_match(forward).is_some() {
                return scroll_into_view(sheet);
            }
            return Task::none();
        }
        Edit::SearchClose => {
            sheet.search_open = false;
            sheet.search_text.clear();
            state.set_editor_keyboard(true);
            return operation::focus(NO_FOCUS);
        }
        Edit::Delimiter(delimiter) => {
            if let Some(text) = sheet.source.clone() {
                if sheet.modified {
                    sheet.status =
                        "Salva o annulla le modifiche prima di cambiare separatore".into();
                    return Task::none();
                }
                let table = parse_with(&text, delimiter);
                sheet.delimiter = delimiter;
                sheet.set_table(table.rows);
            }
        }
        Edit::Header(on) => {
            if sheet.format == Format::Delimited {
                sheet.checkpoint();
                let mut all = Vec::new();
                if sheet.has_header {
                    all.push(sheet.header.clone());
                }
                all.append(&mut sheet.rows);
                sheet.has_header = on;
                sheet.set_table(all);
                sheet.modified = true;
            }
        }
        Edit::Save => {
            if sheet.read_only || sheet.path.as_os_str().is_empty() {
                return update(state, tab, Edit::SaveAs);
            }
            let path = sheet.path.clone();
            let result = write(sheet, &path);
            return update(state, tab, Edit::Saved(result));
        }
        Edit::SaveAs => {
            let stem = sheet
                .path
                .file_stem()
                .map_or_else(|| "foglio".into(), |s| s.to_string_lossy().into_owned());
            let ext = match sheet.format {
                Format::Xls | Format::Xlsx => "xlsx",
                Format::Ods => "ods",
                Format::Delimited => "csv",
            };
            return Task::perform(save_dialog(format!("{stem}.{ext}")), move |path| {
                Msg::Sheet(tab, Edit::SaveAsPicked(path))
            });
        }
        Edit::SaveAsPicked(path) => {
            let Some(mut path) = path else {
                return Task::none();
            };
            if path.extension().is_none() {
                path.set_extension("xlsx");
            }
            if Format::of(&path) == Format::Xls {
                path.set_extension("xlsx");
            }
            // I fogli non ancora letti vanno presi dal file di partenza.
            let result = write(sheet, &path);
            if result.is_ok() {
                let format = Format::of(&path);
                if format == Format::Delimited {
                    sheet.sheets.clear();
                    sheet.book.clear();
                } else if sheet.sheets.is_empty() {
                    sheet.sheets = vec!["Foglio1".into()];
                    sheet.book = vec![Some(sheet.current())];
                } else if let Ok(all) = save_sheets(sheet) {
                    sheet.book = all.into_iter().map(Some).collect();
                }
                sheet.path = path.clone();
                sheet.format = format;
                sheet.read_only = false;
                state.model.apply(Command::SetPath { tab, path });
            }
            return update(state, tab, Edit::Saved(result));
        }
        Edit::Saved(result) => match result {
            Ok(message) => {
                sheet.modified = false;
                sheet.status.clone_from(&message);
                state.status = message;
                if !sheet.path.as_os_str().is_empty() {
                    saved_baseline = Some(sheet.path.clone());
                }
                state.model.apply(Command::SetModified {
                    tab,
                    modified: false,
                });
                state.clear_save_failure(tab);
                if let Some(path) = saved_baseline {
                    state.note_external_baseline(tab, &path);
                }
                return Task::none();
            }
            Err(error) => {
                let message = format!("Errore salvataggio: {error}");
                sheet.status.clone_from(&message);
                state.save_failed(tab, None, message);
                return Task::none();
            }
        },
        Edit::ExportAsk(kind) => {
            let total = sheet.visible.len();
            sheet.export = Some(ExportAsk {
                kind,
                first_n: total > 1,
                n: total.min(100).to_string(),
                all_sheets: false,
            });
            // Con una riga sola non ha senso chiedere (come upstream).
            if total <= 1 && sheet.sheets.len() <= 1 {
                return update(state, tab, Edit::ExportOk);
            }
        }
        Edit::ExportFirst(on) => {
            if let Some(ask) = &mut sheet.export {
                ask.first_n = on;
            }
        }
        Edit::ExportN(value) => {
            if let Some(ask) = &mut sheet.export {
                ask.n = value.chars().filter(char::is_ascii_digit).take(9).collect();
            }
        }
        Edit::ExportAll(on) => {
            if let Some(ask) = &mut sheet.export {
                ask.all_sheets = on;
            }
        }
        Edit::ExportCancel => sheet.export = None,
        Edit::ExportOk => {
            let Some(ask) = sheet.export.take() else {
                return Task::none();
            };
            let total = sheet.visible.len();
            let n = if ask.first_n {
                ask.n
                    .parse::<usize>()
                    .unwrap_or(total)
                    .clamp(1, total.max(1))
            } else {
                total
            };
            let stem = sheet
                .path
                .file_stem()
                .map_or_else(|| "foglio".into(), |s| s.to_string_lossy().into_owned());
            let sheets: Vec<Sheet> = if ask.all_sheets && sheet.sheets.len() > 1 {
                save_sheets(sheet)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|s| {
                        // Valori mostrati, non le formule.
                        let engine = Engine::new(&s.rows);
                        let rows = (0..s.rows.len())
                            .map(|r| (0..s.header.len()).map(|c| engine.display(r, c)).collect())
                            .collect();
                        Sheet { rows, ..s }
                    })
                    .collect()
            } else {
                vec![Sheet {
                    name: sheet
                        .sheets
                        .get(sheet.sheet)
                        .cloned()
                        .unwrap_or_else(|| stem.clone()),
                    header: sheet.header.clone(),
                    rows: sheet.shown_rows(),
                }]
            };
            let many = sheets.len() > 1;
            match ask.kind {
                Export::Markdown => {
                    let text = sheets
                        .iter()
                        .map(|s| {
                            let table =
                                book::to_markdown(&s.header, &s.rows[..n.min(s.rows.len())]);
                            if many {
                                format!("## {}\n\n{table}", s.name)
                            } else {
                                table
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\n\n---\n\n");
                    open_text(state, &format!("{text}\n"), HighlightMode::Markdown);
                }
                Export::Tabularx => {
                    let text = sheets
                        .iter()
                        .map(|s| {
                            let table = book::to_tabularx(
                                &s.header,
                                &s.rows[..n.min(s.rows.len())],
                                &s.name,
                            );
                            if many {
                                format!("% {}\n{table}", s.name)
                            } else {
                                table
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\n\n");
                    open_text(state, &format!("{text}\n"), HighlightMode::Latex);
                }
                Export::Pdf => {
                    return Task::perform(
                        file_dialog(format!("{stem}.pdf"), "PDF", "pdf"),
                        move |path| Msg::Sheet(tab, Edit::PdfPicked(path, n)),
                    );
                }
            }
        }
        Edit::PdfPicked(path, n) => {
            let Some(mut path) = path else {
                return Task::none();
            };
            if path.extension().and_then(OsStr::to_str) != Some("pdf") {
                path.set_extension("pdf");
            }
            let run = |text: &str| {
                vec![oxi_pdf::rich::RichRun {
                    text: text.to_string(),
                    ..Default::default()
                }]
            };
            let title = sheet
                .path
                .file_stem()
                .map_or_else(|| "Foglio".into(), |s| s.to_string_lossy().into_owned());
            let rows = sheet.shown_rows();
            let blocks = vec![
                oxi_pdf::rich::RichBlock::Heading {
                    level: 2,
                    runs: run(&title),
                },
                oxi_pdf::rich::RichBlock::Table {
                    header: sheet.header.iter().map(|h| run(h)).collect(),
                    rows: rows[..n.min(rows.len())]
                        .iter()
                        .map(|r| r.iter().map(|c| run(c)).collect())
                        .collect(),
                },
            ];
            let (paper, _) = state.settings.page_setup();
            let landscape = sheet.header.len() > 6;
            let bytes = oxi_pdf::rich::rich_pdf(&blocks, &paper, [42.0; 4], landscape);
            let message = match fs::write(&path, bytes) {
                Ok(()) => format!("PDF esportato: {}", path.display()),
                Err(error) => format!("Esporta come PDF: {error}"),
            };
            sheet.status.clone_from(&message);
            state.status = message;
        }
        Edit::Chart => {
            sheet.chart = Some(chart::Kind::Bar);
        }
        Edit::ChartKind(kind) => sheet.chart = Some(kind),
        Edit::ChartClose => sheet.chart = None,
        Edit::ChartSave => {
            let stem = sheet
                .path
                .file_stem()
                .map_or_else(|| "grafico".into(), |s| s.to_string_lossy().into_owned());
            return Task::perform(
                file_dialog(
                    format!("{stem}-grafico.png"),
                    "Immagine (*.png, *.svg)",
                    "png",
                ),
                move |path| Msg::Sheet(tab, Edit::ChartSaved(path)),
            );
        }
        Edit::ChartSaved(path) => {
            let (Some(mut path), Some(kind)) = (path, sheet.chart) else {
                return Task::none();
            };
            let (header, rows) = sheet.selection_table();
            let image = chart::svg(kind, &header, &rows);
            let svg_wanted = path.extension().and_then(OsStr::to_str) == Some("svg");
            let result = if svg_wanted {
                fs::write(&path, image).map_err(|e| e.to_string())
            } else {
                path.set_extension("png");
                svg_to_png(&image).and_then(|png| fs::write(&path, png).map_err(|e| e.to_string()))
            };
            sheet.status = match result {
                Ok(()) => format!("Grafico salvato: {}", path.display()),
                Err(error) => format!("Salva grafico: {error}"),
            };
            state.status.clone_from(&sheet.status);
        }
        Edit::Sheet(index) => {
            if index != sheet.sheet && index < sheet.sheets.len() {
                if let Err(error) = sheet.load_sheet(index) {
                    sheet.status = format!("Errore caricamento foglio: {error}");
                }
                sheet.undo.clear();
                sheet.redo.clear();
                sheet.sync_bar();
            }
        }
        Edit::RenameStart(col) => {
            sheet.rename = Some((col, sheet.header.get(col).cloned().unwrap_or_default()));
            state.set_editor_keyboard(false);
            return operation::focus(RENAME_ID);
        }
        Edit::RenameInput(value) => {
            if let Some((_, name)) = &mut sheet.rename {
                *name = value;
            }
        }
        Edit::RenameOk => {
            if let Some((col, name)) = sheet.rename.take() {
                let name = name.trim().to_string();
                if !name.is_empty() && sheet.header.get(col) != Some(&name) {
                    sheet.checkpoint();
                    sheet.header[col] = name;
                    sheet.changed();
                }
            }
            state.set_editor_keyboard(true);
        }
        Edit::RenameCancel => {
            sheet.rename = None;
            state.set_editor_keyboard(true);
        }
        Edit::Undo | Edit::Redo => {
            let (from, to) = if matches!(edit, Edit::Undo) {
                (&mut sheet.undo, &mut sheet.redo)
            } else {
                (&mut sheet.redo, &mut sheet.undo)
            };
            let Some((header, rows)) = from.pop() else {
                return Task::none();
            };
            to.push((
                std::mem::replace(&mut sheet.header, header),
                std::mem::replace(&mut sheet.rows, rows),
            ));
            while sheet.widths.len() < sheet.header.len() {
                sheet.widths.push(100.0);
            }
            sheet.changed();
        }
        Edit::Copy => {
            let ((r0, r1), (c0, c1)) = sheet.selection();
            let text = (r0..=r1)
                .map(|r| {
                    (c0..=c1)
                        .map(|c| sheet.display(sheet.visible.get(r).copied().unwrap_or(r), c))
                        .collect::<Vec<_>>()
                        .join("\t")
                })
                .collect::<Vec<_>>()
                .join("\n");
            sheet.status = format!("Copiate {} celle", (r1 - r0 + 1) * (c1 - c0 + 1));
            return iced::clipboard::write(text);
        }
        Edit::Paste => {
            if !editable {
                return Task::none();
            }
            return iced::clipboard::read().map(move |text| Msg::Sheet(tab, Edit::Pasted(text)));
        }
        Edit::Pasted(text) => {
            let Some(text) = text else {
                return Task::none();
            };
            let block: Vec<Vec<String>> = text
                .trim_end_matches(['\n', '\r'])
                .lines()
                .map(|line| split_line(line.trim_end_matches('\r'), '\t'))
                .collect();
            if block.is_empty() {
                return Task::none();
            }
            sheet.checkpoint();
            let ((top, _), (left, _)) = sheet.selection();
            let needed_cols = left + block.iter().map(Vec::len).max().unwrap_or(0);
            while sheet.header.len() < needed_cols {
                let name = formula::column_name(sheet.header.len());
                sheet.header.push(name);
                sheet.widths.push(100.0);
                for row in &mut sheet.rows {
                    row.push(String::new());
                }
            }
            for (i, values) in block.iter().enumerate() {
                let vrow = top + i;
                if vrow >= sheet.visible.len() {
                    // Oltre la fine: righe nuove in fondo.
                    sheet.rows.push(vec![String::new(); sheet.header.len()]);
                    sheet.visible.push(sheet.rows.len() - 1);
                }
                for (j, value) in values.iter().enumerate() {
                    sheet.set_cell(vrow, left + j, value.clone());
                }
            }
            sheet.anchor = (top, left);
            sheet.cursor = (
                top + block.len() - 1,
                left + block.iter().map(Vec::len).max().unwrap_or(1) - 1,
            );
            sheet.changed();
        }
        Edit::Clear => {
            if !editable {
                return Task::none();
            }
            let ((r0, r1), (c0, c1)) = sheet.selection();
            sheet.checkpoint();
            for r in r0..=r1 {
                for c in c0..=c1 {
                    sheet.set_cell(r, c, String::new());
                }
            }
            sheet.changed();
        }
        Edit::Scrolled(x, y, w, h) => {
            sheet.scroll = (x, y);
            sheet.view = (w, h);
            return Task::none();
        }
    }
    let modified = state.sheet_tabs.get(&tab).is_some_and(|s| s.modified);
    state.model.apply(Command::SetModified { tab, modified });
    Task::none()
}

pub const RENAME_ID: &str = "oxipad-sheet-rename";
/// Id inesistente: dargli il fuoco lo toglie alla barra della formula.
const NO_FOCUS: &str = "oxipad-sheet-grid-focus";
/// Azzurro della selezione (come le righe scelte negli altri pannelli).
const ACCENT: Color = Color::from_rgb(0.19, 0.55, 0.78);

/// SVG → PNG con resvg (lo stesso che disegna le icone di iced).
fn svg_to_png(svg_text: &str) -> Result<Vec<u8>, String> {
    let mut options = resvg::usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    let tree = resvg::usvg::Tree::from_str(svg_text, &options).map_err(|e| e.to_string())?;
    let size = tree.size().to_int_size();
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size.width() * 2, size.height() * 2)
        .ok_or("immagine vuota")?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(2.0, 2.0),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().map_err(|e| e.to_string())
}

fn cell_style(
    c: Chrome,
    selected: bool,
    current: bool,
    head: bool,
    search_match: bool,
    fill_preview: bool,
) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if selected {
            Color { a: 0.35, ..ACCENT }
        } else if fill_preview {
            Color { a: 0.22, ..ACCENT }
        } else if search_match {
            Color {
                r: 0.95,
                g: 0.78,
                b: 0.20,
                a: 0.35,
            }
        } else if head {
            c.panel
        } else {
            Color::TRANSPARENT
        })),
        border: Border {
            color: if current {
                ACCENT
            } else {
                Color {
                    a: 0.85,
                    ..c.border
                }
            },
            width: if current { 2.0 } else { 1.0 },
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn view<'a>(state: &'a State, tab: TabId, sheet: &'a SheetTab) -> Element<'a, Msg> {
    let c = chrome(state);
    let msg = move |edit: Edit| Msg::Sheet(tab, edit);
    let button = |label: &str, edit: Option<Edit>| -> Element<'a, Msg> {
        let mut b = iced::widget::button(text(label.to_string()).size(12))
            .padding(Padding::from([3.0, 8.0]))
            .style(chrome_button_style(c, 4.0));
        if let Some(edit) = edit {
            b = b.on_press(Msg::Sheet(tab, edit));
        }
        b.into()
    };
    let editable = !sheet.read_only;
    let mut tools = row![].spacing(4).align_y(iced::Alignment::Center);
    if sheet.read_only {
        tools = tools.push(
            text("Sola lettura (.xls)")
                .size(12)
                .color(Color::from_rgb8(0xe0, 0xa0, 0x40)),
        );
    } else {
        tools = tools
            .push(button("+ Riga", Some(Edit::AddRow)))
            .push(button("+ Colonna", Some(Edit::AddColumn)))
            .push(button("− Colonna sel.", Some(Edit::DeleteColumns)))
            .push(button("− Righe sel.", Some(Edit::DeleteRows)));
    }
    tools = tools
        .push(button(
            if sheet.search_open {
                "Cerca ✓"
            } else {
                "Cerca"
            },
            Some(Edit::SearchToggle),
        ))
        .push(button(
            if sheet.filter_open {
                "Filtro ✓"
            } else {
                "Filtro"
            },
            Some(Edit::FilterToggle),
        ))
        .push(button(
            "Salva",
            (editable && sheet.modified).then_some(Edit::Save),
        ))
        .push(button("Esporta/Salva come…", Some(Edit::SaveAs)))
        .push(button("→ PDF", Some(Edit::ExportAsk(Export::Pdf))))
        .push(button(
            "→ Markdown",
            Some(Edit::ExportAsk(Export::Markdown)),
        ))
        .push(button(
            "→ tabularx",
            Some(Edit::ExportAsk(Export::Tabularx)),
        ))
        .push(button("Grafico", Some(Edit::Chart)));
    let mut csv_row = row![].spacing(6).align_y(iced::Alignment::Center);
    if sheet.format == Format::Delimited {
        let names = ["Virgola", "Punto e virgola", "Tab", "Barra |"];
        let chars = [',', ';', '\t', '|'];
        let current = chars
            .iter()
            .position(|&d| d == sheet.delimiter)
            .map(|i| crate::i18n::Tr(names[i]));
        csv_row = csv_row
            .push(text("Separatore:").size(12).color(c.text_dim))
            .push(
                iced::widget::pick_list(
                    names.map(crate::i18n::Tr),
                    current,
                    move |crate::i18n::Tr(name)| {
                        let i = names.iter().position(|n| *n == name).unwrap_or(0);
                        Msg::Sheet(tab, Edit::Delimiter(chars[i]))
                    },
                )
                .text_size(12),
            )
            .push(
                iced::widget::checkbox(sheet.has_header)
                    .label(crate::i18n::tr("Prima riga come intestazione colonne"))
                    .on_toggle(move |on| Msg::Sheet(tab, Edit::Header(on)))
                    .size(13)
                    .text_size(12),
            );
    }
    let address = format!(
        "{}{}",
        formula::column_name(sheet.cursor.1),
        sheet.visible.get(sheet.cursor.0).map_or(1, |r| r + 1)
    );
    let mut bar_input = text_input("Seleziona una cella per modificarla…", &sheet.bar)
        .id(BAR_ID)
        .size(13)
        .style(qt_line_edit_style(c));
    if editable {
        bar_input = bar_input
            .on_input(move |v| Msg::Sheet(tab, Edit::Bar(v)))
            .on_submit(msg(Edit::BarSubmit));
    }
    let formula_row = row![
        button("fx ▾", editable.then_some(Edit::Fx)),
        container(text(address).size(12).font(Font::MONOSPACE))
            .width(Length::Fixed(70.0))
            .padding(Padding::from([3.0, 6.0]))
            .style(cell_style(c, false, false, true, false, false)),
        bar_input,
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center);
    let mut body = column![tools].spacing(4).padding(Padding::from([4.0, 6.0]));
    if sheet.format == Format::Delimited {
        body = body.push(csv_row);
    }
    body = body.push(formula_row);
    if sheet.search_open {
        let matches = sheet.search_matches();
        let count = if sheet.search_text.trim().is_empty() {
            String::new()
        } else if matches.is_empty() {
            "Nessuna occorrenza".to_string()
        } else {
            format!("{} occorrenze", matches.len())
        };
        body = body.push(
            row![
                text("Cerca:").size(12).color(c.text),
                text_input("testo da cercare…", &sheet.search_text)
                    .id(SEARCH_ID)
                    .on_input(move |v| Msg::Sheet(tab, Edit::SearchText(v)))
                    .on_submit(msg(Edit::SearchNext))
                    .size(12)
                    .style(qt_line_edit_style(c)),
                button("◀", Some(Edit::SearchPrevious)),
                button("▶", Some(Edit::SearchNext)),
                button("✕", Some(Edit::SearchClose)),
                text(count).size(12).color(c.text_dim),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center),
        );
    }
    if sheet.filter_open {
        let mut choices = vec![Choice(None, "Tutte le colonne".into())];
        choices.extend(
            sheet
                .header
                .iter()
                .enumerate()
                .map(|(i, h)| Choice(Some(i), h.clone())),
        );
        let selected = choices.iter().find(|ch| ch.0 == sheet.filter_col).cloned();
        body = body.push(
            row![
                text("Filtra:").size(12).color(c.text),
                iced::widget::pick_list(choices, selected, move |ch| Msg::Sheet(
                    tab,
                    Edit::FilterColumn(ch)
                ))
                .text_size(12),
                text_input("testo da cercare…", &sheet.filter_text)
                    .id(FILTER_ID)
                    .on_input(move |v| Msg::Sheet(tab, Edit::FilterText(v)))
                    .size(12)
                    .style(qt_line_edit_style(c)),
                button("✗ Pulisci", Some(Edit::FilterClear)),
                text(format!(
                    "{} di {} righe",
                    sheet.visible.len(),
                    sheet.rows.len()
                ))
                .size(12)
                .color(c.text_dim),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center),
        );
    }
    body = body.push(grid(c, tab, sheet));
    if sheet.sheets.len() > 1 {
        let mut bar = row![].spacing(2);
        for (i, name) in sheet.sheets.iter().enumerate() {
            let active = i == sheet.sheet;
            bar = bar.push(
                iced::widget::button(text(name.clone()).size(12))
                    .padding(Padding::from([3.0, 10.0]))
                    .style(move |theme, status| {
                        let mut style = chrome_button_style(c, 3.0)(theme, status);
                        if active {
                            style.background = Some(Background::Color(Color { a: 0.45, ..ACCENT }));
                        }
                        style
                    })
                    .on_press(msg(Edit::Sheet(i))),
            );
        }
        body = body.push(bar);
    }
    body = body.push(text(sheet.stats()).size(12).color(c.text_dim));
    let page: Element<'a, Msg> = container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
    let mut layers = iced::widget::stack![page];
    if let Some((_, name)) = &sheet.rename {
        layers = layers.push(dialog(
            c,
            state.settings.is_dark(),
            column![
                text("Rinomina colonna").size(16).color(c.text),
                text("Nuovo nome:").size(12).color(c.text),
                text_input("", name)
                    .id(RENAME_ID)
                    .on_input(move |v| Msg::Sheet(tab, Edit::RenameInput(v)))
                    .on_submit(msg(Edit::RenameOk))
                    .size(13)
                    .style(qt_line_edit_style(c)),
                row![
                    Space::new().width(Length::Fill),
                    settings_button(c, "OK", msg(Edit::RenameOk)),
                    settings_button(c, "Annulla", msg(Edit::RenameCancel)),
                ]
                .spacing(8),
            ]
            .spacing(10)
            .into(),
            msg(Edit::RenameCancel),
            360.0,
        ));
    }
    if let Some(ask) = &sheet.export {
        let title = match ask.kind {
            Export::Pdf => "Esporta come PDF",
            Export::Markdown => "Converti in Markdown",
            Export::Tabularx => "Converti in tabularx",
        };
        let mut form = column![
            text(title).size(16).color(c.text),
            text("Quante righe vuoi esportare?").size(12).color(c.text),
            row![
                iced::widget::radio("Prime N righe:", true, Some(ask.first_n), move |v| {
                    Msg::Sheet(tab, Edit::ExportFirst(v))
                })
                .size(14)
                .text_size(12),
                text_input("", &ask.n)
                    .on_input(move |v| Msg::Sheet(tab, Edit::ExportN(v)))
                    .width(Length::Fixed(90.0))
                    .size(12)
                    .style(qt_line_edit_style(c)),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            iced::widget::radio("Tutte le righe", false, Some(ask.first_n), move |v| {
                Msg::Sheet(tab, Edit::ExportFirst(v))
            })
            .size(14)
            .text_size(12),
        ]
        .spacing(10);
        if sheet.sheets.len() > 1 && ask.kind != Export::Pdf {
            form = form.push(
                iced::widget::checkbox(ask.all_sheets)
                    .label(crate::i18n::tr(format!(
                        "Tutti i fogli ({})",
                        sheet.sheets.len()
                    )))
                    .on_toggle(move |on| Msg::Sheet(tab, Edit::ExportAll(on)))
                    .size(14)
                    .text_size(12),
            );
        }
        form = form.push(
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "OK", msg(Edit::ExportOk)),
                settings_button(c, "Annulla", msg(Edit::ExportCancel)),
            ]
            .spacing(8),
        );
        layers = layers.push(dialog(
            c,
            state.settings.is_dark(),
            form.into(),
            msg(Edit::ExportCancel),
            380.0,
        ));
    }
    if let Some(kind) = sheet.chart {
        let (header, rows) = sheet.selection_table();
        let image = chart::svg(kind, &header, &rows);
        let mut kinds = row![text("Tipo:").size(12).color(c.text)].spacing(10);
        for k in chart::Kind::ALL {
            kinds = kinds.push(
                iced::widget::radio(crate::i18n::tr(k.label()), k, Some(kind), move |k| {
                    Msg::Sheet(tab, Edit::ChartKind(k))
                })
                .size(14)
                .text_size(12),
            );
        }
        let form = column![
            text("Crea grafico").size(16).color(c.text),
            kinds,
            svg(svg::Handle::from_memory(image.into_bytes()))
                .width(Length::Fixed(chart::WIDTH as f32))
                .height(Length::Fixed(chart::HEIGHT as f32)),
            row![
                settings_button(c, "Salva immagine…", msg(Edit::ChartSave)),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", msg(Edit::ChartClose)),
            ]
            .spacing(8),
        ]
        .spacing(10);
        layers = layers.push(dialog(
            c,
            state.settings.is_dark(),
            form.into(),
            msg(Edit::ChartClose),
            760.0,
        ));
    }
    layers.into()
}

pub fn dialog<'a>(
    c: Chrome,
    dark: bool,
    content: Element<'a, Msg>,
    close: Msg,
    width: f32,
) -> Element<'a, Msg> {
    let panel = container(content)
        .width(Length::Fixed(width))
        .padding(Padding::from(16))
        .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .center(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba8(0, 0, 0, 0.3))),
                ..Default::default()
            }),
    )
    .on_press(close)
    .into()
}

fn grid<'a>(c: Chrome, tab: TabId, sheet: &'a SheetTab) -> Element<'a, Msg> {
    let matching: std::collections::HashSet<(usize, usize)> =
        if sheet.search_open && !sheet.search_text.trim().is_empty() {
            sheet.search_matches().into_iter().collect()
        } else {
            std::collections::HashSet::new()
        };
    let cols = sheet.header.len();
    let total_w: f32 = NUM_W + (0..cols).map(|col| sheet.width(col)).sum::<f32>();
    let first = (sheet.scroll.1 / ROW_H).floor() as usize;
    let count =
        ((sheet.view.1 / ROW_H).ceil() as usize + 2).min(sheet.visible.len().saturating_sub(first));
    // Colonne visibili in orizzontale: le altre sono spazio vuoto.
    let mut x = NUM_W;
    let mut col_first = 0;
    let mut left_pad = 0.0;
    while col_first < cols && x + sheet.width(col_first) < sheet.scroll.0 {
        x += sheet.width(col_first);
        left_pad += sheet.width(col_first);
        col_first += 1;
    }
    let mut col_last = col_first;
    while col_last < cols && x < sheet.scroll.0 + sheet.view.0 + 200.0 {
        x += sheet.width(col_last);
        col_last += 1;
    }
    let right_pad = total_w
        - NUM_W
        - left_pad
        - (col_first..col_last)
            .map(|col| sheet.width(col))
            .sum::<f32>();
    let head_cell = |col: usize| -> Element<'a, Msg> {
        let mark = sheet
            .sort
            .iter()
            .position(|(c, _)| *c == col)
            .map(|i| {
                let arrow = if sheet.sort[i].1 { "▲" } else { "▼" };
                if sheet.sort.len() > 1 {
                    format!(" {arrow}{}", i + 1)
                } else {
                    format!(" {arrow}")
                }
            })
            .unwrap_or_default();
        mouse_area(
            container(
                column![
                    text(formula::column_name(col)).size(10).color(c.text_dim),
                    text(format!("{}{mark}", sheet.header[col]))
                        .size(12)
                        .color(c.text),
                ]
                .spacing(0),
            )
            .width(Length::Fixed(sheet.width(col)))
            .height(Length::Fixed(HEAD_H))
            .padding(Padding::from([2.0, 6.0]))
            .clip(true)
            .style(cell_style(c, false, false, true, false, false)),
        )
        .on_press(Msg::Sheet(tab, Edit::HeaderClick(col)))
        .on_right_press(Msg::Sheet(tab, Edit::HeaderMenu(col)))
        .into()
    };
    let mut head = row![
        container(text(""))
            .width(Length::Fixed(NUM_W))
            .height(Length::Fixed(HEAD_H))
            .style(cell_style(c, false, false, true, false, false)),
        Space::new().width(Length::Fixed(left_pad)),
    ];
    for col in col_first..col_last {
        head = head.push(head_cell(col));
    }
    head = head.push(Space::new().width(Length::Fixed(right_pad.max(0.0))));
    let mut lines = column![
        Space::new().height(Length::Fixed(first as f32 * ROW_H)),
        head
    ];
    let ((_, sel_r1), (_, sel_c1)) = sheet.selection();
    let dragging = sheet.fill_drag.is_some();
    let editable = !sheet.read_only;
    for vrow in first..first + count {
        let data_row = sheet.visible[vrow];
        let mut line = row![
            mouse_area(
                container(text((data_row + 1).to_string()).size(11).color(c.text_dim))
                    .width(Length::Fixed(NUM_W))
                    .height(Length::Fixed(ROW_H))
                    .padding(Padding::from([3.0, 6.0]))
                    .style(cell_style(c, false, false, true, false, false)),
            )
            .on_press(Msg::Sheet(tab, Edit::RowClick(vrow))),
            Space::new().width(Length::Fixed(left_pad)),
        ];
        for col in col_first..col_last {
            let shown = sheet.display(data_row, col);
            let shown = shown.lines().next().unwrap_or("").to_string();
            let numeric = formula::number(&shown).is_some();
            let error = shown.starts_with('#') && sheet.shown.contains_key(&(data_row, col));
            let mut label = text(shown).size(12).color(if error {
                Color::from_rgb8(0xe0, 0x50, 0x50)
            } else {
                c.text
            });
            if numeric {
                label = label
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Right);
            }
            let selected = sheet.selected(vrow, col);
            let current = sheet.cursor == (vrow, col);
            let matched = matching.contains(&(vrow, col));
            let fill_preview = sheet.fill_preview_contains(vrow, col);
            let mut area = mouse_area(
                container(label)
                    .width(Length::Fixed(sheet.width(col)))
                    .height(Length::Fixed(ROW_H))
                    .padding(Padding::from([3.0, 6.0]))
                    .clip(true)
                    .style(cell_style(
                        c,
                        selected,
                        current,
                        false,
                        matched,
                        fill_preview,
                    )),
            )
            .on_press(Msg::Sheet(tab, Edit::Click(vrow, col)))
            .on_double_click(Msg::Sheet(tab, Edit::Open(vrow, col)))
            .on_right_press(Msg::Sheet(tab, Edit::CellMenu(vrow, col)));
            if dragging {
                area = area
                    .on_enter(Msg::Sheet(tab, Edit::FillHover(vrow, col)))
                    .on_release(Msg::Sheet(tab, Edit::FillEnd));
            }
            let mut cell: Element<'a, Msg> = area.into();
            if editable && vrow == sel_r1 && col == sel_c1 {
                let handle = mouse_area(
                    container(
                        Space::new()
                            .width(Length::Fixed(7.0))
                            .height(Length::Fixed(7.0)),
                    )
                    .style(|_| container::Style {
                        background: Some(Background::Color(ACCENT)),
                        border: Border {
                            color: Color::WHITE,
                            width: 1.0,
                            radius: 1.0.into(),
                        },
                        ..Default::default()
                    }),
                )
                .interaction(iced::mouse::Interaction::Crosshair)
                .on_press(Msg::Sheet(tab, Edit::FillStart(vrow, col)))
                .on_release(Msg::Sheet(tab, Edit::FillEnd));
                let overlay = container(handle)
                    .width(Length::Fixed(sheet.width(col)))
                    .height(Length::Fixed(ROW_H))
                    .align_x(iced::alignment::Horizontal::Right)
                    .align_y(iced::alignment::Vertical::Bottom)
                    .padding(Padding::default().right(2.0).bottom(2.0));
                cell = iced::widget::stack![cell, overlay].into();
            }
            line = line.push(cell);
        }
        line = line.push(Space::new().width(Length::Fixed(right_pad.max(0.0))));
        lines = lines.push(line);
    }
    let rest = sheet.visible.len().saturating_sub(first + count) as f32 * ROW_H;
    lines = lines.push(Space::new().height(Length::Fixed(rest)));
    let content: Element<'a, Msg> = if sheet.visible.is_empty() {
        column![
            lines,
            container(
                text(if sheet.rows.is_empty() {
                    "Nessun dato"
                } else {
                    "Nessuna riga corrisponde al filtro"
                })
                .size(12)
                .color(c.text_dim)
            )
            .padding(8)
        ]
        .into()
    } else {
        lines.into()
    };
    container(
        scrollable(content)
            .id(GRID_ID)
            .direction(scrollable::Direction::Both {
                vertical: scrollable::Scrollbar::default(),
                horizontal: scrollable::Scrollbar::default(),
            })
            .on_scroll(move |viewport| {
                let offset = viewport.absolute_offset();
                let bounds = viewport.bounds();
                Msg::Sheet(
                    tab,
                    Edit::Scrolled(offset.x, offset.y, bounds.width, bounds.height),
                )
            })
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .style(move |_| container::Style {
        border: Border {
            color: c.border,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    })
    .height(Length::Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_parsing_with_header_delimiters_and_quotes() {
        let sheet = SheetTab::from_csv(
            PathBuf::from("/x/dati.csv"),
            "\u{feff}nome;voto\n\"Rossi; M\";28\nBianchi;30\n".into(),
        )
        .unwrap();
        assert_eq!(sheet.delimiter, ';');
        assert_eq!(sheet.header, vec!["nome", "voto"]);
        assert_eq!(sheet.rows[0], vec!["Rossi; M", "28"]);
        assert_eq!(split_line("a|\"b|c\"|d", '|'), vec!["a", "b|c", "d"]);
    }

    #[test]
    fn blank_sheet_is_an_editable_grid_and_saves_as_csv() {
        let mut sheet = SheetTab::blank();
        let expected: Vec<String> = (0..8).map(formula::column_name).collect();
        assert_eq!(sheet.header, expected);
        assert_eq!(sheet.rows.len(), 20);
        assert!(sheet.rows.iter().all(|row| row.len() == 8));
        assert!(sheet.rows.iter().flatten().all(String::is_empty));
        sheet.rows[0][0] = "ciao".into();
        let dir = std::env::temp_dir().join(format!("oxipad-blank-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("nuovo.csv");
        write(&sheet, &path).unwrap();
        let table = oxi_spreadsheet::parse(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(table.rows[0][0], "A");
        assert_eq!(table.rows[1][0], "ciao");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_workbook_is_edited_sorted_filtered_and_saved_with_every_sheet() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("sheet-tab");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let path = env.file("voti.xlsx");
        let strings = |v: &[&str]| v.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
        book::write_xlsx(
            &path,
            &[
                Sheet {
                    name: "Voti".into(),
                    header: strings(&["nome", "voto"]),
                    rows: vec![strings(&["Bruno", "30"]), strings(&["Anna", "28"])],
                },
                Sheet {
                    name: "Note".into(),
                    header: strings(&["testo"]),
                    rows: vec![strings(&["intatto"])],
                },
            ],
        )
        .unwrap();
        open_path(&mut state, path.clone());
        let tab = state.active().unwrap();
        let sheet = &state.sheet_tabs[&tab];
        assert_eq!(sheet.sheets, vec!["Voti", "Note"]);
        assert_eq!(sheet.rows.len(), 2);
        assert!(
            !state.documents.contains_key(&tab),
            "nessun editor di testo"
        );
        let run = |state: &mut State, edit: Edit| {
            let _ = update(state, tab, edit);
        };
        // Una formula nella prima cella libera sotto i dati.
        run(&mut state, Edit::Click(1, 0));
        run(&mut state, Edit::AddRow);
        assert_eq!(
            state.sheet_tabs[&tab].cursor,
            (2, 0),
            "riga nuova sotto la selezione"
        );
        run(&mut state, Edit::Click(2, 1));
        run(&mut state, Edit::Bar("=AVERAGE(B1:B2)".into()));
        run(&mut state, Edit::BarSubmit);
        assert_eq!(state.sheet_tabs[&tab].display(2, 1), "29");
        assert!(
            state
                .model
                .snapshot()
                .tabs
                .iter()
                .any(|t| t.id == tab && t.modified)
        );
        // Ordina per voto crescente: 28, 29 (la formula), 30.
        run(&mut state, Edit::HeaderClick(1));
        let shown: Vec<String> = (0..3)
            .map(|r| state.sheet_tabs[&tab].display(r, 1))
            .collect();
        assert_eq!(shown[0], "28");
        run(&mut state, Edit::Undo);
        assert_eq!(
            state.sheet_tabs[&tab].rows[0][0], "Bruno",
            "annulla l'ordinamento"
        );
        run(&mut state, Edit::Redo);
        assert_eq!(state.sheet_tabs[&tab].rows[0][0], "Anna");
        // Filtro: solo le righe con «nn».
        run(&mut state, Edit::FilterToggle);
        run(&mut state, Edit::FilterText("nn".into()));
        assert_eq!(state.sheet_tabs[&tab].visible.len(), 1);
        run(&mut state, Edit::FilterClear);
        assert_eq!(state.sheet_tabs[&tab].visible.len(), 3);
        // Selezione e statistiche.
        run(&mut state, Edit::Click(0, 1));
        state.key_modifiers = keyboard::Modifiers::SHIFT;
        run(&mut state, Edit::Click(2, 1));
        state.key_modifiers = keyboard::Modifiers::default();
        // La formula, finita in riga 2, ora include se stessa: #REF! come
        // upstream (l'ordinamento sposta le formule senza riscriverle).
        assert_eq!(state.sheet_tabs[&tab].display(1, 1), "#REF!");
        let stats = state.sheet_tabs[&tab].stats();
        assert!(
            stats.contains("Selezione: 3r × 1c (3 celle)") && stats.contains("Somma: 58"),
            "{stats}"
        );
        // Rinomina colonna e salvataggio: anche il secondo foglio resta.
        run(&mut state, Edit::RenameStart(1));
        run(&mut state, Edit::RenameInput("esito".into()));
        run(&mut state, Edit::RenameOk);
        run(&mut state, Edit::Save);
        assert!(!state.sheet_tabs[&tab].modified, "{}", state.status);
        assert_eq!(book::sheet_names(&path).unwrap(), vec!["Voti", "Note"]);
        let saved = book::read_sheet(&path, Some("Voti")).unwrap();
        assert_eq!(saved.rows[0], strings(&["nome", "esito"]));
        assert_eq!(
            book::read_sheet(&path, Some("Note")).unwrap().rows[1],
            strings(&["intatto"])
        );
        // Secondo foglio, poi Markdown in una nuova scheda.
        run(&mut state, Edit::Sheet(1));
        assert_eq!(state.sheet_tabs[&tab].header, strings(&["testo"]));
        run(&mut state, Edit::ExportAsk(Export::Markdown));
        assert!(
            state.sheet_tabs[&tab].export.is_some(),
            "più fogli: si chiede quali"
        );
        run(&mut state, Edit::ExportOk);
        let markdown = state.active_editor().map(|e| e.text().to_string()).unwrap();
        assert!(markdown.starts_with("| testo   |"), "{markdown}");
    }

    #[test]
    fn charts_are_saved_as_png() {
        let header = vec!["mese".to_string(), "valore".to_string()];
        let rows = vec![vec!["gen".to_string(), "3".to_string()]];
        let png = svg_to_png(&chart::svg(chart::Kind::Bar, &header, &rows)).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
    }

    #[test]
    fn csv_question_keyboard_paste_and_session() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("sheet-csv");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let path = env.file("dati.csv");
        fs::write(&path, "a,b\n1,2\n").unwrap();
        let events = state.model.apply(Command::OpenPaths(vec![path.clone()]));
        state.handle_events(events);
        let tab = state.active().unwrap();
        assert!(
            state.csv_ask.is_some(),
            "come upstream si chiede come aprire"
        );
        assert!(state.documents.contains_key(&tab), "intanto è testo");
        let _ = crate::update(&mut state, Msg::CsvRemember(true));
        let _ = crate::update(&mut state, Msg::CsvOpen(0));
        assert!(state.sheet_tabs.contains_key(&tab));
        assert_eq!(state.settings.get_string("spreadsheet/csv_open"), "sheet");
        // Tastiera: freccia giù, Canc, incolla un blocco TSV.
        let press = |state: &mut State, key: keyboard::Key, m: keyboard::Modifiers| {
            let _ = key_hook(state, &key, m);
        };
        press(
            &mut state,
            keyboard::Key::Named(Named::ArrowRight),
            keyboard::Modifiers::default(),
        );
        assert_eq!(state.sheet_tabs[&tab].cursor, (0, 1));
        assert_eq!(state.sheet_tabs[&tab].bar, "2");
        press(
            &mut state,
            keyboard::Key::Named(Named::Delete),
            keyboard::Modifiers::default(),
        );
        assert_eq!(state.sheet_tabs[&tab].rows[0][1], "");
        let _ = update(&mut state, tab, Edit::Pasted(Some("x\ty\nz\tw\n".into())));
        let sheet = &state.sheet_tabs[&tab];
        assert_eq!(sheet.header.len(), 3, "colonna aggiunta per l'incolla");
        assert_eq!(sheet.rows[1], vec!["", "z", "w"]);
        // Ctrl+S salva il CSV; la sessione ricorda che è un foglio.
        let _ = crate::run_action(&mut state, Action::Save);
        assert_eq!(fs::read_to_string(&path).unwrap(), "a,b,C\n1,x,y\n,z,w\n");
        let workspace = state.workspace_snapshot();
        assert!(workspace.tabs.iter().any(|t| t.path == path && t.sheet));
    }

    #[test]
    fn sheet_search_finds_navigates_and_closes_with_ctrl_f_and_f3() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("sheet-search");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let path = env.file("nomi.csv");
        fs::write(&path, "nome,voto\nAnna,28\nBruno,30\nAnnina,29\n").unwrap();
        open_path(&mut state, path);
        let tab = state.active().unwrap();
        // Ctrl+F apre la ricerca anche con la tastiera del foglio disattivata.
        state.set_editor_keyboard(false);
        let _ = crate::run_action(&mut state, Action::QuickSearch);
        assert!(state.sheet_tabs[&tab].search_open);
        let _ = update(&mut state, tab, Edit::SearchText("ann".into()));
        assert_eq!(state.sheet_tabs[&tab].search_matches().len(), 2);
        let _ = update(&mut state, tab, Edit::SearchNext);
        assert_eq!(state.sheet_tabs[&tab].cursor, (2, 0));
        assert_eq!(state.sheet_tabs[&tab].bar, "Annina");
        let _ = update(&mut state, tab, Edit::SearchNext);
        assert_eq!(state.sheet_tabs[&tab].cursor, (0, 0));
        let _ = update(&mut state, tab, Edit::SearchPrevious);
        assert_eq!(state.sheet_tabs[&tab].cursor, (2, 0));
        // F3 passa dal percorso globale delle scorciatoie.
        let _ = crate::run_action(&mut state, Action::FindNext);
        assert_eq!(state.sheet_tabs[&tab].cursor, (0, 0));
        // Una ricerca che parte da una cella non corrispondente salta
        // subito alla prima occorrenza.
        let _ = update(&mut state, tab, Edit::Click(3, 1));
        let _ = update(&mut state, tab, Edit::SearchText("30".into()));
        assert_eq!(state.sheet_tabs[&tab].cursor, (1, 1));
        let _ = update(&mut state, tab, Edit::SearchText("zzz".into()));
        assert!(state.sheet_tabs[&tab].search_matches().is_empty());
        assert_eq!(state.sheet_tabs[&tab].status, "Nessuna occorrenza");
        // Ctrl+F da tastiera e chiusura con Esc.
        state.set_editor_keyboard(true);
        let task = key_hook(
            &mut state,
            &keyboard::Key::Character("f".into()),
            keyboard::Modifiers::CTRL,
        );
        assert!(task.is_some());
        assert!(state.sheet_tabs[&tab].search_open);
        let _ = update(&mut state, tab, Edit::SearchClose);
        assert!(!state.sheet_tabs[&tab].search_open);
        assert!(state.sheet_tabs[&tab].search_text.is_empty());
    }

    #[test]
    fn dragging_the_fill_handle_copies_formulas_with_relative_references() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("sheet-fill");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let path = env.file("calcoli.csv");
        fs::write(&path, "a,b,totale\n1,2,=A1+B1\n3,4,\n5,6,\n").unwrap();
        open_path(&mut state, path);
        let tab = state.active().unwrap();
        let _ = update(&mut state, tab, Edit::Click(0, 2));
        let _ = update(&mut state, tab, Edit::FillStart(0, 2));
        assert!(state.sheet_tabs[&tab].fill_drag.is_some());
        let _ = update(&mut state, tab, Edit::FillHover(2, 2));
        assert!(state.sheet_tabs[&tab].fill_preview_contains(1, 2));
        assert!(state.sheet_tabs[&tab].fill_preview_contains(2, 2));
        let _ = update(&mut state, tab, Edit::FillEnd);
        let sheet = &state.sheet_tabs[&tab];
        assert_eq!(sheet.rows[0][2], "=A1+B1");
        assert_eq!(sheet.rows[1][2], "=A2+B2");
        assert_eq!(sheet.rows[2][2], "=A3+B3");
        assert_eq!(sheet.display(1, 2), "7");
        assert_eq!(sheet.display(2, 2), "11");
        assert_eq!(sheet.status, "Riempite 2 celle");
        assert!(sheet.fill_drag.is_none());
        let _ = update(&mut state, tab, Edit::Undo);
        assert_eq!(state.sheet_tabs[&tab].rows[1][2], "");
        assert_eq!(state.sheet_tabs[&tab].rows[2][2], "");
    }

    #[test]
    fn ai_context_contains_sheet_and_applies_csv_or_markdown_tables() {
        let mut sheet = SheetTab::from_csv(
            PathBuf::from("/x/dati.csv"),
            "nome,valore\nA,=1+2\nB,4\n".into(),
        )
        .unwrap();
        let (csv, truncated) = sheet.ai_csv(false, 10_000);
        assert!(!truncated);
        assert!(csv.contains("nome,valore"));
        assert!(csv.contains("A,=1+2"), "{csv}");
        assert_eq!(sheet.ai_address(), "A1");
        assert!(!sheet.ai_csv(false, 5).0.is_empty());
        assert!(sheet.ai_csv(false, 5).1);
        assert!(!sheet.has_multi_selection());

        let cells = sheet
            .apply_ai_csv("| nome | valore |\n|---|---|\n| A | 10 |\n| B | 20 |\n")
            .unwrap();
        assert_eq!(cells, 4);
        assert_eq!(sheet.header, vec!["nome", "valore"]);
        assert_eq!(sheet.rows[1], vec!["B", "20"]);
        assert!(sheet.modified);
        let _ = sheet.apply_ai_csv("nome;valore\nX;1\n").unwrap();
        assert_eq!(sheet.header, vec!["nome", "valore"]);
        assert_eq!(sheet.rows[0], vec!["X", "1"]);
        assert!(sheet.apply_ai_csv("   ").is_err());
    }
}
