//! Logica dell'editor: buffer, cursore, selezione, scroll, undo/redo.
//!
//! Questo modulo non dipende da iced: tutto ciò che fa il widget passa da
//! [`Editor::handle`] con un [`Message`] costruibile a mano, quindi i test
//! girano senza GPU né finestra.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

use oxi_text::{BufferError, ByteOffset, Edit, TextBuffer};

#[cfg(feature = "highlight")]
use crate::highlight::{HighlightClass, HighlightMode, HighlightSpan, Highlighter, StyledRun};

/// Righe del viewport prima che il widget misuri lo spazio reale.
pub const DEFAULT_ROWS: usize = 50;
/// Colonne del viewport prima della prima misura.
pub const DEFAULT_COLUMNS: usize = 120;
/// Stesso limite della pila di undo di `oxi-text`.
const MAX_HISTORY: usize = 256;

/// Selezione: `anchor` resta fermo, `head` è il cursore. Vuota se coincidono.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Selection {
    pub anchor: ByteOffset,
    pub head: ByteOffset,
}

impl Selection {
    /// Selezione vuota (solo cursore) in `at`.
    pub fn caret(at: ByteOffset) -> Self {
        Self {
            anchor: at,
            head: at,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    /// Estremo sinistro.
    pub fn start(&self) -> ByteOffset {
        self.anchor.min(self.head)
    }

    /// Estremo destro.
    pub fn end(&self) -> ByteOffset {
        self.anchor.max(self.head)
    }
}

/// Tipo di modifica git per una riga (indice 0-based).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitMarkKind {
    Added,
    Modified,
    Deleted,
}

/// Righe modificate rispetto a HEAD, come le calcola `git diff --unified=0`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitMarks {
    pub added: BTreeSet<u64>,
    pub modified: BTreeSet<u64>,
    pub deleted: BTreeSet<u64>,
}

impl GitMarks {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.modified.is_empty() && self.deleted.is_empty()
    }

    /// Tipo di marcatore della riga; le modifiche vincono sulle aggiunte e
    /// una cancellazione sullo stesso indice resta visibile in rosso.
    pub fn kind(&self, line: u64) -> Option<GitMarkKind> {
        if self.deleted.contains(&line) {
            Some(GitMarkKind::Deleted)
        } else if self.modified.contains(&line) {
            Some(GitMarkKind::Modified)
        } else if self.added.contains(&line) {
            Some(GitMarkKind::Added)
        } else {
            None
        }
    }
}

/// Tasto già interpretato (indipendente da iced).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    /// Testo stampabile; con `ctrl` è una scorciatoia (`z`, `y`, `a`).
    Text(String),
    Enter,
    Tab,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
}

/// Un tasto con i modificatori che contano per l'editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyInput {
    pub key: Key,
    pub shift: bool,
    pub ctrl: bool,
}

impl KeyInput {
    pub fn new(key: Key) -> Self {
        Self {
            key,
            shift: false,
            ctrl: false,
        }
    }

    /// Testo stampabile senza modificatori.
    pub fn text(text: impl Into<String>) -> Self {
        Self::new(Key::Text(text.into()))
    }

    pub fn shift(mut self) -> Self {
        self.shift = true;
        self
    }

    pub fn ctrl(mut self) -> Self {
        self.ctrl = true;
        self
    }
}

/// Coppia di chiusura per l'auto-chiusura (`None` se il carattere non apre).
fn closing_for(open: char) -> Option<&'static str> {
    match open {
        '(' => Some(")"),
        '[' => Some("]"),
        '{' => Some("}"),
        '"' => Some("\""),
        '\'' => Some("'"),
        '`' => Some("`"),
        _ => None,
    }
}

/// Messaggi del componente. L'applicazione li inoltra a
/// [`Editor::update`] (o a [`Editor::handle`] senza iced).
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// Click sinistro: riga 0-based e colonna di visualizzazione assoluta
    /// (tab espansi). `extend` = Shift premuto (estende la selezione).
    Click {
        line: u64,
        column: u64,
        extend: bool,
    },
    /// Trascinamento col tasto premuto: sposta solo `head`.
    Drag { line: u64, column: u64 },
    /// Rotella, in righe (positivo = verso il basso).
    Scroll { lines: f32 },
    /// Tasto premuto con il widget a fuoco.
    Key(KeyInput),
}

/// Metriche di resa a griglia monospace, in pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    pub font_size: f32,
    /// Altezza fissa di una riga.
    pub row_height: f32,
    /// Larghezza di una cella (font monospace).
    pub char_width: f32,
    /// Margine orizzontale del gutter e del testo.
    pub padding: f32,
    /// Colonne per tab (2.3.0: `editor/tab_width`, default 4).
    pub tab_width: usize,
}

impl Default for Metrics {
    fn default() -> Self {
        Self {
            font_size: 14.0,
            row_height: 18.0,
            // DejaVu Sans Mono / Fira Mono: avanzamento ~0,6 em.
            char_width: 14.0 * 0.6,
            padding: 8.0,
            tab_width: 4,
        }
    }
}

