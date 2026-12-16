//! Modifica esadecimale (punto 9 di oxi-note): tabella a pezzi di byte
//! sopra il file originale. Sovrascrivere, inserire o eliminare costa in
//! proporzione ai pezzi, non alla dimensione del file: un file da
//! gigabyte si modifica leggendo dal disco solo le righe mostrate, e il
//! salvataggio lo riscrive in streaming su un file temporaneo che poi
//! sostituisce l'originale (mai una copia intera in memoria).

use std::io::{self, Read as _, Seek as _, SeekFrom, Write};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::hex_view::Source;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum From {
    Original,
    Added,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Piece {
    from: From,
    start: u64,
    len: u64,
}

/// Limite della cronologia annulla/ripeti.
const HISTORY: usize = 1000;
/// Blocco di lettura per ricerca e salvataggio.
const CHUNK: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct ByteDoc {
    source: Source,
    /// Dimensione dell'originale all'apertura.
    base_len: u64,
    pieces: Vec<Piece>,
    added: Vec<u8>,
    len: u64,
    undo: Vec<(Vec<Piece>, u64)>,
    redo: Vec<(Vec<Piece>, u64)>,
}

impl ByteDoc {
    pub fn new(source: Source, size: u64) -> Self {
        Self {
            source,
            base_len: size,
            pieces: initial_pieces(size),
            added: Vec::new(),
            len: size,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    /// Diverso dall'originale (dopo annulla fino all'inizio torna `false`).
    pub fn is_modified(&self) -> bool {
        self.pieces != initial_pieces(self.base_len)
    }

    /// Copia leggera per la ricerca in sottofondo (senza cronologia).
    pub fn for_search(&self) -> Self {
        Self {
            source: self.source.clone(),
            base_len: self.base_len,
            pieces: self.pieces.clone(),
            added: self.added.clone(),
            len: self.len,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn read_original(&self, start: u64, len: usize) -> io::Result<Vec<u8>> {
        match &self.source {
            Source::Bytes(bytes) => {
                let start = (start as usize).min(bytes.len());
                let end = (start + len).min(bytes.len());
                Ok(bytes[start..end].to_vec())
            }
            Source::File(path) => {
                let mut file = std::fs::File::open(path)?;
                file.seek(SeekFrom::Start(start))?;
                let mut buffer = Vec::with_capacity(len);
                file.take(len as u64).read_to_end(&mut buffer)?;
                Ok(buffer)
            }
        }
    }

    /// Byte `start..start+len` con, per ognuno, se è stato modificato.
    pub fn read_marked(&self, start: u64, len: usize) -> (Vec<u8>, Vec<bool>) {
        let end = (start + len as u64).min(self.len);
        let mut bytes = Vec::with_capacity(len);
        let mut marks = Vec::with_capacity(len);
        let mut position = 0u64;
        for piece in &self.pieces {
            let piece_end = position + piece.len;
            if piece_end > start && position < end {
                let from = start.max(position) - position;
                let to = end.min(piece_end) - position;
                let count = (to - from) as usize;
                match piece.from {
                    From::Original => {
                        let mut chunk = self
                            .read_original(piece.start + from, count)
                            .unwrap_or_default();
                        // File accorciato da fuori: si riempie per non
                        // spostare le colonne.
                        chunk.resize(count, 0);
                        bytes.extend_from_slice(&chunk);
                        marks.extend(std::iter::repeat_n(false, count));
                    }
                    From::Added => {
                        let at = (piece.start + from) as usize;
                        bytes.extend_from_slice(&self.added[at..at + count]);
                        marks.extend(std::iter::repeat_n(true, count));
                    }
                }
            }
            if piece_end >= end {
                break;
            }
            position = piece_end;
        }
        (bytes, marks)
    }

    pub fn read(&self, start: u64, len: usize) -> Vec<u8> {
        self.read_marked(start, len).0
    }

    /// Sostituisce `remove` byte da `at` con `bytes`: sovrascrittura
    /// (`remove == bytes.len()`), inserimento (`remove == 0`) o
    /// eliminazione (`bytes` vuoto).
    pub fn replace(&mut self, at: u64, remove: u64, bytes: &[u8]) {
        let at = at.min(self.len);
        let remove = remove.min(self.len - at);
        if remove == 0 && bytes.is_empty() {
            return;
        }
        let saved = (self.pieces.clone(), self.len);
        self.apply_replace(at, remove, bytes);
        self.undo.push(saved);
        if self.undo.len() > HISTORY {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Applica la sostituzione senza toccare la cronologia: il chiamante
    /// salva lo stato prima (per `replace_all` una sola voce di undo).
    fn apply_replace(&mut self, at: u64, remove: u64, bytes: &[u8]) {
        let inserted = (!bytes.is_empty()).then(|| {
            let piece = Piece {
                from: From::Added,
                start: self.added.len() as u64,
                len: bytes.len() as u64,
            };
            self.added.extend_from_slice(bytes);
            piece
        });
        let mut result = Vec::with_capacity(self.pieces.len() + 2);
        let mut position = 0u64;
        let cut_end = at + remove;
        let mut placed = false;
        for piece in &self.pieces {
            let piece_end = position + piece.len;
            // Parte prima del taglio.
            if position < at {
                let keep = piece_end.min(at) - position;
                result.push(Piece {
                    len: keep,
                    ..*piece
                });
            }
            if !placed && piece_end >= at {
                if let Some(new) = inserted {
                    result.push(new);
                }
                placed = true;
            }
            // Parte dopo il taglio.
            if piece_end > cut_end {
                let skip = cut_end.max(position) - position;
                result.push(Piece {
                    from: piece.from,
                    start: piece.start + skip,
                    len: piece.len - skip,
                });
            }
            position = piece_end;
        }
        if !placed && let Some(new) = inserted {
            result.push(new);
        }
        result.retain(|piece| piece.len > 0);
        self.pieces = merge(result);
        self.len = self.len - remove + bytes.len() as u64;
    }

    pub fn undo(&mut self) -> bool {
        let Some((pieces, len)) = self.undo.pop() else {
            return false;
        };
        self.redo
            .push((std::mem::replace(&mut self.pieces, pieces), self.len));
        self.len = len;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some((pieces, len)) = self.redo.pop() else {
            return false;
        };
        self.undo
            .push((std::mem::replace(&mut self.pieces, pieces), self.len));
        self.len = len;
        true
    }

    /// Prima occorrenza di `needle` da `from`, a blocchi con
    /// sovrapposizione; legge il documento modificato, non il file.
    pub fn find(
        &self,
        needle: &[u8],
        from: u64,
        cancel: &AtomicBool,
    ) -> Result<Option<u64>, String> {
        if needle.is_empty() {
            return Ok(None);
        }
        let mut base = from;
        let mut carry: Vec<u8> = Vec::new();
        while base < self.len {
            if cancel.load(Ordering::Relaxed) {
                return Err("ricerca annullata".to_string());
            }
            let chunk = self.read(base, CHUNK);
            if chunk.is_empty() {
                break;
            }
            let carried = carry.len() as u64;
            let mut haystack = std::mem::take(&mut carry);
            haystack.extend_from_slice(&chunk);
            if let Some(at) = haystack
                .windows(needle.len())
                .position(|window| window == needle)
            {
                return Ok(Some(base - carried + at as u64));
            }
            let keep = needle.len().saturating_sub(1).min(haystack.len());
            carry = haystack[haystack.len() - keep..].to_vec();
            base += chunk.len() as u64;
        }
        Ok(None)
    }

    /// Sostituisce tutte le occorrenze; restituisce quante. Un solo passo
    /// di annulla per tutte.
    pub fn replace_all(
        &mut self,
        needle: &[u8],
        with: &[u8],
        cancel: &AtomicBool,
    ) -> Result<usize, String> {
        const MAX_REPLACE_HITS: usize = 100_000;
        let mut hits = Vec::new();
        let mut from = 0;
        while let Some(at) = self.find(needle, from, cancel)? {
            if hits.len() >= MAX_REPLACE_HITS {
                return Err(format!(
                    "troppe occorrenze (massimo {MAX_REPLACE_HITS}): restringi la ricerca"
                ));
            }
            hits.push(at);
            from = at + needle.len() as u64;
        }
        if hits.is_empty() {
            return Ok(0);
        }
        let saved = (self.pieces.clone(), self.len);
        // Dalla fine: gli offset precedenti restano validi. Nessuna copia
        // della cronologia per ogni occorrenza (prima era quadratica).
        for at in hits.iter().rev() {
            self.apply_replace(*at, needle.len() as u64, with);
        }
        self.undo.push(saved);
        if self.undo.len() > HISTORY {
            self.undo.remove(0);
        }
        self.redo.clear();
        Ok(hits.len())
    }

    /// Scrive tutto il documento in `out`, a blocchi.
    pub fn write_to(&self, out: &mut impl Write) -> io::Result<()> {
        let mut position = 0;
        while position < self.len {
            let chunk = self.read(position, CHUNK);
            if chunk.is_empty() {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "file accorciato",
                ));
            }
            out.write_all(&chunk)?;
            position += chunk.len() as u64;
        }
        Ok(())
    }
}

fn initial_pieces(size: u64) -> Vec<Piece> {
    if size == 0 {
        Vec::new()
    } else {
        vec![Piece {
            from: From::Original,
            start: 0,
            len: size,
        }]
    }
}

fn merge(pieces: Vec<Piece>) -> Vec<Piece> {
    let mut merged: Vec<Piece> = Vec::with_capacity(pieces.len());
    for piece in pieces {
        if let Some(last) = merged.last_mut()
            && last.from == piece.from
            && last.start + last.len == piece.start
        {
            last.len += piece.len;
            continue;
        }
        merged.push(piece);
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn doc(bytes: &[u8]) -> ByteDoc {
        ByteDoc::new(Source::Bytes(Arc::new(bytes.to_vec())), bytes.len() as u64)
    }

    fn all(doc: &ByteDoc) -> Vec<u8> {
        doc.read(0, doc.len() as usize)
    }

    #[test]
    fn overwrite_insert_delete_and_history_match_a_vector_model() {
        let original: Vec<u8> = (0..=255u8).cycle().take(1000).collect();
        let mut doc = doc(&original);
        let mut model = original.clone();
        let mut states = vec![model.clone()];
        let mut seed = 12345u64;
        let mut next = |limit: u64| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) % limit.max(1)
        };
        for step in 0..400 {
            let at = next(model.len() as u64 + 1);
            let remove = next(6).min(model.len() as u64 - at);
            let bytes: Vec<u8> = (0..next(5)).map(|i| (step + i) as u8).collect();
            doc.replace(at, remove, &bytes);
            let (at, remove) = (at as usize, remove as usize);
            model.splice(at..at + remove, bytes.iter().copied());
            if !(remove == 0 && bytes.is_empty()) {
                states.push(model.clone());
            }
            assert_eq!(all(&doc), model, "passo {step}");
            assert_eq!(doc.len(), model.len() as u64);
        }
        // Annulla tutto, poi ripeti tutto.
        for expected in states.iter().rev().skip(1) {
            assert!(doc.undo());
            assert_eq!(&all(&doc), expected);
        }
        assert!(!doc.undo());
        assert!(!doc.is_modified());
        for expected in states.iter().skip(1) {
            assert!(doc.redo());
            assert_eq!(&all(&doc), expected);
        }
        assert!(doc.is_modified());
    }

    #[test]
    fn marks_flag_only_changed_bytes_and_find_sees_edits() {
        let mut doc = doc(b"ABCDEFGHIJ");
        doc.replace(2, 2, b"xy");
        doc.replace(8, 0, b"!!");
        let (bytes, marks) = doc.read_marked(0, 12);
        assert_eq!(bytes, b"ABxyEFGH!!IJ");
        assert_eq!(
            marks,
            vec![
                false, false, true, true, false, false, false, false, true, true, false, false
            ]
        );
        let cancel = AtomicBool::new(false);
        assert_eq!(doc.find(b"H!!I", 0, &cancel), Ok(Some(7)));
        assert_eq!(doc.find(b"CD", 0, &cancel), Ok(None));
    }

    #[test]
    fn replace_all_is_one_undo_step() {
        let mut doc = doc(b"ab-ab-ab");
        let cancel = AtomicBool::new(false);
        assert_eq!(doc.replace_all(b"ab", b"XYZ", &cancel), Ok(3));
        assert_eq!(all(&doc), b"XYZ-XYZ-XYZ");
        assert!(doc.undo());
        assert_eq!(all(&doc), b"ab-ab-ab");
        assert!(!doc.can_undo());
    }

    #[test]
    fn file_backed_edits_stream_to_the_writer() {
        let path = std::env::temp_dir().join(format!("oxipad-hexedit-{}.bin", std::process::id()));
        let original: Vec<u8> = (0..10_000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&path, &original).unwrap();
        let mut doc = ByteDoc::new(Source::File(path.clone()), original.len() as u64);
        doc.replace(9_990, 10, b"");
        doc.replace(0, 1, &[0xFF]);
        doc.replace(5_000, 0, b"inserito");
        let mut out = Vec::new();
        doc.write_to(&mut out).unwrap();
        let mut expected = original.clone();
        expected.truncate(9_990);
        expected[0] = 0xFF;
        expected.splice(5_000..5_000, b"inserito".iter().copied());
        assert_eq!(out, expected);
        let _ = std::fs::remove_file(path);
    }
}
