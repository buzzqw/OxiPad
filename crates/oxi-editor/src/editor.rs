//! Logica dell'editor: buffer, cursore, selezione, scroll, undo/redo.
//!
//! Questo modulo non dipende da iced: tutto ciò che fa il widget passa da
//! [`Editor::handle`] con un [`Message`] costruibile a mano, quindi i test
//! girano senza GPU né finestra.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;
use std::sync::Arc;

use oxi_text::{BufferError, ByteOffset, Edit, TextBuffer};

use crate::cells::{self, cells};
use crate::highlight::{HighlightClass, HighlightMode, HighlightSpan, Highlighter, StyledRun};
use crate::line_index::LineIndex;
use crate::wrap_index::WrapIndex;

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

/// Insieme delle selezioni dell'editor: una primaria e zero o più extra.
///
/// Serve come istantanea per l'undo: una transazione ripristina testo e
/// cursori (multi-cursore compreso) in un solo passo.
#[derive(Debug, Clone, PartialEq, Eq)]
struct SelectionSet {
    primary: Selection,
    extras: Vec<Selection>,
}

/// Tipo di modifica git per una riga (indice 0-based).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitMarkKind {
    Added,
    Modified,
    Deleted,
}

/// Righe modificate rispetto a HEAD, come le calcola `git diff --unified=0`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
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

/// Modalità Vim (vedi blocco vim in fondo a `impl Editor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VimMode {
    Normal,
    Insert,
    Visual,
}

/// Tasto già interpretato (indipendente da iced).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    /// Testo stampabile; con `ctrl` è una scorciatoia (`z`, `y`, `a`).
    Text(String),
    /// Tasto Esc (consumato dal motore Vim in mode non-Insert;
    /// fuori Vim il widget non lo cattura e arriva alla shell).
    Escape,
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
    /// Tasto Insert: alterna la modalità insert/overwrite.
    Insert,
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

/// Severità di una diagnostica inline (squiggle nel canvas).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DiagKind {
    Error,
    Warning,
    Info,
    /// Errore ortografico (ondulata rossa piena).
    Spell,
    /// Suggerimento LanguageTool (ondulata ambra, come upstream).
    Grammar,
}

/// Intervallo inline evidenziato (riferimenti non definiti, duplicati,
/// errori ortografici): offset byte nel buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Diagnostic {
    pub start: u64,
    pub end: u64,
    pub kind: DiagKind,
}

/// Trova la coppia corrispondente a un offset: parentesi/graffe/quadre
/// bilanciate (ignorando escapati e commenti `%`) oppure token
/// `\begin{name}`/`\end{name}` corrispondente. Restituisce gli
/// intervalli byte dei due lati (origine esclusa se non trovata).
#[must_use]
pub fn find_matching_pair(text: &str, at: usize) -> Option<[(usize, usize); 2]> {
    let bytes = text.as_bytes();
    // Ambienti: token \begin{...} / \end{...} che contiene `at`.
    if let Some(pair) = matching_environment(text, at) {
        return Some(pair);
    }
    let probe = |pos: usize| -> Option<(usize, bool)> {
        // (offset, è_apertura)
        let ch = *bytes.get(pos)?;
        match ch {
            b'{' | b'[' | b'(' => Some((pos, true)),
            b'}' | b']' | b')' => Some((pos, false)),
            _ => None,
        }
    };
    let (anchor, opening) = if let Some(found) = probe(at) {
        found
    } else if at > 0 {
        probe(at - 1)?
    } else {
        return None;
    };
    let open_ch = bytes[anchor];
    let (want_open, want_close): (u8, u8) = match open_ch {
        b'{' | b'}' => (b'{', b'}'),
        b'[' | b']' => (b'[', b']'),
        _ => (b'(', b')'),
    };
    let is_open_char = |ch: u8| ch == want_open;
    let is_close_char = |ch: u8| ch == want_close;
    if opening {
        let mut depth = 1i32;
        let mut i = anchor + 1;
        let mut in_comment = false;
        while i < bytes.len() {
            let ch = bytes[i];
            if in_comment {
                if ch == b'\n' {
                    in_comment = false;
                }
                i += 1;
                continue;
            }
            if ch == b'\\' {
                i += 2;
                continue;
            }
            if ch == b'%' {
                in_comment = true;
                i += 1;
                continue;
            }
            if is_open_char(ch) {
                depth += 1;
            } else if is_close_char(ch) {
                depth -= 1;
                if depth == 0 {
                    return Some([(anchor, anchor + 1), (i, i + 1)]);
                }
            }
            i += 1;
        }
        None
    } else {
        let mut depth = 1i32;
        let mut i = anchor;
        let mut in_comment = false;
        while i > 0 {
            i -= 1;
            let ch = bytes[i];
            if in_comment {
                if ch == b'\n' {
                    in_comment = false;
                }
                continue;
            }
            if ch == b'\n' {
                // Potenziale inizio commento a ritroso: controlla se la
                // riga prima di `i` ha un `%` non escapato prima di anchor.
                in_comment = false;
                continue;
            }
            if is_close_char(ch) && !(i + 1 < bytes.len() && bytes[i + 1] == b'\\') {
                // Chiusura preceduta da backslash = escapata: saltala.
                let mut backslashes = 0usize;
                let mut j = i;
                while j > 0 && bytes[j - 1] == b'\\' {
                    backslashes += 1;
                    j -= 1;
                }
                if backslashes.is_multiple_of(2) {
                    depth += 1;
                    continue;
                }
                continue;
            }
            if is_open_char(ch) {
                let mut backslashes = 0usize;
                let mut j = i;
                while j > 0 && bytes[j - 1] == b'\\' {
                    backslashes += 1;
                    j -= 1;
                }
                if !backslashes.is_multiple_of(2) {
                    continue;
                }
                depth -= 1;
                if depth == 0 {
                    return Some([(i, i + 1), (anchor, anchor + 1)]);
                }
            }
        }
        None
    }
}

/// Coppia `\\begin{name}`/`\\end{name}` che contiene `at` (TeXstudio
/// evidenzia entrambe). Si parte dal cursore: se non è dentro un token
/// d'ambiente si esce subito, altrimenti si scorre solo fino alla coppia.
/// Prima si tokenizzava l'intero documento (3 MB, una `String` per nome)
/// a ogni tasto vicino a una graffa.
fn matching_environment(text: &str, at: usize) -> Option<[(usize, usize); 2]> {
    let at = at.min(text.len());
    let line_start = text[..floor_char(text, at)]
        .rfind('\n')
        .map_or(0, |nl| nl + 1);
    // Token che contiene `at`: comincia sulla riga del cursore, prima di lui.
    let mut anchor = None;
    let mut search = line_start;
    while let Some(rel) = text[search..at].find('\\') {
        let start = search + rel;
        if let Some((stop, name, begin)) = environment_token(text, start)
            && at <= stop
        {
            anchor = Some((start, stop, name, begin));
            break;
        }
        search = start + 1;
    }
    let (anchor_start, anchor_stop, anchor_name, anchor_begin) = anchor?;
    let mut depth = 1i32;
    if anchor_begin {
        let mut search = anchor_stop;
        while let Some(rel) = text[search..].find('\\') {
            let start = search + rel;
            match environment_token(text, start) {
                Some((stop, name, begin)) => {
                    if name == anchor_name {
                        depth += if begin { 1 } else { -1 };
                        if depth == 0 {
                            return Some([(anchor_start, anchor_stop), (start, stop)]);
                        }
                    }
                    search = stop;
                }
                None => search = start + 1,
            }
        }
    } else {
        let mut end = anchor_start;
        while let Some(start) = text[..end].rfind('\\') {
            if let Some((stop, name, begin)) = environment_token(text, start)
                && name == anchor_name
            {
                depth += if begin { -1 } else { 1 };
                if depth == 0 {
                    return Some([(start, stop), (anchor_start, anchor_stop)]);
                }
            }
            end = start;
        }
    }
    None
}

fn floor_char(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// `\\begin{name}` o `\\end{name}` che comincia a `start`: (fine, nome, è begin).
fn environment_token(text: &str, start: usize) -> Option<(usize, &str, bool)> {
    let rest = &text[start..];
    let (begin, name_start) = if rest.starts_with("\\begin{") {
        (true, start + 7)
    } else if rest.starts_with("\\end{") {
        (false, start + 5)
    } else {
        return None;
    };
    let close = text[name_start..].find('}')?;
    let name = &text[name_start..name_start + close];
    (!name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '*' || c == '@'))
    .then_some((name_start + close + 1, name, begin))
}