/// Editor modificabile su un [`TextBuffer`].
///
/// Gli offset pubblici sono byte UTF-8 ([`ByteOffset`]); il cursore non sta
/// mai dentro un carattere multibyte né tra `\r` e `\n`.
pub struct Editor {
    buffer: TextBuffer,
    /// Istantanea del testo, rigenerata a ogni modifica.
    text: String,
    /// Inizio (byte) di ogni riga logica.
    line_starts: Vec<usize>,
    selection: Selection,
    /// Colonna desiderata per Su/Giù/PagSu/PagGiù.
    goal_column: Option<usize>,
    top_line: usize,
    left_column: usize,
    word_wrap: bool,
    wrap_width: Cell<usize>,
    wrap_prefix: RefCell<Vec<u64>>,
    wrap_row_starts: RefCell<Vec<usize>>,
    wrap_dirty: Cell<bool>,
    wheel_rest: f32,
    /// `(righe, colonne)` interamente visibili; aggiornato dal widget.
    viewport: Cell<(usize, usize)>,
    metrics: Metrics,
    /// Selezioni `(prima, dopo)` di ogni transazione, parallele allo stack
    /// di undo/redo di `oxi-text`.
    undo_selections: Vec<(Selection, Selection)>,
    redo_selections: Vec<(Selection, Selection)>,
    revision: u64,
    read_only: bool,
    show_line_numbers: bool,
    show_whitespace: bool,
    show_eol: bool,
    typewriter_mode: bool,
    show_git_gutter: bool,
    show_git_blame: bool,
    git_marks: GitMarks,
    git_blame: BTreeMap<u64, String>,
    keyboard_enabled: bool,
    /// Invio mantiene il rientro della riga corrente.
    auto_indent: bool,
    /// Coppie `()[]{}""''` automatiche.
    auto_close: bool,
    /// Tab con tabulazione (true) o con spazi (false).
    use_tabs: bool,
    #[cfg(feature = "highlight")]
    highlighter: RefCell<Highlighter>,
}

impl fmt::Debug for Editor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Editor")
            .field("len_bytes", &self.text.len())
            .field("lines", &self.line_starts.len())
            .field("selection", &self.selection)
            .field("top_line", &self.top_line)
            .field("left_column", &self.left_column)
            .field("revision", &self.revision)
            .finish()
    }
}

impl Editor {
    /// Editor su un buffer già costruito, cursore all'inizio.
    pub fn new(buffer: TextBuffer) -> Self {
        let mut editor = Self {
            buffer,
            text: String::new(),
            line_starts: vec![0],
            selection: Selection::default(),
            goal_column: None,
            top_line: 0,
            left_column: 0,
            word_wrap: false,
            wrap_width: Cell::new(0),
            wrap_prefix: RefCell::new(Vec::new()),
            wrap_row_starts: RefCell::new(Vec::new()),
            wrap_dirty: Cell::new(true),
            wheel_rest: 0.0,
            viewport: Cell::new((DEFAULT_ROWS, DEFAULT_COLUMNS)),
            metrics: Metrics::default(),
            undo_selections: Vec::new(),
            redo_selections: Vec::new(),
            revision: 0,
            read_only: false,
            show_line_numbers: true,
            show_whitespace: false,
            show_eol: false,
            typewriter_mode: false,
            show_git_gutter: true,
            show_git_blame: false,
            git_marks: GitMarks::default(),
            git_blame: BTreeMap::new(),
            keyboard_enabled: true,
            auto_indent: true,
            auto_close: true,
            use_tabs: false,
            #[cfg(feature = "highlight")]
            highlighter: RefCell::new(Highlighter::new(HighlightMode::Plain)),
        };
        editor.refresh();
        editor
    }

    /// Editor su un testo in memoria.
    pub fn from_text(text: &str) -> Self {
        // `&str` è UTF-8 valido per costruzione.
        Self::new(TextBuffer::from_bytes(text.as_bytes()).expect("UTF-8 valido"))
    }

