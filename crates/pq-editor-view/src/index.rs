//! Indice delle righe e file mappato in memoria.
//!
//! Il file non viene mai copiato: [`TextFile`] tiene un `Mmap` (o, per i test,
//! un `Vec<u8>`) e un [`LineIndex`] **sparso**, costruito una sola volta con
//! `memchr`. L'indice registra l'offset d'inizio di una riga ogni
//! [`CHECKPOINT`] righe: su 4 GB con righe da 64 byte sono ~65 000 voci
//! (~0,5 MB) invece di 67 milioni.
//!
//! - riga → offset: checkpoint `line / CHECKPOINT`, poi al più
//!   `CHECKPOINT - 1` salti con `memchr`;
//! - offset → riga: **ricerca binaria** sui checkpoint, poi conteggio dei
//!   `\n` nel tratto residuo.
//!
//! ## Convenzione sulle righe
//!
//! Il terminatore è `\n`; un `\r` immediatamente prima di `\n` (CRLF) fa parte
//! del terminatore e non del contenuto. Il numero di righe è `conteggio('\n') + 1`:
//! un file vuoto ha una riga vuota, `"a\n"` ha due righe (`"a"` e `""`), come
//! in QScintilla/2.3.0. Un `\r` isolato (EOL Mac classico) **non** spezza la
//! riga: vedi i limiti in `lib.rs`.

use std::borrow::Cow;
use std::fs::File;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};

use memmap2::Mmap;

/// Righe tra due checkpoint dell'indice sparso.
pub const CHECKPOINT: u64 = 1024;

/// Indice sparso delle righe di un buffer di byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineIndex {
    /// `checkpoints[k]` = offset d'inizio della riga `k * CHECKPOINT`.
    checkpoints: Vec<u64>,
    line_count: u64,
    len: u64,
}

impl LineIndex {
    /// Costruisce l'indice con una sola passata su `bytes`.
    pub fn build(bytes: &[u8]) -> Self {
        let mut checkpoints = vec![0u64];
        let mut line = 0u64;
        for pos in memchr::memchr_iter(b'\n', bytes) {
            line += 1;
            if line.is_multiple_of(CHECKPOINT) {
                checkpoints.push(pos as u64 + 1);
            }
        }
        Self {
            checkpoints,
            line_count: line + 1,
            len: bytes.len() as u64,
        }
    }

    /// Numero di righe (sempre ≥ 1).
    pub fn line_count(&self) -> u64 {
        self.line_count
    }

    /// Lunghezza in byte del buffer indicizzato.
    pub fn byte_len(&self) -> u64 {
        self.len
    }

    /// Voci dell'indice (utile per misurarne la memoria).
    pub fn checkpoint_count(&self) -> usize {
        self.checkpoints.len()
    }

    /// Offset del primo byte della riga `line` (0-based).
    pub fn line_start(&self, bytes: &[u8], line: u64) -> Option<u64> {
        if line >= self.line_count {
            return None;
        }
        let k = (line / CHECKPOINT) as usize;
        let mut pos = self.checkpoints[k] as usize;
        for _ in 0..line % CHECKPOINT {
            // L'indice garantisce che il `\n` esista.
            pos += memchr::memchr(b'\n', &bytes[pos..])? + 1;
        }
        Some(pos as u64)
    }

    /// Intervallo di byte del contenuto della riga, senza `\n` né `\r\n`.
    pub fn line_range(&self, bytes: &[u8], line: u64) -> Option<Range<usize>> {
        let start = self.line_start(bytes, line)? as usize;
        Some(start..content_end(bytes, start))
    }

    /// Riga (0-based) che contiene il byte `offset`. Un offset oltre la fine
    /// viene portato alla fine del file. Il `\n` (e il `\r` di un CRLF)
    /// appartiene alla riga che termina.
    pub fn line_of_offset(&self, bytes: &[u8], offset: u64) -> u64 {
        let offset = offset.min(self.len);
        let k = self.checkpoints.partition_point(|&start| start <= offset) - 1;
        let from = self.checkpoints[k] as usize;
        let newlines = memchr::memchr_iter(b'\n', &bytes[from..offset as usize]).count();
        k as u64 * CHECKPOINT + newlines as u64
    }
}

/// Fine del contenuto della riga che inizia a `start`.
fn content_end(bytes: &[u8], start: usize) -> usize {
    match memchr::memchr(b'\n', &bytes[start..]) {
        Some(rel) => {
            let nl = start + rel;
            if nl > start && bytes[nl - 1] == b'\r' {
                nl - 1
            } else {
                nl
            }
        }
        None => bytes.len(),
    }
}

enum Storage {
    Mapped(Mmap),
    Owned(Vec<u8>),
}

/// File di testo in sola lettura, mappato in memoria e indicizzato per righe.
pub struct TextFile {
    storage: Storage,
    index: LineIndex,
    path: Option<PathBuf>,
}

impl std::fmt::Debug for TextFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextFile")
            .field("path", &self.path)
            .field("len", &self.index.len)
            .field("lines", &self.index.line_count)
            .finish()
    }
}

