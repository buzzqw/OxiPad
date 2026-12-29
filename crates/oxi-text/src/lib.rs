//! MIRAGGIO text buffer (D-03 / ADR-0009).
//!
//! - UTF-8 byte offsets in typed newtypes; never naked `usize` in the API.
//! - Piece table over an immutable original (owned or mmap) plus an edit
//!   buffer.  A batch of edits is one atomic transaction.
//! - Undo/redo is a transaction tree (here a bounded stack of transactions;
//!   it is the same data model the UI needs, with no global undo pile).
//!   Consecutive single-edit insertions/deletions within
//!   [`DEFAULT_UNDO_GROUP_WINDOW`] of each other merge into one undo step
//!   (see [`TextBuffer::with_undo_group_window`] /
//!   [`TextBuffer::break_undo_group`]).
//! - Line starts and char/UTF-16 conversions are computed lazily.
//!
//! The crate has no UI and no unsafe code.

#![deny(unsafe_code)]

use std::fmt;
use std::ops::{Add, Sub};
use std::path::Path;
use std::time::{Duration, Instant};

use memmap2::Mmap;

/// A byte offset into the UTF-8 buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ByteOffset(pub u64);

/// A Unicode scalar offset (Python/QScintilla character offset).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct CharOffset(pub u64);

/// An UTF-16 code-unit offset (LSP).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Utf16Offset(pub u64);

/// A line/column point; `column` is measured in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Point {
    pub line: u64,
    pub column: u64,
}

impl Add<u64> for ByteOffset {
    type Output = Self;
    fn add(self, rhs: u64) -> Self {
        Self(self.0 + rhs)
    }
}

impl Sub<u64> for ByteOffset {
    type Output = Self;
    fn sub(self, rhs: u64) -> Self {
        Self(self.0 - rhs)
    }
}

impl From<ByteOffset> for usize {
    fn from(value: ByteOffset) -> Self {
        value.0 as usize
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BufferError {
    /// The range is outside the buffer.
    OutOfBounds,
    /// A byte range does not fall on UTF-8 character boundaries.
    NotCharBoundary,
    /// Two edits overlap, or the batch is not sorted.
    OverlappingEdits,
    /// The resulting bytes are not valid UTF-8.
    InvalidUtf8,
    Io(String),
}

impl fmt::Display for BufferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfBounds => write!(f, "offset out of bounds"),
            Self::NotCharBoundary => write!(f, "offset is not a UTF-8 character boundary"),
            Self::OverlappingEdits => write!(f, "edits overlap or are not sorted"),
            Self::InvalidUtf8 => write!(f, "result is not valid UTF-8"),
            Self::Io(error) => write!(f, "I/O: {error}"),
        }
    }
}

impl std::error::Error for BufferError {}

impl From<std::io::Error> for BufferError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

/// Replace bytes `[start, end)` with `text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub start: ByteOffset,
    pub end: ByteOffset,
    pub text: String,
}

impl Edit {
    pub fn insert(at: ByteOffset, text: impl Into<String>) -> Self {
        Self {
            start: at,
            end: at,
            text: text.into(),
        }
    }

    pub fn replace(start: ByteOffset, end: ByteOffset, text: impl Into<String>) -> Self {
        Self {
            start,
            end,
            text: text.into(),
        }
    }
}

/// One atomic multi-cursor operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    pub edits: Vec<Edit>,
    pub inverse: Vec<Edit>,
}

impl Transaction {
    pub fn is_empty(&self) -> bool {
        self.edits.is_empty()
    }
}

#[derive(Debug)]
enum Original {
    /// Owned text shared with the editor snapshot (`Arc<String>`): opening
    /// a document does not keep two full copies of the same bytes.
    Owned(std::sync::Arc<String>),
    Mapped(std::sync::Arc<Mmap>),
}

