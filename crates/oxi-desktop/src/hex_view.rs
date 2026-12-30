//! Editor Hex (P-09, modifica dal punto 9 di oxi-note), da
//! `plugins/hex_viewer_plugin.py`: dock con il file della scheda attiva,
//! righe da 16 byte
//! `offset  hex  │ascii│`, ricerca di una sequenza di byte in sottofondo
//! (annullabile) e offset iniziale.
//!
//! Meglio di upstream: non si ferma ai primi 4 MB (si leggono dal disco
//! solo le righe visibili, a qualunque punto del file), la ricerca accetta
//! anche testo tra virgolette e prosegue dal risultato precedente, i
//! documenti non ancora salvati si vedono dal contenuto in memoria.
//!
//! Modifica (solo per i file su disco): clic su un byte per il cursore,
//! sovrascrivi / inserisci / elimina, sostituisci tutto, annulla e ripeti,
//! salvataggio atomico in streaming ([`crate::hex_edit::ByteDoc`]). I byte
//! modificati sono evidenziati.

use std::io::{Read as _, Seek as _};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use encoding_rs::{Encoding, GBK, SHIFT_JIS, UTF_8, UTF_16BE, UTF_16LE, WINDOWS_1252};
use iced::widget::{column, row};

use super::*;
use crate::hex_edit::ByteDoc;

pub const BYTES_PER_ROW: u64 = 16;
/// Larghezza che mostra una riga intera (offset, 16 byte, ASCII).
pub const DOCK_WIDTH: u16 = 610;
const ROW_HEIGHT: f32 = 15.0;
#[cfg(test)]
const SEARCH_CHUNK: usize = 4 * 1024 * 1024;
pub const SEARCH_ID: &str = "oxipad-hex-search";

#[derive(Debug, Clone)]
pub enum Source {
    File(PathBuf),
    Bytes(Arc<Vec<u8>>),
}

#[derive(Default)]
pub struct HexView {
    pub source: Option<Source>,
    pub tab: Option<TabId>,
    pub size: u64,
    pub label: String,
    pub top_row: u64,
    pub rows: usize,
    window: Vec<u8>,
    window_start: u64,
    pub query: String,
    pub offset_input: String,
    pub info: String,
    pub found: Option<(u64, usize)>,
    cancel: Option<Arc<AtomicBool>>,
    generation: u64,
    /// Contenuto modificabile sopra `source`.
    pub doc: Option<ByteDoc>,
    /// Byte su cui agiscono le modifiche.
    pub cursor: u64,
    marks: Vec<bool>,
    pub edit_input: String,
    pub replace_input: String,
    /// Byte per riga (0 = valore predefinito 16).
    pub bytes_per_row: u64,
}

#[derive(Debug, Clone)]
pub enum Edit {
    Load,
    Query(String),
    Search,
    SearchDone(u64, Vec<u8>, Result<Option<u64>, String>),
    Offset(String),
    OffsetSubmit,
    Wheel(f32),
    Slider(f64),
    Area(Size),
    Cursor(u64),
    ByteInput(String),
    ReplaceInput(String),
    Overwrite,
    Insert,
    Delete,
    ReplaceAll,
    Undo,
    Redo,
    Save,
    Discard,
    BytesPerRow(u64),
}

impl HexView {
    fn bytes_per_row(&self) -> u64 {
        if self.bytes_per_row == 0 {
            BYTES_PER_ROW
        } else {
            self.bytes_per_row.clamp(4, 64)
        }
    }

    fn total_rows(&self) -> u64 {
        self.size.div_ceil(self.bytes_per_row()).max(1)
    }

    fn visible_rows(&self) -> usize {
        self.rows.max(8)
    }

    /// Righe visibili dal disco (o dalla memoria): mai il file intero.
    fn refresh_window(&mut self) {
        let max_top = self.total_rows().saturating_sub(self.visible_rows() as u64);
        self.top_row = self.top_row.min(max_top);
        let bpr = self.bytes_per_row();
        let start = self.top_row * bpr;
        let length = (self.visible_rows() as u64 * bpr).min(self.size.saturating_sub(start));
        self.window_start = start;
        (self.window, self.marks) = match &self.doc {
            Some(doc) => doc.read_marked(start, length as usize),
            None => (Vec::new(), Vec::new()),
        };
    }

    /// Le modifiche valgono solo per i file su disco.
    pub fn editable(&self) -> bool {
        matches!(self.source, Some(Source::File(_))) && self.doc.is_some()
    }