    /// Apre un file UTF-8 (mmap via `oxi-text`). Rifiuta UTF-8 non valido.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, BufferError> {
        let path = path.as_ref();
        #[allow(unused_mut)]
        let mut editor = Self::new(TextBuffer::from_path(path)?);
        #[cfg(feature = "highlight")]
        editor.set_highlight_mode(HighlightMode::for_path(path));
        Ok(editor)
    }

    // ----- accesso ---------------------------------------------------------

    pub fn buffer(&self) -> &TextBuffer {
        &self.buffer
    }

    /// Testo corrente (istantanea coerente con il buffer).
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Posizione del cursore (`selection().head`).
    pub fn set_read_only(&mut self, read_only: bool) {
        self.read_only = read_only;
    }

    /// Sceglie il linguaggio di evidenziazione (estensione o esplicito).
    #[cfg(feature = "highlight")]
    pub fn set_highlight_mode(&mut self, mode: HighlightMode) {
        self.highlighter.borrow_mut().set_mode(mode);
    }

    #[cfg(feature = "highlight")]
    pub fn highlight_mode(&self) -> HighlightMode {
        self.highlighter.borrow().mode()
    }

    /// True se il documento ha un lexer attivo (non `Plain`).
    #[cfg(feature = "highlight")]
    pub fn has_highlighting(&self) -> bool {
        self.highlighter.borrow().mode() != HighlightMode::Plain
    }

    /// Stili delle righe `first..=last`, calcolati solo sulla finestra visibile.
    /// Ogni span è relativo all'inizio della riga.
    #[cfg(feature = "highlight")]
    pub fn highlight_lines(&self, first: u64, last: u64) -> Vec<Vec<HighlightSpan>> {
        let last_line = self.line_starts.len().saturating_sub(1);
        let first = (first as usize).min(last_line);
        let last = (last as usize).min(last_line);
        if last < first {
            return Vec::new();
        }
        self.highlighter
            .borrow_mut()
            .lines(&self.text, &self.line_starts, first, last)
    }

    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// Abilita/disabilita l'input da tastiera (il canvas resta attivo per
    /// mouse e selezione). Serve quando un campo di testo esterno ha il fuoco.
    pub fn set_keyboard_enabled(&mut self, enabled: bool) {
        self.keyboard_enabled = enabled;
    }

    pub fn keyboard_enabled(&self) -> bool {
        self.keyboard_enabled
    }

    pub fn set_auto_indent(&mut self, enabled: bool) {
        self.auto_indent = enabled;
    }

    pub fn auto_indent(&self) -> bool {
        self.auto_indent
    }

    pub fn set_auto_close(&mut self, enabled: bool) {
        self.auto_close = enabled;
    }

    pub fn auto_close(&self) -> bool {
        self.auto_close
    }

    pub fn set_use_tabs(&mut self, use_tabs: bool) {
        self.use_tabs = use_tabs;
    }

    pub fn use_tabs(&self) -> bool {
        self.use_tabs
    }

    pub fn set_show_line_numbers(&mut self, show: bool) {
        self.show_line_numbers = show;
    }

    pub fn show_line_numbers(&self) -> bool {
        self.show_line_numbers
    }

    /// Marker `·` per gli spazi e `→` per le tabulazioni.
    pub fn set_show_whitespace(&mut self, show: bool) {
        self.show_whitespace = show;
    }

    pub fn show_whitespace(&self) -> bool {
        self.show_whitespace
    }

    /// `¶` alla fine di ogni riga visibile.
    pub fn set_show_eol(&mut self, show: bool) {
        self.show_eol = show;
    }

    pub fn show_eol(&self) -> bool {
        self.show_eol
    }

    /// Mantiene la riga del cursore al centro del viewport.
    pub fn set_typewriter_mode(&mut self, enabled: bool) {
        self.typewriter_mode = enabled;
        if enabled {
            self.ensure_cursor_visible();
        }
    }

    pub fn typewriter_mode(&self) -> bool {
        self.typewriter_mode
    }

    pub fn set_show_git_gutter(&mut self, show: bool) {
        self.show_git_gutter = show;
    }

    pub fn show_git_gutter(&self) -> bool {
        self.show_git_gutter
    }

    pub fn set_show_git_blame(&mut self, show: bool) {
        self.show_git_blame = show;
    }

    pub fn show_git_blame(&self) -> bool {
        self.show_git_blame
    }

    /// Sostituisce i marcatori git (righe 0-based).
    pub fn set_git_marks(&mut self, marks: GitMarks) {
        self.git_marks = marks;
    }

    pub fn git_marks(&self) -> &GitMarks {
        &self.git_marks
    }

    /// Autore per riga (0-based) del blame git.
    pub fn set_git_blame(&mut self, blame: BTreeMap<u64, String>) {
        self.git_blame = blame;
    }

    pub fn git_blame(&self) -> &BTreeMap<u64, String> {
        &self.git_blame
    }

    /// Autore della riga, se il blame è noto.
    pub fn blame_author(&self, line: u64) -> Option<&str> {
        self.git_blame.get(&line).map(String::as_str)
    }

    /// Offset di byte corrispondente a riga e colonna di visualizzazione
    /// (0-based, tab espansi), riportato su un confine di carattere.
    pub fn offset_for(&self, line: u64, column: u64) -> ByteOffset {
        ByteOffset(self.byte_at_column(self.clamp_line(line), column as usize) as u64)
    }

    pub fn cursor(&self) -> ByteOffset {
        self.selection.head
    }

    pub fn selection(&self) -> Selection {
        self.selection
    }

    /// Testo selezionato (vuoto se la selezione è vuota).
    pub fn selected_text(&self) -> &str {
        &self.text[self.selection.start().0 as usize..self.selection.end().0 as usize]
    }

    /// Cresce a ogni modifica, undo o redo: il guscio lo usa per "modificato".
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn line_count(&self) -> u64 {
        self.line_starts.len() as u64
    }

    /// Contenuto della riga senza terminatore (`\n` o `\r\n`).
    pub fn line_text(&self, line: u64) -> &str {
        let line = (line as usize).min(self.line_starts.len() - 1);
        &self.text[self.line_starts[line]..self.line_end(line)]
    }

    /// Numero di righe visuali totali.
    pub fn visual_line_count(&self) -> u64 {
        self.ensure_wrap_index();
        if self.word_wrap {
            *self.wrap_prefix.borrow().last().unwrap_or(&0)
        } else {
            self.line_count()
        }
    }

    /// Prima riga visuale della riga logica `line`.
    pub fn visual_row_for_line(&self, line: u64) -> u64 {
        if !self.word_wrap {
            return line;
        }
        self.ensure_wrap_index();
        let prefix = self.wrap_prefix.borrow();
        prefix
            .get(line as usize)
            .copied()
            .unwrap_or_else(|| *prefix.last().unwrap_or(&0))
    }

    /// Riga visuale `visual` -> `(riga logica, riga visuale interna)`.
    pub fn line_at_visual_row(&self, visual: u64) -> (u64, u64) {
        if !self.word_wrap {
            return (visual, 0);
        }
        self.ensure_wrap_index();
        let prefix = self.wrap_prefix.borrow();
        let line = match prefix.binary_search(&visual) {
            Ok(index) => index,
            Err(index) => index.saturating_sub(1),
        }
        .min(self.line_starts.len().saturating_sub(1));
        let start = prefix.get(line).copied().unwrap_or(0);
        (line as u64, visual.saturating_sub(start))
    }

    /// Riga logica all'inizio del viewport.
    pub fn top_logical_line(&self) -> u64 {
        if self.word_wrap {
            self.line_at_visual_row(self.top_line as u64).0
        } else {
            self.top_line as u64
        }
    }

    /// Prima colonna di visualizzazione della riga visuale `row`.
    pub fn visual_row_start(&self, line: u64, row: u64) -> u64 {
        if !self.word_wrap {
            return row * self.wrap_width.get().max(1) as u64;
        }
        self.ensure_wrap_index();
        let line = self.clamp_line(line);
        let prefix = self.wrap_prefix.borrow();
        let starts = self.wrap_row_starts.borrow();
        let first = prefix.get(line).copied().unwrap_or(0) as usize;
        let next = prefix
            .get(line + 1)
            .copied()
            .unwrap_or_else(|| *prefix.last().unwrap_or(&0)) as usize;
        let index = first + row as usize;
        if index >= next {
            return self.display_column(line, self.line_end(line)) as u64 + 1;
        }
        starts.get(index).copied().unwrap_or(0) as u64
    }

    /// Prima colonna non inclusa della riga visuale `row`.
    pub fn visual_row_end(&self, line: u64, row: u64) -> u64 {
        if !self.word_wrap {
            return self.visual_row_start(line, row) + self.wrap_width.get().max(1) as u64;
        }
        self.ensure_wrap_index();
        let line = self.clamp_line(line);
        let prefix = self.wrap_prefix.borrow();
        let starts = self.wrap_row_starts.borrow();
        let first = prefix.get(line).copied().unwrap_or(0) as usize;
        let next = prefix
            .get(line + 1)
            .copied()
            .unwrap_or_else(|| *prefix.last().unwrap_or(&0)) as usize;
        let index = first + row as usize;
        if index >= next {
            return self.display_column(line, self.line_end(line)) as u64 + 1;
        }
        if index + 1 < next {
            starts.get(index + 1).copied().unwrap_or(0) as u64
        } else {
            self.display_column(line, self.line_end(line)) as u64 + 1
        }
    }

    /// Fine del contenuto visibile della riga visuale, senza spazi finali.
    pub fn visual_row_content_end(&self, line: u64, row: u64) -> u64 {
        if !self.word_wrap {
            return self.visual_row_end(line, row);
        }
        let start = self.visual_row_start(line, row) as usize;
        let end = self.visual_row_end(line, row) as usize;
        if end <= start {
            return start as u64;
        }
        let mut content_end = start;
        let mut column = 0_usize;
        for c in self.line_text(line).chars() {
            let next = self.advance(column, c);
            if next > end {
                break;
            }
            if !c.is_whitespace() {
                content_end = next;
            }
            column = next;
        }
        content_end.max(start) as u64
    }

    /// Riga visuale interna del byte `byte` nella sua riga logica.
    pub fn visual_row_within_line(&self, line: usize, byte: usize) -> u64 {
        if !self.word_wrap || self.wrap_width.get() == 0 {
            return 0;
        }
        self.ensure_wrap_index();
        let column = self.display_column(line, byte);
        let prefix = self.wrap_prefix.borrow();
        let starts = self.wrap_row_starts.borrow();
        let first = prefix.get(line).copied().unwrap_or(0) as usize;
        let next = prefix
            .get(line + 1)
            .copied()
            .unwrap_or_else(|| *prefix.last().unwrap_or(&0)) as usize;
        let slice = &starts[first..next];
        let row = match slice.binary_search(&column) {
            Ok(index) => index,
            Err(index) => index.saturating_sub(1),
        };
        row as u64
    }

    fn ensure_wrap_index(&self) {
        if !self.word_wrap || !self.wrap_dirty.get() {
            return;
        }
        let width = self.wrap_width.get().max(1);
        let mut prefix = Vec::with_capacity(self.line_starts.len() + 1);
        let mut row_starts = Vec::new();
        prefix.push(0);
        let mut total = 0_u64;
        for line in 0..self.line_starts.len() {
            let starts = self.word_wrap_starts(line, width);
            total += starts.len() as u64;
            prefix.push(total);
            row_starts.extend(starts);
        }
        *self.wrap_prefix.borrow_mut() = prefix;
        *self.wrap_row_starts.borrow_mut() = row_starts;
        self.wrap_dirty.set(false);
    }

    /// Colonne di inizio delle righe visuali di una riga logica.
    fn word_wrap_starts(&self, line: usize, width: usize) -> Vec<usize> {
        let mut starts = vec![0];
        let mut column = 0_usize;
        let mut row_start = 0_usize;
        let mut last_space: Option<usize> = None;
        for c in self.line_text(line as u64).chars() {
            let next = self.advance(column, c);
            if c == ' ' || c == '\t' {
                last_space = Some(next);
            }
            if next.saturating_sub(row_start) > width {
                if let Some(space) = last_space
                    && space > row_start
                {
                    starts.push(space);
                    row_start = space;
                } else {
                    starts.push(column);
                    row_start = column;
                }
                last_space = None;
            }
            column = next;
        }
        starts
    }

    /// Riga (0-based) e colonna UTF-16 del cursore, per LSP.
    pub fn lsp_position(&self) -> (u64, u64) {
        let head = self.selection.head.0 as usize;
        let line = self.line_of(head);
        let start = self.line_starts[line];
        let column = self.text[start..head].encode_utf16().count();
        (line as u64, column as u64)
    }

    /// Riga (0-based) e colonna in caratteri Unicode del cursore, per SyncTeX.
    pub fn source_position(&self) -> (u64, u64) {
        let head = self.selection.head.0 as usize;
        let line = self.line_of(head);
        let start = self.line_starts[line];
        let column = self.text[start..head].chars().count();
        (line as u64, column as u64)
    }

    /// Riga (0-based) e colonna di visualizzazione del cursore.
    pub fn cursor_position(&self) -> (u64, u64) {
        let head = self.selection.head.0 as usize;
        let line = self.line_of(head);
        (line as u64, self.display_column(line, head) as u64)
    }

    /// Prima riga visibile (0-based).
    pub fn top_line(&self) -> u64 {
        self.top_line as u64
    }

    /// Prima colonna visibile (scroll orizzontale).
    pub fn left_column(&self) -> u64 {
        self.left_column as u64
    }

    pub fn metrics(&self) -> &Metrics {
        &self.metrics
    }

    pub fn set_metrics(&mut self, metrics: Metrics) {
        self.metrics = metrics;
    }

    /// `(righe, colonne)` interamente visibili.
    pub fn viewport(&self) -> (usize, usize) {
        self.viewport.get()
    }

    /// Il widget la chiama in `draw`; i test la impostano a mano.
    pub fn set_viewport(&self, rows: usize, columns: usize) {
        self.viewport.set((rows.max(1), columns.max(1)));
        if self.word_wrap {
            self.set_wrap_width(columns.max(1));
        }
    }

    /// Attiva/disattiva il word wrap. Non cambia gli offset dei byte.
    pub fn set_word_wrap(&mut self, enabled: bool) {
        if self.word_wrap == enabled {
            return;
        }
        self.word_wrap = enabled;
        self.wrap_dirty.set(true);
        if !enabled {
            self.wrap_width.set(0);
        } else {
            self.set_wrap_width(self.viewport.get().1.max(1));
        }
    }

    pub fn word_wrap(&self) -> bool {
        self.word_wrap
    }

    /// Larghezza di wrap in colonne di visualizzazione; `0` se disattivato.
    pub fn wrap_width(&self) -> usize {
        self.wrap_width.get()
    }

    pub fn set_wrap_width(&self, columns: usize) {
        let columns = columns.max(1);
        if self.wrap_width.get() == columns {
            return;
        }
        self.wrap_width.set(columns);
        self.wrap_dirty.set(true);
    }

    // ----- comandi ---------------------------------------------------------

    /// Applica un messaggio. Restituisce `true` se lo stato è cambiato.
    pub fn handle(&mut self, message: Message) -> bool {
        match message {
            Message::Click {
                line,
                column,
                extend,
            } => {
                let at = self.byte_at_column(self.clamp_line(line), column as usize);
                self.goal_column = None;
                self.move_head(at, extend);
                self.ensure_cursor_visible();
                true
            }
            Message::Drag { line, column } => {
                let at = self.byte_at_column(self.clamp_line(line), column as usize);
                self.goal_column = None;
                self.move_head(at, true);
                self.ensure_cursor_visible();
                true
            }
            Message::Scroll { lines } => self.scroll(lines),
            Message::Key(input) => {
                if !self.keyboard_enabled {
                    return false;
                }
                let changed = self.key(input);
                self.ensure_cursor_visible();
                changed
            }
        }
    }

    /// Imposta la selezione (gli estremi vengono riportati su confini validi).
    pub fn set_selection(&mut self, selection: Selection) {
        self.selection = Selection {
            anchor: ByteOffset(self.clamp_offset(selection.anchor.0 as usize) as u64),
            head: ByteOffset(self.clamp_offset(selection.head.0 as usize) as u64),
        };
        self.goal_column = None;
        self.ensure_cursor_visible();
    }

    /// Sostituisce la selezione con `text` (una transazione).
    pub fn insert(&mut self, text: &str) -> bool {
        let (start, end) = self.selected_range();
        self.replace(start, end, text)
    }

    pub fn undo(&mut self) -> bool {
        if !self.buffer.undo() {
            return false;
        }
        let pair = self.undo_selections.pop();
        if let Some(pair) = pair {
            self.redo_selections.push(pair);
        }
        self.after_history(pair.map(|(before, _)| before));
        true
    }

    pub fn redo(&mut self) -> bool {
        if !self.buffer.redo() {
            return false;
        }
        let pair = self.redo_selections.pop();
        if let Some(pair) = pair {
            self.undo_selections.push(pair);
        }
        self.after_history(pair.map(|(_, after)| after));
        true
    }

    fn after_history(&mut self, selection: Option<Selection>) {
        self.refresh();
        self.revision += 1;
        self.goal_column = None;
        let selection = selection.unwrap_or_else(|| Selection::caret(self.selection.head));
        self.set_selection(selection);
    }

    fn key(&mut self, input: KeyInput) -> bool {
        let KeyInput { key, shift, ctrl } = input;
        if self.read_only {
            match &key {
                Key::Text(text) if ctrl && text.eq_ignore_ascii_case("a") => {}
                Key::Text(_) | Key::Enter | Key::Tab | Key::Backspace | Key::Delete => {
                    return false;
                }
                _ => {}
            }
        }
        match key {
            Key::Text(text) if ctrl => match text.to_lowercase().as_str() {
                "z" if shift => self.redo(),
                "z" => self.undo(),
                "y" => self.redo(),
                "a" => {
                    self.selection = Selection {
                        anchor: ByteOffset(0),
                        head: ByteOffset(self.text.len() as u64),
                    };
                    true
                }
                _ => false,
            },
            Key::Text(text) => {
                let text: String = text.chars().filter(|c| !c.is_control()).collect();
                if text.is_empty() {
                    return false;
                }
                if self.auto_close && text.chars().count() == 1 {
                    let open = text.chars().next().unwrap_or_default();
                    if matches!(open, ')' | ']' | '}') {
                        let head = self.selection.head.0 as usize;
                        if self.text[head..].starts_with(open) {
                            let next = head + open.len_utf8();
                            self.set_selection(Selection::caret(ByteOffset(next as u64)));
                            return true;
                        }
                    }
                    if let Some(close) = closing_for(open) {
                        let (start, end) = self.selected_range();
                        if start != end {
                            let selected = self.text[start..end].to_string();
                            return self.replace(start, end, &format!("{open}{selected}{close}"));
                        }
                        let head = self.selection.head.0 as usize;
                        if self.text[head..].starts_with(close) {
                            let next = head + close.len();
                            self.set_selection(Selection::caret(ByteOffset(next as u64)));
                            return true;
                        }
                        let previous = self.text[..head].chars().next_back();
                        let quote = matches!(open, '"' | '\'' | '`');
                        if quote && previous.is_some_and(char::is_alphanumeric) {
                            return self.insert(&text);
                        }
                        if self.insert(&format!("{open}{close}")) {
                            let caret = self.selection.head.0 as usize - close.len();
                            self.set_selection(Selection::caret(ByteOffset(caret as u64)));
                            return true;
                        }
                        return false;
                    }
                }
                self.insert(&text)
            }
            Key::Enter => {
                let eol = self.line_ending();
                if self.auto_indent {
                    let head = self.selection.head.0 as usize;
                    let line = self.line_of(head);
                    let start = self.line_starts[line];
                    let indent: String = self.text[start..head]
                        .chars()
                        .take_while(|c| *c == ' ' || *c == '\t')
                        .collect();
                    self.insert(&format!("{eol}{indent}"))
                } else {
                    self.insert(eol)
                }
            }
            Key::Tab => {
                if self.use_tabs {
                    self.insert("\t")
                } else {
                    self.insert(&" ".repeat(self.metrics.tab_width.max(1)))
                }
            }
            Key::Backspace => {
                let (start, end) = self.selected_range();
                if start != end {
                    self.replace(start, end, "")
                } else if start > 0 {
                    self.replace(self.prev_boundary(start), start, "")
                } else {
                    false
                }
            }
            Key::Delete => {
                let (start, end) = self.selected_range();
                if start != end {
                    self.replace(start, end, "")
                } else if start < self.text.len() {
                    self.replace(start, self.next_boundary(start), "")
                } else {
                    false
                }
            }
            Key::Left => {
                self.goal_column = None;
                let (start, _) = self.selected_range();
                let at = if !shift && !self.selection.is_empty() {
                    start
                } else {
                    self.prev_boundary(self.selection.head.0 as usize)
                };
                self.move_head(at, shift)
            }
            Key::Right => {
                self.goal_column = None;
                let (_, end) = self.selected_range();
                let at = if !shift && !self.selection.is_empty() {
                    end
                } else {
                    self.next_boundary(self.selection.head.0 as usize)
                };
                self.move_head(at, shift)
            }
            Key::Up => self.move_vertical(-1, shift),
            Key::Down => self.move_vertical(1, shift),
            Key::PageUp => {
                let page = self.page();
                self.top_line = self.top_line.saturating_sub(page);
                self.move_vertical(-(page as isize), shift)
            }
            Key::PageDown => {
                let page = self.page();
                self.top_line = (self.top_line + page).min(self.max_top_line());
                self.move_vertical(page as isize, shift)
            }
            Key::Home => {
                self.goal_column = None;
                let at = if ctrl {
                    0
                } else {
                    self.line_starts[self.line_of(self.selection.head.0 as usize)]
                };
                self.move_head(at, shift)
            }
            Key::End => {
                self.goal_column = None;
                let at = if ctrl {
                    self.clamp_offset(self.text.len())
                } else {
                    self.line_end(self.line_of(self.selection.head.0 as usize))
                };
                self.move_head(at, shift)
            }
        }
    }

    fn page(&self) -> usize {
        self.viewport.get().0.saturating_sub(1).max(1)
    }

    fn move_head(&mut self, at: usize, extend: bool) -> bool {
        let before = self.selection;
        self.selection.head = ByteOffset(at as u64);
        if !extend {
            self.selection.anchor = self.selection.head;
        }
        self.selection != before
    }

    fn move_vertical(&mut self, delta: isize, extend: bool) -> bool {
        let head = self.selection.head.0 as usize;
        let line = self.line_of(head);
        if self.word_wrap {
            let row_in_line = self.visual_row_within_line(line, head);
            let row_column = self
                .display_column(line, head)
                .saturating_sub(self.visual_row_start(line as u64, row_in_line) as usize);
            let goal = self.goal_column.unwrap_or(row_column);
            self.goal_column = Some(goal);
            let current = self.visual_row_for_line(line as u64) + row_in_line;
            let total = self.visual_line_count().saturating_sub(1);
            let target_visual = current.saturating_add_signed(delta as i64).min(total);
            let (target_line, target_row) = self.line_at_visual_row(target_visual);
            let at = if target_line == line as u64 && target_row == row_in_line {
                head
            } else {
                self.byte_at_visual_row_column(target_line as usize, target_row, goal)
            };
            return self.move_head(at, extend);
        }
        let goal = match self.goal_column {
            Some(goal) => goal,
            None => self.display_column(line, head),
        };
        self.goal_column = Some(goal);
        let target = line
            .saturating_add_signed(delta)
            .min(self.line_starts.len() - 1);
        let at = if target == line {
            head
        } else {
            self.byte_at_column(target, goal)
        };
        self.move_head(at, extend)
    }

    fn scroll(&mut self, lines: f32) -> bool {
        let lines = lines + self.wheel_rest;
        let step = lines.trunc();
        self.wheel_rest = lines - step;
        let before = self.top_line;
        self.top_line = if step < 0.0 {
            self.top_line.saturating_sub((-step) as usize)
        } else {
            self.top_line.saturating_add(step as usize)
        }
        .min(self.max_top_line());
        self.top_line != before
    }

    fn max_top_line(&self) -> usize {
        let rows = self.viewport.get().0;
        let total = if self.word_wrap {
            self.visual_line_count()
        } else {
            self.line_count()
        };
        total.saturating_sub(rows as u64) as usize
    }

    /// Porta il cursore dentro il viewport (verticale e orizzontale).
    pub fn ensure_cursor_visible(&mut self) {
        let (rows, columns) = self.viewport.get();
        let head = self.selection.head.0 as usize;
        let line = self.line_of(head);
        let visual = if self.word_wrap {
            self.visual_row_for_line(line as u64) + self.visual_row_within_line(line, head)
        } else {
            line as u64
        };
        if visual < self.top_line as u64 {
            self.top_line = visual as usize;
        } else if visual >= self.top_line as u64 + rows as u64 {
            self.top_line = (visual + 1).saturating_sub(rows as u64) as usize;
        }
        if self.typewriter_mode {
            let centered = visual.saturating_sub(rows as u64 / 2);
            self.top_line = centered.min(self.max_top_line() as u64) as usize;
        }
        let column = self.display_column(line, head);
        if column < self.left_column {
            self.left_column = column;
        } else if column >= self.left_column + columns {
            self.left_column = column + 1 - columns;
        }
    }

    /// Una transazione `oxi-text`; il cursore va dopo il testo inserito.
    fn replace(&mut self, start: usize, end: usize, text: &str) -> bool {
        if start == end && text.is_empty() {
            return false;
        }
        let before = self.selection;
        let edit = Edit::replace(ByteOffset(start as u64), ByteOffset(end as u64), text);
        if self.buffer.apply(vec![edit]).is_err() {
            return false;
        }
        self.refresh();
        self.revision += 1;
        self.goal_column = None;
        self.selection = Selection::caret(ByteOffset((start + text.len()) as u64));
        self.undo_selections.push((before, self.selection));
        if self.undo_selections.len() > MAX_HISTORY {
            self.undo_selections.remove(0);
        }
        self.redo_selections.clear();
        true
    }

    // ----- geometria del testo --------------------------------------------

    fn refresh(&mut self) {
        #[cfg(feature = "highlight")]
        self.highlighter.borrow_mut().invalidate();
        self.text = self.buffer.text();
        self.line_starts.clear();
        self.line_starts.push(0);
        self.line_starts.extend(
            self.text
                .bytes()
                .enumerate()
                .filter(|&(_, byte)| byte == b'\n')
                .map(|(index, _)| index + 1),
        );
        self.wrap_dirty.set(true);
    }

    fn selected_range(&self) -> (usize, usize) {
        (
            self.selection.start().0 as usize,
            self.selection.end().0 as usize,
        )
    }

    fn clamp_line(&self, line: u64) -> usize {
        (line as usize).min(self.line_starts.len() - 1)
    }

    fn line_of(&self, byte: usize) -> usize {
        match self.line_starts.binary_search(&byte) {
            Ok(line) => line,
            Err(line) => line - 1,
        }
    }

    /// Fine del contenuto della riga (esclude `\n` e un `\r` che lo precede).
    fn line_end(&self, line: usize) -> usize {
        let Some(&next) = self.line_starts.get(line + 1) else {
            return self.text.len();
        };
        let mut end = next - 1;
        if end > self.line_starts[line] && self.text.as_bytes()[end - 1] == b'\r' {
            end -= 1;
        }
        end
    }

    /// Terminatore per Invio: quello della prima riga (default `\n`).
    fn line_ending(&self) -> &'static str {
        match self.text.find('\n') {
            Some(index) if index > 0 && self.text.as_bytes()[index - 1] == b'\r' => "\r\n",
            _ => "\n",
        }
    }

    /// Riporta `byte` su un confine di carattere, fuori da una coppia CRLF.
    fn clamp_offset(&self, byte: usize) -> usize {
        let mut byte = byte.min(self.text.len());
        while !self.text.is_char_boundary(byte) {
            byte -= 1;
        }
        let bytes = self.text.as_bytes();
        if byte > 0 && byte < bytes.len() && bytes[byte - 1] == b'\r' && bytes[byte] == b'\n' {
            byte -= 1;
        }
        byte
    }

    fn prev_boundary(&self, byte: usize) -> usize {
        if byte == 0 {
            return 0;
        }
        if self.text[..byte].ends_with("\r\n") {
            return byte - 2;
        }
        self.text[..byte]
            .char_indices()
            .next_back()
            .map_or(0, |(index, _)| index)
    }

    fn next_boundary(&self, byte: usize) -> usize {
        let rest = &self.text[byte..];
        if rest.starts_with("\r\n") {
            return byte + 2;
        }
        rest.chars().next().map_or(byte, |c| byte + c.len_utf8())
    }

    fn advance(&self, column: usize, c: char) -> usize {
        if c == '\t' {
            let tab = self.metrics.tab_width.max(1);
            (column / tab + 1) * tab
        } else {
            column + 1
        }
    }

    /// Colonna di visualizzazione (tab espansi) di `byte` nella riga `line`.
    fn display_column(&self, line: usize, byte: usize) -> usize {
        let start = self.line_starts[line];
        let byte = byte.clamp(start, self.line_end(line));
        self.text[start..byte]
            .chars()
            .fold(0, |column, c| self.advance(column, c))
    }

    /// Byte più vicino alla colonna `column` dentro una riga visuale.
    fn byte_at_visual_row_column(&self, line: usize, row: u64, column: usize) -> usize {
        let target = self.visual_row_start(line as u64, row) as usize + column;
        self.byte_at_column(line, target)
    }

    /// Byte più vicino alla colonna di visualizzazione `target`.
    fn byte_at_column(&self, line: usize, target: usize) -> usize {
        let start = self.line_starts[line];
        let end = self.line_end(line);
        let mut column = 0;
        for (index, c) in self.text[start..end].char_indices() {
            let next = self.advance(column, c);
            if target < next {
                return if (target - column) * 2 < next - column {
                    start + index
                } else {
                    start + index + c.len_utf8()
                };
            }
            column = next;
        }
        end
    }

    // ----- supporto al rendering (puro, testabile) -------------------------

    /// Larghezza del gutter dei numeri di riga (0 se nascosto).
    pub fn gutter_width(&self) -> f32 {
        if !self.show_line_numbers {
            return 0.0;
        }
        self.gutter_digits() as f32 * self.metrics.char_width + 2.0 * self.metrics.padding
    }

    /// Cifre del numero di riga più grande (minimo 3).
    pub fn gutter_digits(&self) -> usize {
        self.line_starts.len().to_string().len().max(3)
    }

    /// Ascissa della colonna `left_column()`.
    pub fn text_origin_x(&self) -> f32 {
        self.gutter_width() + self.metrics.padding
    }

    /// Riga e colonna assolute sotto il punto `(x, y)` relativo al widget.
    pub fn cell_at(&self, x: f32, y: f32) -> (u64, u64) {
        let visual = (self.top_line as f32 + (y / self.metrics.row_height).floor()).max(0.0) as u64;
        let line = if self.word_wrap {
            self.line_at_visual_row(visual).0
        } else {
            visual
        };
        let column = ((x - self.text_origin_x()) / self.metrics.char_width)
            .round()
            .max(0.0);
        (line, self.left_column as u64 + column as u64)
    }

    /// Testo visibile della riga dalla colonna `left` per `columns` celle:
    /// tab espansi in spazi, caratteri di controllo come `U+FFFD`.
    pub fn visible_segment(&self, line: u64, left: usize, columns: usize) -> String {
        self.visible_segment_abs(line, left, left.saturating_add(columns))
    }

    /// Segmento visibile di una singola riga visuale in modalità wrap.
    pub fn visible_segment_for_row(
        &self,
        line: u64,
        row: u64,
        left: usize,
        columns: usize,
    ) -> String {
        let row_start = self.visual_row_start(line, row) as usize;
        let row_end = self.visual_row_content_end(line, row) as usize;
        let start = left.max(row_start);
        let end = left.saturating_add(columns).min(row_end);
        self.visible_segment_abs(line, start, end)
    }

    fn visible_segment_abs(&self, line: u64, left: usize, right: usize) -> String {
        if right <= left {
            return String::new();
        }
        let mut out = String::new();
        let mut column = 0;
        for c in self.line_text(line).chars() {
            let next = self.advance(column, c);
            if next > left {
                if c == '\t' {
                    let start = column.max(left);
                    let end = next.min(right);
                    if self.show_whitespace && column >= left {
                        out.push('→');
                        out.extend(std::iter::repeat_n(' ', end - start - 1));
                    } else {
                        out.extend(std::iter::repeat_n(' ', end - start));
                    }
                } else if c == ' ' && self.show_whitespace {
                    out.push('·');
                } else if c.is_control() {
                    out.push('\u{FFFD}');
                } else {
                    out.push(c);
                }
            }
            column = next;
            if column >= right {
                break;
            }
        }
        out
    }

    /// Colonna di fine del contenuto della riga (senza terminatore).
    pub fn line_content_columns(&self, line: u64) -> u64 {
        let line = self.clamp_line(line);
        self.display_column(line, self.line_end(line)) as u64
    }

    /// Tratti visibili della riga con la classe di sintassi, tab espansi.
    ///
    /// Restituisce segmenti contigui e omogenei: il widget fa una sola
    /// `fill_text` per colore invece di una per carattere.
    #[cfg(feature = "highlight")]
    pub fn styled_runs(
        &self,
        line: u64,
        left: usize,
        columns: usize,
        spans: &[HighlightSpan],
    ) -> Vec<StyledRun> {
        self.styled_runs_abs(line, left, left.saturating_add(columns), spans)
    }

    /// Tratti visibili di una singola riga visuale in modalità wrap.
    pub fn styled_runs_for_row(
        &self,
        line: u64,
        row: u64,
        left: usize,
        columns: usize,
        spans: &[HighlightSpan],
    ) -> Vec<StyledRun> {
        let row_start = self.visual_row_start(line, row) as usize;
        let row_end = self.visual_row_content_end(line, row) as usize;
        let left = left.max(row_start);
        let right = left.saturating_add(columns).min(row_end);
        self.styled_runs_abs(line, left, right, spans)
    }

    fn styled_runs_abs(
        &self,
        line: u64,
        left: usize,
        right: usize,
        spans: &[HighlightSpan],
    ) -> Vec<StyledRun> {
        let mut pieces: Vec<(usize, HighlightClass, String)> = Vec::new();
        let mut column = 0usize;
        let mut span_index = 0usize;
        for (index, c) in self.line_text(line).char_indices() {
            let next = self.advance(column, c);
            if next > left && column < right {
                while span_index < spans.len() && spans[span_index].end <= index {
                    span_index += 1;
                }
                let class = spans
                    .get(span_index)
                    .filter(|span| span.start <= index && index < span.end)
                    .map_or(HighlightClass::Default, |span| span.class);
                let start = column.max(left);
                let end = next.min(right);
                let text = if c == '\t' {
                    if self.show_whitespace && column >= left {
                        let mut marker = String::from("→");
                        marker.push_str(&" ".repeat(end - start - 1));
                        marker
                    } else {
                        " ".repeat(end - start)
                    }
                } else if c == ' ' && self.show_whitespace {
                    "·".to_string()
                } else if c.is_control() {
                    "\u{FFFD}".to_string()
                } else {
                    c.to_string()
                };
                pieces.push((start, class, text));
            }
            column = next;
            if column >= right {
                break;
            }
        }

        let mut runs: Vec<StyledRun> = Vec::new();
        for (start, class, text) in pieces {
            if let Some(last) = runs.last_mut()
                && last.class == class
                && last.column + last.text.chars().count() as u64 == start as u64
            {
                last.text.push_str(&text);
            } else {
                runs.push(StyledRun {
                    column: start as u64,
                    text,
                    class,
                });
            }
        }
        runs
    }

    #[cfg(test)]
    pub(crate) fn line_starts_for_tests(&self) -> Vec<usize> {
        self.line_starts.clone()
    }

    /// Colonne `[inizio, fine)` della selezione sulla riga `line`; la fine
    /// include una cella in più se la selezione copre il terminatore.
    pub fn selection_columns(&self, line: u64) -> Option<(u64, u64)> {
        if self.selection.is_empty() {
            return None;
        }
        let line = self.clamp_line(line);
        let (start, end) = self.selected_range();
        let line_start = self.line_starts[line];
        let content_end = self.line_end(line);
        let next = self
            .line_starts
            .get(line + 1)
            .copied()
            .unwrap_or(self.text.len());
        if start >= next.max(content_end + 1) || end <= line_start {
            return None;
        }
        let first = if start <= line_start {
            0
        } else {
            self.display_column(line, start)
        };
        let last = if end > content_end {
            self.display_column(line, content_end) + 1
        } else {
            self.display_column(line, end)
        };
        (last > first).then_some((first as u64, last as u64))
    }

    /// Selezione limitata a una singola riga visuale in modalità wrap.
    pub fn selection_columns_for_row(&self, line: u64, row: u64) -> Option<(u64, u64)> {
        let (first, last) = self.selection_columns(line)?;
        let row_start = self.visual_row_start(line, row);
        let row_end = self.visual_row_content_end(line, row);
        let first = first.max(row_start);
        let last = last.min(row_end);
        (last > first).then_some((first, last))
    }
}