impl Original {
    fn as_slice(&self) -> &[u8] {
        match self {
            Self::Owned(text) => text.as_bytes(),
            Self::Mapped(map) => map.as_ref(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Original,
    Edit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Piece {
    source: Source,
    start: u64,
    len: u64,
}

/// `len` byte del testo originale che nel file salvato stanno a `saved`.
#[derive(Debug, Clone, Copy)]
struct SavedSpan {
    original: u64,
    len: u64,
    saved: u64,
}

/// Default gap between successive [`TextBuffer::apply`] calls within which
/// consecutive edits may merge into a single undo step (300 ms, as in Zed).
pub const DEFAULT_UNDO_GROUP_WINDOW: Duration = Duration::from_millis(300);

/// Budget (bytes of edit/inverse text) kept on the undo stack before the
/// oldest transactions are dropped.  The stack is also limited to 256 steps;
/// a count cap alone allowed a sequence of large pastes to retain hundreds
/// of megabytes.
const DEFAULT_MAX_UNDO_BYTES: usize = 64 * 1024 * 1024;

fn transaction_bytes(transaction: &Transaction) -> usize {
    transaction
        .edits
        .iter()
        .chain(transaction.inverse.iter())
        .map(|edit| edit.text.len())
        .sum()
}

/// Direction of a run of single-edit deletions that may keep merging.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GroupKind {
    /// Forward typing: each new insertion starts where the last one ended.
    Insert,
    /// Backspace run: each new deletion ends where the previous one started.
    DeleteBackward,
    /// Delete-key run: each new deletion starts where the previous one started.
    DeleteForward,
    /// A lone deletion; the next deletion decides the direction.
    DeleteFresh,
}

/// State of the groupable run on top of the undo stack, if any.
///
/// Invariant: this is `Some` only immediately after a successful
/// [`TextBuffer::apply`] whose (possibly merged) transaction is on top of
/// the undo stack and consists of a single pure insertion or deletion.
/// Anything else (undo/redo, [`TextBuffer::break_undo_group`], a
/// multi-edit or replace transaction) clears it.
#[derive(Debug, Clone, Copy)]
struct LastGroup {
    kind: GroupKind,
    /// Position in the *current* buffer where a continuation must attach:
    /// for [`GroupKind::Insert`] the end of the inserted span, for the
    /// deletion kinds the start of the (now empty) deleted span.
    position: u64,
}

fn classify_group(transaction: &Transaction) -> Option<LastGroup> {
    if transaction.edits.len() != 1 || transaction.inverse.len() != 1 {
        return None;
    }
    let edit = &transaction.edits[0];
    if edit.start == edit.end && !edit.text.is_empty() {
        Some(LastGroup {
            kind: GroupKind::Insert,
            position: edit.start.0 + edit.text.len() as u64,
        })
    } else if edit.text.is_empty() && edit.start < edit.end {
        Some(LastGroup {
            kind: GroupKind::DeleteFresh,
            position: edit.start.0,
        })
    } else {
        None
    }
}

/// Append a piece, merging it into the previous one when both are
/// contiguous in the same source (typing appends to `edit_bytes` one
/// character at a time: without merging every keystroke is a piece).
fn push_piece(out: &mut Vec<Piece>, piece: Piece) {
    if piece.len == 0 {
        return;
    }
    if let Some(last) = out.last_mut()
        && last.source == piece.source
        && last.start + last.len == piece.start
    {
        last.len += piece.len;
        return;
    }
    out.push(piece);
}

fn is_pure_insert(edit: &Edit) -> bool {
    edit.start == edit.end && !edit.text.is_empty()
}

fn is_pure_delete(edit: &Edit) -> bool {
    edit.text.is_empty() && edit.start < edit.end
}

/// A UTF-8 text buffer with a piece table.
#[derive(Debug)]
pub struct TextBuffer {
    original: Original,
    edit_bytes: Vec<u8>,
    pieces: Vec<Piece>,
    /// End offset (exclusive) of every piece, parallel to `pieces`: binary
    /// search of the piece holding an offset instead of a linear walk.
    piece_ends: Vec<u64>,
    byte_len: u64,
    line_starts: Option<Vec<u64>>,
    undo: Vec<Transaction>,
    redo: Vec<Transaction>,
    max_undo: usize,
    max_undo_bytes: usize,
    /// Bytes of edit/inverse text currently on the undo stack.
    undo_bytes: usize,
    undo_group_window: Duration,
    last_group: Option<LastGroup>,
    last_edit_at: Option<Instant>,
    /// Testo cancellato all'indietro accumulato al contrario per il gruppo
    /// undo attivo: evita `insert_str(0, ...)` O(n²) a ogni backspace.
    delete_pending: String,
    /// Tratti del testo originale nell'ultima versione salvata (o aperta),
    /// ordinati: base di [`Self::edits_since_saved`].
    saved: Vec<SavedSpan>,
    saved_len: u64,
    /// Prossima lunghezza di `edit_bytes` a cui vale la pena riscansionare
    /// tutti i pezzi per decidere se compattare: dopo la soglia di 1 MiB un
    /// tasto non deve più pagare O(pezzi) quando la ratio live/allocata è
    /// buona.
    compact_check_at: usize,
    /// Test hook: when set inside the crate, [`TextBuffer::now`] returns
    /// this instead of the system clock so grouping tests are
    /// deterministic.  No public setter exists.
    now_override: Option<Instant>,
}

impl Clone for Original {
    fn clone(&self) -> Self {
        match self {
            Self::Owned(text) => Self::Owned(std::sync::Arc::clone(text)),
            Self::Mapped(map) => Self::Mapped(std::sync::Arc::clone(map)),
        }
    }
}

impl TextBuffer {
    /// Buffer from owned bytes.  Rejects invalid UTF-8.
    pub fn from_bytes(bytes: impl Into<Vec<u8>>) -> Result<Self, BufferError> {
        let bytes = bytes.into();
        let text = String::from_utf8(bytes).map_err(|_| BufferError::InvalidUtf8)?;
        Ok(Self::from_string(text))
    }

    /// Buffer from an owned UTF-8 string, without copying it.
    pub fn from_string(text: String) -> Self {
        let len = text.len() as u64;
        Self {
            original: Original::Owned(std::sync::Arc::new(text)),
            edit_bytes: Vec::new(),
            pieces: vec![Piece {
                source: Source::Original,
                start: 0,
                len,
            }],
            piece_ends: vec![len],
            byte_len: len,
            line_starts: None,
            undo: Vec::new(),
            redo: Vec::new(),
            max_undo: 256,
            max_undo_bytes: DEFAULT_MAX_UNDO_BYTES,
            undo_bytes: 0,
            undo_group_window: DEFAULT_UNDO_GROUP_WINDOW,
            last_group: None,
            last_edit_at: None,
            delete_pending: String::new(),
            saved: vec![SavedSpan {
                original: 0,
                len,
                saved: 0,
            }],
            saved_len: len,
            compact_check_at: 0,
            now_override: None,
        }
    }

    /// Buffer from a small file read into an owned shared string (same
    /// BOM handling and UTF-8 validation as [`Self::from_path`]).
    pub fn from_path_owned(path: impl AsRef<Path>) -> Result<Self, BufferError> {
        let bytes = std::fs::read(path)?;
        let mut text = String::from_utf8(bytes).map_err(|_| BufferError::InvalidUtf8)?;
        if text.starts_with('\u{feff}') {
            text.drain(..'\u{feff}'.len_utf8());
        }
        Ok(Self::from_string(text))
    }

    /// Buffer from a file: mmap, no copy.
    ///
    /// # Safety
    ///
    /// The map is read-only and owned by the buffer.  If another process
    /// truncates the file while it is mapped, accessing the removed pages can
    /// raise SIGBUS; callers must treat external truncation as hostile and
    /// invalidate the buffer (see S9).
    #[allow(unsafe_code)]
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, BufferError> {
        let file = std::fs::File::open(path)?;
        // SAFETY: read-only mapping owned by `TextBuffer`; see the doc note.
        let map = unsafe { Mmap::map(&file)? };
        // La validazione scorre tutto il file: sequenziale, così il
        // kernel non tiene residenti tutte le pagine lette.
        #[cfg(unix)]
        let _ = map.advise(memmap2::Advice::Sequential);
        if std::str::from_utf8(map.as_ref()).is_err() {
            return Err(BufferError::InvalidUtf8);
        }
        // Dopo la validazione l'accesso è casuale (salti di riga, scroll):
        // il readahead aggressivo di Sequential non serve più.
        #[cfg(unix)]
        let _ = map.advise(memmap2::Advice::Normal);
        // UTF-8 con BOM: il BOM non fa parte del testo (come upstream);
        // il desktopp lo registra nel rilevamento e lo riscrive al salvataggio.
        let start = if map.starts_with(&[0xEF, 0xBB, 0xBF]) {
            3
        } else {
            0
        };
        let len = (map.len() - start) as u64;
        Ok(Self {
            original: Original::Mapped(std::sync::Arc::new(map)),
            edit_bytes: Vec::new(),
            pieces: vec![Piece {
                source: Source::Original,
                start: start as u64,
                len,
            }],
            piece_ends: vec![len],
            byte_len: len,
            line_starts: None,
            undo: Vec::new(),
            redo: Vec::new(),
            max_undo: 256,
            max_undo_bytes: DEFAULT_MAX_UNDO_BYTES,
            undo_bytes: 0,
            undo_group_window: DEFAULT_UNDO_GROUP_WINDOW,
            last_group: None,
            last_edit_at: None,
            delete_pending: String::new(),
            saved: vec![SavedSpan {
                original: start as u64,
                len,
                saved: 0,
            }],
            saved_len: len,
            compact_check_at: 0,
            now_override: None,
        })
    }

    /// Builder: set the undo-grouping window (see
    /// [`Self::set_undo_group_window`]).
    pub fn with_undo_group_window(mut self, window: Duration) -> Self {
        self.undo_group_window = window;
        self
    }

    /// Set the maximum gap between successive [`Self::apply`] calls for
    /// their edits to merge into one undo step.  The gap is measured from
    /// the previous edit (a sliding window), not from the start of the
    /// group.  [`Duration::ZERO`] disables grouping: every `apply` is its
    /// own undo step.
    pub fn set_undo_group_window(&mut self, window: Duration) {
        self.undo_group_window = window;
    }

    /// The undo-grouping window currently in effect.
    pub fn undo_group_window(&self) -> Duration {
        self.undo_group_window
    }

    /// Force the next [`Self::apply`] to start a new undo step, however
    /// soon and however contiguous it is.  Callers should invoke this on
    /// barriers such as cursor movement or focus changes.  No-op when no
    /// group is open.
    pub fn break_undo_group(&mut self) {
        self.flush_delete_pending();
        self.last_group = None;
        self.last_edit_at = None;
    }

    /// Materializza in un'unica `insert_str(0, ...)` il testo cancellato
    /// all'indietro accumulato al contrario durante il gruppo attivo.
    fn flush_delete_pending(&mut self) {
        if self.delete_pending.is_empty() {
            return;
        }
        if let Some(top) = self.undo.last_mut()
            && top.inverse.len() == 1
        {
            let prepend: String = self.delete_pending.chars().rev().collect();
            top.inverse[0].text.insert_str(0, &prepend);
        }
        self.delete_pending.clear();
    }

    /// Number of undo steps currently on the undo stack (after grouping).
    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    /// Number of steps currently on the redo stack.
    pub fn redo_depth(&self) -> usize {
        self.redo.len()
    }

    fn now(&self) -> Instant {
        self.now_override.unwrap_or_else(Instant::now)
    }

    /// If `transaction` (already validated, coordinates in the current
    /// buffer) continues the group on top of the undo stack, return the
    /// kind of the merged group.  Only single-edit transactions merge:
    /// a pure insertion continuing forward, or a pure deletion continuing
    /// backward (backspace) or forward (delete key).
    fn mergeable_kind(&self, now: Instant, transaction: &Transaction) -> Option<GroupKind> {
        if self.undo_group_window.is_zero() || transaction.edits.len() != 1 {
            return None;
        }
        let last = self.last_group?;
        let last_at = self.last_edit_at?;
        // A clock that went backwards (only possible via the test hook)
        // counts as expired rather than panicking.
        let elapsed = now.checked_duration_since(last_at)?;
        if elapsed > self.undo_group_window {
            return None;
        }
        let top = self.undo.last()?;
        if top.edits.len() != 1 || top.inverse.len() != 1 {
            return None;
        }
        let edit = &transaction.edits[0];
        match last.kind {
            GroupKind::Insert if is_pure_insert(edit) && edit.start.0 == last.position => {
                Some(GroupKind::Insert)
            }
            GroupKind::DeleteBackward if is_pure_delete(edit) && edit.end.0 == last.position => {
                Some(GroupKind::DeleteBackward)
            }
            GroupKind::DeleteForward if is_pure_delete(edit) && edit.start.0 == last.position => {
                Some(GroupKind::DeleteForward)
            }
            GroupKind::DeleteFresh if is_pure_delete(edit) && edit.end.0 == last.position => {
                Some(GroupKind::DeleteBackward)
            }
            GroupKind::DeleteFresh if is_pure_delete(edit) && edit.start.0 == last.position => {
                Some(GroupKind::DeleteForward)
            }
            _ => None,
        }
    }

    /// Coalesce `transaction` into the group on top of the undo stack.
    /// Both stay single-edit transactions, so the existing batch
    /// undo/redo (`apply_raw`) semantics are unchanged.
    fn merge_into_top(&mut self, kind: GroupKind, transaction: &Transaction) -> LastGroup {
        let top = self
            .undo
            .last_mut()
            .expect("mergeable_kind required a top transaction");
        let edit = &transaction.edits[0];
        let inverse = &transaction.inverse[0];
        match kind {
            GroupKind::Insert => {
                top.edits[0].text.push_str(&edit.text);
                top.inverse[0].end = ByteOffset(top.inverse[0].end.0 + edit.text.len() as u64);
                LastGroup {
                    kind,
                    position: edit.start.0 + edit.text.len() as u64,
                }
            }
            GroupKind::DeleteBackward => {
                // Il testo cancellato si accumula al contrario in un buffer
                // unico (materializzato in una volta a fine gruppo): prima
                // `insert_str(0, ...)` copiava tutto il gruppo a ogni tasto.
                for ch in inverse.text.chars().rev() {
                    self.delete_pending.push(ch);
                }
                top.edits[0].start = edit.start;
                top.inverse[0].start = edit.start;
                top.inverse[0].end = edit.start;
                LastGroup {
                    kind,
                    position: edit.start.0,
                }
            }
            GroupKind::DeleteForward => {
                top.edits[0].end = ByteOffset(top.edits[0].end.0 + (edit.end.0 - edit.start.0));
                top.inverse[0].text.push_str(&inverse.text);
                LastGroup {
                    kind,
                    position: edit.start.0,
                }
            }
            GroupKind::DeleteFresh => unreachable!("fresh deletions resolve to a direction"),
        }
    }

    fn trim_undo_bytes(&mut self) {
        while self.undo.len() > 1 && self.undo_bytes > self.max_undo_bytes {
            let dropped = self.undo.remove(0);
            self.undo_bytes = self.undo_bytes.saturating_sub(transaction_bytes(&dropped));
        }
    }

    pub fn len_bytes(&self) -> u64 {
        self.byte_len
    }

    /// Reconstructs the current text.  Callers that only need offsets should
    /// use the conversion helpers, which also build the text on demand.
    pub fn text(&self) -> String {
        let mut bytes = Vec::with_capacity(self.byte_len as usize);
        self.write_pieces(&mut bytes);
        // The invariant is checked on every apply.
        String::from_utf8(bytes).expect("text buffer invariant")
    }

    /// Text of `[start, end)`, clamped to the buffer bounds.  Only the
    /// pieces intersecting the range are copied, so this is
    /// O(range + pieces spanned), never O(file): it is the read used on
    /// the typing path (edit validation, inverse capture).
    ///
    /// Ranges that start or end inside a multi-byte character are
    /// returned lossily rather than panicking; callers that need strict
    /// boundaries validate with the same check `apply` uses first.
    pub fn text_range(&self, start: u64, end: u64) -> String {
        let start = start.min(self.byte_len);
        let end = end.min(self.byte_len);
        if start >= end {
            return String::new();
        }
        let mut bytes = Vec::with_capacity((end - start) as usize);
        for index in self.piece_index(start)..self.pieces.len() {
            let piece = self.pieces[index];
            let position = self.piece_start(index);
            let piece_end = self.piece_ends[index];
            let from = start.max(position);
            let to = end.min(piece_end);
            if from < to {
                let source = self.source(piece.source);
                let from_in_piece = piece.start + (from - position);
                let slice_start = from_in_piece as usize;
                bytes.extend_from_slice(&source[slice_start..slice_start + (to - from) as usize]);
            }
            if piece_end >= end {
                break;
            }
        }
        match String::from_utf8(bytes) {
            Ok(text) => text,
            Err(error) => String::from_utf8_lossy(error.as_bytes()).into_owned(),
        }
    }

    /// Byte at `offset`, looked up piece-locally (no full-text copy).
    pub fn byte_at(&self, offset: u64) -> Option<u8> {
        if offset >= self.byte_len {
            return None;
        }
        let index = self.piece_index(offset);
        let piece = self.pieces[index];
        self.source(piece.source)
            .get((piece.start + (offset - self.piece_start(index))) as usize)
            .copied()
    }

    /// UTF-8 boundary check on the piece table itself: in a valid UTF-8
    /// buffer an offset is a boundary iff it is 0/len or the byte there
    /// is not a continuation byte.
    fn is_char_boundary(&self, offset: u64) -> bool {
        if offset == 0 || offset == self.byte_len {
            return true;
        }
        match self.byte_at(offset) {
            Some(byte) => byte & 0xC0 != 0x80,
            None => false,
        }
    }

    /// Splice `starts` (the line starts of the pre-edit text) for one
    /// edit given in pre-edit coordinates, then for a whole batch by
    /// processing edits in reverse: applying the last edit first keeps
    /// every earlier edit's coordinates valid in the intermediate text,
    /// and each splice shifts the already-updated tail by its delta.
    ///
    /// Single-edit rule: starts `<= start` are kept verbatim, starts in
    /// `(start, end]` belonged to replaced text and are dropped, starts
    /// `> end` shift by `inserted.len() - (end - start)`.  New starts
    /// come only from '\n' bytes inside the inserted text.
    fn splice_line_starts(starts: &mut Vec<u64>, edits: &[(u64, u64, &str)]) {
        for &(start, end, inserted) in edits.iter().rev() {
            let delta = inserted.len() as i64 - (end - start) as i64;
            let keep_up_to = starts.partition_point(|&s| s <= start);
            let tail_from = starts.partition_point(|&s| s <= end);
            if delta != 0 {
                for entry in &mut starts[tail_from..] {
                    *entry = (*entry as i64 + delta) as u64;
                }
            }
            let new_starts: Vec<u64> = inserted
                .bytes()
                .enumerate()
                .filter(|&(_, byte)| byte == b'\n')
                .map(|(index, _)| start + index as u64 + 1)
                .collect();
            starts.splice(keep_up_to..tail_from, new_starts);
        }
    }

    fn source(&self, source: Source) -> &[u8] {
        match source {
            Source::Original => self.original.as_slice(),
            Source::Edit => &self.edit_bytes,
        }
    }

    fn write_pieces(&self, out: &mut Vec<u8>) {
        for piece in &self.pieces {
            let source = self.source(piece.source);
            let start = piece.start as usize;
            out.extend_from_slice(&source[start..start + piece.len as usize]);
        }
    }

    // Il solo unsafe è la `madvise` di fine scansione (sotto).
    #[allow(unsafe_code)]
    fn line_starts(&mut self) -> &[u64] {
        if self.line_starts.is_none() {
            // First build only: stream the piece source bytes directly
            // (no `String` copy of the whole buffer). `memchr` finds the
            // newlines at memory bandwidth; on a mapped source advise
            // Sequential so the kernel drops pages behind the scan
            // instead of building up resident RSS over a huge file.
            let mut starts = vec![0u64];
            let mut position = 0u64;
            for piece in &self.pieces {
                let mapped = match (&self.original, piece.source) {
                    (Original::Mapped(map), Source::Original) => Some(map.clone()),
                    _ => None,
                };
                #[cfg(unix)]
                if let Some(map) = &mapped {
                    let _ = map.advise(memmap2::Advice::Sequential);
                }
                let source = self.source(piece.source);
                let slice = &source[piece.start as usize..(piece.start + piece.len) as usize];
                for index in memchr::memchr_iter(b'\n', slice) {
                    starts.push(position + index as u64 + 1);
                }
                #[cfg(unix)]
                if let Some(map) = &mapped {
                    // Scansione finita: lascia cadere le pagine pulite
                    // faultate (si ricaricano dal file alla lettura);
                    // la mappa resta, la RSS no. Solo per l'intera
                    // mappa (puntatore già allineato a pagina).
                    if piece.start == 0 && piece.len as usize == map.len() {
                        unsafe {
                            libc::madvise(
                                map.as_ptr() as *mut libc::c_void,
                                map.len(),
                                libc::MADV_DONTNEED,
                            );
                        }
                    }
                    // Torna all'accesso casuale dell'editor.
                    let _ = map.advise(memmap2::Advice::Normal);
                }
                position += piece.len;
            }
            self.line_starts = Some(starts);
        }
        self.line_starts.as_deref().unwrap_or(&[0])
    }

    /// The shared owned text when the buffer is still the untouched
    /// original string: lets the editor snapshot share it instead of
    /// copying the whole document.
    pub fn shared_text(&self) -> Option<std::sync::Arc<String>> {
        let piece = self.pieces.first()?;
        if self.pieces.len() != 1
            || piece.source != Source::Original
            || piece.start != 0
            || piece.len != self.byte_len
        {
            return None;
        }
        match &self.original {
            Original::Owned(text) => Some(std::sync::Arc::clone(text)),
            Original::Mapped(_) => None,
        }
    }

    /// The shared mapping when the buffer is exactly one original piece
    /// over a file mapping — lets callers borrow the mapped text
    /// instead of copying the whole buffer.
    pub fn mapped_arc(&self) -> Option<std::sync::Arc<Mmap>> {
        let piece = self.pieces.first()?;
        if self.pieces.len() != 1
            || piece.source != Source::Original
            || piece.start != 0
            || piece.len != self.byte_len
        {
            return None;
        }
        match &self.original {
            Original::Mapped(map) => Some(map.clone()),
            Original::Owned(_) => None,
        }
    }

    /// Byte offset of every line start, building the index if needed.
    pub fn line_start_offsets(&mut self) -> Vec<u64> {
        self.line_starts().to_vec()
    }

    /// As [`Self::line_start_offsets`] but borrows the index instead of
    /// cloning it (on a 100M-line file the clone alone is ~1 GB).
    pub fn line_starts_slice(&mut self) -> &[u64] {
        self.line_starts()
    }

    pub fn line_count(&mut self) -> u64 {
        self.line_starts().len() as u64
    }

    /// Applies a non-overlapping batch atomically.  Returns the transaction
    /// that can be undone.
    ///
    /// Undo grouping: a single-edit transaction that continues the
    /// previous one (forward insertion, backspace run or delete-key run)
    /// within [`Self::undo_group_window`] of it merges into the top undo
    /// step instead of creating a new one; the returned transaction is
    /// then the merged group.  Multi-edit batches and replacements never
    /// merge, and neither do edits after a gap in position or time, after
    /// [`Self::break_undo_group`], or after undo/redo.  A rejected edit
    /// leaves the open group untouched.
    pub fn apply(&mut self, edits: Vec<Edit>) -> Result<Transaction, BufferError> {
        if edits.is_empty() {
            return Ok(Transaction {
                edits: Vec::new(),
                inverse: Vec::new(),
            });
        }
        Ok(self
            .apply_internal(edits, true)?
            .expect("transazione richiesta"))
    }

    /// Come [`Self::apply`], ma senza restituire la transazione (che nei
    /// gruppi lunghi veniva clonata a ogni tasto solo per essere scartata
    /// dal chiamante).
    pub fn apply_silent(&mut self, edits: Vec<Edit>) -> Result<(), BufferError> {
        if edits.is_empty() {
            return Ok(());
        }
        self.apply_internal(edits, false).map(|_| ())
    }

    fn apply_internal(
        &mut self,
        mut edits: Vec<Edit>,
        want_transaction: bool,
    ) -> Result<Option<Transaction>, BufferError> {
        edits.sort_by_key(|edit| (edit.start, edit.end));
        // Validate piece-locally: no full-text copy on the typing path.
        // Error mapping is unchanged from the previous `text()`-based
        // validation (out-of-bounds/overlap -> OverlappingEdits).
        let mut previous_end = 0u64;
        for edit in &edits {
            if edit.start.0 > edit.end.0
                || edit.end.0 > self.byte_len
                || edit.start.0 < previous_end
            {
                return Err(BufferError::OverlappingEdits);
            }
            if !self.is_char_boundary(edit.start.0) || !self.is_char_boundary(edit.end.0) {
                return Err(BufferError::NotCharBoundary);
            }
            previous_end = edit.end.0;
        }

        let mut inverse = Vec::with_capacity(edits.len());
        let mut delta: i64 = 0;
        for edit in &edits {
            // Inverse positions are in the *post-edit* buffer: prior edits
            // may have shifted this range.
            let post_start = (edit.start.0 as i64 + delta) as u64;
            let new_len = edit.text.len() as u64;
            // Only the replaced span is materialised.
            let old_text = self.text_range(edit.start.0, edit.end.0);
            inverse.push(Edit::replace(
                ByteOffset(post_start),
                ByteOffset(post_start + new_len),
                old_text,
            ));
            delta += new_len as i64 - (edit.end.0 - edit.start.0) as i64;
        }

        self.splice_pieces(&edits);
        self.compact_edit_bytes();
        // Maintain the cache incrementally when it exists; when it is
        // `None` it stays `None` and the next line query builds it once
        // (streaming over the piece sources, see `line_starts`).
        if let Some(starts) = &mut self.line_starts {
            let spans: Vec<(u64, u64, &str)> = edits
                .iter()
                .map(|edit| (edit.start.0, edit.end.0, edit.text.as_str()))
                .collect();
            Self::splice_line_starts(starts, &spans);
        }

        let transaction = Transaction { edits, inverse };
        // Decide before mutating the group state; `transaction` coordinates
        // are in the pre-edit buffer, like `last_group.position`.
        let now = self.now();
        let merge_kind = self.mergeable_kind(now, &transaction);

        if !matches!(merge_kind, Some(GroupKind::DeleteBackward)) {
            self.flush_delete_pending();
        }
        self.redo.clear();
        let result = if let Some(kind) = merge_kind {
            self.last_group = Some(self.merge_into_top(kind, &transaction));
            self.undo_bytes += transaction_bytes(&transaction);
            self.trim_undo_bytes();
            if want_transaction {
                self.flush_delete_pending();
                Some(
                    self.undo
                        .last()
                        .expect("mergeable_kind required a top transaction")
                        .clone(),
                )
            } else {
                None
            }
        } else {
            let returned = if want_transaction {
                Some(transaction.clone())
            } else {
                None
            };
            self.last_group = classify_group(&transaction);
            self.undo_bytes += transaction_bytes(&transaction);
            self.undo.push(transaction);
            if self.undo.len() > self.max_undo {
                let dropped = self.undo.remove(0);
                self.undo_bytes = self.undo_bytes.saturating_sub(transaction_bytes(&dropped));
            }
            self.trim_undo_bytes();
            returned
        };
        self.last_edit_at = Some(now);
        Ok(result)
    }

    /// Applica un batch ordinato non sovrapposto aggiornando solo la
    /// finestra di pezzi toccata: prima ogni edit ricostruiva tutti i pezzi
    /// e l'indice degli estremi. Gli estremi successivi slittano del delta.
    fn splice_pieces(&mut self, edits: &[Edit]) {
        if edits.is_empty() {
            return;
        }
        let first_start = edits[0].start.0;
        let last_end = edits[edits.len() - 1].end.0;
        let old_len = self.pieces.len();
        let start_piece = if old_len == 0 || first_start >= self.byte_len {
            old_len
        } else {
            self.piece_index(first_start)
        };
        let mut end_piece = if old_len == 0 || last_end >= self.byte_len {
            old_len
        } else {
            let index = self.piece_index(last_end);
            if self.piece_start(index) == last_end {
                index
            } else {
                (index + 1).min(old_len)
            }
        };
        if end_piece < start_piece {
            end_piece = start_piece;
        }
        let (span_start, span_end) = if end_piece == start_piece {
            (first_start, first_start)
        } else {
            let span_start = if start_piece == old_len {
                first_start
            } else {
                self.piece_start(start_piece)
            };
            let span_end = if end_piece == 0 {
                last_end
            } else {
                self.piece_ends[end_piece - 1]
            };
            (span_start, span_end)
        };
        let mut inserted: Vec<(u64, u64)> = Vec::with_capacity(edits.len());
        for edit in edits {
            if edit.text.is_empty() {
                inserted.push((0, 0));
            } else {
                let start = self.edit_bytes.len() as u64;
                self.edit_bytes.extend_from_slice(edit.text.as_bytes());
                inserted.push((start, edit.text.len() as u64));
            }
        }
        let mut replacement = Vec::new();
        let mut cursor = span_start;
        for (edit, (start, len)) in edits.iter().zip(inserted) {
            self.emit_range(&mut replacement, cursor, edit.start.0);
            if len > 0 {
                push_piece(
                    &mut replacement,
                    Piece {
                        source: Source::Edit,
                        start,
                        len,
                    },
                );
            }
            cursor = edit.end.0;
        }
        self.emit_range(&mut replacement, cursor, span_end);

        let new_count = replacement.len();
        self.pieces.splice(start_piece..end_piece, replacement);
        // Fondu i pezzi adiacenti alla giunzione (es. digitazione ripetuta
        // allo stesso confine) e riallinea gli estremi dal primo toccato.
        let from = start_piece.saturating_sub(1);
        let to = (start_piece + new_count + 1).min(self.pieces.len());
        if from < to {
            let mut merged = Vec::with_capacity(to - from);
            for piece in &self.pieces[from..to] {
                push_piece(&mut merged, *piece);
            }
            self.pieces.splice(from..to, merged);
        }
        self.piece_ends.truncate(from);
        let mut end = if from == 0 {
            0
        } else {
            self.piece_ends[from - 1]
        };
        for piece in &self.pieces[from..] {
            end += piece.len;
            self.piece_ends.push(end);
        }
        self.byte_len = end;
    }

    fn emit_range(&self, out: &mut Vec<Piece>, start: u64, end: u64) {
        if end <= start {
            return;
        }
        let first = self.piece_index(start);
        for index in first..self.pieces.len() {
            let piece = self.pieces[index];
            let position = self.piece_start(index);
            let piece_end = self.piece_ends[index];
            let from = start.max(position);
            let to = end.min(piece_end);
            if from < to {
                push_piece(
                    out,
                    Piece {
                        source: piece.source,
                        start: piece.start + (from - position),
                        len: to - from,
                    },
                );
            }
            if piece_end >= end {
                break;
            }
        }
    }

    /// Compatta `edit_bytes` quando i byte non più referenziati dai pezzi
    /// sono più della metà: prima cresceva senza fine (ogni tasto aggiunge
    /// una copia testuale e cancellazioni/undo non la recuperavano mai).
    fn compact_edit_bytes(&mut self) {
        const MIN_COMPACT: usize = 1 << 20;
        if self.edit_bytes.len() < MIN_COMPACT || self.edit_bytes.len() < self.compact_check_at {
            return;
        }
        // Ricontrolla solo dopo altri 256 KiB di edit: i byte morti in eccesso
        // restano limitati a questo margine, evitando la scansione di tutti i
        // pezzi a ogni tasto quando `edit_bytes` è grande ma quasi tutto vivo.
        self.compact_check_at = self.edit_bytes.len() + MIN_COMPACT / 4;
        let live: u64 = self
            .pieces
            .iter()
            .filter(|piece| piece.source == Source::Edit)
            .map(|piece| piece.len)
            .sum();
        if self.edit_bytes.len() as u64 <= live.saturating_mul(2) {
            return;
        }
        let mut compacted = Vec::with_capacity(live as usize);
        for piece in &mut self.pieces {
            if piece.source == Source::Edit {
                let start = piece.start as usize;
                let end = start + piece.len as usize;
                let new_start = compacted.len() as u64;
                compacted.extend_from_slice(&self.edit_bytes[start..end]);
                piece.start = new_start;
            }
        }
        self.edit_bytes = compacted;
        self.compact_check_at = self.edit_bytes.len() + MIN_COMPACT / 4;
    }

    /// Index of the piece holding `offset` (the last piece for `offset ==
    /// len`); 0 for an empty buffer.
    fn piece_index(&self, offset: u64) -> usize {
        self.piece_ends
            .partition_point(|&end| end <= offset)
            .min(self.pieces.len().saturating_sub(1))
    }

    fn piece_start(&self, index: usize) -> u64 {
        if index == 0 {
            0
        } else {
            self.piece_ends[index - 1]
        }
    }

    /// Text of `[start, end)` borrowed from the piece sources when the
    /// range lies inside one piece (the common case for a line or a
    /// word): no copy. `None` when it spans pieces, is out of bounds or
    /// is not on character boundaries.
    pub fn borrow_range(&self, start: u64, end: u64) -> Option<&str> {
        if start > end || end > self.byte_len {
            return None;
        }
        if start == end {
            return Some("");
        }
        let index = self.piece_index(start);
        if end > self.piece_ends[index] {
            return None;
        }
        let piece = self.pieces[index];
        let from = (piece.start + (start - self.piece_start(index))) as usize;
        let bytes = &self.source(piece.source)[from..from + (end - start) as usize];
        std::str::from_utf8(bytes).ok()
    }

    /// Write the whole text to `out` piece by piece: no copy of the
    /// buffer (saving a multi-GB edited file streams from the mapping and
    /// the edit bytes).
    pub fn write_to(&self, out: &mut impl std::io::Write) -> std::io::Result<()> {
        for piece in &self.pieces {
            let source = self.source(piece.source);
            let start = piece.start as usize;
            out.write_all(&source[start..start + piece.len as usize])?;
        }
        Ok(())
    }

    /// The current text is now what the file on disk holds.
    pub fn mark_saved(&mut self) {
        let mut at = 0;
        self.saved.clear();
        for piece in &self.pieces {
            if piece.source == Source::Original {
                self.saved.push(SavedSpan {
                    original: piece.start,
                    len: piece.len,
                    saved: at,
                });
            }
            at += piece.len;
        }
        self.saved_len = at;
    }

    /// Edits (in coordinates of the text last saved or opened) that turn
    /// that text into the current one, without reading the unchanged part:
    /// the crash-recovery copy of a huge document. `None` when they carry
    /// more than `max_text` bytes of text.
    ///
    /// Pieces never change order, so the original spans of the current text
    /// and of the saved one can be walked together.
    pub fn edits_since_saved(&self, max_text: usize) -> Option<Vec<Edit>> {
        let mut edits = Vec::new();
        let mut position = 0u64;
        let mut pending: Vec<u8> = Vec::new();
        let mut total = 0usize;
        let mut add = |pending: &mut Vec<u8>, bytes: &[u8]| {
            total += bytes.len();
            let fits = total <= max_text;
            if fits {
                pending.extend_from_slice(bytes);
            }
            fits
        };
        let mut flush = |pending: &mut Vec<u8>, from: u64, to: u64| -> Option<()> {
            if from < to || !pending.is_empty() {
                let text = String::from_utf8(std::mem::take(pending)).ok()?;
                edits.push(Edit::replace(ByteOffset(from), ByteOffset(to), text));
            }
            Some(())
        };
        for piece in &self.pieces {
            let source = self.source(piece.source);
            let end = piece.start + piece.len;
            let mut at = piece.start;
            if piece.source == Source::Original {
                let first = self
                    .saved
                    .partition_point(|span| span.original + span.len <= at);
                for span in &self.saved[first..] {
                    if span.original >= end {
                        break;
                    }
                    let from = span.original.max(at);
                    let to = (span.original + span.len).min(end);
                    if !add(&mut pending, &source[at as usize..from as usize]) {
                        return None;
                    }
                    let kept = span.saved + (from - span.original);
                    flush(&mut pending, position, kept)?;
                    position = kept + (to - from);
                    at = to;
                }
            }
            if !add(&mut pending, &source[at as usize..end as usize]) {
                return None;
            }
        }
        flush(&mut pending, position, self.saved_len)?;
        Some(edits)
    }

    /// Number of pieces (diagnostics and tests).
    pub fn piece_count(&self) -> usize {
        self.pieces.len()
    }

    /// Drop the line index: callers that keep their own index (the
    /// editor on huge files) stop paying its upkeep on every edit and its
    /// 8 bytes per line. Line queries rebuild it on demand.
    pub fn release_line_index(&mut self) {
        self.line_starts = None;
    }

    /// The transaction undo would revert next / redo would re-apply next.
    /// After [`Self::undo`], `redo_top().inverse` are the edits just
    /// applied (coordinates in the text before the undo); after
    /// [`Self::redo`], `undo_top().edits` likewise.
    pub fn undo_top(&mut self) -> Option<&Transaction> {
        self.flush_delete_pending();
        self.undo.last()
    }

    pub fn redo_top(&mut self) -> Option<&Transaction> {
        self.flush_delete_pending();
        self.redo.last()
    }

    pub fn undo(&mut self) -> bool {
        // Undo/redo are themselves grouping barriers: an edit after them
        // never merges into the transaction they moved between stacks.
        self.break_undo_group();
        let Some(transaction) = self.undo.pop() else {
            return false;
        };
        self.undo_bytes = self
            .undo_bytes
            .saturating_sub(transaction_bytes(&transaction));
        if self.apply_raw(&transaction.inverse).is_ok() {
            self.redo.push(transaction);
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        self.break_undo_group();
        let Some(transaction) = self.redo.pop() else {
            return false;
        };
        if self.apply_raw(&transaction.edits).is_ok() {
            self.undo_bytes += transaction_bytes(&transaction);
            self.undo.push(transaction);
            true
        } else {
            false
        }
    }

    fn apply_raw(&mut self, edits: &[Edit]) -> Result<(), BufferError> {
        // Reuse `apply` without touching the undo stack.
        let mut sorted = edits.to_vec();
        sorted.sort_by_key(|edit| (edit.start, edit.end));
        self.splice_pieces(&sorted);
        self.compact_edit_bytes();
        // Undo/redo restore the index by the same delta splice, using
        // the inverse/forward edit spans (coordinates in the text being
        // left), so an exact previous `line_starts` is recovered
        // without a rescan or a Vec snapshot per transaction.
        if let Some(starts) = &mut self.line_starts {
            let spans: Vec<(u64, u64, &str)> = sorted
                .iter()
                .map(|edit| (edit.start.0, edit.end.0, edit.text.as_str()))
                .collect();
            Self::splice_line_starts(starts, &spans);
        }
        Ok(())
    }

    /// Byte offset of a Unicode scalar offset.
    ///
    /// Scorre i pezzi senza materializzare l'intero testo: prima ogni
    /// conversione (usata dall'LSP a ogni tasto) copiava tutto il file.
    pub fn byte_of_char(&mut self, offset: CharOffset) -> Result<ByteOffset, BufferError> {
        let mut chars = 0u64;
        let mut base = 0u64;
        for index in 0..self.pieces.len() {
            let piece = self.pieces[index];
            let source = self.source(piece.source);
            let start = piece.start as usize;
            let slice = &source[start..start + piece.len as usize];
            let text = std::str::from_utf8(slice).map_err(|_| BufferError::InvalidUtf8)?;
            for (byte, _) in text.char_indices() {
                if chars == offset.0 {
                    return Ok(ByteOffset(base + byte as u64));
                }
                chars += 1;
            }
            base += piece.len;
        }
        if chars == offset.0 {
            Ok(ByteOffset(self.byte_len))
        } else {
            Err(BufferError::OutOfBounds)
        }
    }

    /// Unicode scalar offset of a byte offset.
    pub fn char_of_byte(&mut self, offset: ByteOffset) -> Result<CharOffset, BufferError> {
        if offset.0 > self.byte_len || !self.is_char_boundary(offset.0) {
            return Err(BufferError::NotCharBoundary);
        }
        let mut chars = 0u64;
        let mut position = 0u64;
        for index in 0..self.pieces.len() {
            let piece = self.pieces[index];
            let piece_end = self.piece_ends[index];
            let source = self.source(piece.source);
            let start = piece.start as usize;
            let take = (offset.0.min(piece_end) - position) as usize;
            if take > 0 {
                let text = std::str::from_utf8(&source[start..start + take])
                    .map_err(|_| BufferError::InvalidUtf8)?;
                chars += text.chars().count() as u64;
            }
            position = piece_end;
            if position >= offset.0 {
                break;
            }
        }
        Ok(CharOffset(chars))
    }

    /// UTF-16 code-unit offset of a byte offset.
    pub fn utf16_of_byte(&mut self, offset: ByteOffset) -> Result<Utf16Offset, BufferError> {
        if offset.0 > self.byte_len || !self.is_char_boundary(offset.0) {
            return Err(BufferError::NotCharBoundary);
        }
        let mut units = 0u64;
        let mut position = 0u64;
        for index in 0..self.pieces.len() {
            let piece = self.pieces[index];
            let piece_end = self.piece_ends[index];
            let source = self.source(piece.source);
            let start = piece.start as usize;
            let take = (offset.0.min(piece_end) - position) as usize;
            if take > 0 {
                let text = std::str::from_utf8(&source[start..start + take])
                    .map_err(|_| BufferError::InvalidUtf8)?;
                units += text.chars().map(|c| c.len_utf16() as u64).sum::<u64>();
            }
            position = piece_end;
            if position >= offset.0 {
                break;
            }
        }
        Ok(Utf16Offset(units))
    }

    /// Line/byte-column point for a byte offset.
    pub fn point_of_byte(&mut self, offset: ByteOffset) -> Result<Point, BufferError> {
        if offset.0 > self.byte_len {
            return Err(BufferError::OutOfBounds);
        }
        let starts = self.line_starts();
        let line = match starts.binary_search(&offset.0) {
            Ok(index) => index as u64,
            Err(index) => index as u64 - 1,
        };
        Ok(Point {
            line,
            column: offset.0 - starts[line as usize],
        })
    }
}

#[cfg(test)]
mod tests;