    pub fn is_modified(&self) -> bool {
        self.doc.as_ref().is_some_and(ByteDoc::is_modified)
    }

    /// Dopo una modifica: dimensione, cursore e righe visibili.
    fn after_edit(&mut self, cursor: u64) {
        self.size = self.doc.as_ref().map_or(0, ByteDoc::len);
        self.cursor = cursor.min(self.size.saturating_sub(1));
        self.found = None;
        self.show_offset(self.cursor);
        self.info = if self.is_modified() {
            format!(
                "Modificato (non salvato): {} byte",
                group_thousands(self.size)
            )
        } else {
            format!("Dimensione: {} byte", group_thousands(self.size))
        };
    }

    fn show_offset(&mut self, offset: u64) {
        let row = offset / self.bytes_per_row();
        let visible = self.visible_rows() as u64;
        if row < self.top_row || row >= self.top_row + visible {
            self.top_row = row.saturating_sub(visible / 3);
        }
        self.refresh_window();
    }

    /// Fino a `max` byte a partire dal cursore, per l'anteprima delle
    /// decodifiche (dal documento modificabile o dalla sorgente).
    pub fn preview_bytes(&self, max: usize) -> Vec<u8> {
        if self.size == 0 {
            return Vec::new();
        }
        let at = self.cursor.min(self.size.saturating_sub(1));
        let len = (max as u64).min(self.size.saturating_sub(at)) as usize;
        if len == 0 {
            return Vec::new();
        }
        if let Some(doc) = &self.doc {
            return doc.read(at, len);
        }
        match &self.source {
            Some(Source::Bytes(bytes)) => {
                let start = at as usize;
                bytes
                    .get(start..(start + len).min(bytes.len()))
                    .map_or_else(Vec::new, <[u8]>::to_vec)
            }
            Some(Source::File(path)) => {
                let Ok(mut file) = std::fs::File::open(path) else {
                    return Vec::new();
                };
                if file.seek(std::io::SeekFrom::Start(at)).is_err() {
                    return Vec::new();
                }
                let mut buf = vec![0u8; len];
                let read = file.read(&mut buf).unwrap_or(0);
                buf.truncate(read);
                buf
            }
            None => Vec::new(),
        }
    }
}

/// Decodifiche dello stesso frammento in più encoding: `(nome, testo)`.
/// I caratteri di controllo diventano `·` per restare leggibili.
pub fn encoding_preview(bytes: &[u8]) -> Vec<(&'static str, String)> {
    const DECODERS: [(&str, &Encoding); 6] = [
        ("UTF-8", UTF_8),
        ("UTF-16 LE", UTF_16LE),
        ("UTF-16 BE", UTF_16BE),
        ("Windows-1252", WINDOWS_1252),
        ("Shift-JIS", SHIFT_JIS),
        ("GBK", GBK),
    ];
    DECODERS
        .iter()
        .map(|(label, encoding)| {
            let (decoded, _) = encoding.decode_without_bom_handling(bytes);
            let text: String = decoded
                .chars()
                .map(|ch| {
                    if ch == '\n' || ch == '\t' {
                        ch
                    } else if ch.is_control() {
                        '·'
                    } else {
                        ch
                    }
                })
                .take(120)
                .collect();
            (*label, text)
        })
        .collect()
}

/// Sequenza da cercare: byte esadecimali («4D 5A», «0x4d5a») oppure testo
/// tra virgolette («"PDF"»).
pub fn parse_needle(query: &str) -> Option<Vec<u8>> {
    let query = query.trim();
    if let Some(inner) = query.strip_prefix('"') {
        let inner = inner.strip_suffix('"').unwrap_or(inner);
        return (!inner.is_empty()).then(|| inner.as_bytes().to_vec());
    }
    let digits: String = query
        .split_whitespace()
        .map(|part| part.trim_start_matches("0x").trim_start_matches("0X"))
        .collect();
    if digits.is_empty() || !digits.len().is_multiple_of(2) {
        return None;
    }
    let bytes = digits.as_bytes();
    if !bytes.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

/// Offset scritto in decimale o in esadecimale (`0x…`).
pub fn parse_offset(text: &str) -> Option<u64> {
    let text = text.trim().replace(['_', '.', ' '], "");
    match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => u64::from_str_radix(hex, 16).ok(),
        None => text.parse().ok(),
    }
}