/// Versione precedente (tokenizza tutto il testo): riferimento dei test.
#[cfg(test)]
fn matching_environment_full(text: &str, at: usize) -> Option<[(usize, usize); 2]> {
    #[derive(Clone)]
    struct Token {
        start: usize,
        stop: usize,
        name: String,
        begin: bool,
    }
    let bytes = text.as_bytes();
    let mut tokens: Vec<Token> = Vec::new();
    let mut i = 0usize;
    while i + 1 < bytes.len() {
        if bytes[i] == b'\\'
            && (text[i..].starts_with("\\begin{") || text[i..].starts_with("\\end{"))
        {
            let begin = text[i..].starts_with("\\begin{");
            let name_start = i + if begin { 7 } else { 5 };
            if let Some(close) = text[name_start..].find('}') {
                let name = &text[name_start..name_start + close];
                if !name.is_empty()
                    && name
                        .chars()
                        .all(|c| c.is_alphanumeric() || c == '*' || c == '@')
                {
                    tokens.push(Token {
                        start: i,
                        stop: name_start + close + 1,
                        name: name.to_string(),
                        begin,
                    });
                    i = name_start + close + 1;
                    continue;
                }
            }
        }
        i += 1;
    }
    let anchor = tokens.iter().position(|t| at > t.start && at <= t.stop)?;
    let anchor_token = &tokens[anchor];
    if anchor_token.begin {
        let mut depth = 1i32;
        for token in &tokens[anchor + 1..] {
            if token.name == anchor_token.name {
                if token.begin {
                    depth += 1;
                } else {
                    depth -= 1;
                    if depth == 0 {
                        return Some([
                            (anchor_token.start, anchor_token.stop),
                            (token.start, token.stop),
                        ]);
                    }
                }
            }
        }
    } else {
        let mut depth = 1i32;
        for token in tokens[..anchor].iter().rev() {
            if token.name == anchor_token.name {
                if token.begin {
                    depth -= 1;
                    if depth == 0 {
                        return Some([
                            (token.start, token.stop),
                            (anchor_token.start, anchor_token.stop),
                        ]);
                    }
                } else {
                    depth += 1;
                }
            }
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// Click sinistro: riga 0-based e colonna di visualizzazione assoluta
    /// (tab espansi). `extend` = Shift premuto (estende la selezione).
    Click {
        line: u64,
        column: u64,
        extend: bool,
    },
    /// Doppio click sinistro: seleziona la parola a riga/colonna
    /// (stessi campi di visualizzazione di [`Message::Click`]). Su un
    /// carattere non-parola ricade sul caret, come un click singolo.
    SelectWord { line: u64, column: u64 },
    /// Triplo click: seleziona la frase che contiene la cella
    /// (fino ai terminatori `.`/`!`/`?`, entro il paragrafo).
    SelectSentence { line: u64, column: u64 },
    /// Quadruplo click: seleziona il paragrafo (blocco separato da
    /// righe vuote) che contiene la cella.
    SelectParagraph { line: u64, column: u64 },
    /// Trascinamento col tasto premuto: sposta solo `head`.
    Drag { line: u64, column: u64 },
    /// Alt+clic: inizio di una selezione rettangolare (con Shift, parte
    /// dal cursore).
    RectStart {
        line: u64,
        column: u64,
        extend: bool,
    },
    /// Alt+trascina: l'altro angolo del rettangolo.
    RectDrag { line: u64, column: u64 },
    /// Alt+Shift+freccia: estende il rettangolo di una riga o colonna.
    RectKey(Key),
    /// Rotella, in righe (positivo = verso il basso).
    Scroll { lines: f32 },
    /// Tasto centrale: il cursore va nel punto; il desktop vi incolla la
    /// selezione primaria (X11), come QScintilla.
    MiddleClick { line: u64, column: u64 },
    /// Rilascio del tasto sinistro dopo una selezione col mouse: il
    /// desktop la copia nella selezione primaria.
    MouseUp,
    /// Trascinamento del testo selezionato rilasciato in `line`/`column`:
    /// lo sposta (con Ctrl lo copia).
    DropText { line: u64, column: u64, copy: bool },
    /// Zoom carattere (Ctrl+rotella): delta in punti font, segno =
    /// direzione (positivo ingrandisce). Il desktop lo instrada sulla
    /// sua logica globale/per-pannello; in standalone lo applica
    /// direttamente alle metriche.
    Zoom(i32),
    /// Clic sul margine di piegatura della riga `line` (0-based): piega o
    /// espande la regione che vi inizia.
    ToggleFold { line: u64 },
    /// Tasto premuto con il widget a fuoco.
    Key(KeyInput),
    /// Click destro: posizione rispetto ai bounds del widget.
    ContextMenu { x: f32, y: f32 },
    /// Puntatore fermo su una cella (riga/colonna di visualizzazione):
    /// il desktop lo usa per i tooltip dei comandi LaTeX.
    Hover { line: u64, column: u64 },
    /// Trascinamento della barra verticale: prima riga visibile.
    ScrollToRow(u64),
    /// Trascinamento della barra orizzontale: prima colonna visibile.
    ScrollToColumn(u64),
    /// Clic nel gutter fuori dal margine di piegatura: attiva/disattiva il
    /// breakpoint alla riga `line` (0-based). Gestito dal desktop.
    ToggleBreakpoint { line: u64 },
}

/// Metriche di resa a griglia monospace, in pixel.
#[derive(Debug, Clone, PartialEq)]
pub struct Metrics {
    /// Famiglia di font richiesta (`editor/font_family` nell'upstream);
    /// `None` = monospace di sistema.
    pub font_family: Option<String>,
    pub font_size: f32,
    /// Altezza fissa di una riga, in pixel.
    pub row_height: f32,
    /// Larghezza di una cella (font monospace).
    pub char_width: f32,
    /// Margine orizzontale del gutter e del testo.
    pub padding: f32,
    /// Colonne per tab (2.3.0: `editor/tab_width`, default 4).
    pub tab_width: usize,
}

impl Metrics {
    /// Corpo del testo in pixel: `font_size` è in punti (96 dpi).
    #[must_use]
    pub fn pixel_size(&self) -> f32 {
        self.font_size * 4.0 / 3.0
    }

    /// Imposta il corpo in punti e le misure che ne derivano.
    pub fn set_point_size(&mut self, points: f32) {
        self.font_size = points;
        let px = self.pixel_size();
        self.row_height = (px * 1.3).floor().max(12.0);
        self.char_width = px * 0.6;
    }
}

impl Default for Metrics {
    fn default() -> Self {
        Self {
            font_family: None,
            font_size: 10.5,
            row_height: 18.0,
            // DejaVu Sans Mono / Fira Mono: avanzamento ~0,6 em.
            char_width: 14.0 * 0.6,
            padding: 8.0,
            tab_width: 4,
        }
    }
}

/// Righe logiche la cui cache di wrap va ricalcolata (coordinate
/// correnti, estremi inclusi). `All` = ricarica/completa, cambio
/// larghezza, undo/redo; `Lines` = solo le righe toccate dagli edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WrapDirty {
    Clean,
    Lines(usize, usize),
    All,
}

/// Geometria delle righe visuali di una riga logica, calcolata in un solo
/// passaggio: colonne di inizio, offset byte di ogni riga e fine contenuto
/// (senza spazi finali). Evita che il rendering con wrap ripercorra la riga
/// dall'inizio per ogni riga visuale (O(righe_visive × lunghezza_riga)).
#[derive(Debug, Default)]
struct WrapLineCache {
    line: usize,
    revision: u64,
    wrap_width: usize,
    tab_width: usize,
    columns: Vec<usize>,
    bytes: Vec<usize>,
    content_ends: Vec<u64>,
    /// Colonna di fine riga completa (senza terminatore), tab inclusi.
    line_columns: usize,
}

/// Dimensione minima (byte) per usare la mappa come istantanea.
///
/// Sotto soglia l'istantanea resta una copia posseduta, come prima dello
/// snapshot mappato: se un altro processo tronca o riscrive sul posto il
/// file aperto, la vista non legge pagine sparite (SIGBUS) né byte
/// cambiati sotto un `&str` (UTF-8 non più garantito). Sopra soglia il
/// rischio è il limite noto di ogni viewer mmap (`oxi-editor-view`),
/// accettato per non copiare GB all'apertura.
pub const MAPPED_SNAPSHOT_MIN_BYTES: usize = 64 * 1024 * 1024;

/// Istantanea del testo dell'editor.
///
/// Finché il buffer è un singolo pezzo su file mappato e non è stato
/// modificato, l'istantanea è la mappa stessa: niente copia da 8 GB
/// (né heap equivalente) per aprire e scorrere un file enorme. Alla
/// prima modifica si materializza la forma posseduta (il buffer ha
/// già applicato l'edit: la copia è lo stato post-edit).
#[derive(Clone)]
enum TextSnapshot {
    Owned(std::sync::Arc<String>),
    Mapped(Arc<memmap2::Mmap>),
    /// Documento enorme in modifica: il testo è il piece table del buffer,
    /// letto pezzo per pezzo (niente copia intera alla prima modifica).
    Pieces,
}

// Copie intere del testo fatte da documenti a pezzi (vedi
// [`Editor::whole`]): i test controllano che digitare, muoversi e
// disegnare non ne facciano. Per thread: l'interfaccia lavora su un
// thread solo, e i test paralleli non si sommano a vicenda.
thread_local! {
    static MATERIALIZATIONS: Cell<usize> = const { Cell::new(0) };
}

/// Numero di copie intere del testo fatte finora (su questo thread) da
/// documenti a pezzi.
#[must_use]
pub fn materializations() -> usize {
    MATERIALIZATIONS.with(Cell::get)
}

/// Testo della mappa (validata UTF-8 all'apertura).
fn mapped_str(map: &memmap2::Mmap) -> &str {
    // SAFETY: mappa validata UTF-8 in `TextBuffer::from_path` e
    // immutabile (sola lettura): i byte non cambiano mai finché vive.
    #[allow(unsafe_code)]
    unsafe {
        std::str::from_utf8_unchecked(map)
    }
}

impl TextSnapshot {
    #[cfg(test)]
    fn is_mapped(&self) -> bool {
        matches!(self, Self::Mapped(_))
    }

    fn replace_range(&mut self, range: std::ops::Range<usize>, replacement: &str) {
        match self {
            Self::Owned(text) => std::sync::Arc::make_mut(text).replace_range(range, replacement),
            // Chi chiama deve materializzare prima (refresh_from_inner).
            Self::Mapped(_) | Self::Pieces => {
                debug_assert!(false, "replace_range su snapshot mappato o a pezzi");
            }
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
    text: TextSnapshot,
    /// Inizio (byte) di ogni riga logica.
    line_starts: LineIndex,
    /// Copia intera del testo a pezzi, fatta solo se qualcuno la chiede.
    materialized: std::cell::OnceCell<String>,
    /// Intervalli a cavallo di più pezzi già copiati (svuotato a ogni modifica).
    slices: elsa::FrozenMap<(usize, usize), Box<str>>,
    selection: Selection,
    /// Cursori/selezioni aggiuntive del multi-cursore (la primaria è
    /// [`Editor::selection`]).
    extra_selections: Vec<Selection>,
    /// Angoli (riga, colonna) della selezione rettangolare in corso.
    rectangle: Option<[(u64, u64); 2]>,
    /// Colonna desiderata per Su/Giù/PagSu/PagGiù.
    goal_column: Option<usize>,
    top_line: usize,
    left_column: usize,
    word_wrap: bool,
    wrap_width: Cell<usize>,
    wrap_index: RefCell<WrapIndex>,
    wrap_dirty: Cell<WrapDirty>,
    wrap_line_cache: RefCell<WrapLineCache>,
    wheel_rest: f32,
    /// `(righe, colonne)` interamente visibili; aggiornato dal widget.
    viewport: Cell<(usize, usize)>,
    /// Rettangolo del widget in coordinate finestra all'ultimo disegno
    /// (x, y, larghezza, altezza): ancora i popup al caret.
    screen_bounds: Cell<Option<(f32, f32, f32, f32)>>,
    /// Colonne massime (cache incrementale per la barra orizzontale).
    /// Cresce con gli edit; può restare più grande dopo una cancellazione
    /// della riga più lunga finché non si ricarica il documento.
    max_columns_value: Cell<usize>,
    metrics: Metrics,
    /// Selezioni `(prima, dopo)` di ogni transazione, parallele allo stack
    /// di undo/redo di `oxi-text`. Ogni istantanea include i cursori extra.
    undo_selections: Vec<(SelectionSet, SelectionSet)>,
    redo_selections: Vec<(SelectionSet, SelectionSet)>,
    revision: u64,
    /// Profondità della pila undo allo stato salvato su disco (punto di
    /// salvataggio stile Scintilla): `None` se non è più raggiungibile
    /// (branch sotto il salvataggio o edit raggruppato dentro la
    /// transazione salvata). Vedi [`Self::is_modified`].
    saved_depth: Option<usize>,
    /// `(revisione, etichetta)` di [`Self::line_ending_label`].
    line_ending_cache: std::cell::Cell<Option<(u64, &'static str)>>,
    /// Identità dell'istanza: un documento ricaricato è un editor nuovo
    /// che riparte da `revision == 0`; le cache esterne la confrontano.
    instance: u64,
    /// `(revisione, primo byte modificato)` delle ultime modifiche, per
    /// [`Self::unchanged_prefix_since`]. Limitato a [`CHANGE_LOG_LEN`].
    change_log: std::collections::VecDeque<(u64, usize)>,
    /// Revisioni `<= change_floor` non sono più coperte dal registro.
    change_floor: u64,
    read_only: bool,
    show_line_numbers: bool,
    /// Margine di piegatura nel gutter (frecce per le regioni piegabili).
    show_fold_margin: bool,
    sticky_scroll: bool,
    /// Titoli del documento per [`Self::sticky_lines`].
    pub(crate) section_cache: RefCell<Option<crate::sticky::Sections>>,
    show_whitespace: bool,
    show_eol: bool,
    /// Marchi colorati (`Ctrl+1..5` upstream): intervalli in byte
    /// con indice colore 1–5, tenuti allineati alle modifiche.
    marks: Vec<(u64, u64, u8)>,
    /// Fine riga per i testi senza ancora nessun newline (default
    /// `file/default_line_ending` dell'upstream).
    default_eol: Option<&'static str>,
    typewriter_mode: bool,
    /// Diagnostiche inline (squiggle) impostate dal desktop.
    diagnostics: Vec<Diagnostic>,
    /// Note diagnostiche mostrate a fine riga `(riga 0-based, testo, tipo)`.
    diagnostic_notes: Vec<(u64, String, DiagKind)>,
    /// Intervalli della coppia sotto il cursore (matching parentesi/amb.).
    match_highlights: Vec<(u64, u64)>,
    /// Occorrenze della parola sotto il cursore.
    word_highlights: Vec<(u64, u64)>,
    /// `(revisione, inizio, fine)` della parola per cui `word_highlights`
    /// è stato calcolato: muoversi dentro la stessa parola non riscansiona
    /// il documento.
    word_highlight_key: Option<(u64, usize, usize)>,
    /// Risultati della ricerca incrementale.
    find_highlights: Vec<(u64, u64)>,
    /// Riga guida verticale visiva (`editor/edge_column`); 0 = spenta.
    edge_column: usize,
    /// Zona morta typewriter in righe (`editor/typewriter_deadzone`).
    typewriter_deadzone: usize,
    show_git_gutter: bool,
    show_git_blame: bool,
    git_marks: GitMarks,
    git_blame: BTreeMap<u64, String>,
    /// Segnalibri (righe logiche 0-based) disegnati nel gutter.
    bookmarks: std::collections::BTreeSet<u64>,
    /// Breakpoint del debugger (righe logiche 0-based) nel gutter.
    breakpoints: std::collections::BTreeSet<u64>,
    /// Token semantici LSP (offset byte assoluti) che sovrascrivono i colori
    /// del lexer nelle righe visibili.
    semantic_tokens: Vec<(u64, u64, HighlightClass)>,
    /// Inlay hints LSP mostrati come annotazione a fine riga (riga 0-based).
    inlay_hints: Vec<(u64, String)>,
    keyboard_enabled: bool,
    focus_request: u64,
    vim_enabled: bool,
    vim_mode: VimMode,
    vim_pending: Option<char>,
    vim_register: String,
    vim_register_linewise: bool,
    /// Prefisso numerico del comando Vim (`3dw`).
    vim_count: u32,
    /// Riga di comando Vim (`:`), accumulata tasto per tasto.
    vim_command: Option<String>,
    /// Invio mantiene il rientro della riga corrente.
    auto_indent: bool,
    /// Coppie `()[]{}""''` automatiche.
    auto_close: bool,
    /// Tab con tabulazione (true) o con spazi (false).
    use_tabs: bool,
    /// Modalità overwrite (tasto Insert): digitare sostituisce il
    /// carattere sotto il cursore invece di inserirlo.
    overwrite: bool,
    /// Sostituisce `--`, `---`, `...` e virgolette dritte con caratteri
    /// tipografici (escluso codice e LaTeX).
    smart_typography: bool,
    /// Attenua le righe fuori dal paragrafo del cursore.
    paragraph_focus: bool,
    /// Intervalli di righe piegati `(intestazione, ultima riga)`, inclusivi.
    folded: Vec<(usize, usize)>,
    /// Cache delle regioni piegabili, svuotata a ogni modifica del testo.
    fold_cache: RefCell<Option<Vec<(usize, usize)>>>,
    /// Soglia dello snapshot mappato ([`MAPPED_SNAPSHOT_MIN_BYTES`]).
    mapped_snapshot_min: usize,
    #[cfg(feature = "highlight")]
    highlighter: RefCell<Highlighter>,
}

/// Sovrascrive gli span del lexer con i token semantici LSP, spezzando gli
/// span ai confini dei token.
fn apply_semantic_overlay(
    tokens: &[(u64, u64, HighlightClass)],
    line_starts: &[usize],
    first: usize,
    lines: &mut [Vec<HighlightSpan>],
) {
    if tokens.is_empty() || line_starts.is_empty() {
        return;
    }
    for &(token_start, token_end, class) in tokens {
        let token_start = token_start as usize;
        let token_end = token_end as usize;
        if token_end <= token_start {
            continue;
        }
        let start_line = line_starts
            .partition_point(|&start| start <= token_start)
            .saturating_sub(1);
        let end_line = line_starts
            .partition_point(|&start| start <= token_end.saturating_sub(1))
            .saturating_sub(1);
        for line in start_line..=end_line {
            if line < first || line >= first + lines.len() {
                continue;
            }
            let Some(&line_start) = line_starts.get(line) else {
                continue;
            };
            let line_limit = line_starts.get(line + 1).copied().unwrap_or(usize::MAX);
            let seg_start = token_start.max(line_start) - line_start;
            let seg_end = token_end.min(line_limit) - line_start;
            if seg_end <= seg_start {
                continue;
            }
            let spans = &mut lines[line - first];
            let mut out = Vec::with_capacity(spans.len() + 2);
            for span in spans.drain(..) {
                if span.end <= seg_start || span.start >= seg_end {
                    out.push(span);
                    continue;
                }
                if span.start < seg_start {
                    out.push(HighlightSpan {
                        start: span.start,
                        end: seg_start,
                        class: span.class,
                    });
                }
                let overlap_start = span.start.max(seg_start);
                let overlap_end = span.end.min(seg_end);
                if overlap_end > overlap_start {
                    out.push(HighlightSpan {
                        start: overlap_start,
                        end: overlap_end,
                        class,
                    });
                }
                if span.end > seg_end {
                    out.push(HighlightSpan {
                        start: seg_end,
                        end: span.end,
                        class: span.class,
                    });
                }
            }
            *spans = out;
        }
    }
}

impl fmt::Debug for Editor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Editor")
            .field("len_bytes", &self.doc_len())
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
        Self::with_mapped_snapshot_min(buffer, MAPPED_SNAPSHOT_MIN_BYTES)
    }

    /// Come [`Self::new`] con soglia dello snapshot mappato esplicita
    /// (i test la abbassano per esercitare il percorso mappato).
    pub(crate) fn with_mapped_snapshot_min(buffer: TextBuffer, mapped_snapshot_min: usize) -> Self {
        let mut editor = Self {
            buffer,
            text: TextSnapshot::Owned(std::sync::Arc::new(String::new())),
            line_starts: LineIndex::default(),
            materialized: std::cell::OnceCell::new(),
            slices: elsa::FrozenMap::new(),
            selection: Selection::default(),
            extra_selections: Vec::new(),
            rectangle: None,
            goal_column: None,
            top_line: 0,
            left_column: 0,
            word_wrap: false,
            wrap_width: Cell::new(0),
            wrap_index: RefCell::new(WrapIndex::default()),
            line_ending_cache: std::cell::Cell::new(None),
            wrap_dirty: Cell::new(WrapDirty::All),
            wrap_line_cache: RefCell::new(WrapLineCache::default()),
            wheel_rest: 0.0,
            viewport: Cell::new((DEFAULT_ROWS, DEFAULT_COLUMNS)),
            screen_bounds: Cell::new(None),
            max_columns_value: Cell::new(0),
            metrics: Metrics::default(),
            undo_selections: Vec::new(),
            redo_selections: Vec::new(),
            revision: 0,
            saved_depth: Some(0),
            instance: {
                static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            },
            change_log: std::collections::VecDeque::new(),
            change_floor: 0,
            read_only: false,
            show_line_numbers: true,
            show_fold_margin: true,
            sticky_scroll: false,
            section_cache: RefCell::new(None),
            show_whitespace: false,
            show_eol: false,
            marks: Vec::new(),
            default_eol: None,
            typewriter_mode: false,
            diagnostics: Vec::new(),
            diagnostic_notes: Vec::new(),
            match_highlights: Vec::new(),
            word_highlights: Vec::new(),
            word_highlight_key: None,
            find_highlights: Vec::new(),
            edge_column: 0,
            typewriter_deadzone: 0,
            show_git_gutter: true,
            show_git_blame: false,
            git_marks: GitMarks::default(),
            git_blame: BTreeMap::new(),
            bookmarks: std::collections::BTreeSet::new(),
            breakpoints: std::collections::BTreeSet::new(),
            semantic_tokens: Vec::new(),
            inlay_hints: Vec::new(),
            keyboard_enabled: true,
            focus_request: 0,
            vim_enabled: false,
            vim_mode: VimMode::Insert,
            vim_pending: None,
            vim_register: String::new(),
            vim_register_linewise: false,
            vim_count: 0,
            vim_command: None,
            auto_indent: true,
            auto_close: true,
            use_tabs: false,
            overwrite: false,
            smart_typography: false,
            paragraph_focus: false,
            folded: Vec::new(),
            fold_cache: RefCell::new(None),
            mapped_snapshot_min,
            #[cfg(feature = "highlight")]
            highlighter: RefCell::new(Highlighter::new(HighlightMode::Plain)),
        };
        editor.refresh();
        editor
    }

    /// Editor su un testo in memoria.
    pub fn from_text(text: &str) -> Self {
        Self::from_string(text.to_owned())
    }

    /// Editor su una stringa già posseduta (nessuna copia del testo).
    pub fn from_string(text: String) -> Self {
        Self::new(TextBuffer::from_string(text))
    }

    /// Apre un file UTF-8. Sotto la soglia dello snapshot mappato legge il
    /// file in una stringa posseduta condivisa con lo snapshot (una sola
    /// copia); sopra la soglia usa la mappa senza copia. Rifiuta UTF-8 non
    /// valido.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, BufferError> {
        let path = path.as_ref();
        let buffer = match std::fs::metadata(path) {
            Ok(metadata) if metadata.len() < MAPPED_SNAPSHOT_MIN_BYTES as u64 => {
                TextBuffer::from_path_owned(path)?
            }
            _ => TextBuffer::from_path(path)?,
        };
        #[allow(unused_mut)]
        let mut editor = Self::new(buffer);
        #[cfg(feature = "highlight")]
        editor.set_highlight_mode(HighlightMode::for_path(path));
        Ok(editor)
    }

    // ----- accesso ---------------------------------------------------------

    pub fn buffer(&self) -> &TextBuffer {
        &self.buffer
    }

    /// Barriera esplicita del raggruppamento undo: la prossima modifica
    /// inizia un nuovo passo anche se ravvicinata nel tempo.
    pub fn break_undo_group(&mut self) {
        self.buffer.break_undo_group();
    }

    /// Testo corrente (istantanea coerente con il buffer).
    pub fn text(&self) -> &str {
        self.whole()
    }

    /// Testo attorno a `at`: `(inizio, finestra)`. Per i documenti normali
    /// è tutto il testo (inizio 0, nessuna copia); per quelli a pezzi una
    /// finestra di `radius` byte per lato, sui confini di carattere.
    ///
    /// La finestra non entra nella cache `slices`: una finestra da 1 MB
    /// accodata a ogni movimento del cursore su un documento a pezzi
    /// cresceva la memoria finché non arrivava una modifica.
    pub fn text_near(&self, at: usize, radius: usize) -> (usize, std::borrow::Cow<'_, str>) {
        if !self.is_piecewise() {
            return (0, std::borrow::Cow::Borrowed(self.whole()));
        }
        let len = self.doc_len();
        let mut start = at.min(len).saturating_sub(radius);
        while !self.is_boundary(start) {
            start -= 1;
        }
        let mut end = at.saturating_add(radius).min(len);
        while !self.is_boundary(end) {
            end += 1;
        }
        (start, self.read_range(start, end))
    }

    /// Fine riga del documento per la barra di stato e i menu: `"CRLF"`,
    /// `"CR"` o `"LF"`. Per i documenti normali vale la presenza ovunque
    /// nel testo; per quelli a pezzi la prima riga (niente scansione di
    /// gigabyte a ogni costruzione dei menu).
    pub fn line_ending_label(&self) -> &'static str {
        if self.is_piecewise() {
            return match self.line_ending() {
                "\r\n" => "CRLF",
                "\r" => "CR",
                _ => "LF",
            };
        }
        // La barra di stato la chiede a ogni fotogramma: prima rileggeva
        // ogni volta tutto il documento (2 ms su 3 MB).
        if let Some((revision, label)) = self.line_ending_cache.get()
            && revision == self.revision
        {
            return label;
        }
        let text = self.whole();
        let label = if memchr::memchr(b'\r', text.as_bytes()).is_none() {
            "LF"
        } else if text.contains("\r\n") {
            "CRLF"
        } else {
            "CR"
        };
        self.line_ending_cache.set(Some((self.revision, label)));
        label
    }

    /// Testo di `[start, end)` senza cache: preso in prestito se possibile,
    /// altrimenti copiato solo per chi lo chiede (ricerche a finestre su
    /// documenti enormi: niente accumulo di copie fino alla modifica).
    /// Gli estremi vengono portati sui confini di carattere e nel testo.
    pub fn read_range(&self, start: usize, end: usize) -> std::borrow::Cow<'_, str> {
        let len = self.doc_len();
        let mut start = start.min(len);
        while !self.is_boundary(start) {
            start -= 1;
        }
        let mut end = end.clamp(start, len);
        while !self.is_boundary(end) {
            end += 1;
        }
        match &self.text {
            TextSnapshot::Pieces => match self.buffer.borrow_range(start as u64, end as u64) {
                Some(text) => std::borrow::Cow::Borrowed(text),
                None => std::borrow::Cow::Owned(self.buffer.text_range(start as u64, end as u64)),
            },
            _ => std::borrow::Cow::Borrowed(&self.whole()[start..end]),
        }
    }

    /// Inizio della riga che contiene `offset`.
    pub fn line_start_at(&self, offset: usize) -> usize {
        self.line_starts
            .get(self.line_of(offset.min(self.doc_len())))
    }

    /// Lunghezza del testo in byte, senza materializzarlo.
    pub fn len_bytes(&self) -> usize {
        self.doc_len()
    }

    /// Vero se il documento è letto a pezzi (enorme e modificato).
    pub fn is_piecewise(&self) -> bool {
        matches!(self.text, TextSnapshot::Pieces)
    }

    /// Vero se l'istantanea è ancora la mappa del file (nessuna copia).
    #[cfg(test)]
    pub(crate) fn snapshot_is_mapped(&self) -> bool {
        self.text.is_mapped()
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
        // Documento a pezzi: niente colori (l'evidenziatore vuole il testo
        // intero e un indice contiguo); i documenti enormi sono testo.
        let Some(starts) = self.line_starts.as_flat() else {
            return vec![Vec::new(); last - first + 1];
        };
        let mut lines = self
            .highlighter
            .borrow_mut()
            .lines(self.whole(), starts, first, last);
        if !self.semantic_tokens.is_empty() {
            apply_semantic_overlay(&self.semantic_tokens, starts, first, &mut lines);
        }
        lines
    }

    /// Impronta di tutto ciò che il widget disegna: usata dalla cache del
    /// canvas per non ricostruire la geometria quando nulla è cambiato.
    #[must_use]
    pub fn render_fingerprint(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        // Un Editor ricaricato da disco è una nuova istanza con revisione 0:
        // senza l'identità la cache canvas riuserebbe la geometria vecchia.
        self.instance.hash(&mut hasher);
        self.revision.hash(&mut hasher);
        self.selection.anchor.0.hash(&mut hasher);
        self.selection.head.0.hash(&mut hasher);
        for selection in &self.extra_selections {
            selection.anchor.0.hash(&mut hasher);
            selection.head.0.hash(&mut hasher);
        }
        self.rectangle
            .map(|corners| [corners[0].0, corners[0].1, corners[1].0, corners[1].1])
            .hash(&mut hasher);
        self.top_line.hash(&mut hasher);
        self.left_column.hash(&mut hasher);
        self.word_wrap.hash(&mut hasher);
        self.wrap_width.get().hash(&mut hasher);
        let (rows, columns) = self.viewport.get();
        (rows, columns).hash(&mut hasher);
        let metrics = self.metrics();
        metrics.font_family.hash(&mut hasher);
        metrics.font_size.to_bits().hash(&mut hasher);
        metrics.row_height.to_bits().hash(&mut hasher);
        metrics.char_width.to_bits().hash(&mut hasher);
        metrics.padding.to_bits().hash(&mut hasher);
        metrics.tab_width.hash(&mut hasher);
        [
            self.show_line_numbers,
            self.show_fold_margin,
            self.sticky_scroll,
            self.show_whitespace,
            self.show_eol,
            self.typewriter_mode,
            self.show_git_gutter,
            self.show_git_blame,
            self.keyboard_enabled,
            self.paragraph_focus,
            self.folded_count() > 0,
        ]
        .hash(&mut hasher);
        self.default_eol.hash(&mut hasher);
        self.edge_column.hash(&mut hasher);
        self.typewriter_deadzone.hash(&mut hasher);
        self.marks.hash(&mut hasher);
        self.folded.hash(&mut hasher);
        self.diagnostics.hash(&mut hasher);
        self.diagnostic_notes.hash(&mut hasher);
        self.match_highlights.hash(&mut hasher);
        self.word_highlights.hash(&mut hasher);
        self.find_highlights.hash(&mut hasher);
        self.git_marks.hash(&mut hasher);
        self.git_blame.hash(&mut hasher);
        self.bookmarks.hash(&mut hasher);
        self.breakpoints.hash(&mut hasher);
        self.semantic_tokens.hash(&mut hasher);
        self.inlay_hints.hash(&mut hasher);
        #[cfg(feature = "highlight")]
        if let Ok(highlighter) = self.highlighter.try_borrow() {
            std::mem::discriminant(&highlighter.mode()).hash(&mut hasher);
        }
        hasher.finish()
    }

    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// Abilita/disabilita l'input da tastiera (il canvas resta attivo per
    /// mouse e selezione). Serve quando un campo di testo esterno ha il fuoco.
    /// Chiede alla vista di riprendere il fuoco (dopo un clic in un
    /// pannello che porta nel documento).
    pub fn request_focus(&mut self) {
        self.focus_request = self.focus_request.wrapping_add(1);
    }

    pub fn focus_request(&self) -> u64 {
        self.focus_request
    }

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

    /// Nome del modo Vim in corso; vuoto se il motore è spento.
    pub fn vim_label(&self) -> &'static str {
        if !self.vim_enabled {
            return "";
        }
        if self.vim_command.is_some() {
            return "COMMAND";
        }
        match self.vim_mode {
            VimMode::Normal => "NORMAL",
            VimMode::Insert => "INSERT",
            VimMode::Visual => "VISUAL",
        }
    }

    /// True se la modalità overwrite è attiva (tasto Insert).
    pub fn insert_mode(&self) -> bool {
        self.overwrite
    }

    pub fn set_smart_typography(&mut self, enabled: bool) {
        self.smart_typography = enabled;
    }

    pub fn smart_typography(&self) -> bool {
        self.smart_typography
    }

    pub fn set_paragraph_focus(&mut self, enabled: bool) {
        self.paragraph_focus = enabled;
    }

    pub fn paragraph_focus(&self) -> bool {
        self.paragraph_focus
    }

    // ----- folding ---------------------------------------------------------

    /// Intervalli piegabili: blocchi per rientro e ambienti `\begin`/`\end`.
    /// Righe 0-based, `(intestazione, ultima riga)` inclusi.
    #[must_use]
    pub fn fold_regions(&self) -> Vec<(usize, usize)> {
        // Documento enorme in modifica: la scansione di tutte le righe a
        // ogni tasto costerebbe secondi; niente piegatura, come per
        // struttura e indice oltre i 64 MB.
        if self.is_piecewise() {
            return Vec::new();
        }
        let line_count = self.line_starts.len();
        let mut regions: Vec<(usize, usize)> = Vec::new();

        // Rientro: un blocco parte quando la riga seguente è più rientrata.
        let indent = |line: usize| -> usize { fold_indent(self.line_text(line as u64)) };
        let mut line = 0;
        while line + 1 < line_count {
            let current = indent(line);
            let next = indent(line + 1);
            let blank = self.line_text((line + 1) as u64).trim().is_empty();
            if next > current && !blank {
                let mut end = line + 1;
                while end + 1 < line_count
                    && (indent(end + 1) > current
                        || self.line_text((end + 1) as u64).trim().is_empty())
                {
                    end += 1;
                }
                // Non piegare una riga sola senza contenuto.
                if end > line {
                    regions.push((line, end));
                }
                line = end + 1;
            } else {
                line += 1;
            }
        }

        // Ambienti LaTeX: `\begin{env}` … `\end{env}` con annidamento.
        let mut stack: Vec<(usize, String)> = Vec::new();
        for line in 0..line_count {
            for token in fold_env_tokens(self.line_text(line as u64)) {
                match token {
                    FoldToken::Begin(env) => stack.push((line, env.to_string())),
                    FoldToken::End(env) => {
                        if let Some(pos) = stack.iter().rposition(|(_, open)| open == env) {
                            let (start, _) = stack.remove(pos);
                            if line > start {
                                regions.push((start, line));
                            }
                            stack.truncate(pos);
                        }
                    }
                }
            }
        }

        regions.sort_unstable();
        regions.dedup();
        regions
    }

    /// Intervalli piegabili con la cache del rendering.
    fn cached_fold_regions(&self) -> Vec<(usize, usize)> {
        if let Some(regions) = self.fold_cache.borrow().as_ref() {
            return regions.clone();
        }
        let regions = self.fold_regions();
        *self.fold_cache.borrow_mut() = Some(regions.clone());
        regions
    }

    /// Marcatori del margine di piegatura: `(riga intestazione, piegata)`.
    /// Una riga compare una volta sola anche se più regioni vi iniziano.
    #[must_use]
    pub fn fold_markers(&self) -> Vec<(usize, bool)> {
        // Le regioni sono ordinate (`fold_regions` ordina e deduplica):
        // le intestazioni uguali sono consecutive e basta un passaggio
        // lineare. La versione precedente cercava ogni intestazione fra
        // quelle già raccolte: quadratica, ~68 ms per tasto su 1 MB.
        let folded: std::collections::HashSet<usize> =
            self.folded.iter().map(|(start, _)| *start).collect();
        let mut markers: Vec<(usize, bool)> = Vec::new();
        for (start, _end) in self.cached_fold_regions() {
            let is_folded = folded.contains(&start);
            match markers.last_mut() {
                Some((line, flag)) if *line == start => *flag |= is_folded,
                _ => markers.push((start, is_folded)),
            }
        }
        markers
    }

    /// True se la riga è l'intestazione di una regione piegabile.
    #[must_use]
    pub fn is_fold_header(&self, line: usize) -> bool {
        self.cached_fold_regions()
            .iter()
            .any(|(start, _)| *start == line)
    }

    /// Piega la regione che inizia alla riga `line`, o la espande se era già
    /// piegata. Restituisce `true` se qualcosa è cambiato.
    pub fn toggle_fold(&mut self, line: usize) -> bool {
        if self.folded.iter().any(|(start, _)| *start == line) {
            self.folded.retain(|(start, _)| *start != line);
            return true;
        }
        let end = self
            .cached_fold_regions()
            .into_iter()
            .filter(|(start, _)| *start == line)
            .map(|(_, end)| end)
            .max();
        let Some(end) = end else {
            return false;
        };
        self.folded.push((line, end));
        self.folded.sort_unstable();
        true
    }

    /// Piega tutti i blocchi. Restituisce il numero di intervalli.
    pub fn fold_all(&mut self) -> usize {
        self.folded = self.cached_fold_regions();
        self.folded.len()
    }

    /// Espande tutto.
    pub fn unfold_all(&mut self) {
        self.folded.clear();
    }

    pub fn folded_count(&self) -> usize {
        self.folded.len()
    }

    /// True per le righe nascoste da un blocco piegato (l'intestazione resta).
    #[must_use]
    pub fn is_line_folded(&self, line: usize) -> bool {
        self.folded
            .iter()
            .any(|(start, end)| line > *start && line <= *end)
    }

    /// Paragrafo della riga `line`: righe consecutive non vuote, inclusi gli
    /// estremi. Una riga vuota è un paragrafo di una riga sola.
    #[must_use]
    pub fn paragraph_bounds(&self, line: usize) -> (usize, usize) {
        let last = self.line_starts.len().saturating_sub(1);
        let line = line.min(last);
        if self.line_text(line as u64).trim().is_empty() {
            return (line, line);
        }
        let mut start = line;
        while start > 0 && !self.line_text((start - 1) as u64).trim().is_empty() {
            start -= 1;
        }
        let mut end = line;
        while end < last && !self.line_text((end + 1) as u64).trim().is_empty() {
            end += 1;
        }
        (start, end)
    }

    /// Paragrafo del cursore.
    #[must_use]
    pub fn cursor_paragraph(&self) -> (usize, usize) {
        self.paragraph_bounds(self.line_of(self.selection.head.0 as usize))
    }

    pub fn set_show_line_numbers(&mut self, show: bool) {
        self.show_line_numbers = show;
    }

    pub fn show_line_numbers(&self) -> bool {
        self.show_line_numbers
    }

    /// Colonne in cui disegnare le guide di indentazione della riga: i
    /// multipli del tab prima del primo carattere. Una riga vuota segue il
    /// blocco che la circonda.
    #[must_use]
    pub fn indent_guides(&self, line: u64) -> Vec<u64> {
        let mut out = Vec::new();
        self.indent_guides_into(line, &mut out);
        out
    }

    /// Come [`Self::indent_guides`], riusando il vettore del chiamante:
    /// il rendering chiama questa per ogni riga visibile a ogni frame.
    pub fn indent_guides_into(&self, line: u64, out: &mut Vec<u64>) {
        /// Righe vuote esaminate al massimo cercando il blocco.
        const REACH: u64 = 50;
        let tab = self.metrics.tab_width.max(1) as u64;
        // Colonna del primo carattere; `None` per una riga bianca.
        let indent = |line: u64| -> Option<u64> {
            let text = self.line_text(line);
            let mut column = 0;
            for c in text.chars() {
                match c {
                    ' ' => column += 1,
                    '\t' => column += tab - column % tab,
                    '\r' | '\n' => return None,
                    _ => return Some(column),
                }
            }
            None
        };
        let total = self.line_count();
        let depth = indent(line).unwrap_or_else(|| {
            let above = (line.saturating_sub(REACH)..line).rev().find_map(indent);
            let below = (line + 1..total.min(line + REACH)).find_map(indent);
            above.unwrap_or(0).min(below.unwrap_or(0))
        });
        out.clear();
        let mut column = tab;
        while column < depth {
            out.push(column);
            column += tab;
        }
    }

    /// Tiene in cima alla vista le intestazioni della sezione o del blocco
    /// mostrato (vedi [`Self::sticky_lines`]).
    pub fn set_sticky_scroll(&mut self, enabled: bool) {
        self.sticky_scroll = enabled;
    }

    pub fn sticky_scroll(&self) -> bool {
        self.sticky_scroll
    }

    pub fn set_show_fold_margin(&mut self, show: bool) {
        self.show_fold_margin = show;
    }

    pub fn show_fold_margin(&self) -> bool {
        self.show_fold_margin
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

    pub fn set_default_eol(&mut self, eol: &'static str) {
        self.default_eol = Some(eol);
    }

    #[must_use]
    pub fn default_eol(&self) -> Option<&'static str> {
        self.default_eol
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

    pub fn set_edge_column(&mut self, column: usize) {
        self.edge_column = column.min(300);
    }

    #[must_use]
    pub fn edge_column(&self) -> usize {
        self.edge_column
    }

    pub fn set_typewriter_deadzone(&mut self, lines: usize) {
        self.typewriter_deadzone = lines.min(20);
    }

    #[must_use]
    pub fn typewriter_deadzone(&self) -> usize {
        self.typewriter_deadzone
    }

    pub fn set_diagnostics(&mut self, diagnostics: Vec<Diagnostic>) {
        self.diagnostics = diagnostics;
    }

    /// Note diagnostiche mostrate a fine riga (dal pannello Build/LSP).
    pub fn set_diagnostic_notes(&mut self, notes: Vec<(u64, String, DiagKind)>) {
        self.diagnostic_notes = notes;
    }

    #[must_use]
    pub fn diagnostic_note(&self, line: u64) -> Option<(&str, DiagKind)> {
        self.diagnostic_notes
            .iter()
            .find(|(note_line, _, _)| *note_line == line)
            .map(|(_, text, kind)| (text.as_str(), *kind))
    }

    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    pub fn set_match_highlights(&mut self, highlights: Vec<(u64, u64)>) {
        self.match_highlights = highlights;
    }

    #[must_use]
    pub fn match_highlights(&self) -> &[(u64, u64)] {
        &self.match_highlights
    }

    /// «Evidenziazione automatica parola»: tutte le occorrenze intere della
    /// parola in cui si trova il cursore. Niente con una selezione, con il
    /// cursore sul bordo della parola o su file oltre 200 kB (come upstream).
    pub fn update_word_highlights(&mut self, enabled: bool) {
        let selection = self.selection;
        if !enabled || selection.anchor != selection.head || self.doc_len() > 200_000 {
            self.word_highlights.clear();
            self.word_highlight_key = None;
            return;
        }
        let revision = self.revision;
        let caret = (selection.head.0 as usize).min(self.doc_len());
        let computed = {
            let text = self.whole();
            let word = |c: char| c.is_alphanumeric() || c == '_';
            let (before, after) = text.split_at(caret);
            if !before.chars().next_back().is_some_and(word)
                || !after.chars().next().is_some_and(word)
            {
                None
            } else {
                let start = caret - (before.len() - before.trim_end_matches(word).len());
                let end = caret + (after.len() - after.trim_start_matches(word).len());
                if self.word_highlight_key == Some((revision, start, end)) {
                    return;
                }
                let needle = &text[start..end];
                if needle.chars().count() < 2 {
                    None
                } else {
                    let found = text
                        .match_indices(needle)
                        .filter(|(at, hit)| {
                            !text[..*at].chars().next_back().is_some_and(word)
                                && !text[at + hit.len()..].chars().next().is_some_and(word)
                        })
                        .map(|(at, hit)| (at as u64, (at + hit.len()) as u64))
                        .take(5000)
                        .collect();
                    Some((start, end, found))
                }
            }
        };
        match computed {
            Some((start, end, found)) => {
                self.word_highlights = found;
                self.word_highlight_key = Some((revision, start, end));
            }
            None => {
                self.word_highlights.clear();
                self.word_highlight_key = None;
            }
        }
    }

    #[must_use]
    pub fn word_highlights(&self) -> &[(u64, u64)] {
        &self.word_highlights
    }

    pub fn set_find_highlights(&mut self, highlights: Vec<(u64, u64)>) {
        self.find_highlights = highlights;
    }

    #[must_use]
    pub fn find_highlights(&self) -> &[(u64, u64)] {
        &self.find_highlights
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

    /// Sostituisce i segnalibri mostrati nel gutter (righe logiche 0-based).
    pub fn set_bookmarks(&mut self, bookmarks: std::collections::BTreeSet<u64>) {
        self.bookmarks = bookmarks;
    }

    #[must_use]
    pub fn bookmarks(&self) -> &std::collections::BTreeSet<u64> {
        &self.bookmarks
    }

    /// Sostituisce i breakpoint disegnati nel gutter (righe logiche 0-based).
    pub fn set_breakpoints(&mut self, breakpoints: std::collections::BTreeSet<u64>) {
        self.breakpoints = breakpoints;
    }

    #[must_use]
    pub fn breakpoints(&self) -> &std::collections::BTreeSet<u64> {
        &self.breakpoints
    }

    /// Sostituisce i token semantici LSP (offset byte assoluti e classe).
    pub fn set_semantic_tokens(&mut self, tokens: Vec<(u64, u64, HighlightClass)>) {
        self.semantic_tokens = tokens;
    }

    #[must_use]
    pub fn semantic_tokens(&self) -> &[(u64, u64, HighlightClass)] {
        &self.semantic_tokens
    }

    /// Sostituisce gli inlay hint a fine riga `(riga 0-based, testo)`.
    pub fn set_inlay_hints(&mut self, hints: Vec<(u64, String)>) {
        self.inlay_hints = hints;
    }

    #[must_use]
    pub fn inlay_hints(&self) -> &[(u64, String)] {
        &self.inlay_hints
    }

    /// Testo dell'inlay hint per la riga, se presente.
    #[must_use]
    pub fn inlay_hint(&self, line: u64) -> Option<&str> {
        self.inlay_hints
            .iter()
            .find(|(hint_line, _)| *hint_line == line)
            .map(|(_, text)| text.as_str())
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

    /// Offset di byte di riga e colonna contata in caratteri (0-based), come
    /// la danno compilatori, ricerche e riga di comando: il tab e i
    /// caratteri larghi valgono uno.
    pub fn offset_for_char(&self, line: u64, column: u64) -> ByteOffset {
        let line = self.clamp_line(line);
        let start = self.line_starts.get(line);
        let text = self.slice(start, self.line_end(line));
        let byte = text
            .char_indices()
            .nth(column as usize)
            .map_or(text.len(), |(at, _)| at);
        ByteOffset((start + byte) as u64)
    }

    pub fn cursor(&self) -> ByteOffset {
        self.selection.head
    }

    pub fn selection(&self) -> Selection {
        self.selection
    }

    /// Marchi colorati correnti: `(inizio, fine, colore 1–5)` in byte.
    #[must_use]
    pub fn marks(&self) -> &[(u64, u64, u8)] {
        &self.marks
    }

    /// Marca/ smarca la selezione col colore dato (toggle, come
    /// upstream): vero se la selezione è stata marcata.
    pub fn mark_selection(&mut self, color: u8) -> bool {
        if !(1..=5).contains(&color) {
            return false;
        }
        let (start, end) = self.selected_range();
        if start == end {
            return false;
        }
        let existing = self
            .marks
            .iter()
            .position(|(ms, me, c)| *c == color && *ms as usize == start && *me as usize == end);
        if let Some(index) = existing {
            self.marks.remove(index);
            return false;
        }
        self.marks
            .retain(|(ms, me, c)| !(*c == color && (*ms as usize) < end && start < *me as usize));
        self.marks.push((start as u64, end as u64, color));
        self.marks.sort_by_key(|(start, _, _)| *start);
        true
    }

    /// Marca tutte le occorrenze intere della parola sotto il
    /// cursore col colore dato; restituisce il conteggio.
    pub fn mark_word_at_cursor(&mut self, color: u8) -> usize {
        if !(1..=5).contains(&color) {
            return 0;
        }
        let cursor = self.selection.head.0 as usize;
        let chars: Vec<(usize, char)> = self.whole().char_indices().collect();
        let at = chars
            .iter()
            .position(|(pos, _)| *pos >= cursor)
            .unwrap_or(chars.len());
        let word_char = |ch: char| ch.is_alphanumeric() || ch == '_';
        let mut lo = at;
        while lo > 0 && word_char(chars[lo - 1].1) {
            lo -= 1;
        }
        let mut hi = at;
        while hi < chars.len() && word_char(chars[hi].1) {
            hi += 1;
        }
        if lo == hi {
            // Cursore esattamente a fine parola: guarda indietro.
            if at == 0 || !word_char(chars[at - 1].1) {
                return 0;
            }
            hi = at;
            lo = at;
            while lo > 0 && word_char(chars[lo - 1].1) {
                lo -= 1;
            }
        }
        let word_start = chars[lo].0;
        let word_end = if hi < chars.len() {
            chars[hi].0
        } else {
            self.doc_len()
        };
        let word = self.slice(word_start, word_end).to_string();
        if word.is_empty() {
            return 0;
        }
        self.marks.retain(|(_, _, c)| *c != color);
        let mut count = 0;
        let mut index = 0;
        while let Some(found) = self.whole()[index..].find(&word) {
            let start = index + found;
            let end = start + word.len();
            let before_ok = start == 0
                || !self.whole()[..start]
                    .chars()
                    .next_back()
                    .is_some_and(word_char);
            let after_ok = end == self.doc_len() || !self.char_at(end).is_some_and(word_char);
            if before_ok && after_ok {
                self.marks.push((start as u64, end as u64, color));
                count += 1;
            }
            index = start + word.len().max(1);
        }
        self.marks.sort_by_key(|(start, _, _)| *start);
        count
    }

    /// Rimuove tutti i marchi colorati.
    pub fn clear_marks(&mut self) {
        self.marks.clear();
    }

    /// Testo selezionato (vuoto se la selezione è vuota).
    pub fn selected_text(&self) -> &str {
        self.slice(
            self.selection.start().0 as usize,
            self.selection.end().0 as usize,
        )
    }

    /// Cursori/selezioni aggiuntive oltre alla primaria.
    pub fn extra_selections(&self) -> &[Selection] {
        &self.extra_selections
    }

    /// Numero totale di selezioni (primaria inclusa).
    pub fn selection_count(&self) -> usize {
        1 + self.extra_selections.len()
    }

    /// Istantanea di tutte le selezioni, primaria per prima.
    pub fn all_selections(&self) -> Vec<Selection> {
        let mut out = Vec::with_capacity(self.selection_count());
        out.push(self.selection);
        out.extend(self.extra_selections.iter().copied());
        out
    }

    /// Rimuove i cursori extra (Esc), mantenendo la selezione primaria.
    /// Restituisce `true` se c'era qualcosa da rimuovere.
    pub fn clear_extra_selections(&mut self) -> bool {
        self.rectangle = None;
        if self.extra_selections.is_empty() {
            return false;
        }
        self.extra_selections.clear();
        self.goal_column = None;
        true
    }

    /// Ctrl+D: se la selezione è vuota sceglie la parola sotto il cursore;
    /// poi aggiunge l'occorrenza successiva come selezione extra.
    pub fn select_next_occurrence(&mut self) -> bool {
        if self.selection.is_empty() {
            let head = self.selection.head.0 as usize;
            let Some((start, end)) = self.word_range_at(head) else {
                return false;
            };
            self.selection = Selection {
                anchor: ByteOffset(start as u64),
                head: ByteOffset(end as u64),
            };
            self.rectangle = None;
            self.goal_column = None;
            return true;
        }
        let needle = self.selected_text().to_string();
        if needle.is_empty() {
            return false;
        }
        let ranges = self.selection_ranges();
        let max_end = ranges.iter().map(|(_, end)| *end).max().unwrap_or(0);
        let matches = self.occurrences(&needle);
        let candidate = matches
            .iter()
            .copied()
            .find(|(start, end)| *start >= max_end && !ranges.contains(&(*start, *end)))
            .or_else(|| {
                matches
                    .iter()
                    .copied()
                    .find(|range| !ranges.contains(range))
            });
        let Some((start, end)) = candidate else {
            return false;
        };
        self.extra_selections.push(Selection {
            anchor: ByteOffset(start as u64),
            head: ByteOffset(end as u64),
        });
        self.rectangle = None;
        self.goal_column = None;
        true
    }

    /// Ctrl+Shift+D: seleziona tutte le occorrenze della parola o della
    /// selezione corrente.
    pub fn select_all_occurrences(&mut self) -> bool {
        if self.selection.is_empty() {
            let head = self.selection.head.0 as usize;
            let Some((start, end)) = self.word_range_at(head) else {
                return false;
            };
            self.selection = Selection {
                anchor: ByteOffset(start as u64),
                head: ByteOffset(end as u64),
            };
        }
        let needle = self.selected_text().to_string();
        if needle.is_empty() {
            return false;
        }
        let primary = self.selection;
        let matches = self.occurrences(&needle);
        let mut extras = Vec::new();
        for (start, end) in matches {
            let selection = Selection {
                anchor: ByteOffset(start as u64),
                head: ByteOffset(end as u64),
            };
            if selection != primary {
                extras.push(selection);
            }
        }
        let changed = extras != self.extra_selections;
        self.extra_selections = extras;
        self.rectangle = None;
        self.goal_column = None;
        changed
    }

    /// Ctrl+Alt+Su: aggiunge un cursore sulla riga sopra il cursore più in
    /// alto, alla stessa colonna. Il nuovo cursore diventa il primario.
    pub fn add_cursor_above(&mut self) -> bool {
        self.add_cursor_vertical(-1)
    }

    /// Ctrl+Alt+Giù: aggiunge un cursore sulla riga sotto il cursore più in
    /// basso, alla stessa colonna. Il nuovo cursore diventa il primario.
    pub fn add_cursor_below(&mut self) -> bool {
        self.add_cursor_vertical(1)
    }

    fn add_cursor_vertical(&mut self, delta: isize) -> bool {
        let heads: Vec<usize> = self
            .all_selections()
            .iter()
            .map(|selection| selection.head.0 as usize)
            .collect();
        let reference = if delta < 0 {
            heads.iter().copied().min().unwrap_or(0)
        } else {
            heads.iter().copied().max().unwrap_or(0)
        };
        let line = self.line_of(reference);
        let goal = self.display_column(line, reference);
        let target_line = line.saturating_add_signed(delta);
        if target_line == line || target_line >= self.line_starts.len() {
            return false;
        }
        let target = self.byte_at_column(target_line, goal);
        self.rectangle = None;
        if heads.contains(&target) {
            return false;
        }
        let previous = self.selection;
        self.selection = Selection::caret(ByteOffset(target as u64));
        self.extra_selections.push(previous);
        self.goal_column = None;
        true
    }

    /// Ctrl+Shift+Alt+C: sostituisce ogni selezione (dall'alto in basso) con
    /// i numeri 1, 2, 3… in un'unica transazione, poi torna a un solo cursore.
    pub fn insert_incremental_numbers(&mut self) -> bool {
        if self.selection_count() <= 1 {
            return false;
        }
        let mut ordered: Vec<(usize, usize, usize)> = self
            .all_selections()
            .iter()
            .enumerate()
            .map(|(index, selection)| {
                (
                    selection.start().0 as usize,
                    selection.end().0 as usize,
                    index,
                )
            })
            .collect();
        ordered.sort_unstable_by_key(|(start, end, _)| (*start, *end));
        let top_index = ordered[0].2;
        let mut entries = Vec::with_capacity(ordered.len());
        for (rank, (start, end, index)) in ordered.into_iter().enumerate() {
            let text = (rank + 1).to_string();
            let caret = text.len();
            entries.push((start, end, index, text, caret));
        }
        if !self.apply_entries(entries) {
            return false;
        }
        let caret = self
            .all_selections()
            .get(top_index)
            .copied()
            .unwrap_or(self.selection);
        self.selection = Selection::caret(caret.head);
        self.extra_selections.clear();
        // L'undo deve riportare anche allo stato a un solo cursore.
        let after = self.selections_state();
        if let Some((_, saved)) = self.undo_selections.last_mut() {
            *saved = after;
        }
        true
    }

    /// Cresce a ogni modifica, undo o redo: il guscio lo usa per "modificato".
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Segna lo stato corrente come salvato su disco (dopo un salvataggio
    /// riuscito o al caricamento).
    pub fn mark_saved(&mut self) {
        self.saved_depth = Some(self.buffer.undo_depth());
        self.buffer.mark_saved();
    }

    /// Il file su disco non è più quello del buffer (cambiato da un altro
    /// programma): resta modificato fino al prossimo salvataggio.
    pub fn mark_unsaved(&mut self) {
        self.saved_depth = None;
    }

    /// Vero se il contenuto differisce dallo stato salvato: tenere
    /// conto del punto di salvataggio nella pila undo, così annullare
    /// fino allo stato salvato (o rifare fino a lì) toglie il
    /// modificato, e un branch sotto il salvataggio resta modificato
    /// finché non si salva di nuovo.
    #[must_use]
    pub fn is_modified(&self) -> bool {
        self.saved_depth != Some(self.buffer.undo_depth())
    }

    /// Identità di questo editor (unica nel processo).
    #[must_use]
    pub fn instance_id(&self) -> u64 {
        self.instance
    }

    /// Byte fino al quale il testo è identico a com'era alla revisione
    /// `revision`: il minimo inizio delle modifiche successive
    /// (`usize::MAX` se non ce ne sono). `None` se la revisione è troppo
    /// vecchia per il registro: il chiamante deve ricalcolare tutto.
    /// Serve alle cache che scandiscono il prefisso prima del cursore,
    /// per riprendere da un punto di controllo invece che dall'inizio.
    #[must_use]
    pub fn unchanged_prefix_since(&self, revision: u64) -> Option<usize> {
        if revision > self.revision || revision < self.change_floor {
            return None;
        }
        Some(
            self.change_log
                .iter()
                .filter(|(rev, _)| *rev > revision)
                .map(|(_, start)| *start)
                .min()
                .unwrap_or(usize::MAX),
        )
    }

    pub fn line_count(&self) -> u64 {
        self.line_starts.len() as u64
    }

    /// Contenuto della riga senza terminatore (`\n` o `\r\n`).
    pub fn line_text(&self, line: u64) -> &str {
        let line = (line as usize).min(self.line_starts.len() - 1);
        self.slice(self.line_starts.get(line), self.line_end(line))
    }

    /// Numero di righe visuali totali.
    pub fn visual_line_count(&self) -> u64 {
        self.ensure_wrap_index();
        if self.word_wrap {
            self.wrap_index.borrow().total()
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
        self.wrap_index.borrow().line_prefix(line as usize)
    }

    /// Riga visuale `visual` -> `(riga logica, riga visuale interna)`.
    pub fn line_at_visual_row(&self, visual: u64) -> (u64, u64) {
        if !self.word_wrap {
            return (visual, 0);
        }
        self.ensure_wrap_index();
        let (line, start) = self.wrap_index.borrow().line_at_visual(visual);
        let line = line.min(self.line_starts.len().saturating_sub(1));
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
        let index = self.wrap_index.borrow();
        match index
            .rows_of(line)
            .and_then(|starts| starts.get(row as usize))
        {
            Some(start) => *start as u64,
            None => self.display_column(line, self.line_end(line)) as u64 + 1,
        }
    }

    /// Prima colonna non inclusa della riga visuale `row`.
    pub fn visual_row_end(&self, line: u64, row: u64) -> u64 {
        if !self.word_wrap {
            return self.visual_row_start(line, row) + self.wrap_width.get().max(1) as u64;
        }
        self.ensure_wrap_index();
        let line = self.clamp_line(line);
        let index = self.wrap_index.borrow();
        match index
            .rows_of(line)
            .and_then(|starts| starts.get(row as usize + 1))
        {
            Some(start) => *start as u64,
            None => self.display_column(line, self.line_end(line)) as u64 + 1,
        }
    }

    fn ensure_wrap_line_cache(&self, line: usize) -> usize {
        let line = self.clamp_line(line as u64);
        let wrap_width = self.wrap_width.get();
        let tab_width = self.metrics.tab_width;
        let revision = self.revision;
        {
            let cache = self.wrap_line_cache.borrow();
            if cache.line == line
                && cache.revision == revision
                && cache.wrap_width == wrap_width
                && cache.tab_width == tab_width
                && !cache.columns.is_empty()
            {
                return line;
            }
        }
        self.ensure_wrap_index();
        let columns: Vec<usize> = self
            .wrap_index
            .borrow()
            .rows_of(line)
            .map(|starts| starts.to_vec())
            .unwrap_or_default();
        let text = self.line_text(line as u64);
        let mut bytes = vec![text.len(); columns.len()];
        let mut content_ends = vec![0u64; columns.len()];
        let mut line_columns = 0usize;
        if !columns.is_empty() {
            let mut byte_row = 0usize;
            while byte_row < columns.len() && columns[byte_row] == 0 {
                bytes[byte_row] = 0;
                byte_row += 1;
            }
            let mut content_row = 0usize;
            let mut nonws = vec![0usize; columns.len()];
            let mut column = 0usize;
            for cell in cells(text) {
                let byte = cell.at;
                while byte_row < columns.len() && columns[byte_row] <= column {
                    bytes[byte_row] = byte;
                    byte_row += 1;
                }
                let next = self.advance(column, &cell);
                while content_row + 1 < columns.len() && next > columns[content_row + 1] {
                    content_row += 1;
                }
                if !cell.first().is_whitespace() {
                    nonws[content_row] = next;
                }
                column = next;
            }
            while byte_row < columns.len() {
                bytes[byte_row] = text.len();
                byte_row += 1;
            }
            for index in 0..columns.len() {
                content_ends[index] = nonws[index].max(columns[index]) as u64;
            }
            line_columns = column;
        }
        *self.wrap_line_cache.borrow_mut() = WrapLineCache {
            line,
            revision,
            wrap_width,
            tab_width,
            columns,
            bytes,
            content_ends,
            line_columns,
        };
        line
    }

    /// `(offset byte, colonna iniziale, fine contenuto)` di una riga visuale.
    fn wrap_row_geometry(&self, line: u64, row: u64) -> Option<(usize, usize, u64)> {
        if !self.word_wrap {
            return None;
        }
        self.ensure_wrap_line_cache(line as usize);
        let cache = self.wrap_line_cache.borrow();
        let row = row as usize;
        Some((
            *cache.bytes.get(row)?,
            *cache.columns.get(row)?,
            *cache.content_ends.get(row)?,
        ))
    }

    /// Fine del contenuto visibile della riga visuale, senza spazi finali.
    pub fn visual_row_content_end(&self, line: u64, row: u64) -> u64 {
        if !self.word_wrap {
            return self.visual_row_end(line, row);
        }
        let line = self.ensure_wrap_line_cache(line as usize);
        if let Some(&end) = self.wrap_line_cache.borrow().content_ends.get(row as usize) {
            return end;
        }
        self.visual_row_start(line as u64, row)
    }

    /// Riga visuale interna del byte `byte` nella sua riga logica.
    pub fn visual_row_within_line(&self, line: usize, byte: usize) -> u64 {
        if !self.word_wrap || self.wrap_width.get() == 0 {
            return 0;
        }
        self.ensure_wrap_index();
        let column = self.display_column(line, byte);
        let index = self.wrap_index.borrow();
        let slice: &[usize] = index.rows_of(line).unwrap_or(&[]);
        let row = match slice.binary_search(&column) {
            Ok(index) => index,
            Err(index) => index.saturating_sub(1),
        };
        row as u64
    }

    /// Segna l'intera cache di wrap come da ricalcolare (caricamento,
    /// undo/redo, cambio larghezza o attivazione del wrap). Le voci
    /// per-riga tornano vuote, in parallelo a `line_starts`.
    fn mark_wrap_all(&self) {
        // Niente un Vec per riga finché il wrap non serve: su un file
        // da 100M+ righe sarebbero GB di vettori vuoti anche a wrap
        // spento. `ensure_wrap_index` ricostruisce da `WrapDirty::All`.
        self.wrap_index.borrow_mut().clear();
        self.wrap_line_cache.replace(WrapLineCache::default());
        self.wrap_dirty.set(WrapDirty::All);
    }

    /// Ricalcola la cache di wrap di tutte le righe e i prefissi.
    fn rebuild_wrap_all(&self, width: usize) {
        let line_count = self.line_starts.len();
        let mut index = WrapIndex::default();
        index.rebuild_with(line_count, |line, out| {
            self.word_wrap_starts_into(line, width, out);
        });
        *self.wrap_index.borrow_mut() = index;
        self.wrap_dirty.set(WrapDirty::Clean);
    }

    fn ensure_wrap_index(&self) {
        if !self.word_wrap {
            return;
        }
        let width = self.wrap_width.get().max(1);
        match self.wrap_dirty.get() {
            WrapDirty::Clean => {}
            WrapDirty::All => self.rebuild_wrap_all(width),
            WrapDirty::Lines(first, last) => {
                let line_count = self.line_starts.len();
                if line_count == 0 {
                    self.rebuild_wrap_all(width);
                    return;
                }
                let first = first.min(line_count - 1);
                let last = last.min(line_count - 1);
                let valid = first <= last && {
                    let index = self.wrap_index.borrow();
                    index.len() == line_count
                        && (first == 0
                            || index
                                .rows_of(first - 1)
                                .is_some_and(|rows| !rows.is_empty()))
                        && index.rows_of(last + 1).is_none_or(|rows| !rows.is_empty())
                };
                if !valid {
                    self.rebuild_wrap_all(width);
                    return;
                }
                // Solo le righe sporche pagano il wrap carattere per
                // carattere; il resto resta nei blocchi.
                self.wrap_index.borrow_mut().replace_rows_with(
                    first,
                    last + 1,
                    last - first + 1,
                    |line, out| self.word_wrap_starts_into(line, width, out),
                );
                self.wrap_dirty.set(WrapDirty::Clean);
            }
        }
    }

    /// Splice della cache di wrap per un singolo edit, chiamato da
    /// [`Self::refresh_from_inner`] subito prima dello splice di
    /// `line_starts` per lo stesso edit (stesso ordine inverso).
    ///
    /// `start`/`end`/`inserted` sono in coordinate pre-edit. Siano
    /// `f`/`l` le righe logiche che contengono `start`/`end` e `m` i
    /// newline inseriti: le righe sostituite `f..=l` diventano `m + 1`
    /// segnaposto vuoti; `ensure_wrap_index` ricalcola solo il segmento
    /// sporco (e lo fonde con eventuali dirty precedenti).
    fn splice_wrap_for_edit(&self, start: usize, end: usize, inserted: &str) {
        let line_count = self.line_starts.len();
        if line_count == 0 || self.wrap_index.borrow().len() != line_count {
            self.mark_wrap_all();
            return;
        }
        let dirty_before = self.wrap_dirty.get();
        let first = self.line_of(start).min(line_count - 1);
        let last = self.line_of(end).min(line_count - 1).max(first);
        let newlines = inserted.bytes().filter(|byte| *byte == b'\n').count();
        let line_delta = newlines as i64 - (last - first) as i64;
        let shift = |index: usize| -> usize {
            if index < first {
                index
            } else if index <= last {
                first
            } else {
                (index as i64 + line_delta).max(0) as usize
            }
        };
        let new_dirty = match dirty_before {
            WrapDirty::All => WrapDirty::All,
            WrapDirty::Clean => WrapDirty::Lines(first, first + newlines),
            WrapDirty::Lines(lo, hi) => {
                let mapped_lo = shift(lo);
                let mapped_hi = if hi < first {
                    hi
                } else if hi <= last {
                    first + newlines
                } else {
                    (hi as i64 + line_delta).max(0) as usize
                };
                WrapDirty::Lines(mapped_lo.min(first), mapped_hi.max(first + newlines))
            }
        };
        self.wrap_dirty.set(new_dirty);
        self.wrap_index
            .borrow_mut()
            .replace_rows_with(first, last + 1, newlines + 1, |_, out| out.clear());
    }

    /// Colonne di inizio delle righe visuali di una riga logica.
    fn word_wrap_starts_into(&self, line: usize, width: usize, starts: &mut Vec<usize>) {
        starts.clear();
        starts.push(0);
        // Ogni grafema tranne il tab occupa non più colonne che byte: una riga senza tab con al più `width` byte
        // sta in una riga visuale. Evita il ciclo per carattere sulla
        // gran parte delle righe quando un resize ricalcola tutto il wrap.
        let text = self.line_text(line as u64);
        if text.len() <= width && memchr::memchr(b'\t', text.as_bytes()).is_none() {
            return;
        }
        let mut column = 0_usize;
        let mut row_start = 0_usize;
        let mut last_space: Option<usize> = None;
        for cell in cells(text) {
            let next = self.advance(column, &cell);
            if matches!(cell.text, " " | "\t") {
                last_space = Some(next);
            }
            if next.saturating_sub(row_start) > width {
                if let Some(space) = last_space
                    && space > row_start
                {
                    starts.push(space);
                    row_start = space;
                } else if column > row_start {
                    starts.push(column);
                    row_start = column;
                }
                last_space = None;
            }
            column = next;
        }
    }

    /// Riga (0-based) e colonna UTF-16 del cursore, per LSP.
    pub fn lsp_position(&self) -> (u64, u64) {
        let head = self.selection.head.0 as usize;
        let line = self.line_of(head);
        let start = self.line_starts.get(line);
        let column = self.slice(start, head).encode_utf16().count();
        (line as u64, column as u64)
    }

    /// Riga (0-based) e colonna in caratteri Unicode del cursore, per SyncTeX.
    pub fn source_position(&self) -> (u64, u64) {
        let head = self.selection.head.0 as usize;
        let line = self.line_of(head);
        let start = self.line_starts.get(line);
        let column = self.slice(start, head).chars().count();
        (line as u64, column as u64)
    }

    /// Riga (0-based) e colonna di visualizzazione del cursore.
    pub fn cursor_position(&self) -> (u64, u64) {
        self.cursor_position_of(self.selection.head)
    }

    /// Riga e colonna di visualizzazione di un offset qualsiasi.
    pub fn cursor_position_of(&self, offset: ByteOffset) -> (u64, u64) {
        let head = self.clamp_offset(offset.0 as usize);
        let line = self.line_of(head);
        (line as u64, self.display_column(line, head) as u64)
    }

    /// Riga visuale (wrap compreso) di un offset qualsiasi.
    pub fn visual_row_of(&self, offset: ByteOffset) -> u64 {
        let head = self.clamp_offset(offset.0 as usize);
        let line = self.line_of(head);
        if self.word_wrap {
            self.visual_row_for_line(line as u64) + self.visual_row_within_line(line, head)
        } else {
            line as u64
        }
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
    /// Registra dove il widget è stato disegnato (coordinate finestra).
    pub fn set_screen_bounds(&self, x: f32, y: f32, width: f32, height: f32) {
        self.screen_bounds.set(Some((x, y, width, height)));
    }

    /// Ultimo rettangolo del widget in coordinate finestra, se disegnato.
    #[must_use]
    pub fn screen_bounds(&self) -> Option<(f32, f32, f32, f32)> {
        self.screen_bounds.get()
    }

    pub fn set_viewport(&self, rows: usize, columns: usize) {
        self.viewport.set((rows.max(1), columns.max(1)));
        if self.word_wrap {
            self.set_wrap_width(columns.max(1));
        }
    }

    /// Numero massimo di colonne del documento, per la barra di
    /// scorrimento orizzontale. Il valore è calcolato al caricamento e
    /// aggiornato in modo incrementale dagli edit: mai una scansione del
    /// file a ogni tasto o a ogni disegno.
    #[must_use]
    pub fn max_columns(&self) -> usize {
        self.max_columns_value.get().max(1)
    }

    /// Porta la prima riga visibile a `row` (barra verticale).
    pub fn scroll_to_row(&mut self, row: u64) -> bool {
        let rows = self.viewport.get().0 as u64;
        let max = self.visual_line_count().saturating_sub(rows);
        let row = row.min(max) as usize;
        let changed = row != self.top_line;
        self.top_line = row;
        changed
    }

    /// Porta la prima colonna visibile a `column` (barra orizzontale).
    pub fn scroll_to_column(&mut self, column: u64) -> bool {
        let columns = self.viewport.get().1 as u64;
        let max = (self.max_columns() as u64).saturating_sub(columns);
        let column = column.min(max) as usize;
        let changed = column != self.left_column;
        self.left_column = column;
        changed
    }

    /// Attiva/disattiva il word wrap. Non cambia gli offset dei byte.
    pub fn set_word_wrap(&mut self, enabled: bool) {
        if self.word_wrap == enabled {
            return;
        }
        self.word_wrap = enabled;
        self.mark_wrap_all();
        if enabled {
            // Con il wrap non c'è scroll orizzontale: un `left_column`
            // ereditato tagliava l'inizio di ogni riga visuale.
            self.left_column = 0;
        }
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
        self.mark_wrap_all();
    }

    // ----- comandi ---------------------------------------------------------

    // ----- modalita' Vim (base) -------------------------------------------
    //
    // Attiva solo con `vim_enabled`: in Insert il comportamento e'
    // identico al normale (salvo Esc -> Normal, intercettato nel
    // widget). Normal/Visual intercettano i tasti lettera in
    // `handle`; le frecce/Home/End passano alla logica esistente con
    // shift = estensione visiva. Copertura: motion hjkl/freccie,
    // 0/^/$, w/b/e, gg/G, operatori d/y (dd/yy/dw/de/db/d$/d0),
    // x, i/a/A/I/o/O, v, p/P, u, prefissi numerici e comandi `:`
    // (riga, `s`/`%s`, `noh`).

    pub fn set_vim_mode(&mut self, enabled: bool) {
        // Riapplicare le impostazioni (qualunque altra preferenza) non
        // deve far uscire dall'Inserimento a metà digitazione.
        if enabled == self.vim_enabled {
            return;
        }
        self.vim_enabled = enabled;
        if enabled {
            self.vim_mode = VimMode::Normal;
        }
        self.vim_pending = None;
        self.vim_count = 0;
        self.vim_command = None;
    }

    pub fn vim_enabled(&self) -> bool {
        self.vim_enabled
    }

    pub fn vim_active(&self) -> bool {
        self.vim_enabled && self.vim_mode != VimMode::Insert
    }

    fn vim_extend(&self) -> bool {
        self.vim_mode == VimMode::Visual
    }

    fn vim_move(&mut self, at: usize) -> bool {
        let extend = self.vim_extend();
        self.move_head(at, extend)
    }

    fn vim_line_start(&self, line: usize) -> usize {
        let line = self.clamp_line(line as u64);
        self.line_starts.get(line)
    }

    fn vim_first_nonblank(&self, line: usize) -> usize {
        let start = self.vim_line_start(line);
        let mut at = start;
        while self.byte(at).is_some_and(|b| matches!(b, b' ' | b'\t')) {
            at += 1;
        }
        // Non oltre la fine riga.
        let end = self.line_end(line);
        at.min(end)
    }

    fn vim_delete_range(
        &mut self,
        start: usize,
        end: usize,
        register: String,
        linewise: bool,
    ) -> bool {
        self.vim_register = register;
        self.vim_register_linewise = linewise;
        self.set_selection(Selection {
            anchor: ByteOffset(start as u64),
            head: ByteOffset(end as u64),
        });
        let changed = self.insert("");
        self.set_selection(Selection::caret(ByteOffset(start as u64)));
        changed
    }

    fn vim_word_class(b: u8) -> u8 {
        // 0 = whitespace, 1 = parola (alnum/_), 2 = altro.
        if b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' {
            0
        } else if b.is_ascii_alphanumeric() || b == b'_' {
            1
        } else {
            2
        }
    }

    fn vim_word_forward(&self, from: usize) -> usize {
        let len = self.doc_len();
        let mut at = from.min(len);
        if at < len {
            let class = Self::vim_word_class(self.byte(at).unwrap_or(0));
            if class != 0 {
                while at < len && Self::vim_word_class(self.byte(at).unwrap_or(0)) == class {
                    at += 1;
                }
            }
            while at < len && Self::vim_word_class(self.byte(at).unwrap_or(0)) == 0 {
                at += 1;
            }
        }
        at
    }

    fn vim_word_backward(&self, from: usize) -> usize {
        let len = self.doc_len();
        let mut at = from.min(len);
        while at > 0 && Self::vim_word_class(self.byte(at - 1).unwrap_or(0)) == 0 {
            at -= 1;
        }
        if at > 0 {
            let class = Self::vim_word_class(self.byte(at - 1).unwrap_or(0));
            while at > 0 && Self::vim_word_class(self.byte(at - 1).unwrap_or(0)) == class {
                at -= 1;
            }
        }
        at
    }

    fn vim_word_end(&self, from: usize) -> usize {
        let len = self.doc_len();
        let mut at = (from + 1).min(len);
        while at < len && Self::vim_word_class(self.byte(at).unwrap_or(0)) == 0 {
            at += 1;
        }
        if at < len {
            let class = Self::vim_word_class(self.byte(at).unwrap_or(0));
            while at + 1 < len && Self::vim_word_class(self.byte(at + 1).unwrap_or(0)) == class {
                at += 1;
            }
        }
        at
    }

    /// Esegue un tasto in modalita' Vim (Normal/Visual); ritorna
    /// `true` se il tasto e' stato consumato dal motore.
    fn vim_action(&mut self, input: KeyInput) -> bool {
        let KeyInput { key, shift, ctrl } = input;
        if matches!(key, Key::Escape) {
            self.vim_command = None;
            self.vim_count = 0;
            if self.vim_mode == VimMode::Insert {
                self.vim_mode = VimMode::Normal;
                return true;
            }
            let had_pending = self.vim_pending.take().is_some();
            if self.vim_mode == VimMode::Visual {
                self.vim_mode = VimMode::Normal;
                let head = self.selection.head;
                self.selection.anchor = head;
                return true;
            }
            return had_pending;
        }
        if ctrl {
            return false;
        }

        // Riga di comando `:`: ogni tasto modifica il testo del comando.
        if let Some(mut command) = self.vim_command.take() {
            match &key {
                Key::Enter => {
                    self.vim_exec(&command);
                    return true;
                }
                Key::Backspace => {
                    command.pop();
                    self.vim_command = Some(command);
                    return true;
                }
                Key::Text(text) => {
                    if text.chars().all(|c| !c.is_control()) {
                        command.push_str(text);
                    }
                    self.vim_command = Some(command);
                    return true;
                }
                _ => {
                    self.vim_command = Some(command);
                    return true;
                }
            }
        }

        let extend = self.vim_extend();
        let head = self.selection.head.0 as usize;
        // Prefisso numerico; `0` senza conteggio resta il motion inizio riga.
        if let Key::Text(text) = &key
            && text.chars().count() == 1
        {
            let c = text.chars().next().unwrap();
            if c.is_ascii_digit() && (self.vim_count > 0 || c != '0') {
                self.vim_count = self
                    .vim_count
                    .saturating_mul(10)
                    .saturating_add(u32::from(c) - u32::from('0'));
                return true;
            }
            if c == ':' && self.vim_mode == VimMode::Normal {
                self.vim_command = Some(String::new());
                self.vim_count = 0;
                return true;
            }
        }
        let count = (self.vim_count > 0).then_some(self.vim_count as usize);
        self.vim_count = 0;
        // Operatore in attesa (d/y/g).
        if let Some(pending) = self.vim_pending.take() {
            return self.vim_operator(pending, &key, count);
        }
        match &key {
            Key::Text(text) if text.chars().count() == 1 => {
                let c = text.chars().next().unwrap();
                self.vim_letter_inner(c, head, extend, count)
            }
            Key::Enter => {
                let n = count.unwrap_or(1) as u64;
                let (line, _) = self.cursor_position();
                let next = self.clamp_line(line + n);
                self.vim_move(self.vim_first_nonblank(next))
            }
            Key::Backspace => {
                let mut at = self.selection.head.0 as usize;
                for _ in 0..count.unwrap_or(1) {
                    at = self.vim_word_backward(at);
                }
                self.vim_move(at)
            }
            Key::Up
            | Key::Down
            | Key::Left
            | Key::Right
            | Key::Home
            | Key::End
            | Key::PageUp
            | Key::PageDown => {
                let mut changed = false;
                for _ in 0..count.unwrap_or(1) {
                    changed |= self.key(KeyInput {
                        key: key.clone(),
                        shift: shift || extend,
                        ctrl: false,
                    });
                }
                changed
            }
            Key::Delete => {
                if extend {
                    self.vim_delete_visual()
                } else {
                    self.key(KeyInput::new(Key::Delete))
                }
            }
            _ => false,
        }
    }

    /// Esegue un comando `:` (riga, `s/…/…/`, `%s/…/…/`, `noh`).
    fn vim_exec(&mut self, command: &str) -> bool {
        let command = command.trim();
        if command.is_empty() || command == "noh" || command == "nohlsearch" {
            return true;
        }
        let last_line = if self.doc_len() == 0 {
            0
        } else {
            self.line_of(self.doc_len() - 1) as u64
        };
        if command == "$" {
            return self.vim_move(self.vim_first_nonblank(last_line as usize));
        }
        if let Ok(number) = command.parse::<u64>() {
            let line = number.saturating_sub(1).min(last_line);
            return self.vim_move(self.vim_first_nonblank(line as usize));
        }
        let (whole, rest) = match command.strip_prefix('%') {
            Some(rest) => (true, rest),
            None => (false, command),
        };
        let Some(rest) = rest.strip_prefix('s') else {
            return true;
        };
        let Some(delimiter) = rest.chars().next() else {
            return true;
        };
        let body = &rest[delimiter.len_utf8()..];
        let mut parts = body.splitn(3, delimiter);
        let (Some(old), Some(new)) = (parts.next(), parts.next()) else {
            return true;
        };
        let global = parts.next().is_some_and(|flags| flags.contains('g'));
        self.vim_substitute(whole, old, new, global)
    }

    fn vim_substitute(&mut self, whole: bool, old: &str, new: &str, global: bool) -> bool {
        if old.is_empty() {
            return true;
        }
        let (start, end) = if whole {
            (0, self.doc_len())
        } else {
            let (line, _) = self.cursor_position();
            (
                self.vim_line_start(line as usize),
                self.line_end(line as usize),
            )
        };
        if start >= end {
            return true;
        }
        let slice = self.slice(start, end);
        let replaced = if global {
            slice.replace(old, new)
        } else {
            slice.replacen(old, new, 1)
        };
        if replaced == slice {
            return true;
        }
        let updated = format!(
            "{}{}{}",
            &self.whole()[..start],
            replaced,
            &self.whole()[end..]
        );
        let changed = self.replace(0, self.doc_len(), &updated);
        self.set_selection(Selection::caret(ByteOffset(start as u64)));
        changed
    }

    fn vim_letter_inner(
        &mut self,
        c: char,
        head: usize,
        visual: bool,
        count: Option<usize>,
    ) -> bool {
        let _ = visual;
        let n = count.unwrap_or(1);
        match c {
            'h' => {
                let mut to = head;
                for _ in 0..n {
                    to = self.prev_boundary(to.min(self.doc_len()));
                }
                self.vim_move(to)
            }
            'l' => {
                let mut to = head;
                for _ in 0..n {
                    let line_end = self.line_end(self.line_of(self.clamp_offset(to)));
                    if to < line_end {
                        to = self.next_boundary(to);
                    }
                    to = to.min(line_end);
                }
                self.vim_move(to)
            }
            'j' => {
                let mut changed = false;
                for _ in 0..n {
                    changed |= self.key(KeyInput {
                        key: Key::Down,
                        shift: visual,
                        ctrl: false,
                    });
                }
                changed
            }
            'k' => {
                let mut changed = false;
                for _ in 0..n {
                    changed |= self.key(KeyInput {
                        key: Key::Up,
                        shift: visual,
                        ctrl: false,
                    });
                }
                changed
            }
            'w' => {
                let mut at = self.selection.head.0 as usize;
                for _ in 0..n {
                    at = self.vim_word_forward(at);
                }
                self.vim_move(at)
            }
            'b' => {
                let mut at = self.selection.head.0 as usize;
                for _ in 0..n {
                    at = self.vim_word_backward(at);
                }
                self.vim_move(at)
            }
            'e' => {
                let mut at = self.selection.head.0 as usize;
                for _ in 0..n {
                    at = self.vim_word_end(at);
                }
                self.vim_move(at)
            }
            '0' => {
                let (line, _) = self.cursor_position();
                self.vim_move(self.vim_line_start(line as usize))
            }
            '^' => {
                let (line, _) = self.cursor_position();
                self.vim_move(self.vim_first_nonblank(line as usize))
            }
            '$' => {
                let (line, _) = self.cursor_position();
                self.vim_move(self.line_end(line as usize))
            }
            'G' => {
                // Con conteggio `NG` va alla riga N; senza, all'ultima.
                let (line, _) = self.cursor_position();
                let target = match count {
                    Some(number) => self.clamp_line(number.saturating_sub(1) as u64),
                    None => {
                        if self.doc_len() == 0 {
                            0
                        } else {
                            self.line_of(self.doc_len() - 1)
                        }
                    }
                };
                let _ = line;
                self.vim_move(self.vim_first_nonblank(target))
            }
            'g' => {
                // Il conteggio arriva al secondo `g`: `5gg` = riga 5.
                self.vim_count = count.unwrap_or(0) as u32;
                self.vim_pending = Some('g');
                true
            }
            'i' if !visual => {
                self.vim_mode = VimMode::Insert;
                true
            }
            'a' if !visual => {
                let line_end = self.line_end(self.line_of(self.clamp_offset(head)));
                if head < line_end {
                    self.move_head(head + 1, false);
                }
                self.vim_mode = VimMode::Insert;
                true
            }
            'A' if !visual => {
                let (line, _) = self.cursor_position();
                self.move_head(self.line_end(line as usize), false);
                self.vim_mode = VimMode::Insert;
                true
            }
            'I' if !visual => {
                let (line, _) = self.cursor_position();
                self.move_head(self.vim_first_nonblank(line as usize), false);
                self.vim_mode = VimMode::Insert;
                true
            }
            'o' if !visual => {
                let (line, _) = self.cursor_position();
                self.move_head(self.line_end(line as usize), false);
                self.key(KeyInput::new(Key::Enter));
                self.vim_mode = VimMode::Insert;
                true
            }
            'O' if !visual => {
                let (line, _) = self.cursor_position();
                self.move_head(self.vim_first_nonblank(line as usize), false);
                self.key(KeyInput::new(Key::Enter));
                self.key(KeyInput::new(Key::Up));
                self.vim_mode = VimMode::Insert;
                true
            }
            'x' => {
                if visual {
                    self.vim_delete_visual()
                } else {
                    let start = self.selection.head.0 as usize;
                    let mut end = start;
                    for _ in 0..n {
                        if end >= self.doc_len() {
                            break;
                        }
                        end = self.next_boundary(end);
                    }
                    if end > start {
                        let register = self.slice(start, end).to_string();
                        self.vim_delete_range(start, end, register, false)
                    } else {
                        true
                    }
                }
            }
            'd' if visual => self.vim_delete_visual(),
            'y' if visual => self.vim_yank_visual(),
            'd' => {
                self.vim_count = count.unwrap_or(0) as u32;
                self.vim_pending = Some('d');
                true
            }
            'y' => {
                self.vim_count = count.unwrap_or(0) as u32;
                self.vim_pending = Some('y');
                true
            }
            'v' => {
                if visual {
                    self.vim_mode = VimMode::Normal;
                    let head = self.selection.head;
                    self.selection.anchor = head;
                } else {
                    self.vim_mode = VimMode::Visual;
                    self.selection.anchor = self.selection.head;
                }
                true
            }
            'u' if !visual => {
                let mut changed = false;
                for _ in 0..n {
                    changed |= self.undo();
                }
                changed
            }
            'p' if !visual => {
                let mut changed = false;
                for _ in 0..n {
                    changed |= self.vim_paste(true);
                }
                changed
            }
            'P' if !visual => {
                let mut changed = false;
                for _ in 0..n {
                    changed |= self.vim_paste(false);
                }
                changed
            }
            _ => true,
        }
    }

    fn vim_operator(&mut self, pending: char, key: &Key, count: Option<usize>) -> bool {
        let head = self.selection.head.0 as usize;
        let n = count.unwrap_or(1);
        if pending == 'g' {
            if matches!(key, Key::Text(text) if text == "g") {
                let target = if self.doc_len() == 0 {
                    0
                } else {
                    let last = self.line_of(self.doc_len() - 1) as u64;
                    (n as u64).saturating_sub(1).min(last)
                };
                return self.vim_move(self.vim_first_nonblank(target as usize));
            }
            return true;
        }
        let delete = pending == 'd';
        let target: Option<(usize, usize, bool)> = match key {
            Key::Text(text) if text.as_str() == "d" || text.as_str() == "y" => {
                // dd / yy: `n` righe (con newline se presente).
                let line = self.line_of(self.clamp_offset(head));
                let last = self.clamp_line(line as u64 + n as u64 - 1);
                let mut start = self.vim_line_start(line);
                let mut end = self.line_end(last);
                let len = self.doc_len();
                if end < len && self.byte(end) == Some(b'\n') {
                    end += 1;
                } else if start > 0 && end == len {
                    // Ultima riga senza newline: includi il \n precedente.
                    start -= 1;
                }
                Some((start, end, true))
            }
            Key::Text(text) if text.as_str() == "w" => {
                let mut end = head;
                for _ in 0..n {
                    end = self.vim_word_forward(end);
                }
                Some((head, end, false))
            }
            Key::Text(text) if text.as_str() == "e" => {
                let mut end = head;
                for _ in 0..n {
                    end = self.vim_word_end(end);
                }
                Some((head, (end + 1).min(self.doc_len()), false))
            }
            Key::Text(text) if text.as_str() == "b" => {
                let mut start = head;
                for _ in 0..n {
                    start = self.vim_word_backward(start);
                }
                Some((start, head, false))
            }
            Key::Text(text) if text.as_str() == "$" => {
                let (line, _) = self.cursor_position();
                Some((head, self.line_end(line as usize), false))
            }
            Key::Text(text) if text.as_str() == "0" || text.as_str() == "^" => {
                let (line, _) = self.cursor_position();
                let start = if text.as_str() == "0" {
                    self.vim_line_start(line as usize)
                } else {
                    self.vim_first_nonblank(line as usize)
                };
                Some((start, head, false))
            }
            _ => None,
        };
        let Some((start, end, linewise)) = target else {
            return true;
        };
        let (start, end) = (start.min(end), end.max(start));
        let register = self.slice(start, end).to_string();
        if delete {
            self.vim_delete_range(start, end, register, linewise)
        } else {
            self.vim_register = register;
            self.vim_register_linewise = linewise;
            if !linewise && start < head {
                self.move_head(start, false);
            }
            true
        }
    }

    fn vim_delete_visual(&mut self) -> bool {
        let start = self.selection.anchor.0.min(self.selection.head.0) as usize;
        let end = self.selection.anchor.0.max(self.selection.head.0) as usize;
        let register = self.slice(start, end).to_string();
        self.vim_mode = VimMode::Normal;
        self.vim_delete_range(start, end, register, false)
    }

    fn vim_yank_visual(&mut self) -> bool {
        let start = self.selection.anchor.0.min(self.selection.head.0) as usize;
        let end = self.selection.anchor.0.max(self.selection.head.0) as usize;
        self.vim_register = self.slice(start, end).to_string();
        self.vim_register_linewise = false;
        self.vim_mode = VimMode::Normal;
        self.move_head(start, false)
    }

    fn vim_paste(&mut self, after: bool) -> bool {
        if self.vim_register.is_empty() {
            return true;
        }
        let head = self.selection.head.0 as usize;
        if self.vim_register_linewise {
            let text = self.vim_register.trim_end_matches('\n').to_string();
            let (line, _) = self.cursor_position();
            let next_line = self.clamp_line(line + 1);
            let (at, payload) = if next_line as u64 > line {
                (self.vim_line_start(next_line), format!("{text}\n"))
            } else {
                (self.doc_len(), format!("\n{text}"))
            };
            self.set_selection(Selection::caret(ByteOffset(at as u64)));
            let changed = self.insert(&payload);
            self.set_selection(Selection::caret(ByteOffset(at as u64)));
            return changed;
        }
        let line_end = self.line_end(self.line_of(self.clamp_offset(head)));
        let at = if after && head < line_end {
            let next = head + 1;
            if next < self.doc_len() && self.is_boundary(next) {
                next
            } else {
                head
            }
        } else {
            head
        };
        self.set_selection(Selection::caret(ByteOffset(at as u64)));
        self.insert(&self.vim_register.clone())
    }

    /// Applica un messaggio. Restituisce `true` se lo stato è cambiato.
    pub fn handle(&mut self, message: Message) -> bool {
        if matches!(
            message,
            Message::Click { .. }
                | Message::SelectWord { .. }
                | Message::SelectSentence { .. }
                | Message::SelectParagraph { .. }
                | Message::Key(_)
        ) {
            self.rectangle = None;
        }
        match message {
            Message::ContextMenu { .. }
            | Message::Hover { .. }
            | Message::MouseUp
            | Message::ToggleBreakpoint { .. } => false,
            Message::MiddleClick { line, column } => {
                let at = self.byte_at_column(self.clamp_line(line), column as usize);
                self.goal_column = None;
                self.extra_selections.clear();
                self.move_head(at, false);
                true
            }
            Message::DropText { line, column, copy } => {
                let at = self.byte_at_column(self.clamp_line(line), column as usize);
                self.move_selection_to(ByteOffset(at as u64), copy)
            }
            Message::ScrollToRow(row) => self.scroll_to_row(row),
            Message::ScrollToColumn(column) => self.scroll_to_column(column),
            Message::RectStart {
                line,
                column,
                extend,
            } => {
                let anchor = if extend {
                    self.cursor_position()
                } else {
                    (self.clamp_line(line) as u64, column)
                };
                self.select_rectangle(anchor, (line, column));
                true
            }
            Message::RectDrag { line, column } => {
                let anchor = self
                    .rectangle
                    .map_or_else(|| self.cursor_position(), |corners| corners[0]);
                self.select_rectangle(anchor, (line, column));
                true
            }
            Message::RectKey(key) => {
                if !self.keyboard_enabled {
                    return false;
                }
                let [anchor, (mut line, mut column)] = self.rectangle.unwrap_or_else(|| {
                    let at = self.cursor_position();
                    [at, at]
                });
                match key {
                    Key::Up => line = line.saturating_sub(1),
                    Key::Down => line += 1,
                    Key::Left => column = column.saturating_sub(1),
                    Key::Right => column += 1,
                    _ => return false,
                }
                self.select_rectangle(anchor, (line, column));
                true
            }
            Message::Click {
                line,
                column,
                extend,
            } => {
                let at = self.byte_at_column(self.clamp_line(line), column as usize);
                self.goal_column = None;
                self.extra_selections.clear();
                self.move_head(at, extend);
                self.ensure_cursor_visible();
                true
            }
            Message::SelectWord { line, column } => {
                let line = self.clamp_line(line);
                let at = self.clamp_offset(self.byte_at_column(line, column as usize));
                let is_word = |c: char| c.is_alphanumeric() || c == '_';
                let char_at = self.char_at(at);
                let range = if char_at.is_some_and(is_word) {
                    self.word_range_at(at)
                } else if at == self.line_end(line) && at > self.line_starts.get(line) {
                    // Fine riga/testo (nessun carattere-parola in `at`):
                    // vale il carattere subito prima, sulla stessa riga,
                    // solo se è un carattere-parola.
                    let previous = self.prev_boundary(at);
                    let prev_is_word = previous >= self.line_starts.get(line)
                        && previous < at
                        && self.slice(previous, at).chars().next().is_some_and(is_word);
                    if prev_is_word {
                        self.word_range_at(at)
                    } else {
                        None
                    }
                } else {
                    None
                };
                let before = self.selection;
                let had_extras = !self.extra_selections.is_empty();
                self.goal_column = None;
                self.extra_selections.clear();
                let selected_word = range.is_some_and(|(start, end)| start < end);
                if let Some((start, end)) = range.filter(|(start, end)| start < end) {
                    self.selection = Selection {
                        anchor: ByteOffset(start as u64),
                        head: ByteOffset(end as u64),
                    };
                } else {
                    self.selection = Selection::caret(ByteOffset(at as u64));
                }
                self.ensure_cursor_visible();
                selected_word || had_extras || before != self.selection
            }
            Message::SelectSentence { line, column }
            | Message::SelectParagraph { line, column } => {
                let sentence = matches!(message, Message::SelectSentence { .. });
                let line = self.clamp_line(line);
                let at = self.clamp_offset(self.byte_at_column(line, column as usize));
                let (start, end) = if sentence {
                    self.sentence_range_at(at)
                } else {
                    self.paragraph_range_at(at)
                };
                let before = self.selection;
                let had_extras = !self.extra_selections.is_empty();
                self.goal_column = None;
                self.extra_selections.clear();
                if start < end {
                    self.selection = Selection {
                        anchor: ByteOffset(start as u64),
                        head: ByteOffset(end as u64),
                    };
                } else {
                    self.selection = Selection::caret(ByteOffset(at as u64));
                }
                self.ensure_cursor_visible();
                had_extras || before != self.selection
            }
            Message::Drag { line, column } => {
                let at = self.byte_at_column(self.clamp_line(line), column as usize);
                self.goal_column = None;
                self.move_head(at, true);
                self.ensure_cursor_visible();
                true
            }
            Message::Scroll { lines } => self.scroll(lines),
            Message::Zoom(delta) => {
                // Stesse proporzioni di settings::apply_metrics.
                let size = (self.metrics.font_size + delta as f32).clamp(6.0, 96.0);
                if (size - self.metrics.font_size).abs() < f32::EPSILON {
                    return false;
                }
                self.metrics.set_point_size(size);
                true
            }
            Message::ToggleFold { line } => self.toggle_fold(line as usize),
            Message::Key(input) => {
                if !self.keyboard_enabled {
                    return false;
                }
                if self.vim_enabled
                    && (self.vim_mode != VimMode::Insert || input.key == Key::Escape)
                {
                    let changed = self.vim_action(input);
                    self.ensure_cursor_visible();
                    return changed;
                }
                let changed = self.key(input);
                self.ensure_cursor_visible();
                changed
            }
        }
    }

    /// Imposta la selezione primaria (gli estremi vengono riportati su
    /// confini validi) e rimuove gli eventuali cursori extra.
    pub fn set_selection(&mut self, selection: Selection) {
        self.rectangle = None;
        self.extra_selections.clear();
        self.selection = Selection {
            anchor: ByteOffset(self.clamp_offset(selection.anchor.0 as usize) as u64),
            head: ByteOffset(self.clamp_offset(selection.head.0 as usize) as u64),
        };
        self.goal_column = None;
        self.ensure_cursor_visible();
    }

    /// Sostituisce la selezione con `text` (una transazione).
    /// Una selezione per riga fra le due colonne; le righe corte si fermano
    /// alla loro fine (niente spazio virtuale, come upstream).
    fn select_rectangle(&mut self, anchor: (u64, u64), head: (u64, u64)) {
        let head = (self.clamp_line(head.0) as u64, head.1);
        let (top, bottom) = (anchor.0.min(head.0), anchor.0.max(head.0));
        let mut extras = Vec::new();
        for line in top..=bottom {
            let selection = Selection {
                anchor: self.offset_for(line, anchor.1),
                head: self.offset_for(line, head.1),
            };
            if line == head.0 {
                self.selection = selection;
            } else {
                extras.push(selection);
            }
        }
        self.extra_selections = extras;
        self.rectangle = Some([anchor, head]);
        self.goal_column = None;
        self.ensure_cursor_visible();
    }

    pub fn is_rectangular(&self) -> bool {
        self.rectangle.is_some() && !self.extra_selections.is_empty()
    }

    /// Testo di tutte le selezioni, dall'alto in basso, una per riga.
    pub fn copy_text(&self) -> String {
        if self.extra_selections.is_empty() {
            return self.selected_text().to_string();
        }
        let mut ranges = self.selection_ranges();
        ranges.sort_unstable();
        let parts: Vec<&str> = ranges
            .iter()
            .map(|(start, end)| self.slice(*start, *end))
            .collect();
        if parts.iter().all(|part| part.is_empty()) {
            String::new()
        } else {
            parts.join("\n")
        }
    }

    /// Cancella il contenuto di tutte le selezioni (Taglia).
    pub fn delete_selected(&mut self) -> bool {
        if self.extra_selections.is_empty() {
            return self.insert("");
        }
        let empty = vec![String::new(); self.selection_count()];
        self.replace_selections_with(&empty)
    }

    /// Incolla un blocco copiato in rettangolo: una riga del blocco per riga
    /// del documento, tutte alla colonna del cursore.
    pub fn paste_rectangle(&mut self, block: &str) -> bool {
        self.extra_selections.clear();
        let start = self.selection.start();
        let (line, column) = self.cursor_position_of(start);
        let (end_line, _) = self.cursor_position_of(self.selection.end());
        // Materializza solo per il calcolo dell'incolla rettangolare.
        let mut text = self.whole().to_string();
        let mut edits = Vec::new();
        let count = self.line_starts.len() as u64;
        let mut tail = String::new();
        for (index, part) in block.split('\n').enumerate() {
            let target = line + index as u64;
            if target < count {
                let at = self.offset_for(target, column).0 as usize;
                let have = self.cursor_position_of(ByteOffset(at as u64)).1;
                let pad = " ".repeat(column.saturating_sub(have) as usize);
                edits.push((at, format!("{pad}{part}")));
            } else {
                tail.push('\n');
                tail.push_str(&" ".repeat(column as usize));
                tail.push_str(part);
            }
        }
        // Dal fondo: le posizioni precedenti restano valide.
        text.push_str(&tail);
        for (at, part) in edits.iter().rev() {
            text.insert_str(*at, part);
        }
        // La selezione sparisce insieme all'inserimento (stessa riga).
        if line == end_line && !self.selection.is_empty() {
            let from = start.0 as usize + edits.first().map_or(0, |(_, part)| part.len());
            let length = (self.selection.end().0 - start.0) as usize;
            text.replace_range(from..from + length, "");
        }
        let len = self.doc_len();
        let changed = self.replace(0, len, &text);
        let caret = self.offset_for(line, column);
        self.set_selection(Selection::caret(caret));
        changed
    }

    /// La cella (riga, colonna di visualizzazione) cade dentro la
    /// selezione principale non vuota: lì un clic inizia a trascinare.
    pub fn is_in_selection(&self, line: u64, column: u64) -> bool {
        if self.selection.is_empty()
            || !self.extra_selections.is_empty()
            || self.rectangle.is_some()
        {
            return false;
        }
        let line = self.clamp_line(line);
        let at = self.byte_at_column(line, column as usize) as u64;
        // Oltre la fine della riga la cella non è testo selezionato.
        let (_, end_column) = self.cursor_position_of(ByteOffset(self.line_end(line) as u64));
        column < end_column + 1 && at >= self.selection.start().0 && at < self.selection.end().0
    }

    /// Sposta (o con `copy` duplica) il testo selezionato in `at`, in un
    /// solo passo di annullamento; il testo resta selezionato nella nuova
    /// posizione. Rilasciato dentro la selezione stessa non cambia nulla.
    pub fn move_selection_to(&mut self, at: ByteOffset, copy: bool) -> bool {
        let (start, end) = (
            self.selection.start().0 as usize,
            self.selection.end().0 as usize,
        );
        let at = (at.0 as usize).min(self.doc_len());
        if start == end || (at >= start && at <= end && !copy) {
            self.set_selection(Selection::caret(ByteOffset(at as u64)));
            return false;
        }
        let moved = self.slice(start, end).to_string();
        let len = moved.len();
        self.extra_selections.clear();
        self.break_undo_group();
        let (from, to, replacement, selected_from) = if copy {
            (at, at, moved, at)
        } else if at < start {
            (at, end, format!("{moved}{}", self.slice(at, start)), at)
        } else {
            (
                start,
                at,
                format!("{}{moved}", self.slice(end, at)),
                at - len,
            )
        };
        let changed = self.replace(from, to, &replacement);
        self.break_undo_group();
        self.set_selection(Selection {
            anchor: ByteOffset(selected_from as u64),
            head: ByteOffset((selected_from + len) as u64),
        });
        changed
    }

    pub fn insert(&mut self, text: &str) -> bool {
        let (start, end) = self.selected_range();
        self.replace(start, end, text)
    }

    /// Sostituisce `start..end` (byte) come passo undo a sé: non si fonde
    /// con la digitazione vicina e l'annullamento riporta la selezione che
    /// c'era prima. Per le riscritture automatiche (formattazione al
    /// salvataggio), che non devono buttare la cronologia.
    pub fn replace_as_step(&mut self, start: usize, end: usize, text: &str) -> bool {
        self.buffer.break_undo_group();
        let changed = self.replace(start, end, text);
        self.buffer.break_undo_group();
        changed
    }

    /// Digitazione in overwrite: sostituisce il passo di carattere
    /// sotto il cursore; a fine riga/testo (o sul terminatore)
    /// inserisce normalmente.
    fn insert_overwriting(&mut self, text: &str) -> bool {
        let head = self.selection.head.0 as usize;
        if head >= self.doc_len() {
            return self.insert(text);
        }
        let next = self.next_boundary(head);
        if self.slice(head, next).starts_with(['\r', '\n']) {
            return self.insert(text);
        }
        self.replace(head, next, text)
    }

    pub fn undo(&mut self) -> bool {
        if !self.buffer.undo() {
            return false;
        }
        // Modifiche appena applicate: l'inverso della transazione passata
        // sullo stack di redo, in coordinate del testo prima dell'undo.
        let applied = self
            .buffer
            .redo_top()
            .map(|transaction| transaction.inverse.clone())
            .unwrap_or_default();
        let pair = self.undo_selections.pop();
        if let Some(pair) = pair.clone() {
            self.redo_selections.push(pair);
        }
        self.after_history(&applied, pair.map(|(before, _)| before));
        true
    }

    pub fn redo(&mut self) -> bool {
        if !self.buffer.redo() {
            return false;
        }
        let applied = self
            .buffer
            .undo_top()
            .map(|transaction| transaction.edits.clone())
            .unwrap_or_default();
        let pair = self.redo_selections.pop();
        if let Some(pair) = pair.clone() {
            self.undo_selections.push(pair);
        }
        self.after_history(&applied, pair.map(|(_, after)| after));
        true
    }

    /// Dopo undo/redo: aggiornamento incrementale con le sole modifiche
    /// applicate (prima: copia e riscansione di tutto il testo, 2,6 s su
    /// 1 GB). Le pieghe si azzerano come prima.
    fn after_history(&mut self, applied: &[Edit], selection: Option<SelectionSet>) {
        // Undo/redo ripristinano testi diversi: gli intervalli in
        // byte dei marchi non sono più affidabili, vanno rimossi.
        self.marks.clear();
        let mut edits: Vec<(usize, usize, &str)> = applied
            .iter()
            .map(|edit| {
                (
                    edit.start.0 as usize,
                    edit.end.0 as usize,
                    edit.text.as_str(),
                )
            })
            .collect();
        edits.sort_by_key(|&(start, end, _)| (start, end));
        if edits.is_empty() {
            self.refresh();
        } else {
            self.refresh_from_inner(&edits, true);
        }
        self.revision += 1;
        self.goal_column = None;
        let selection = selection.unwrap_or_else(|| self.selections_state());
        self.restore_selections(selection);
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
            // Esc collassa i cursori extra sul primario (true se ne
            // rimossi); senza extra resta libero per la shell.
            Key::Escape => self.clear_extra_selections(),
            Key::Insert => {
                self.overwrite = !self.overwrite;
                true
            }
            Key::Text(text) if ctrl => match text.to_lowercase().as_str() {
                // Solo Ctrl+Y rifà (upstream); Ctrl+Shift+Z non è mappato.
                "z" if !shift => self.undo(),
                "y" => self.redo(),
                "a" => {
                    self.selection = Selection {
                        anchor: ByteOffset(0),
                        head: ByteOffset(self.doc_len() as u64),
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
                if !self.extra_selections.is_empty() {
                    let texts = vec![text.clone(); self.selection_count()];
                    return self.replace_selections_with(&texts);
                }
                // Overwrite: solo cursore singolo senza selezione;
                // con selezione vale la sostituzione normale.
                if self.overwrite && self.selection.is_empty() {
                    return self.insert_overwriting(&text);
                }
                if self.smart_typography && text.chars().count() == 1 {
                    let c = text.chars().next().unwrap_or_default();
                    if let Some(changed) = self.smart_typo(c) {
                        return changed;
                    }
                }
                if self.auto_close && text.chars().count() == 1 {
                    let open = text.chars().next().unwrap_or_default();
                    if matches!(open, ')' | ']' | '}') {
                        let head = self.selection.head.0 as usize;
                        if self.char_at(head) == Some(open) {
                            let next = head + open.len_utf8();
                            self.set_selection(Selection::caret(ByteOffset(next as u64)));
                            return true;
                        }
                    }
                    if let Some(close) = closing_for(open) {
                        let (start, end) = self.selected_range();
                        if start != end {
                            let selected = self.slice(start, end).to_string();
                            return self.replace(start, end, &format!("{open}{selected}{close}"));
                        }
                        let head = self.selection.head.0 as usize;
                        if self.starts_with_at(head, close) {
                            let next = head + close.len();
                            self.set_selection(Selection::caret(ByteOffset(next as u64)));
                            return true;
                        }
                        let previous = self.char_before(head);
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
                let plans: Vec<(String, usize)> = self
                    .all_selections()
                    .iter()
                    .map(|selection| self.enter_text(selection, eol))
                    .collect();
                let texts: Vec<String> = plans.iter().map(|(text, _)| text.clone()).collect();
                let carets: Vec<usize> = plans.iter().map(|(_, caret)| *caret).collect();
                // Il percorso a cursore singolo resta `insert` (segna i
                // marchi); solo un cursore tra parentesi da dividere
                // (caret prima della fine del testo inserito) o il
                // multi-cursore passano dalla sostituzione con caret
                // espliciti, sempre in un'unica transazione.
                if !self.extra_selections.is_empty()
                    || carets
                        .iter()
                        .zip(&texts)
                        .any(|(caret, text)| *caret != text.len())
                {
                    self.replace_selections_with_carets(&texts, &carets)
                } else {
                    self.insert(&texts[0])
                }
            }
            Key::Tab if shift => self.dedent_lines(),
            Key::Tab => {
                // Con più cursori o una selezione su più righe Tab
                // rientra le righe coinvolte invece di sostituire
                // la selezione; altrimenti inserisce tab/spazi.
                let multiline = {
                    let (start, end) = self.selected_range();
                    start != end
                        && self.line_of(self.clamp_offset(start))
                            != self.line_of(self.clamp_offset(end))
                };
                if self.selection_count() > 1 || multiline {
                    return self.indent_lines();
                }
                if self.use_tabs {
                    self.insert("\t")
                } else {
                    self.insert(&" ".repeat(self.metrics.tab_width.max(1)))
                }
            }
            Key::Backspace => {
                if !self.extra_selections.is_empty() {
                    return self.delete_selections_multi(true, ctrl);
                }
                let (start, end) = self.selected_range();
                if start != end {
                    self.replace(start, end, "")
                } else if ctrl {
                    let target = self.prev_word_boundary(start);
                    if target < start {
                        self.replace(target, start, "")
                    } else {
                        false
                    }
                } else if start > 0 {
                    self.replace(self.prev_boundary(start), start, "")
                } else {
                    false
                }
            }
            Key::Delete => {
                if !self.extra_selections.is_empty() {
                    return self.delete_selections_multi(false, ctrl);
                }
                let (start, end) = self.selected_range();
                if start != end {
                    self.replace(start, end, "")
                } else if ctrl {
                    let target = self.next_word_boundary(start);
                    if target > start {
                        self.replace(start, target, "")
                    } else {
                        false
                    }
                } else if start < self.doc_len() {
                    self.replace(start, self.next_boundary(start), "")
                } else {
                    false
                }
            }
            Key::Left => {
                self.goal_column = None;
                let targets: Vec<usize> = self
                    .all_selections()
                    .iter()
                    .map(|selection| {
                        if ctrl {
                            self.prev_word_boundary(selection.head.0 as usize)
                        } else if !shift && !selection.is_empty() {
                            selection.start().0 as usize
                        } else {
                            self.prev_boundary(selection.head.0 as usize)
                        }
                    })
                    .collect();
                self.move_selections(targets, shift)
            }
            Key::Right => {
                self.goal_column = None;
                let targets: Vec<usize> = self
                    .all_selections()
                    .iter()
                    .map(|selection| {
                        if ctrl {
                            self.next_word_boundary(selection.head.0 as usize)
                        } else if !shift && !selection.is_empty() {
                            selection.end().0 as usize
                        } else {
                            self.next_boundary(selection.head.0 as usize)
                        }
                    })
                    .collect();
                self.move_selections(targets, shift)
            }
            Key::Up => self.move_vertical_any(-1, shift),
            Key::Down => self.move_vertical_any(1, shift),
            Key::PageUp => {
                let page = self.page();
                self.top_line = self.top_line.saturating_sub(page);
                self.move_vertical_any(-(page as isize), shift)
            }
            Key::PageDown => {
                let page = self.page();
                self.top_line = (self.top_line + page).min(self.max_top_line());
                self.move_vertical_any(page as isize, shift)
            }
            Key::Home => {
                self.goal_column = None;
                let targets: Vec<usize> = self
                    .all_selections()
                    .iter()
                    .map(|selection| {
                        if ctrl {
                            0
                        } else {
                            self.line_starts
                                .get(self.line_of(selection.head.0 as usize))
                        }
                    })
                    .collect();
                self.move_selections(targets, shift)
            }
            Key::End => {
                self.goal_column = None;
                let targets: Vec<usize> = self
                    .all_selections()
                    .iter()
                    .map(|selection| {
                        if ctrl {
                            self.clamp_offset(self.doc_len())
                        } else {
                            self.line_end(self.line_of(selection.head.0 as usize))
                        }
                    })
                    .collect();
                self.move_selections(targets, shift)
            }
        }
    }

    fn page(&self) -> usize {
        self.viewport.get().0.saturating_sub(1).max(1)
    }

    /// Applica la tipografia intelligente al carattere appena digitato.
    /// `None` = il carattere va inserito normalmente. Salta codice e LaTeX.
    fn smart_typo(&mut self, c: char) -> Option<bool> {
        if !matches!(c, '-' | '.' | '"' | '\'') {
            return None;
        }
        let head = self.selection.head.0 as usize;
        let line = self.line_of(head);
        let start = self.line_starts.get(line);
        let prefix = self.slice(start, head);
        let stripped = self.line_text(line as u64).trim_start();
        // Blocchi di codice Markdown o righe rientrate a mano.
        if stripped.starts_with("```") || prefix.starts_with('\t') || prefix.starts_with("    ") {
            return None;
        }
        // In LaTeX sorgente non si toccano virgolette, trattini e puntini:
        // sono sintassi (`--`, `...`, `"` nei pacchetti babel) e non prosa.
        #[cfg(feature = "highlight")]
        if self.highlight_mode() == HighlightMode::Latex {
            return None;
        }
        let before = |n: usize| -> Option<char> {
            let slice = &prefix[..prefix.len().saturating_sub(n)];
            slice.chars().next_back()
        };
        match c {
            '-' => {
                let last = before(0)?;
                if last == '–' {
                    let from = head.saturating_sub('–'.len_utf8());
                    return Some(self.replace(from, head, "—"));
                }
                if last == '-' {
                    let from = head.saturating_sub(1);
                    return Some(self.replace(from, head, "–"));
                }
                if prefix.ends_with("--") {
                    let from = head.saturating_sub(2);
                    return Some(self.replace(from, head, "—"));
                }
                None
            }
            '.' => {
                if prefix.ends_with("..") {
                    let from = head.saturating_sub(2);
                    return Some(self.replace(from, head, "…"));
                }
                None
            }
            '"' => {
                let close = before(0).is_some_and(|p| {
                    p.is_alphanumeric() || matches!(p, '.' | '!' | '?' | ',' | ';' | '\'' | '’')
                });
                let quote = if close { "”" } else { "“" };
                Some(self.replace(head, head, quote))
            }
            '\'' => {
                let close = before(0).is_some_and(|p| {
                    p.is_alphanumeric() || matches!(p, '.' | '!' | '?' | ',' | ';' | '”' | '’')
                });
                let quote = if close { "’" } else { "‘" };
                Some(self.replace(head, head, quote))
            }
            _ => None,
        }
    }

    fn move_head(&mut self, at: usize, extend: bool) -> bool {
        let before = self.selection;
        self.selection.head = ByteOffset(at as u64);
        if !extend {
            self.selection.anchor = self.selection.head;
        }
        self.selection != before
    }

    /// Applica nuovi `head` (uno per selezione, primaria per prima). Con
    /// `extend` gli ancoraggi restano fermi (Shift); altrimenti la selezione
    /// collassa sul cursore.
    fn move_selections(&mut self, targets: Vec<usize>, extend: bool) -> bool {
        if targets.len() != self.selection_count() {
            return false;
        }
        let mut changed = false;
        let mut all = self.all_selections();
        for (selection, at) in all.iter_mut().zip(targets) {
            let new = if extend {
                Selection {
                    anchor: selection.anchor,
                    head: ByteOffset(at as u64),
                }
            } else {
                Selection::caret(ByteOffset(at as u64))
            };
            if new != *selection {
                changed = true;
            }
            *selection = new;
        }
        self.selection = all.remove(0);
        self.extra_selections = all;
        self.goal_column = None;
        changed
    }

    /// Colonne desiderate: la primaria conserva `goal_column` tra un tasto e
    /// l'altro; gli extra ripartono dalla loro colonna corrente.
    fn move_vertical_any(&mut self, delta: isize, extend: bool) -> bool {
        if self.extra_selections.is_empty() {
            return self.move_vertical(delta, extend);
        }
        let mut changed = self.move_vertical(delta, extend);
        let extras = self.extra_selections.clone();
        let mut new_extras = Vec::with_capacity(extras.len());
        for selection in extras {
            let target = self.vertical_target(selection.head.0 as usize, delta, None);
            let new = if extend {
                Selection {
                    anchor: selection.anchor,
                    head: ByteOffset(target as u64),
                }
            } else {
                Selection::caret(ByteOffset(target as u64))
            };
            if new != selection {
                changed = true;
            }
            new_extras.push(new);
        }
        self.extra_selections = new_extras;
        changed
    }

    fn move_vertical(&mut self, delta: isize, extend: bool) -> bool {
        let head = self.selection.head.0 as usize;
        let line = self.line_of(head);
        let goal = self.goal_column.unwrap_or_else(|| {
            if self.word_wrap {
                let row_in_line = self.visual_row_within_line(line, head);
                self.display_column(line, head)
                    .saturating_sub(self.visual_row_start(line as u64, row_in_line) as usize)
            } else {
                self.display_column(line, head)
            }
        });
        self.goal_column = Some(goal);
        let at = self.vertical_target(head, delta, Some(goal));
        self.move_head(at, extend)
    }

    /// Byte destinazione spostandosi di `delta` righe da `head`.
    fn vertical_target(&self, head: usize, delta: isize, goal: Option<usize>) -> usize {
        let head = self.clamp_offset(head);
        let line = self.line_of(head);
        if self.word_wrap {
            let row_in_line = self.visual_row_within_line(line, head);
            let row_column = self
                .display_column(line, head)
                .saturating_sub(self.visual_row_start(line as u64, row_in_line) as usize);
            let goal = goal.unwrap_or(row_column);
            let current = self.visual_row_for_line(line as u64) + row_in_line;
            let total = self.visual_line_count().saturating_sub(1);
            let target_visual = current.saturating_add_signed(delta as i64).min(total);
            let (target_line, target_row) = self.line_at_visual_row(target_visual);
            if target_line == line as u64 && target_row == row_in_line {
                return head;
            }
            return self.byte_at_visual_row_column(target_line as usize, target_row, goal);
        }
        let goal = goal.unwrap_or_else(|| self.display_column(line, head));
        let target = line
            .saturating_add_signed(delta)
            .min(self.line_starts.len() - 1);
        if target == line {
            head
        } else {
            self.byte_at_column(target, goal)
        }
    }

    // ----- multi-cursore: testo ------------------------------------------

    fn selections_state(&self) -> SelectionSet {
        SelectionSet {
            primary: self.selection,
            extras: self.extra_selections.clone(),
        }
    }

    fn restore_selections(&mut self, set: SelectionSet) {
        let primary = Selection {
            anchor: ByteOffset(self.clamp_offset(set.primary.anchor.0 as usize) as u64),
            head: ByteOffset(self.clamp_offset(set.primary.head.0 as usize) as u64),
        };
        let extras = set
            .extras
            .into_iter()
            .map(|selection| Selection {
                anchor: ByteOffset(self.clamp_offset(selection.anchor.0 as usize) as u64),
                head: ByteOffset(self.clamp_offset(selection.head.0 as usize) as u64),
            })
            .collect();
        self.selection = primary;
        self.extra_selections = extras;
        self.goal_column = None;
    }

    /// Sostituisce ogni selezione con il testo corrispondente, in una sola
    /// transazione. Usa la posizione di ogni selezione per ricalcolare i
    /// cursori dopo le modifiche.
    fn replace_selections_with(&mut self, texts: &[String]) -> bool {
        let carets: Vec<usize> = texts.iter().map(String::len).collect();
        self.replace_selections_with_carets(texts, &carets)
    }

    /// Come [`Self::replace_selections_with`], ma ogni caret finisce a
    /// `carets[i]` byte dentro il testo inserito per la selezione `i`
    /// (Invio tra parentesi: caret sulla riga centrale).
    fn replace_selections_with_carets(&mut self, texts: &[String], carets: &[usize]) -> bool {
        if texts.len() != self.selection_count() || carets.len() != texts.len() {
            return false;
        }
        let entries: Vec<(usize, usize, usize, String, usize)> = self
            .all_selections()
            .iter()
            .enumerate()
            .map(|(index, selection)| {
                (
                    selection.start().0 as usize,
                    selection.end().0 as usize,
                    index,
                    texts[index].clone(),
                    carets[index],
                )
            })
            .collect();
        self.apply_entries(entries)
    }

    fn delete_selections_multi(&mut self, backspace: bool, word: bool) -> bool {
        let len = self.doc_len();
        let mut entries = Vec::with_capacity(self.selection_count());
        let mut changed = false;
        for (index, selection) in self.all_selections().iter().enumerate() {
            let (start, end) = (selection.start().0 as usize, selection.end().0 as usize);
            let (from, to) = if start != end {
                changed = true;
                (start, end)
            } else if backspace {
                let from = if word {
                    self.prev_word_boundary(start)
                } else {
                    self.prev_boundary(start)
                };
                if from < start {
                    changed = true;
                }
                (from, start)
            } else if end < len || word {
                let to = if word {
                    self.next_word_boundary(end)
                } else {
                    self.next_boundary(end)
                };
                if to > end {
                    changed = true;
                }
                (end, to)
            } else {
                (end, end)
            };
            entries.push((from, to, index, String::new(), 0));
        }
        if !changed {
            return false;
        }
        self.apply_entries(entries)
    }

    /// Righe toccate da ogni selezione: per una selezione non vuota
    /// che finisce a colonna 0 la riga finale è esclusa; un cursore
    /// vuoto tocca la sua riga.
    fn lines_touched_by_selections(&self) -> BTreeSet<usize> {
        let mut lines = BTreeSet::new();
        for selection in self.all_selections() {
            let start = self.clamp_offset(selection.start().0 as usize);
            let end = self.clamp_offset(selection.end().0 as usize);
            let first = self.line_of(start);
            let mut last = self.line_of(end);
            if end > start && last > first && end == self.line_starts.get(last) {
                last -= 1;
            }
            for line in first..=last {
                lines.insert(line);
            }
        }
        lines
    }

    /// Testo inserito da Invio per una selezione e offset del caret
    /// dentro il testo inserito. Con auto-indent: copia il rientro
    /// della riga; se prima del caret l'ultimo carattere non-spazio è
    /// `{`/`[`/`(` aggiunge un'unità, se dopo è `}`/`]`/`)` toglie
    /// un'unità e, tra una coppia `{|}`, apre tre righe col caret in
    /// mezzo. Senza auto-indent (o senza parentesi) resta il
    /// comportamento storico: `eol` più rientro invariato.
    fn enter_text(&self, selection: &Selection, eol: &str) -> (String, usize) {
        if !self.auto_indent {
            return (eol.to_string(), eol.len());
        }
        let head = self.clamp_offset(selection.head.0 as usize);
        let line = self.line_of(head);
        let start = self.line_starts.get(line);
        let indent: String = self
            .slice(start, head)
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .collect();
        let before = self
            .slice(start, head)
            .chars()
            .rev()
            .find(|c| !c.is_whitespace());
        let after = self
            .slice(head, self.line_end(line))
            .chars()
            .find(|c| !c.is_whitespace());
        let unit = self.indent_unit();
        let opener = before.filter(|c| matches!(c, '{' | '[' | '('));
        // Coppia da dividere: `{|}` diventa tre righe, caret in mezzo.
        if let Some(open) = opener
            && after == closing_for(open).and_then(|close| close.chars().next())
        {
            let text = format!("{eol}{indent}{unit}{eol}{indent}");
            let caret = eol.len() + indent.len() + unit.len();
            return (text, caret);
        }
        if after.is_some_and(|c| matches!(c, '}' | ']' | ')')) {
            let text = format!("{eol}{}", self.dedent_one_unit(&indent));
            let caret = text.len();
            return (text, caret);
        }
        let text = match opener {
            Some(_) => format!("{eol}{indent}{unit}"),
            None => format!("{eol}{indent}"),
        };
        let caret = text.len();
        (text, caret)
    }

    /// Togle un'unità di rientro da `indent` (minimo stringa vuota):
    /// una tabulazione finale, o fino a `tab_width` spazi finali.
    fn dedent_one_unit(&self, indent: &str) -> String {
        if let Some(stripped) = indent.strip_suffix('\t') {
            return stripped.to_string();
        }
        let trailing = indent.chars().rev().take_while(|c| *c == ' ').count();
        let remove = trailing.min(self.metrics.tab_width.max(1));
        indent[..indent.len() - remove].to_string()
    }

    fn indent_unit(&self) -> String {
        if self.use_tabs {
            "\t".to_string()
        } else {
            " ".repeat(self.metrics.tab_width.max(1))
        }
    }

    /// Tab con selezione multi-riga o più cursori: aggiunge un
    /// livello di rientro a ogni riga toccata, in una transazione.
    fn indent_lines(&mut self) -> bool {
        let unit = self.indent_unit();
        let edits: Vec<(usize, usize, String)> = self
            .lines_touched_by_selections()
            .iter()
            .map(|&line| {
                let at = self.line_starts.get(line);
                (at, at, unit.clone())
            })
            .collect();
        self.apply_line_edits(edits)
    }

    /// Shift+Tab: toglie un livello di rientro (una tabulazione o
    /// fino a `tab_width` spazi) dalle righe toccate.
    fn dedent_lines(&mut self) -> bool {
        let width = self.metrics.tab_width.max(1);
        let mut edits = Vec::new();
        for line in self.lines_touched_by_selections() {
            let start = self.line_starts.get(line);
            let text = self.slice(start, self.line_end(line));
            let remove = if text.starts_with('\t') {
                1
            } else {
                text.chars().take_while(|c| *c == ' ').count().min(width)
            };
            if remove > 0 {
                edits.push((start, start + remove, String::new()));
            }
        }
        self.apply_line_edits(edits)
    }

    /// Applica edit `(inizio, fine, testo)` ordinati e non sovrapposti come
    /// un solo passo annullabile. `false` se non sono validi per il testo.
    pub fn apply_edits_as_step(&mut self, edits: Vec<(usize, usize, String)>) -> bool {
        self.buffer.break_undo_group();
        let changed = self.apply_line_edits(edits);
        self.buffer.break_undo_group();
        changed
    }

    /// Applica edit ordinati e non sovrapposti in una sola
    /// transazione rimappando le selezioni (ancora e cursore)
    /// attraverso gli edit, invece di collassarle come
    /// [`Self::apply_entries`].
    fn apply_line_edits(&mut self, edits: Vec<(usize, usize, String)>) -> bool {
        let mut previous_end = 0usize;
        for (start, end, _) in &edits {
            if start > end
                || *end > self.doc_len()
                || *start < previous_end
                || !self.is_boundary(*start)
                || !self.is_boundary(*end)
            {
                return false;
            }
            previous_end = *end;
        }
        if !edits
            .iter()
            .any(|(start, end, text)| start != end || !text.is_empty())
        {
            return false;
        }
        let before = self.selections_state();
        let depth_before = self.buffer.undo_depth();
        let buffer_edits: Vec<Edit> = edits
            .iter()
            .map(|(start, end, text)| {
                Edit::replace(ByteOffset(*start as u64), ByteOffset(*end as u64), text)
            })
            .collect();
        if self.buffer.apply_silent(buffer_edits).is_err() {
            return false;
        }
        let spans: Vec<(usize, usize, &str)> = edits
            .iter()
            .map(|(start, end, text)| (*start, *end, text.as_str()))
            .collect();
        self.refresh_from_inner(&spans, true);
        self.revision += 1;
        self.goal_column = None;
        let map = |offset: usize| -> usize {
            let mut delta: i64 = 0;
            for (start, end, text) in &edits {
                if offset < *start {
                    break;
                }
                if start == end {
                    // Inserimento (rientro): chi sta sul punto si
                    // sposta dopo il testo inserito.
                    delta += text.len() as i64;
                } else if offset > *start && offset < *end {
                    return (*start as i64 + delta).max(0) as usize;
                } else if offset >= *end {
                    delta += text.len() as i64 - (*end - *start) as i64;
                }
            }
            (offset as i64 + delta).max(0) as usize
        };
        let map_selection = |selection: &Selection| Selection {
            anchor: ByteOffset(self.clamp_offset(map(selection.anchor.0 as usize)) as u64),
            head: ByteOffset(self.clamp_offset(map(selection.head.0 as usize)) as u64),
        };
        let mut all: Vec<Selection> = self.all_selections().iter().map(map_selection).collect();
        self.selection = all.remove(0);
        self.extra_selections = all;
        let after = self.selections_state();
        self.record_undo(before, after, depth_before);
        true
    }

    /// Ogni voce è `(start, end, indice, testo, caret)`: dopo
    /// l'applicazione il caret dell'indice `indice` sta a `caret` byte
    /// dall'inizio del testo inserito in quella voce.
    fn apply_entries(&mut self, mut entries: Vec<(usize, usize, usize, String, usize)>) -> bool {
        entries.sort_unstable_by_key(|(start, end, _, _, _)| (*start, *end));
        let mut previous_end = 0usize;
        for (start, end, _, _, _) in &entries {
            if start > end
                || *end > self.doc_len()
                || *start < previous_end
                || !self.is_boundary(*start)
                || !self.is_boundary(*end)
            {
                return false;
            }
            previous_end = *end;
        }
        if !entries
            .iter()
            .any(|(start, end, _, text, _)| start != end || !text.is_empty())
        {
            return false;
        }
        let before = self.selections_state();
        let edits: Vec<Edit> = entries
            .iter()
            .map(|(start, end, _, text, _)| {
                Edit::replace(ByteOffset(*start as u64), ByteOffset(*end as u64), text)
            })
            .collect();
        let mut carets = vec![0usize; entries.len()];
        let mut delta: i64 = 0;
        for (start, end, index, text, caret) in &entries {
            let post_start = (*start as i64 + delta) as usize;
            carets[*index] = post_start + (*caret).min(text.len());
            delta += text.len() as i64 - (*end - *start) as i64;
        }
        let depth_before = self.buffer.undo_depth();
        if self.buffer.apply_silent(edits).is_err() {
            return false;
        }
        let spans: Vec<(usize, usize, &str)> = entries
            .iter()
            .map(|(start, end, _, text, _)| (*start, *end, text.as_str()))
            .collect();
        self.refresh_from_inner(&spans, true);
        self.revision += 1;
        self.goal_column = None;
        let mut selections: Vec<Selection> = carets
            .into_iter()
            .map(|offset| Selection::caret(ByteOffset(self.clamp_offset(offset) as u64)))
            .collect();
        self.selection = selections.remove(0);
        self.extra_selections = selections;
        let after = self.selections_state();
        self.record_undo(before, after, depth_before);
        true
    }

    /// Intervalli `(start, end)` di tutte le selezioni.
    fn selection_ranges(&self) -> Vec<(usize, usize)> {
        self.all_selections()
            .iter()
            .map(|selection| (selection.start().0 as usize, selection.end().0 as usize))
            .collect()
    }

    fn occurrences(&self, needle: &str) -> Vec<(usize, usize)> {
        if needle.is_empty() {
            return Vec::new();
        }
        self.whole()
            .match_indices(needle)
            .map(|(start, value)| (start, start + value.len()))
            .collect()
    }

    /// Confine parola indietro (Ctrl+Sinistra): salta i separatori
    /// e poi i caratteri-parola; da dentro una parola va al suo
    /// inizio.
    fn prev_word_boundary(&self, from: usize) -> usize {
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let mut at = self.clamp_offset(from);
        while at > 0 {
            let previous = self.prev_boundary(at);
            let Some(c) = self.slice(previous, at).chars().next() else {
                break;
            };
            if is_word(c) {
                break;
            }
            at = previous;
        }
        while at > 0 {
            let previous = self.prev_boundary(at);
            let Some(c) = self.slice(previous, at).chars().next() else {
                break;
            };
            if !is_word(c) {
                break;
            }
            at = previous;
        }
        at
    }

    /// Confine parola avanti (Ctrl+Destra): salta i separatori e
    /// poi i caratteri-parola; da dentro una parola va alla sua fine.
    fn next_word_boundary(&self, from: usize) -> usize {
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let mut at = self.clamp_offset(from);
        while at < self.doc_len() {
            let next = self.next_boundary(at);
            let Some(c) = self.slice(at, next).chars().next() else {
                break;
            };
            if is_word(c) {
                break;
            }
            at = next;
        }
        while at < self.doc_len() {
            let next = self.next_boundary(at);
            let Some(c) = self.slice(at, next).chars().next() else {
                break;
            };
            if !is_word(c) {
                break;
            }
            at = next;
        }
        at
    }

    /// Intervallo della parola (lettere, cifre, `_`) attorno a `head`.
    /// Paragrafo (blocco senza righe vuote) attorno a `at`, senza
    /// spaziature di testa/coda.
    fn paragraph_range_at(&self, at: usize) -> (usize, usize) {
        let line = self.line_of(at);
        let mut first = line;
        while first > 0 && !self.line_text(first as u64 - 1).trim().is_empty() {
            first -= 1;
        }
        let mut last = line;
        let line_count = self.line_starts.len();
        while last + 1 < line_count && !self.line_text(last as u64 + 1).trim().is_empty() {
            last += 1;
        }
        let mut start = self.line_starts.get(first);
        let mut end = self.line_end(last);
        while start < end && self.char_at(start).is_some_and(char::is_whitespace) {
            start = self.char_at(start).map_or(start, |c| start + c.len_utf8());
        }
        while end > start {
            let previous = self.prev_boundary(end);
            if self
                .slice(previous, end)
                .chars()
                .next()
                .is_some_and(|c| c.is_whitespace())
            {
                end = previous;
            } else {
                break;
            }
        }
        (start, end)
    }

    /// Frase attorno a `at` dentro il suo paragrafo: confini ai
    /// terminatori `.`/`!`/`?` seguiti da spazio o fine paragrafo
    /// (il punto decimale fra cifre non conta) e all'interruzione di
    /// riga LaTeX `\\` (così nelle tabelle la "frase" è la riga).
    /// Senza alcun terminatore nel paragrafo, ricade sulla riga.
    fn sentence_range_at(&self, at: usize) -> (usize, usize) {
        let (start_para, end_para) = self.paragraph_range_at(at);
        if start_para >= end_para || at < start_para || at > end_para {
            return (start_para, end_para);
        }
        let slice = self.slice(start_para, end_para);
        let chars: Vec<(usize, char)> = slice.char_indices().collect();
        let at_rel = at - start_para;
        // Indice esclusivo di fine frase se in `i` inizia un terminatore.
        let terminator_end = |i: usize| -> Option<usize> {
            let (_, c) = chars[i];
            let prev = (i > 0).then(|| chars[i - 1].1);
            let next = chars.get(i + 1).map(|(_, c)| *c);
            if c == '\\' && next == Some('\\') {
                return Some(i + 2);
            }
            if !matches!(c, '.' | '!' | '?') {
                return None;
            }
            if c == '.'
                && prev.is_some_and(|p| p.is_ascii_digit())
                && next.is_some_and(|n| n.is_ascii_digit())
            {
                return None;
            }
            (next.is_none() || next.is_some_and(|n| n.is_whitespace())).then_some(i + 1)
        };
        let mut start = 0usize;
        let mut found_start = false;
        for (i, &(byte_index, _)) in chars.iter().enumerate() {
            if byte_index >= at_rel {
                break;
            }
            if let Some(end) = terminator_end(i) {
                start = end;
                found_start = true;
            }
        }
        if !found_start {
            // Confine debole: riga che segue una riga strutturale
            // (`\begin{...}{...}` chiusa da `}` o da `\\`) inizia una
            // nuova "frase" (la riga di una tabella dopo l'intestazione).
            let at_line = self.line_of(at);
            if at_line > self.line_of(start_para) {
                let previous = self.line_text(at_line as u64 - 1);
                let previous = previous.trim_end();
                if previous.ends_with('}') || previous.ends_with("\\\\") {
                    let line_start = self.line_starts.get(at_line) - start_para;
                    if let Some(at_index) = chars
                        .iter()
                        .position(|(byte, c)| *byte >= line_start && !c.is_whitespace())
                    {
                        start = at_index;
                    }
                }
            }
        }
        while start < chars.len() && chars[start].1.is_whitespace() {
            start += 1;
        }
        let mut end = chars.len();
        let mut found_end = false;
        for (i, &(byte_index, _)) in chars.iter().enumerate() {
            if byte_index >= at_rel
                && let Some(term_end) = terminator_end(i)
            {
                end = term_end;
                found_end = true;
                break;
            }
        }
        if !found_start && !found_end {
            // Nessun terminatore nel paragrafo: la riga è l'unità.
            let line = self.line_of(at);
            let mut start = self.line_starts.get(line);
            let mut end = self.line_end(line);
            while start < end && self.char_at(start).is_some_and(char::is_whitespace) {
                start += self.char_at(start).map_or(1, char::len_utf8);
            }
            while end > start {
                let previous = self.prev_boundary(end);
                if self
                    .slice(previous, end)
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_whitespace())
                {
                    end = previous;
                } else {
                    break;
                }
            }
            return (start, end);
        }
        let to_abs = |index: usize| -> usize {
            if index >= chars.len() {
                end_para
            } else {
                start_para + chars[index].0
            }
        };
        (to_abs(start), to_abs(end))
    }

    fn word_range_at(&self, head: usize) -> Option<(usize, usize)> {
        let head = self.clamp_offset(head);
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let mut start = head;
        while start > 0 {
            let previous = self.prev_boundary(start);
            let Some(c) = self.slice(previous, start).chars().next() else {
                break;
            };
            if is_word(c) {
                start = previous;
            } else {
                break;
            }
        }
        let mut end = head;
        while end < self.doc_len() {
            let next = self.next_boundary(end);
            let Some(c) = self.slice(end, next).chars().next() else {
                break;
            };
            if is_word(c) {
                end = next;
            } else {
                break;
            }
        }
        (start < end).then_some((start, end))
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
        // Le righe fissate in cima non devono coprire il cursore.
        while self.sticky_scroll
            && self.top_line > 0
            && visual < (self.top_line + self.sticky_lines().len()) as u64
        {
            self.top_line -= 1;
        }
        if self.typewriter_mode {
            // Zona morta: entro ±deadzone righe dal centro la vista non
            // si muove; oltre, il cursore torna al centro.
            let half = rows as u64 / 2;
            let low = half.saturating_sub(self.typewriter_deadzone as u64);
            let high = half + self.typewriter_deadzone as u64;
            let offset = visual.saturating_sub(self.top_line as u64);
            if offset < low || offset > high {
                let centered = visual.saturating_sub(half);
                self.top_line = centered.min(self.max_top_line() as u64) as usize;
            }
        }
        // In wrap non esiste scroll orizzontale: la colonna assoluta
        // di una riga lunga farebbe scattare left_column e il disegno
        // delle righe visuali partirebbe dalla colonna sbagliata.
        if self.word_wrap {
            self.left_column = 0;
            return;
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
        let before = self.selections_state();
        let depth_before = self.buffer.undo_depth();
        let edit = Edit::replace(ByteOffset(start as u64), ByteOffset(end as u64), text);
        if self.buffer.apply_silent(vec![edit]).is_err() {
            return false;
        }
        self.refresh_from(&[(start, end, text)]);
        // Riallinea i marchi: quelli prima dell'edit restano, quelli
        // dopo slittano del delta, quelli sovrapposti cadono.
        let delta = text.len() as i64 - (end - start) as i64;
        self.marks.retain_mut(|(mark_start, mark_end, _)| {
            if *mark_end as usize <= start {
                true
            } else if *mark_start as usize >= end {
                *mark_start = (*mark_start as i64 + delta) as u64;
                *mark_end = (*mark_end as i64 + delta) as u64;
                true
            } else {
                false
            }
        });
        self.revision += 1;
        self.goal_column = None;
        self.selection = Selection::caret(ByteOffset((start + text.len()) as u64));
        self.extra_selections.clear();
        let after = self.selections_state();
        self.record_undo(before, after, depth_before);
        true
    }

    /// Registra una coppia di selezioni per undo/redo. Se il buffer ha
    /// raggruppato l'edit (profondità invariata), aggiorna solo lo stato
    /// «dopo» della cima: l'undo del gruppo torna alla selezione iniziale.
    fn record_undo(&mut self, before: SelectionSet, after: SelectionSet, depth_before: usize) {
        // Punto di salvataggio: un edit sopra un salvataggio già
        // annullato (branch) o raggruppato DENTRO la transazione
        // salvata rende lo stato salvato irraggiungibile.
        if let Some(saved) = self.saved_depth
            && (depth_before < saved
                || (self.buffer.undo_depth() == depth_before && depth_before == saved))
        {
            self.saved_depth = None;
        }
        if self.buffer.undo_depth() == depth_before
            && let Some(top) = self.undo_selections.last_mut()
        {
            top.1 = after;
        } else {
            self.undo_selections.push((before, after));
            if self.undo_selections.len() > MAX_HISTORY {
                self.undo_selections.remove(0);
            }
        }
        self.redo_selections.clear();
    }

    // ----- geometria del testo --------------------------------------------

    fn refresh(&mut self) {
        self.wrap_line_cache.replace(WrapLineCache::default());
        self.refresh_highlighter(None);
        self.materialized = std::cell::OnceCell::new();
        self.slices = elsa::FrozenMap::new();
        let mapped = self
            .buffer
            .mapped_arc()
            .filter(|map| map.len() >= self.mapped_snapshot_min);
        if let Some(map) = mapped {
            // File mappato non modificato: istantanea senza copia, e gli
            // inizi riga vengono dall'indice (già costruito in scansione
            // del buffer) invece di una seconda lettura completa.
            self.text = TextSnapshot::Mapped(map);
            self.line_starts = LineIndex::Flat(self.buffer_line_starts());
        } else if self.is_piecewise() {
            // Ricalcolo completo di un documento a pezzi (raro: i percorsi
            // normali sono incrementali): resta a pezzi.
            self.line_starts = LineIndex::Flat(self.buffer_line_starts()).into_blocks();
        } else {
            let text = self
                .buffer
                .shared_text()
                .unwrap_or_else(|| std::sync::Arc::new(self.buffer.text()));
            let starts: Vec<usize> = std::iter::once(0)
                .chain(memchr::memchr_iter(b'\n', text.as_bytes()).map(|index| index + 1))
                .collect();
            self.text = TextSnapshot::Owned(text);
            self.line_starts = LineIndex::Flat(starts);
        }
        self.mark_wrap_all();
        let max_columns = if self.doc_len() >= self.mapped_snapshot_min.max(1) {
            // Oltre la soglia dello snapshot mappato (64 MB): niente scansione carattere per carattere
            // di tutto il file (e niente copie di righe enormi per
            // misurarla). Lunghezza in byte dalle righe: per il
            // multibyte sovrastima la larghezza, innocuo per lo scroll.
            self.line_starts.longest_span(self.doc_len()).max(1)
        } else {
            // Un solo passaggio sul testo: per l'ASCII la colonna è il numero
            // di byte, altrimenti si contano i caratteri (stessa regola di
            // `line_text` che esclude `\r` finale).
            let text = self.whole();
            if text.is_ascii() {
                text.split('\n')
                    .map(|line| line.strip_suffix('\r').unwrap_or(line).len())
                    .max()
                    .unwrap_or(0)
                    .max(1)
            } else {
                text.split('\n')
                    .map(|line| cells::text_width(line.strip_suffix('\r').unwrap_or(line)))
                    .max()
                    .unwrap_or(0)
                    .max(1)
            }
        };
        self.max_columns_value.set(max_columns);
        // Gli intervalli piegati sono validi finché il testo non cambia.
        self.folded.clear();
        self.fold_cache.replace(None);
    }

    /// Inizi riga dal buffer, convertiti; poi il buffer lascia il suo indice
    /// (uno solo in memoria: 8 byte per riga risparmiati, e il buffer non
    /// lo aggiorna più a ogni modifica).
    fn buffer_line_starts(&mut self) -> Vec<usize> {
        let starts = self
            .buffer
            .line_starts_slice()
            .iter()
            .map(|&offset| offset as usize)
            .collect();
        self.buffer.release_line_index();
        starts
    }

    /// Incrementally refresh the `text` snapshot and `line_starts`
    /// after a successful `buffer.apply`, instead of copying the whole
    /// buffer and rescanning it.
    ///
    /// `edits` are `(start, old_end, inserted)` in *pre-edit*
    /// coordinates, sorted and non-overlapping (the same spans just
    /// passed to `buffer.apply`, which succeeded).  Splicing in reverse
    /// keeps each earlier span's coordinates valid in the text being
    /// rewritten.  For `line_starts` the same reverse pass applies the
    /// single-edit rule: starts `<= start` are kept, starts in
    /// `(start, old_end]` are dropped, later starts shift by
    /// `inserted.len() - (old_end - start)`, and new starts come only
    /// from '\n' bytes inside the inserted text.
    ///
    /// Highlighter state before the first edit is preserved (the text
    /// there is unchanged).  `clear_folds` reproduces the old full
    /// [`Self::refresh`] behaviour of the multi-edit paths, whose fold
    /// line-numbers the edit may have shifted.
    fn refresh_from(&mut self, edits: &[(usize, usize, &str)]) {
        self.refresh_from_inner(edits, false);
    }

    fn refresh_from_inner(&mut self, edits: &[(usize, usize, &str)], clear_folds: bool) {
        self.wrap_line_cache.replace(WrapLineCache::default());
        self.refresh_highlighter(edits.first().map(|&(start, _, _)| start));
        // Da snapshot mappato la prima modifica materializza lo stato
        // già post-edit del buffer: niente doppia applicazione.
        // Mappa o pezzi: il buffer contiene già il testo post-edit, che
        // l'istantanea legge direttamente (nessuna copia, nessuna seconda
        // applicazione); la mappa diventa «a pezzi» alla prima modifica.
        // Anche i documenti posseduti grandi passano al piece table alla
        // prima modifica: con `TextSnapshot::Owned` ogni tasto faceva una
        // `String::replace_range` spostando tutta la coda del file.
        const OWNED_TO_PIECES_MIN: usize = 16 * 1024 * 1024;
        let switch_owned =
            matches!(self.text, TextSnapshot::Owned(_)) && self.doc_len() >= OWNED_TO_PIECES_MIN;
        let from_buffer =
            matches!(self.text, TextSnapshot::Mapped(_) | TextSnapshot::Pieces) || switch_owned;
        self.materialized = std::cell::OnceCell::new();
        self.slices = elsa::FrozenMap::new();
        // Piegatura, in coordinate pre-edit: `None` = regioni invariate.
        let fold_shifts = if clear_folds {
            None
        } else {
            self.fold_line_shifts(edits, from_buffer)
        };
        if from_buffer && !self.is_piecewise() {
            self.text = TextSnapshot::Pieces;
            self.line_starts = std::mem::take(&mut self.line_starts).into_blocks();
        }
        for &(start, end, inserted) in edits.iter().rev() {
            if !from_buffer {
                self.text.replace_range(start..end, inserted);
            }
            // Solo il testo inserito: contare la riga intera a ogni tasto
            // sarebbe O(riga) e su una riga da 1 MB si sentirebbe.
            let longest = inserted
                .split('\n')
                .map(cells::text_width)
                .max()
                .unwrap_or(0);
            if longest > self.max_columns_value.get() {
                self.max_columns_value.set(longest);
            }
        }
        // Cache di wrap: stessa scansione inversa degli splice di
        // `line_starts`; per ogni edit (coordinate pre-edit) si
        // sostituiscono le sole righe toccate con placeholder vuoti.
        // Se l'allineamento cache/`line_starts` è rotto si ricade su
        // `All` (ricalcolo completo alla prossima misura).
        if self.wrap_dirty.get() != WrapDirty::All
            && self.wrap_index.borrow().len() != self.line_starts.len()
        {
            self.mark_wrap_all();
        }
        for &(start, end, inserted) in edits.iter().rev() {
            self.splice_wrap_for_edit(start, end, inserted);
            self.line_starts.splice(start, end, inserted);
        }
        if clear_folds {
            self.folded.clear();
            self.fold_cache.replace(None);
        } else if let Some(shifts) = fold_shifts {
            // La struttura può essere cambiata: regioni da ricalcolare.
            // Le pieghe aperte dall'utente seguono lo spostamento delle
            // righe; quelle toccate dalla modifica si riaprono, così una
            // piega non nasconde mai righe che non le appartengono più.
            self.fold_cache.replace(None);
            for &(first, last, delta) in shifts.iter().rev() {
                self.folded.retain_mut(|(start, end)| {
                    if *end < first {
                        true
                    } else if *start > last {
                        *start = start.saturating_add_signed(delta);
                        *end = end.saturating_add_signed(delta);
                        true
                    } else {
                        false
                    }
                });
            }
        }
    }

    /// Effetto delle modifiche (coordinate pre-edit) sulla piegatura.
    ///
    /// `None` se nessuna modifica può cambiare le regioni: modifica dentro
    /// una sola riga, senza a capo, che lascia identici rientro, stato
    /// «riga vuota» e token `\begin`/`\end` della riga — gli unici dati che
    /// [`Self::fold_regions`] legge. È il caso della digitazione normale, che
    /// così non paga la scansione dell'intero documento a ogni tasto.
    /// Altrimenti, per ogni modifica: `(prima riga, ultima riga, delta righe)`.
    fn fold_line_shifts(
        &self,
        edits: &[(usize, usize, &str)],
        from_buffer: bool,
    ) -> Option<Vec<(usize, usize, isize)>> {
        let line_of = |offset: usize| self.line_starts.count_le(offset) - 1;
        let neutral = |start: usize, end: usize, inserted: &str| {
            /// Oltre questa lunghezza di riga il confronto costerebbe come
            /// la scansione completa: si ricalcola e basta.
            const MAX_LINE: usize = 64 * 1024;
            // Dal buffer il testo è già quello nuovo: niente confronto.
            if from_buffer || inserted.contains(['\n', '\r']) {
                return false;
            }
            let line = line_of(start);
            let line_start = self.line_starts.get(line);
            let line_end = self.line_end(line);
            if end > line_end || line_end - line_start > MAX_LINE {
                return false;
            }
            let old = self.slice(line_start, line_end);
            let mut new = String::with_capacity(old.len() + inserted.len());
            new.push_str(&old[..start - line_start]);
            new.push_str(inserted);
            new.push_str(&old[end - line_start..]);
            fold_indent(old) == fold_indent(&new)
                && old.trim().is_empty() == new.trim().is_empty()
                && fold_env_tokens(old).eq(fold_env_tokens(&new))
        };
        if edits
            .iter()
            .all(|&(start, end, inserted)| neutral(start, end, inserted))
        {
            return None;
        }
        Some(
            edits
                .iter()
                .map(|&(start, end, inserted)| {
                    let first = line_of(start);
                    let last = line_of(end);
                    let added = inserted.matches('\n').count() as isize;
                    (first, last, added - (last - first) as isize)
                })
                .collect(),
        )
    }

    fn refresh_highlighter(&mut self, offset: Option<usize>) {
        // Ogni modifica del testo passa di qui subito prima che la
        // revisione avanzi: la si registra come revisione successiva.
        // Una chiamata senza avanzamento (cambio modalità) aggiunge solo
        // un'invalidazione in più, mai una in meno.
        if self.change_log.len() == CHANGE_LOG_LEN
            && let Some((rev, _)) = self.change_log.pop_front()
        {
            self.change_floor = self.change_floor.max(rev);
        }
        self.change_log
            .push_back((self.revision + 1, offset.unwrap_or(0)));
        #[cfg(feature = "highlight")]
        {
            let mut highlighter = self.highlighter.borrow_mut();
            if let Some(offset) = offset {
                highlighter.invalidate_from(offset);
            } else {
                highlighter.invalidate();
            }
        }
        #[cfg(not(feature = "highlight"))]
        let _ = offset;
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
        self.line_starts.line_of(byte)
    }

    // ----- accesso al testo (snapshot intero, mappa o pezzi) ---------------

    /// Lunghezza del documento in byte.
    fn doc_len(&self) -> usize {
        match &self.text {
            TextSnapshot::Owned(text) => text.len(),
            TextSnapshot::Mapped(map) => map.len(),
            TextSnapshot::Pieces => self.buffer.len_bytes() as usize,
        }
    }

    /// Testo intero. Gratis per snapshot intero e mappa; sui pezzi
    /// (documento enorme in modifica) materializza una copia, contata da
    /// [`materializations`]: i percorsi di digitazione, movimento e disegno
    /// non devono passare di qui.
    fn whole(&self) -> &str {
        match &self.text {
            TextSnapshot::Owned(text) => text.as_str(),
            TextSnapshot::Mapped(map) => mapped_str(map),
            TextSnapshot::Pieces => self.materialized.get_or_init(|| {
                MATERIALIZATIONS.with(|count| count.set(count.get() + 1));
                self.buffer.text()
            }),
        }
    }

    /// Testo di `[start, end)`. Sui pezzi è preso in prestito se sta in un
    /// pezzo solo; altrimenti copiato una volta per intervallo fino alla
    /// prossima modifica.
    fn slice(&self, start: usize, end: usize) -> &str {
        match &self.text {
            TextSnapshot::Pieces => {
                if let Some(text) = self.buffer.borrow_range(start as u64, end as u64) {
                    return text;
                }
                assert!(
                    start <= end && end <= self.doc_len(),
                    "slice {start}..{end} fuori dal testo ({})",
                    self.doc_len()
                );
                if let Some(text) = self.slices.get(&(start, end)) {
                    return text;
                }
                self.slices.insert(
                    (start, end),
                    self.buffer
                        .text_range(start as u64, end as u64)
                        .into_boxed_str(),
                )
            }
            _ => &self.whole()[start..end],
        }
    }

    /// Byte in posizione `at`.
    fn byte(&self, at: usize) -> Option<u8> {
        match &self.text {
            TextSnapshot::Pieces => self.buffer.byte_at(at as u64),
            _ => self.whole().as_bytes().get(at).copied(),
        }
    }

    fn is_boundary(&self, at: usize) -> bool {
        match &self.text {
            TextSnapshot::Pieces => {
                at == 0
                    || at == self.doc_len()
                    || self.byte(at).is_some_and(|byte| byte & 0xC0 != 0x80)
            }
            _ => self.whole().is_char_boundary(at),
        }
    }

    /// Carattere che inizia in `at` (`at` su un confine).
    fn char_at(&self, at: usize) -> Option<char> {
        if at >= self.doc_len() {
            return None;
        }
        let end = (at + 4).min(self.doc_len());
        let mut end_boundary = end;
        while !self.is_boundary(end_boundary) {
            end_boundary -= 1;
        }
        self.slice(at, end_boundary).chars().next()
    }

    /// Carattere che finisce in `at` (`at` su un confine).
    fn char_before(&self, at: usize) -> Option<char> {
        if at == 0 {
            return None;
        }
        let mut start = at.saturating_sub(4);
        while !self.is_boundary(start) {
            start += 1;
        }
        self.slice(start, at).chars().next_back()
    }

    /// Vero se il testo in `at` comincia con `prefix`.
    fn starts_with_at(&self, at: usize, prefix: &str) -> bool {
        let end = at + prefix.len();
        end <= self.doc_len() && self.is_boundary(end) && self.slice(at, end) == prefix
    }

    /// Fine del contenuto della riga (esclude `\n` e un `\r` che lo precede).
    fn line_end(&self, line: usize) -> usize {
        if line + 1 >= self.line_starts.len() {
            return self.doc_len();
        }
        let mut end = self.line_starts.get(line + 1) - 1;
        if end > self.line_starts.get(line) && self.byte(end - 1) == Some(b'\r') {
            end -= 1;
        }
        end
    }

    /// Terminatore per Invio: quello della prima riga (default `\n`).
    fn line_ending(&self) -> &'static str {
        // Solo la prima riga: niente scansione dell'intero documento.
        let end = if self.line_starts.len() > 1 {
            self.line_starts.get(1)
        } else {
            self.doc_len()
        };
        let mut at = 0;
        while at < end {
            match self.byte(at) {
                Some(b'\r') => {
                    return if self.byte(at + 1) == Some(b'\n') {
                        "\r\n"
                    } else {
                        "\r"
                    };
                }
                Some(b'\n') => return "\n",
                _ => {}
            }
            at += 1;
        }
        self.default_eol.unwrap_or("\n")
    }

    /// Riporta `byte` su un confine di carattere, fuori da una coppia CRLF.
    fn clamp_offset(&self, byte: usize) -> usize {
        let mut byte = byte.min(self.doc_len());
        while !self.is_boundary(byte) {
            byte -= 1;
        }
        if byte > 0
            && byte < self.doc_len()
            && self.byte(byte - 1) == Some(b'\r')
            && self.byte(byte) == Some(b'\n')
        {
            byte -= 1;
        }
        byte
    }

    fn prev_boundary(&self, byte: usize) -> usize {
        if byte == 0 {
            return 0;
        }
        if byte >= 2 && self.byte(byte - 1) == Some(b'\n') && self.byte(byte - 2) == Some(b'\r') {
            return byte - 2;
        }
        // Percorso veloce: due byte ASCII non si combinano.
        if self.byte(byte - 1).is_some_and(|b| b.is_ascii())
            && (byte < 2 || self.byte(byte - 2).is_some_and(|b| b.is_ascii()))
        {
            return byte - 1;
        }
        let mut from = byte.saturating_sub(CLUSTER_REACH);
        while !self.is_boundary(from) {
            from += 1;
        }
        from + cells::last_start(&self.read_range(from, byte))
    }

    fn next_boundary(&self, byte: usize) -> usize {
        if self.byte(byte) == Some(b'\r') && self.byte(byte + 1) == Some(b'\n') {
            return byte + 2;
        }
        if self.byte(byte).is_some_and(|b| b.is_ascii())
            && self.byte(byte + 1).is_none_or(|b| b.is_ascii())
        {
            return byte + 1;
        }
        let ahead = self.read_range(byte, byte.saturating_add(CLUSTER_REACH));
        cells(&ahead)
            .next()
            .map_or(byte, |cell| byte + cell.text.len())
    }

    fn advance(&self, column: usize, cell: &cells::Cell<'_>) -> usize {
        if cell.text == "\t" {
            let tab = self.metrics.tab_width.max(1);
            (column / tab + 1) * tab
        } else {
            column + cell.width
        }
    }

    /// Colonna di visualizzazione (tab espansi) di `byte` nella riga `line`.
    fn display_column(&self, line: usize, byte: usize) -> usize {
        let start = self.line_starts.get(line);
        let byte = byte.clamp(start, self.line_end(line));
        let text = self.slice(start, byte);
        // Senza tab basta la larghezza del testo, che per ASCII e latino
        // non passa dai grafemi (la funzione gira per ogni riga visibile a
        // ogni frame).
        if memchr::memchr(b'\t', text.as_bytes()).is_none() {
            return cells::text_width(text);
        }
        cells(text).fold(0, |column, cell| self.advance(column, &cell))
    }

    /// Byte più vicino alla colonna `column` dentro una riga visuale.
    fn byte_at_visual_row_column(&self, line: usize, row: u64, column: usize) -> usize {
        let target = self.visual_row_start(line as u64, row) as usize + column;
        self.byte_at_column(line, target)
    }

    /// Byte più vicino alla colonna di visualizzazione `target`.
    fn byte_at_column(&self, line: usize, target: usize) -> usize {
        let start = self.line_starts.get(line);
        let end = self.line_end(line);
        let mut column = 0;
        for cell in cells(self.slice(start, end)) {
            let next = self.advance(column, &cell);
            if target < next {
                return if (target - column) * 2 < next - column {
                    start + cell.at
                } else {
                    start + cell.at + cell.text.len()
                };
            }
            column = next;
        }
        end
    }

    // ----- supporto al rendering (puro, testabile) -------------------------

    /// Larghezza del gutter (numeri di riga e margine di piegatura).
    pub fn gutter_width(&self) -> f32 {
        let numbers = if self.show_line_numbers {
            self.gutter_digits() as f32 * self.metrics.char_width + 2.0 * self.metrics.padding
        } else {
            0.0
        };
        numbers + self.fold_margin_width()
    }

    /// Larghezza del margine di piegatura: una cella se è visibile.
    pub fn fold_margin_width(&self) -> f32 {
        if self.show_fold_margin {
            self.metrics.char_width
        } else {
            0.0
        }
    }

    /// Ascissa in cui inizia il margine di piegatura (a destra dei numeri).
    pub fn fold_margin_left(&self) -> f32 {
        if !self.show_fold_margin {
            return 0.0;
        }
        if self.show_line_numbers {
            self.gutter_digits() as f32 * self.metrics.char_width + 2.0 * self.metrics.padding
        } else {
            0.0
        }
    }

    /// Cifre del numero di riga più grande (minimo 3).
    pub fn gutter_digits(&self) -> usize {
        let mut digits = 1usize;
        let mut lines = self.line_starts.len();
        while lines >= 10 {
            digits += 1;
            lines /= 10;
        }
        digits.max(3)
    }

    /// Ascissa della colonna `left_column()`.
    pub fn text_origin_x(&self) -> f32 {
        self.gutter_width() + self.metrics.padding
    }

    /// Riga e colonna assolute sotto il punto `(x, y)` relativo al widget.
    pub fn cell_at(&self, x: f32, y: f32) -> (u64, u64) {
        let visual = (self.top_line as f32 + (y / self.metrics.row_height).floor()).max(0.0) as u64;
        let (line, offset_in_line) = if self.word_wrap {
            let (line, row) = self.line_at_visual_row(visual);
            // In wrap la x è relativa alla riga visuale: la colonna
            // assoluta parte da visual_row_start, non da left_column.
            (line, self.visual_row_start(line, row))
        } else {
            (visual, self.left_column as u64)
        };
        let column = ((x - self.text_origin_x()) / self.metrics.char_width)
            .round()
            .max(0.0);
        (line, offset_in_line + column as u64)
    }

    /// Testo visibile della riga dalla colonna `left` per `columns` celle:
    /// tab espansi in spazi, caratteri di controllo come `U+FFFD`.
    pub fn visible_segment(&self, line: u64, left: usize, columns: usize) -> String {
        self.plain_runs(line, left, columns)
            .into_iter()
            .map(|(_, text)| text)
            .collect()
    }

    /// Tratti visibili della riga senza sintassi: `(colonna, testo)`. Uno
    /// solo per ASCII e latino; i caratteri larghi ne aprono uno ciascuno.
    pub fn plain_runs(&self, line: u64, left: usize, columns: usize) -> Vec<(u64, String)> {
        let right = left.saturating_add(columns);
        self.cell_runs(line, 0, 0, left, right, |_| ())
            .into_iter()
            .map(|(column, text, ())| (column, text))
            .collect()
    }

    /// Testo visibile di una singola riga visuale in modalità wrap.
    pub fn visible_segment_for_row(
        &self,
        line: u64,
        row: u64,
        left: usize,
        columns: usize,
    ) -> String {
        self.plain_runs_for_row(line, row, left, columns)
            .into_iter()
            .map(|(_, text)| text)
            .collect()
    }

    /// Come [`Self::plain_runs`], per una riga visuale in modalità wrap.
    pub fn plain_runs_for_row(
        &self,
        line: u64,
        row: u64,
        left: usize,
        columns: usize,
    ) -> Vec<(u64, String)> {
        let (byte_start, start_column, row_start, row_end) = self.row_bounds(line, row);
        let left = left.max(row_start);
        let right = left.saturating_add(columns).min(row_end);
        self.cell_runs(line, byte_start, start_column, left, right, |_| ())
            .into_iter()
            .map(|(column, text, ())| (column, text))
            .collect()
    }

    /// `(byte, colonna di quel byte, inizio, fine)` di una riga visuale.
    fn row_bounds(&self, line: u64, row: u64) -> (usize, usize, usize, usize) {
        if let Some((byte, start, end)) = self.wrap_row_geometry(line, row) {
            return (byte, start, start, end as usize);
        }
        let start = self.visual_row_start(line, row) as usize;
        (0, 0, start, self.visual_row_content_end(line, row) as usize)
    }

    /// Tratti di celle contigue della stessa classe fra le colonne `left` e
    /// `right`, leggendo la riga da `start_byte` (colonna `start_column`).
    ///
    /// Un solo passaggio: i grafemi si accodano al tratto corrente finché la
    /// classe non cambia. Quelli che il font principale potrebbe non avere
    /// ([`cells::Cell::flows`]) fanno tratto a sé, così ciò che segue
    /// riparte dalla colonna giusta.
    fn cell_runs<C: Copy + PartialEq>(
        &self,
        line: u64,
        start_byte: usize,
        start_column: usize,
        left: usize,
        right: usize,
        mut class_at: impl FnMut(usize) -> C,
    ) -> Vec<(u64, String, C)> {
        let mut runs: Vec<(u64, String, C)> = Vec::new();
        if right <= left {
            return runs;
        }
        // Colonna a cui il tratto corrente accetta il grafema successivo.
        let mut merge_at = usize::MAX;
        let mut column = start_column;
        let source = self.line_text(line).get(start_byte..).unwrap_or("");
        for cell in cells(source) {
            let next = self.advance(column, &cell);
            if next > left {
                let class = class_at(start_byte + cell.at);
                let start = column.max(left);
                let clipped = column < left;
                let flows = cell.flows() || clipped;
                let same_run = flows
                    && merge_at == start
                    && runs.last().is_some_and(|(_, _, last)| *last == class);
                if !same_run {
                    runs.push((start as u64, String::new(), class));
                }
                let text = &mut runs.last_mut().expect("tratto appena inserito").1;
                let first = cell.first();
                let mut end = next;
                if first == '\t' {
                    end = next.min(right);
                    let width = end - start;
                    if self.show_whitespace && !clipped {
                        text.push('→');
                        text.extend(std::iter::repeat_n(' ', width - 1));
                    } else {
                        text.extend(std::iter::repeat_n(' ', width));
                    }
                } else if clipped {
                    // Metà di un carattere largo oltre il bordo sinistro.
                    text.extend(std::iter::repeat_n(' ', next - start));
                } else if first == ' ' && self.show_whitespace {
                    text.push('·');
                } else if first.is_control() {
                    text.push('\u{FFFD}');
                } else {
                    text.push_str(cell.text);
                }
                merge_at = if flows { end } else { usize::MAX };
            }
            column = next;
            if column >= right {
                break;
            }
        }
        runs
    }

    /// Colonna di fine del contenuto della riga (senza terminatore).
    pub fn line_content_columns(&self, line: u64) -> u64 {
        let line = self.clamp_line(line);
        let start = self.line_starts.get(line);
        let end = self.line_end(line);
        // Riga enorme: il fold carattere per carattere a ogni frame
        // (minimappa/colonne) costerebbe secondi; la lunghezza in byte
        // basta come stima di larghezza (sovrastima col multibyte).
        if end - start > 1024 * 1024 {
            return (end - start) as u64;
        }
        if self.word_wrap && self.wrap_width.get() > 0 {
            self.ensure_wrap_line_cache(line);
            return self.wrap_line_cache.borrow().line_columns as u64;
        }
        self.display_column(line, end) as u64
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
        let (byte_start, start_column, row_start, row_end) = self.row_bounds(line, row);
        let left = left.max(row_start);
        let right = left.saturating_add(columns).min(row_end);
        self.styled_runs_slice_abs(line, byte_start, start_column, left, right, spans)
    }

    fn styled_runs_abs(
        &self,
        line: u64,
        left: usize,
        right: usize,
        spans: &[HighlightSpan],
    ) -> Vec<StyledRun> {
        self.styled_runs_slice_abs(line, 0, 0, left, right, spans)
    }

    fn styled_runs_slice_abs(
        &self,
        line: u64,
        start_byte: usize,
        start_column: usize,
        left: usize,
        right: usize,
        spans: &[HighlightSpan],
    ) -> Vec<StyledRun> {
        let mut span_index = 0usize;
        self.cell_runs(line, start_byte, start_column, left, right, |index| {
            while span_index < spans.len() && spans[span_index].end <= index {
                span_index += 1;
            }
            spans
                .get(span_index)
                .filter(|span| span.start <= index && index < span.end)
                .map_or(HighlightClass::Default, |span| span.class)
        })
        .into_iter()
        .map(|(column, text, class)| StyledRun {
            column,
            text,
            class,
        })
        .collect()
    }

    /// Passa alla lettura a pezzi come un documento enorme alla prima
    /// modifica, qualunque sia la dimensione (test).
    #[cfg(test)]
    pub(crate) fn force_pieces(&mut self) {
        self.text = TextSnapshot::Pieces;
        self.line_starts = std::mem::take(&mut self.line_starts).into_blocks();
        self.buffer.release_line_index();
        self.materialized = std::cell::OnceCell::new();
        self.slices = elsa::FrozenMap::new();
        self.fold_cache.replace(None);
    }

    #[cfg(test)]
    pub(crate) fn line_starts_for_tests(&self) -> Vec<usize> {
        (0..self.line_starts.len())
            .map(|line| self.line_starts.get(line))
            .collect()
    }

    /// Colonne `[inizio, fine)` della selezione primaria sulla riga `line`;
    /// la fine include una cella in più se la selezione copre il terminatore.
    pub fn selection_columns(&self, line: u64) -> Option<(u64, u64)> {
        self.selection_columns_of(self.selection, line)
    }

    /// Come [`Editor::selection_columns`], per una selezione qualsiasi
    /// (serve a disegnare i cursori extra).
    pub fn selection_columns_of(&self, selection: Selection, line: u64) -> Option<(u64, u64)> {
        if selection.is_empty() {
            return None;
        }
        let line = self.clamp_line(line);
        let (start, end) = (selection.start().0 as usize, selection.end().0 as usize);
        let line_start = self.line_starts.get(line);
        let content_end = self.line_end(line);
        let next = if line + 1 < self.line_starts.len() {
            self.line_starts.get(line + 1)
        } else {
            self.doc_len()
        };
        if start >= next.max(content_end + 1) || end <= line_start {
            return None;
        }
        let first = if start <= line_start {
            0
        } else {
            self.display_column(line, start)
        };
        let last = if end > content_end {
            // Riga interamente selezionata: con il wrap la colonna di fine
            // riga è già nella geometria cacheata (niente scansione della
            // riga per ogni riga visuale).
            let columns = if self.word_wrap {
                self.ensure_wrap_line_cache(line);
                self.wrap_line_cache.borrow().line_columns
            } else {
                self.display_column(line, content_end)
            };
            columns + 1
        } else {
            self.display_column(line, end)
        };
        (last > first).then_some((first as u64, last as u64))
    }

    /// Selezione limitata a una singola riga visuale in modalità wrap.
    pub fn selection_columns_for_row(&self, line: u64, row: u64) -> Option<(u64, u64)> {
        self.selection_columns_for_row_of(self.selection, line, row)
    }

    /// Come [`Editor::selection_columns_for_row`], per una selezione qualsiasi.
    pub fn selection_columns_for_row_of(
        &self,
        selection: Selection,
        line: u64,
        row: u64,
    ) -> Option<(u64, u64)> {
        let (first, last) = self.selection_columns_of(selection, line)?;
        let row_start = self.visual_row_start(line, row);
        let row_end = self.visual_row_content_end(line, row);
        let first = first.max(row_start);
        let last = last.min(row_end);
        (last > first).then_some((first, last))
    }
}

/// Byte letti attorno al cursore per trovare i confini di un grafema.
const CLUSTER_REACH: usize = 256;

/// Modifiche ricordate da [`Editor::unchanged_prefix_since`].
const CHANGE_LOG_LEN: usize = 256;

/// Rientro di una riga per la piegatura (tab = 4 colonne).
fn fold_indent(line: &str) -> usize {
    line.chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum()
}

/// Token `\begin{env}` / `\end{env}` di una riga, nell'ordine.
#[derive(Debug, PartialEq, Eq)]
enum FoldToken<'a> {
    Begin(&'a str),
    End(&'a str),
}

fn fold_env_tokens(line: &str) -> impl Iterator<Item = FoldToken<'_>> {
    let env = |name: &str| -> usize { name.find('}').unwrap_or(name.len()) };
    line.match_indices('\\').filter_map(move |(at, _)| {
        let tail = &line[at..];
        if let Some(name) = tail.strip_prefix("\\begin{") {
            Some(FoldToken::Begin(&name[..env(name)]))
        } else {
            tail.strip_prefix("\\end{")
                .map(|name| FoldToken::End(&name[..env(name)]))
        }
    })
}

#[cfg(test)]
mod environment_tests {
    use super::{matching_environment, matching_environment_full};

    #[test]
    fn local_environment_match_equals_the_full_scan() {
        let unit = "\\begin{itemize}\n  \\item città {a}\n  \\begin{itemize}\\item x\\end{itemize}\n\\end{itemize}\n\\begin{equation*} x \\end{equation*} \\end{orfano}\n\\begin{non chiuso}\n";
        let text = format!(
            "\\begin{{document}}\n{}\\end{{document}}\n",
            unit.repeat(40)
        );
        for at in 0..=text.len() {
            if !text.is_char_boundary(at) {
                continue;
            }
            assert_eq!(
                matching_environment(&text, at),
                matching_environment_full(&text, at),
                "posizione {at}"
            );
        }
    }
}