impl TextFile {
    /// Apre `path` con `mmap` e costruisce l'indice (una passata sul file).
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref();
        let file = File::open(path)?;
        let storage = if file.metadata()?.len() == 0 {
            Storage::Owned(Vec::new())
        } else {
            // SAFETY: la mappa è in sola lettura. Se un altro processo tronca o
            // riscrive il file mentre è aperto, il contenuto visto può
            // cambiare (o l'accesso fallire con SIGBUS): è il limite noto di
            // ogni viewer basato su mmap, documentato in `lib.rs`.
            Storage::Mapped(unsafe { Mmap::map(&file)? })
        };
        let mut text = Self::with_storage(storage);
        text.path = Some(path.to_path_buf());
        Ok(text)
    }

    /// Costruisce da byte in memoria (test, buffer piccoli).
    pub fn from_bytes(bytes: impl Into<Vec<u8>>) -> Self {
        Self::with_storage(Storage::Owned(bytes.into()))
    }

    fn with_storage(storage: Storage) -> Self {
        let index = match &storage {
            Storage::Mapped(map) => LineIndex::build(map),
            Storage::Owned(vec) => LineIndex::build(vec),
        };
        Self {
            storage,
            index,
            path: None,
        }
    }

    /// Byte del file.
    pub fn bytes(&self) -> &[u8] {
        match &self.storage {
            Storage::Mapped(map) => map,
            Storage::Owned(vec) => vec,
        }
    }

    /// Percorso, se aperto da disco.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Indice delle righe.
    pub fn index(&self) -> &LineIndex {
        &self.index
    }

    /// Numero di righe (sempre ≥ 1).
    pub fn line_count(&self) -> u64 {
        self.index.line_count
    }

    /// Lunghezza in byte.
    pub fn byte_len(&self) -> u64 {
        self.index.len
    }

    /// Offset d'inizio della riga.
    pub fn line_start(&self, line: u64) -> Option<u64> {
        self.index.line_start(self.bytes(), line)
    }

    /// Riga che contiene `offset`.
    pub fn line_of_offset(&self, offset: u64) -> u64 {
        self.index.line_of_offset(self.bytes(), offset)
    }

    /// Contenuto grezzo della riga, senza terminatore.
    pub fn line_bytes(&self, line: u64) -> Option<&[u8]> {
        let range = self.index.line_range(self.bytes(), line)?;
        Some(&self.bytes()[range])
    }

    /// Contenuto della riga come testo (UTF-8 lossy), troncato a `max_bytes`
    /// sul confine di un carattere.
    pub fn line_text(&self, line: u64, max_bytes: usize) -> Option<Cow<'_, str>> {
        self.line_bytes(line)
            .map(|bytes| String::from_utf8_lossy(truncate_utf8(bytes, max_bytes)))
    }

    /// Fino a `count` righe consecutive a partire da `first`: un solo salto
    /// nell'indice, poi scansione sequenziale.
    pub fn lines_from(&self, first: u64, count: usize) -> Lines<'_> {
        let pos = self.line_start(first).map(|p| p as usize);
        Lines {
            bytes: self.bytes(),
            pos,
            left: count,
        }
    }
}

/// Iteratore sulle righe (contenuto senza terminatore) di un [`TextFile`].
pub struct Lines<'a> {
    bytes: &'a [u8],
    pos: Option<usize>,
    left: usize,
}

impl<'a> Iterator for Lines<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        if self.left == 0 {
            return None;
        }
        let start = self.pos?;
        self.left -= 1;
        let end = content_end(self.bytes, start);
        self.pos = memchr::memchr(b'\n', &self.bytes[start..]).map(|rel| start + rel + 1);
        Some(&self.bytes[start..end])
    }
}

/// Tronca a `max` byte senza spezzare una sequenza UTF-8 valida.
pub fn truncate_utf8(bytes: &[u8], max: usize) -> &[u8] {
    if bytes.len() <= max {
        return bytes;
    }
    let mut cut = max;
    // Al più 3 byte di continuazione (10xxxxxx) da scartare.
    while cut > 0 && max - cut < 4 && bytes[cut] & 0xC0 == 0x80 {
        cut -= 1;
    }
    &bytes[..cut]
}

/// Testo da mostrare per una riga: UTF-8 lossy, troncato a `max_bytes`, tab
/// espansi a multipli di `tab_width` colonne (colonna = carattere Unicode).
pub fn display_line(bytes: &[u8], max_bytes: usize, tab_width: usize) -> String {
    let text = String::from_utf8_lossy(truncate_utf8(bytes, max_bytes));
    if !text.contains('\t') || tab_width == 0 {
        return text.into_owned();
    }
    let mut out = String::with_capacity(text.len() + 8);
    let mut col = 0usize;
    for ch in text.chars() {
        if ch == '\t' {
            let n = tab_width - col % tab_width;
            out.extend(std::iter::repeat_n(' ', n));
            col += n;
        } else {
            out.push(ch);
            col += 1;
        }
    }
    out
}