/// Prima occorrenza di `needle` da `from` in poi, a blocchi con
/// sovrapposizione (una sequenza a cavallo di due blocchi si trova).
#[cfg(test)]
pub fn search_source(
    source: &Source,
    needle: &[u8],
    from: u64,
    cancel: &AtomicBool,
) -> Result<Option<u64>, String> {
    let size = match source {
        Source::Bytes(bytes) => bytes.len() as u64,
        Source::File(path) => fs::metadata(path).map_err(|error| error.to_string())?.len(),
    };
    ByteDoc::new(source.clone(), size).find(needle, from, cancel)
}

/// Carica il file (o il contenuto) della scheda attiva.
pub fn load_current(state: &mut State) {
    let tab = state.active();
    let path = tab.and_then(|tab| {
        state
            .pdf_tabs
            .get(&tab)
            .map(|pdf| pdf.path.clone())
            .or_else(|| active_path(state))
    });
    let hex = &mut state.hex_view;
    if hex.is_modified() {
        hex.info = "Modifiche esadecimali non salvate: salva o scarta prima".to_string();
        return;
    }
    if let Some(cancel) = hex.cancel.take() {
        cancel.store(true, Ordering::Relaxed);
    }
    hex.generation = hex.generation.wrapping_add(1);
    hex.tab = tab;
    hex.top_row = 0;
    hex.cursor = 0;
    hex.found = None;
    match path.filter(|path| path.is_file()) {
        Some(path) => {
            hex.size = fs::metadata(&path).map_or(0, |meta| meta.len());
            let name = path.file_name().map_or_else(
                || path.display().to_string(),
                |name| name.to_string_lossy().into_owned(),
            );
            hex.label = format!("{name}  ({} byte)", group_thousands(hex.size));
            hex.info = format!("Dimensione: {} byte", group_thousands(hex.size));
            hex.source = Some(Source::File(path));
        }
        None => match tab.and_then(|tab| state.documents.get(&tab)) {
            Some(editor) => {
                let bytes = Arc::new(editor.text().as_bytes().to_vec());
                hex.size = bytes.len() as u64;
                hex.label = format!(
                    "Documento non salvato  ({} byte)",
                    group_thousands(hex.size)
                );
                hex.info = "Contenuto in memoria (UTF-8)".to_string();
                hex.source = Some(Source::Bytes(bytes));
            }
            None => {
                hex.size = 0;
                hex.source = None;
                hex.label = "Nessun file".to_string();
                hex.info = "(Nessun file aperto)".to_string();
            }
        },
    }
    hex.doc = hex
        .source
        .clone()
        .map(|source| ByteDoc::new(source, hex.size));
    hex.offset_input = "0".to_string();
    hex.refresh_window();
}

/// La scheda attiva è cambiata con il dock aperto: si ricarica (come
/// `on_editor_changed` upstream).
pub fn follow_active(state: &mut State) {
    // Con modifiche non salvate il dock resta sul suo file.
    if state.panels.dock_open(8)
        && state.active() != state.hex_view.tab
        && !state.hex_view.is_modified()
    {
        load_current(state);
    }
}

pub fn group_thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    let hex = &mut state.hex_view;
    match edit {
        Edit::Load => load_current(state),
        Edit::Query(query) => {
            hex.query = query;
            hex.found = None;
        }
        Edit::Search => {
            if let Some(cancel) = hex.cancel.take() {
                cancel.store(true, Ordering::Relaxed);
                hex.info = "Annullamento ricerca…".to_string();
                return Task::none();
            }
            let Some(doc) = hex.doc.as_ref().map(ByteDoc::for_search) else {
                return Task::none();
            };
            let Some(needle) = parse_needle(&hex.query) else {
                hex.info = "⚠ Sequenza hex non valida".to_string();
                return Task::none();
            };
            // Dal risultato precedente in avanti, altrimenti dall'offset
            // iniziale: Invio ripetuto trova la successiva.
            let from = match hex.found {
                Some((at, _)) => at + 1,
                None => parse_offset(&hex.offset_input).unwrap_or(0),
            };
            let cancel = Arc::new(AtomicBool::new(false));
            hex.cancel = Some(Arc::clone(&cancel));
            hex.info = "Ricerca in corso…".to_string();
            let generation = hex.generation;
            let (sender, receiver) = futures::channel::oneshot::channel();
            std::thread::spawn(move || {
                let result = doc.find(&needle, from, &cancel);
                let _ = sender.send((needle, result));
            });
            return Task::perform(receiver, move |result| {
                let (needle, result) =
                    result.unwrap_or_else(|_| (Vec::new(), Err("ricerca interrotta".to_string())));
                Msg::Hex(Edit::SearchDone(generation, needle, result))
            });
        }
        Edit::SearchDone(generation, needle, result) => {
            if generation != hex.generation {
                return Task::none();
            }
            hex.cancel = None;
            let shown: String = needle
                .iter()
                .map(|byte| format!("{byte:02X}"))
                .collect::<Vec<_>>()
                .join(" ");
            match result {
                Ok(Some(at)) => {
                    hex.found = Some((at, needle.len()));
                    hex.cursor = at;
                    hex.info = format!("✓ Trovato a offset 0x{at:08X} ({})", group_thousands(at));
                    hex.show_offset(at);
                }
                Ok(None) => {
                    hex.found = None;
                    hex.info = format!("Byte non trovati: {shown}");
                }
                Err(error) => hex.info = format!("Errore ricerca: {error}"),
            }
        }
        Edit::Offset(value) => hex.offset_input = value,
        Edit::OffsetSubmit => match parse_offset(&hex.offset_input) {
            Some(offset) if offset < hex.size.max(1) => {
                hex.top_row = offset / hex.bytes_per_row();
                hex.cursor = offset;
                hex.found = None;
                hex.refresh_window();
            }
            _ => hex.info = "⚠ Offset fuori dal file".to_string(),
        },
        Edit::Wheel(lines) => {
            let step = (lines * 3.0).round() as i64;
            hex.top_row = (hex.top_row as i64 - step).max(0) as u64;
            hex.refresh_window();
        }
        Edit::Slider(value) => {
            hex.top_row = value.max(0.0) as u64;
            hex.refresh_window();
        }
        Edit::Area(size) => {
            let rows = ((size.height - 4.0) / ROW_HEIGHT).floor().max(1.0) as usize;
            if rows != hex.rows {
                hex.rows = rows;
                hex.refresh_window();
            }
        }
        Edit::Cursor(at) => {
            hex.cursor = at.min(hex.size.saturating_sub(1));
            hex.offset_input = format!("0x{:X}", hex.cursor);
        }
        Edit::ByteInput(value) => hex.edit_input = value,
        Edit::ReplaceInput(value) => hex.replace_input = value,
        Edit::Overwrite | Edit::Insert | Edit::Delete | Edit::ReplaceAll => {
            apply_edit(hex, &edit);
        }
        Edit::Undo | Edit::Redo => {
            let done = hex.doc.as_mut().is_some_and(|doc| {
                if matches!(edit, Edit::Undo) {
                    doc.undo()
                } else {
                    doc.redo()
                }
            });
            if done {
                let cursor = hex.cursor;
                hex.after_edit(cursor);
            }
        }
        Edit::BytesPerRow(value) => {
            hex.bytes_per_row = value.clamp(4, 64);
            hex.show_offset(hex.cursor);
        }
        Edit::Save => save(state),
        Edit::Discard => {
            if let Some(doc) = hex.doc.as_mut() {
                while doc.undo() {}
            }
            let cursor = hex.cursor;
            hex.after_edit(cursor);
            hex.info = "Modifiche esadecimali scartate".to_string();
        }
    }
    Task::none()
}

fn apply_edit(hex: &mut HexView, edit: &Edit) {
    if !hex.editable() {
        hex.info = "⚠ Modificabile solo un file salvato su disco".to_string();
        return;
    }
    let cursor = hex.cursor;
    let bytes = parse_needle(&hex.edit_input);
    let Some(doc) = hex.doc.as_mut() else { return };
    match edit {
        Edit::Overwrite | Edit::Insert => {
            let Some(bytes) = bytes else {
                hex.info = "⚠ Byte non validi: es. «DE AD» o «\"testo\"»".to_string();
                return;
            };
            let remove = if matches!(edit, Edit::Overwrite) {
                bytes.len() as u64
            } else {
                0
            };
            doc.replace(cursor, remove, &bytes);
            hex.after_edit(cursor + bytes.len() as u64);
        }
        Edit::Delete => {
            // Selezione trovata con la ricerca, altrimenti un byte.
            let remove = match hex.found {
                Some((at, len)) if at == cursor => len as u64,
                _ => 1,
            };
            if doc.len() == 0 {
                return;
            }
            doc.replace(cursor, remove, &[]);
            hex.after_edit(cursor);
        }
        Edit::ReplaceAll => {
            let (Some(needle), Some(with)) = (
                parse_needle(&hex.query),
                parse_needle(&hex.replace_input)
                    .or_else(|| hex.replace_input.trim().is_empty().then(Vec::new)),
            ) else {
                hex.info = "⚠ Sequenze non valide (Cerca / Sostituisci con)".to_string();
                return;
            };
            match doc.replace_all(&needle, &with, &AtomicBool::new(false)) {
                Ok(0) => hex.info = "Byte non trovati".to_string(),
                Ok(count) => {
                    hex.after_edit(cursor);
                    hex.info = format!("Sostituite {count} occorrenze (non salvato)");
                }
                Err(error) => hex.info = format!("Errore: {error}"),
            }
        }
        _ => {}
    }
}

/// Salvataggio atomico in streaming: file temporaneo nella stessa
/// cartella, sincronizzato, stessi permessi, poi rinominato sull'originale.
fn save(state: &mut State) {
    let hex = &state.hex_view;
    let (Some(Source::File(path)), Some(doc)) = (hex.source.clone(), hex.doc.as_ref()) else {
        return;
    };
    if !doc.is_modified() {
        state.hex_view.info = "Nessuna modifica da salvare".to_string();
        return;
    }
    // Il file aperto anche come testo con modifiche: una delle due
    // versioni andrebbe persa.
    let text_tab = state
        .model
        .snapshot()
        .tabs
        .iter()
        .find(|tab| tab.path.as_deref() == Some(path.as_path()))
        .map(|tab| (tab.id, tab.modified));
    if let Some((_, true)) = text_tab {
        state.hex_view.info =
            "⚠ Il file ha modifiche non salvate nell'editor: salvale o annullale prima".to_string();
        return;
    }
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    // Un link simbolico resta un link: si riscrive la sua destinazione.
    let target = save_target(&path);
    let temp = target.with_file_name(format!(
        ".{}.oxipad-hex-{}-{}",
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let permissions = fs::metadata(&path).ok().map(|meta| meta.permissions());
    let result = (|| -> std::io::Result<()> {
        let file = oxi_build::temp::create_private(&temp)?;
        if let Some(permissions) = &permissions {
            fs::set_permissions(&temp, permissions.clone())?;
        }
        let mut writer = std::io::BufWriter::new(file);
        doc.write_to(&mut writer)?;
        let file = writer
            .into_inner()
            .map_err(std::io::IntoInnerError::into_error)?;
        file.sync_all()?;
        fs::rename(&temp, &target)?;
        oxi_build::temp::sync_parent_dir(&target);
        Ok(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_file(&temp);
        state.hex_view.info = format!("Errore salvando: {error}");
        return;
    }
    let size = fs::metadata(&path).map_or(0, |meta| meta.len());
    let hex = &mut state.hex_view;
    hex.size = size;
    hex.doc = Some(ByteDoc::new(Source::File(path.clone()), size));
    let cursor = hex.cursor;
    hex.after_edit(cursor);
    hex.info = format!(
        "Salvato {} ({} byte)",
        path.display(),
        group_thousands(size)
    );
    if let Some((tab, false)) = text_tab {
        state.reload_tab(tab, &path);
    }
}

/// Una riga: offset, 16 byte in esadecimale e la loro resa ASCII, con i
/// byte trovati evidenziati.
fn row_spans<'a>(
    offset: u64,
    chunk: &[u8],
    marks: &[bool],
    found: Option<(u64, usize)>,
    cursor: Option<u64>,
    bytes_per_row: usize,
) -> Vec<iced::widget::text::Span<'a, Msg>> {
    let changed = Color::from_rgb8(0xff, 0x6b, 0x6b);
    let caret = Color::from_rgb8(0x26, 0x4f, 0x78);
    let offset_color = Color::from_rgb8(0x6a, 0x9f, 0xb5);
    let byte_color = Color::from_rgb8(0xd4, 0xd4, 0xd4);
    let ascii_color = Color::from_rgb8(0xb5, 0xbd, 0x68);
    let mark = Color::from_rgb8(0xe0, 0x8a, 0x00);
    let hit = |index: usize| {
        found.is_some_and(|(at, len)| {
            let position = offset + index as u64;
            position >= at && position < at + len as u64
        })
    };
    let mut spans = vec![iced::widget::span(format!("{offset:08X}  ")).color(offset_color)];
    for index in 0..bytes_per_row {
        let cell = chunk
            .get(index)
            .map_or_else(|| "  ".to_string(), |byte| format!("{byte:02X}"));
        let position = offset + index as u64;
        let mut span = iced::widget::span(cell).color(byte_color);
        if marks.get(index).copied().unwrap_or(false) {
            span = span.color(changed);
        }
        if hit(index) {
            span = span.background(mark).color(Color::BLACK);
        } else if cursor == Some(position) {
            span = span.background(caret).underline(true);
        }
        if index < chunk.len() {
            span = span.link(Msg::Hex(Edit::Cursor(position)));
        }
        spans.push(span);
        spans.push(iced::widget::span(if index == 7 { "  " } else { " " }).color(byte_color));
    }
    spans.push(iced::widget::span(" │").color(offset_color));
    for (index, byte) in chunk.iter().enumerate() {
        let ch = if (32..127).contains(byte) {
            *byte as char
        } else {
            '·'
        };
        let position = offset + index as u64;
        let mut span = iced::widget::span(ch.to_string()).color(ascii_color);
        if marks.get(index).copied().unwrap_or(false) {
            span = span.color(changed);
        }
        if hit(index) {
            span = span.background(mark).color(Color::BLACK);
        } else if cursor == Some(position) {
            span = span.background(caret);
        }
        spans.push(span.link(Msg::Hex(Edit::Cursor(position))));
    }
    spans.push(iced::widget::span("│").color(offset_color));
    spans
}

pub fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let hex = &state.hex_view;
    let bpr = hex.bytes_per_row();
    let small = |label: &str, message: Msg| -> Element<'_, Msg> {
        iced::widget::button(text(label.to_string()).size(11).color(c.text))
            .on_press(message)
            .padding(Padding::from([3.0, 6.0]))
            .style(chrome_button_style(c, 4.0))
            .into()
    };
    let top = row![
        text(hex.label.clone())
            .size(11)
            .color(c.text)
            .width(Length::Fill),
        small("⟳ Carica file corrente", Msg::Hex(Edit::Load)),
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center);
    let search = row![
        text("Cerca byte (hex):").size(11).color(c.text_dim),
        text_input("es. 4D 5A  oppure  FF FE", &hex.query)
            .id(SEARCH_ID)
            .on_input(|value| Msg::Hex(Edit::Query(value)))
            .on_submit(Msg::Hex(Edit::Search))
            .size(11)
            .padding(Padding::from([2.0, 4.0]))
            .width(Length::Fill),
        small(
            if hex.cancel.is_some() {
                "Annulla"
            } else {
                "Cerca"
            },
            Msg::Hex(Edit::Search)
        ),
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center);
    let offset = row![
        text("Offset iniziale:").size(11).color(c.text_dim),
        text_input("0 o 0x…", &hex.offset_input)
            .on_input(|value| Msg::Hex(Edit::Offset(value)))
            .on_submit(Msg::Hex(Edit::OffsetSubmit))
            .size(11)
            .padding(Padding::from([2.0, 4.0]))
            .width(Length::Fixed(110.0)),
        text("Byte/riga:").size(11).color(c.text_dim),
        iced::widget::pick_list([8u64, 16, 24, 32, 48, 64], Some(bpr), |value| Msg::Hex(
            Edit::BytesPerRow(value)
        ))
        .text_size(11)
        .padding(Padding::from([2.0, 4.0])),
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center);
    let rows = hex
        .window
        .chunks(bpr as usize)
        .enumerate()
        .map(|(index, chunk)| {
            let offset = hex.window_start + index as u64 * bpr;
            let marks = hex.marks.get(index * bpr as usize..).unwrap_or_default();
            let cursor = hex.editable().then_some(hex.cursor);
            iced::widget::rich_text(row_spans(
                offset,
                chunk,
                marks,
                hex.found,
                cursor,
                bpr as usize,
            ))
            .on_link_click(|message| message)
            .size(11)
            .font(Font::MONOSPACE)
            .line_height(iced::widget::text::LineHeight::Absolute(Pixels(ROW_HEIGHT)))
            .wrapping(iced::widget::text::Wrapping::None)
            .into()
        });
    let lines =
        scrollable(iced::widget::Column::with_children(rows).padding(Padding::from([2.0, 6.0])))
            .direction(iced::widget::scrollable::Direction::Horizontal(
                iced::widget::scrollable::Scrollbar::new()
                    .width(6.0)
                    .scroller_width(6.0),
            ))
            .width(Length::Fill)
            .height(Length::Fill);
    let max_top = hex.total_rows().saturating_sub(hex.visible_rows() as u64) as f64;
    let body = row![
        mouse_area(lines).on_scroll(|delta| {
            let lines = match delta {
                iced::mouse::ScrollDelta::Lines { y, .. } => y,
                iced::mouse::ScrollDelta::Pixels { y, .. } => y / ROW_HEIGHT,
            };
            Msg::Hex(Edit::Wheel(lines))
        }),
        // Il cursore in alto = inizio del file.
        iced::widget::vertical_slider(
            0.0..=max_top.max(1.0),
            max_top - hex.top_row as f64,
            move |value| { Msg::Hex(Edit::Slider(max_top - value)) }
        )
        .step(1.0)
        .width(10.0),
    ]
    .spacing(2)
    .height(Length::Fill);
    let body = iced::widget::sensor(
        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x1a, 0x1a, 0x1a))),
                ..Default::default()
            }),
    )
    .on_show(|size| Msg::Hex(Edit::Area(size)))
    .on_resize(|size| Msg::Hex(Edit::Area(size)));
    let field = |placeholder: &str, value: &str, on_input: fn(String) -> Edit| {
        text_input(placeholder, value)
            .on_input(move |value| Msg::Hex(on_input(value)))
            .size(11)
            .padding(Padding::from([2.0, 4.0]))
            .width(Length::Fill)
    };
    let mut controls = column![].spacing(4);
    if hex.editable() {
        let modified = hex.is_modified();
        let can_undo = hex.doc.as_ref().is_some_and(ByteDoc::can_undo);
        let can_redo = hex.doc.as_ref().is_some_and(ByteDoc::can_redo);
        controls = controls
            .push(
                row![
                    text("Cursore").size(11).color(c.text_dim),
                    text(format!("0x{:08X}", hex.cursor))
                        .size(11)
                        .font(Font::MONOSPACE)
                        .color(c.text),
                    field(
                        "byte: DE AD  o  \"testo\"",
                        &hex.edit_input,
                        Edit::ByteInput
                    )
                    .on_submit(Msg::Hex(Edit::Overwrite)),
                ]
                .spacing(6)
                .align_y(iced::Alignment::Center),
            )
            .push(
                row![
                    small("Sovrascrivi", Msg::Hex(Edit::Overwrite)),
                    small("Inserisci", Msg::Hex(Edit::Insert)),
                    small("Elimina", Msg::Hex(Edit::Delete)),
                ]
                .spacing(6),
            )
            .push(
                row![
                    text("Sostituisci con:").size(11).color(c.text_dim),
                    field(
                        "byte (vuoto = elimina)",
                        &hex.replace_input,
                        Edit::ReplaceInput
                    ),
                    small("Sostituisci tutto", Msg::Hex(Edit::ReplaceAll)),
                ]
                .spacing(6)
                .align_y(iced::Alignment::Center),
            );
        let mut actions = row![].spacing(6).align_y(iced::Alignment::Center);
        if can_undo {
            actions = actions.push(small("Annulla", Msg::Hex(Edit::Undo)));
        }
        if can_redo {
            actions = actions.push(small("Ripeti", Msg::Hex(Edit::Redo)));
        }
        if modified {
            actions = actions
                .push(small("Salva", Msg::Hex(Edit::Save)))
                .push(small("Scarta modifiche", Msg::Hex(Edit::Discard)));
        }
        controls = controls.push(actions);
    }
    let bytes = hex.preview_bytes(64);
    let preview: Element<'_, Msg> = if bytes.is_empty() {
        Space::new().height(Length::Fixed(0.0)).into()
    } else {
        let rows = encoding_preview(&bytes)
            .into_iter()
            .map(|(label, decoded)| {
                row![
                    text(format!("{label:>12}"))
                        .size(10)
                        .font(Font::MONOSPACE)
                        .color(c.text_dim)
                        .width(Length::Fixed(100.0)),
                    text(decoded)
                        .size(10)
                        .font(Font::MONOSPACE)
                        .color(c.text)
                        .width(Length::Fill),
                ]
                .spacing(6)
                .into()
            });
        container(column(rows).spacing(1))
            .padding(Padding::from([4.0, 6.0]))
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(c.bar)),
                border: Border {
                    color: c.border,
                    width: 1.0,
                    radius: 3.0.into(),
                },
                ..Default::default()
            })
            .into()
    };
    column![
        top,
        search,
        offset,
        controls,
        body,
        preview,
        text(hex.info.clone()).size(11).color(c.text_dim),
    ]
    .spacing(4)
    .padding(4)
    .height(Length::Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_text_and_offsets() {
        assert_eq!(parse_needle("4D 5A"), Some(vec![0x4d, 0x5a]));
        assert_eq!(parse_needle("0xff 0xFE"), Some(vec![0xff, 0xfe]));
        assert_eq!(parse_needle("\"PDF\""), Some(b"PDF".to_vec()));
        assert_eq!(parse_needle("4D 5"), None);
        assert_eq!(parse_needle("zz"), None);
        assert_eq!(parse_offset("0x10"), Some(16));
        assert_eq!(parse_offset("1.024"), Some(1024));
        assert_eq!(group_thousands(1_234_567), "1.234.567");
    }

    #[test]
    fn bytes_per_row_can_change_inline() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("hex-bpr");
        let (mut state, _) = fresh(&env, 1, Doc::Tex);
        let _ = run_action(&mut state, Action::LeftPanel(8));
        let _ = update(
            &mut state,
            Edit::Area(Size::new(500.0, 8.0 * ROW_HEIGHT + 4.0)),
        );
        let _ = update(&mut state, Edit::BytesPerRow(8));
        assert_eq!(state.hex_view.bytes_per_row(), 8);
        assert_eq!(
            state.hex_view.window.len() as u64,
            (8 * 8).min(state.hex_view.size)
        );
    }

    #[test]
    fn encoding_preview_decodes_the_same_bytes_in_multiple_encodings() {
        let utf8 = encoding_preview(b"caf\xc3\xa9");
        assert_eq!(utf8[0].0, "UTF-8");
        assert_eq!(utf8[0].1, "café");
        let utf16: Vec<u8> = "ciao"
            .encode_utf16()
            .flat_map(|unit| unit.to_le_bytes())
            .collect();
        let decoded = encoding_preview(&utf16);
        assert_eq!(decoded[1].0, "UTF-16 LE");
        assert_eq!(decoded[1].1, "ciao");
        let latin = encoding_preview(&[0x80, 0x41]);
        assert_eq!(latin[3].0, "Windows-1252");
        assert!(latin[3].1.contains('€'));
        let control = encoding_preview(&[0x00]);
        assert!(!control[0].1.is_empty());
    }

    #[test]
    fn search_finds_a_sequence_across_chunk_borders() {
        let directory = std::env::temp_dir().join(format!("oxipad-hex-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("dati.bin");
        // La sequenza a cavallo tra il primo e il secondo blocco da 4 MB.
        let mut bytes = vec![0u8; SEARCH_CHUNK + 10];
        bytes[SEARCH_CHUNK - 2..SEARCH_CHUNK + 2].copy_from_slice(&[0xCA, 0xFE, 0xBA, 0xBE]);
        std::fs::write(&path, &bytes).unwrap();
        let cancel = AtomicBool::new(false);
        let source = Source::File(path.clone());
        let needle = [0xCA, 0xFE, 0xBA, 0xBE];
        assert_eq!(
            search_source(&source, &needle, 0, &cancel),
            Ok(Some(SEARCH_CHUNK as u64 - 2))
        );
        assert_eq!(
            search_source(&source, &needle, SEARCH_CHUNK as u64, &cancel),
            Ok(None)
        );
        let memory = Source::Bytes(Arc::new(b"abcPDFxyzPDF".to_vec()));
        assert_eq!(search_source(&memory, b"PDF", 4, &cancel), Ok(Some(9)));
        cancel.store(true, Ordering::Relaxed);
        assert!(search_source(&source, &needle, 0, &cancel).is_err());
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn the_dock_reads_only_the_visible_rows() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("hex-view");
        let (mut state, _) = fresh(&env, 1, Doc::Tex);
        let _ = run_action(&mut state, Action::LeftPanel(8));
        assert!(state.panels.dock_open(8));
        let hex = &state.hex_view;
        assert!(hex.label.contains("byte"), "{}", hex.label);
        let _ = update(
            &mut state,
            Edit::Area(Size::new(500.0, 10.0 * ROW_HEIGHT + 4.0)),
        );
        assert_eq!(
            state.hex_view.window.len() as u64,
            (10 * BYTES_PER_ROW).min(state.hex_view.size)
        );
        let _ = update(&mut state, Edit::Query("\"documentclass\"".into()));
        let _ = update(&mut state, Edit::Search);
        assert!(
            state.hex_view.info.contains("Ricerca"),
            "{}",
            state.hex_view.info
        );
    }
}

#[cfg(test)]
mod panic_regression_tests {
    use super::parse_needle;

    #[test]
    fn non_ascii_needle_is_rejected_without_panicking() {
        assert_eq!(parse_needle("aéa"), None);
        assert_eq!(parse_needle("0x4D5a"), Some(vec![0x4d, 0x5a]));
    }
}
