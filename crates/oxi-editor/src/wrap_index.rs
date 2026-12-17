//! Indice del word-wrap a blocchi.
//!
//! Prima ogni modifica spostava due vettori paralleli a tutte le righe
//! (`wrap_rows` e `wrap_prefix`): su file grandi con wrap attivo ogni
//! tasto costava O(righe) e la memoria si spostava in blocco. Qui le
//! righe visuali stanno in blocchi di [`BLOCK`] righe logiche con il
//! totale di righe visuali precedenti al blocco; uno splice tocca solo i
//! blocchi interessati e aggiorna i totali dei blocchi successivi.

const BLOCK: usize = 1024;

#[derive(Debug, Clone)]
struct Block {
    /// Colonne di inizio delle righe visuali, appiattite: le righe della
    /// riga logica `i` stanno in `starts[offsets[i]..offsets[i + 1]]`.
    /// Prima ogni riga logica aveva il proprio `Vec<usize>` (24 byte +
    /// heap anche per una riga che sta in una sola riga visuale).
    starts: Vec<usize>,
    /// `offsets[i]` = indice in `starts` della prima riga visuale della
    /// riga logica `i`, e anche numero di righe visuali prima di `i`.
    offsets: Vec<usize>,
    /// Righe visuali prima di questo blocco.
    prefix: u64,
    /// Riga logica di `offsets[0]`.
    first_line: usize,
}

impl Block {
    fn new(rows: Vec<Vec<usize>>) -> Self {
        let total: usize = rows.iter().map(Vec::len).sum();
        let mut starts = Vec::with_capacity(total);
        let mut offsets = Vec::with_capacity(rows.len() + 1);
        offsets.push(0);
        for row in &rows {
            starts.extend_from_slice(row);
            offsets.push(starts.len());
        }
        Self {
            starts,
            offsets,
            prefix: 0,
            first_line: 0,
        }
    }

    fn row_count(&self) -> usize {
        self.offsets.len().saturating_sub(1)
    }

    fn row(&self, offset: usize) -> &[usize] {
        let begin = self.offsets[offset];
        let end = self.offsets[offset + 1];
        &self.starts[begin..end]
    }

    fn total(&self) -> u64 {
        self.offsets.last().copied().unwrap_or(0) as u64
    }

    fn push_row(&mut self, row: &[usize]) {
        self.starts.extend_from_slice(row);
        self.offsets.push(self.starts.len());
    }

    fn split(&self, offset: usize) -> (Self, Self) {
        let cut = self.offsets[offset];
        let left = Self {
            starts: self.starts[..cut].to_vec(),
            offsets: self.offsets[..=offset].to_vec(),
            prefix: 0,
            first_line: 0,
        };
        let right = Self {
            starts: self.starts[cut..].to_vec(),
            offsets: self.offsets[offset..]
                .iter()
                .map(|value| value - cut)
                .collect(),
            prefix: 0,
            first_line: 0,
        };
        (left, right)
    }
}

#[derive(Debug, Default, Clone)]
pub(crate) struct WrapIndex {
    blocks: Vec<Block>,
    /// Righe logiche totali.
    len: usize,
}

impl WrapIndex {
    pub(crate) fn clear(&mut self) {
        self.blocks.clear();
        self.len = 0;
    }

    pub(crate) fn len(&self) -> usize {
        self.len
    }

    pub(crate) fn total(&self) -> u64 {
        self.blocks
            .last()
            .map_or(0, |block| block.prefix + block.total())
    }

    /// `(blocco, offset)` della riga logica `line`, con ricerca binaria
    /// sui `first_line` dei blocchi.
    fn block_for_line(&self, line: usize) -> Option<(usize, usize)> {
        if self.blocks.is_empty() || line >= self.len {
            return None;
        }
        let position = self
            .blocks
            .partition_point(|block| block.first_line <= line);
        let index = position
            .saturating_sub(1)
            .min(self.blocks.len().saturating_sub(1));
        let block = &self.blocks[index];
        if line < block.first_line + block.row_count() {
            Some((index, line - block.first_line))
        } else {
            None
        }
    }

    fn recompute_meta(&mut self, from: usize) {
        let (mut first_line, mut prefix) = if from == 0 {
            (0, 0)
        } else {
            let previous = &self.blocks[from - 1];
            (
                previous.first_line + previous.row_count(),
                previous.prefix + previous.total(),
            )
        };
        for block in self.blocks.iter_mut().skip(from) {
            block.first_line = first_line;
            block.prefix = prefix;
            first_line += block.row_count();
            prefix += block.total();
        }
    }

    /// Righe visuali prima della riga logica `line` (0..=len).
    pub(crate) fn line_prefix(&self, line: usize) -> u64 {
        if line >= self.len {
            return self.total();
        }
        let Some((index, offset)) = self.block_for_line(line) else {
            return 0;
        };
        let block = &self.blocks[index];
        block.prefix + block.offsets.get(offset).copied().unwrap_or(0) as u64
    }

    /// Riga visuale `visual` -> `(linea logica, prefisso visuale)`.
    pub(crate) fn line_at_visual(&self, visual: u64) -> (usize, u64) {
        let Some(last) = self.blocks.len().checked_sub(1) else {
            return (0, 0);
        };
        let index = self
            .blocks
            .partition_point(|block| block.prefix <= visual)
            .saturating_sub(1)
            .min(last);
        let block = &self.blocks[index];
        let Some(last_row) = block.row_count().checked_sub(1) else {
            return (block.first_line, block.prefix);
        };
        let local = visual.saturating_sub(block.prefix);
        let offset = if local >= block.total() {
            last_row
        } else {
            block
                .offsets
                .partition_point(|&count| count as u64 <= local)
                .saturating_sub(1)
                .min(last_row)
        };
        let start = block.offsets.get(offset).copied().unwrap_or(0) as u64;
        (block.first_line + offset, block.prefix + start)
    }

    pub(crate) fn rows_of(&self, line: usize) -> Option<&[usize]> {
        let (index, offset) = self.block_for_line(line)?;
        Some(self.blocks[index].row(offset))
    }

    /// Costruisce i blocchi riempiendo una riga per volta con un unico
    /// scratch riutilizzato: durante un rebuild completo (resize, undo)
    /// non si alloca un `Vec` per ogni riga logica.
    fn blocks_from_rows(count: usize, mut fill: impl FnMut(usize, &mut Vec<usize>)) -> Vec<Block> {
        let mut blocks = Vec::with_capacity(count / BLOCK + 1);
        let mut scratch = Vec::new();
        let mut block = Block::new(Vec::new());
        for line in 0..count {
            scratch.clear();
            fill(line, &mut scratch);
            block.push_row(&scratch);
            if block.row_count() == BLOCK {
                blocks.push(std::mem::replace(&mut block, Block::new(Vec::new())));
            }
        }
        if block.row_count() > 0 {
            blocks.push(block);
        }
        blocks
    }

    pub(crate) fn rebuild_with(
        &mut self,
        line_count: usize,
        fill: impl FnMut(usize, &mut Vec<usize>),
    ) {
        self.blocks = Self::blocks_from_rows(line_count, fill);
        self.len = line_count;
        self.recompute_meta(0);
    }

    pub(crate) fn rebuild(&mut self, line_count: usize, rows: impl Iterator<Item = Vec<usize>>) {
        self.blocks.clear();
        self.len = 0;
        let mut current: Vec<Vec<usize>> = Vec::with_capacity(BLOCK);
        let mut count = 0usize;
        for starts in rows.take(line_count) {
            count += 1;
            current.push(starts);
            if current.len() == BLOCK {
                self.blocks.push(Block::new(std::mem::take(&mut current)));
            }
        }
        if !current.is_empty() {
            self.blocks.push(Block::new(current));
        }
        self.len = count;
        self.recompute_meta(0);
    }

    fn split_at(&mut self, line: usize) -> usize {
        if line == 0 {
            return 0;
        }
        if line >= self.len {
            return self.blocks.len();
        }
        let Some((index, offset)) = self.block_for_line(line) else {
            return self.blocks.len();
        };
        if offset == 0 {
            return index;
        }
        let old_first_line = self.blocks[index].first_line;
        let old_prefix = self.blocks[index].prefix;
        let (mut left, right) = self.blocks[index].split(offset);
        // The left half keeps the position of the original block; only the
        // blocks from the split point onward need recomputing.
        left.first_line = old_first_line;
        left.prefix = old_prefix;
        self.blocks[index] = left;
        self.blocks.insert(index + 1, right);
        self.recompute_meta(index + 1);
        index + 1
    }

    /// Come [`Self::replace_rows`], riempiendo le righe nuove con un unico
    /// scratch invece di materializzare `Vec<Vec<usize>>`.
    pub(crate) fn replace_rows_with(
        &mut self,
        first: usize,
        last: usize,
        new_count: usize,
        mut fill: impl FnMut(usize, &mut Vec<usize>),
    ) {
        let first = first.min(self.len);
        let last = last.clamp(first, self.len);
        if first == last && new_count == 0 {
            return;
        }
        let start_block = self.split_at(first);
        let end_block = self.split_at(last);
        self.blocks.drain(start_block..end_block);
        let inserted = Self::blocks_from_rows(new_count, |index, out| fill(first + index, out));
        self.blocks.splice(start_block..start_block, inserted);
        self.len = self.len - (last - first) + new_count;
        self.recompute_meta(start_block);
        if self.blocks.len() > self.len / BLOCK * 4 + 64 {
            let old = std::mem::take(&mut self.blocks);
            let mut rows = Vec::with_capacity(self.len);
            for block in &old {
                for offset in 0..block.row_count() {
                    rows.push(block.row(offset).to_vec());
                }
            }
            let count = rows.len();
            self.rebuild(count, rows.into_iter());
        }
    }

    /// Sostituisce le righe logiche `[first, last)` con `new_rows`.
    #[cfg(test)]
    pub(crate) fn replace_rows(&mut self, first: usize, last: usize, new_rows: Vec<Vec<usize>>) {
        let first = first.min(self.len);
        let last = last.clamp(first, self.len);
        if first == last && new_rows.is_empty() {
            return;
        }
        let start_block = self.split_at(first);
        let end_block = self.split_at(last);
        self.blocks.drain(start_block..end_block);
        let new_count = new_rows.len();
        let mut inserted: Vec<Block> = Vec::new();
        let mut chunk: Vec<Vec<usize>> = Vec::with_capacity(BLOCK.min(new_rows.len()));
        for row in new_rows {
            chunk.push(row);
            if chunk.len() == BLOCK {
                inserted.push(Block::new(std::mem::take(&mut chunk)));
            }
        }
        if !chunk.is_empty() {
            inserted.push(Block::new(chunk));
        }
        self.blocks.splice(start_block..start_block, inserted);
        self.len = self.len - (last - first) + new_count;
        self.recompute_meta(start_block);
        // Blocchi troppo numerosi dopo molte modifiche sparse: ricompatta.
        if self.blocks.len() > self.len / BLOCK * 4 + 64 {
            let old = std::mem::take(&mut self.blocks);
            let mut rows = Vec::with_capacity(self.len);
            for block in &old {
                for offset in 0..block.row_count() {
                    rows.push(block.row(offset).to_vec());
                }
            }
            let count = rows.len();
            self.rebuild(count, rows.into_iter());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows_of_len(n: usize, wrap: usize) -> Vec<Vec<usize>> {
        (0..n)
            .map(|i| (0..=i % wrap).map(|r| r * 10).collect())
            .collect()
    }

    fn flat(index: &WrapIndex) -> (Vec<Vec<usize>>, Vec<u64>) {
        let mut rows = Vec::new();
        let mut prefix = Vec::new();
        let mut total = 0u64;
        for line in 0..index.len() {
            rows.push(
                index
                    .rows_of(line)
                    .map(<[usize]>::to_vec)
                    .unwrap_or_default(),
            );
            prefix.push(total);
            total += rows.last().unwrap().len() as u64;
        }
        prefix.push(total);
        (rows, prefix)
    }

    #[test]
    fn block_index_matches_flat_under_edits() {
        let mut index = WrapIndex::default();
        let rows = rows_of_len(5000, 4);
        index.rebuild(rows.len(), rows.clone().into_iter());
        assert_eq!(
            index.total(),
            rows.iter().map(|r| r.len() as u64).sum::<u64>()
        );
        for line in 0..rows.len() {
            assert_eq!(
                index.line_prefix(line),
                rows[..line].iter().map(|r| r.len() as u64).sum::<u64>()
            );
            assert_eq!(index.rows_of(line), Some(rows[line].as_slice()));
        }
        let mut model = rows.clone();
        let edits = [
            (10usize, 12usize, 60usize),
            (900, 900, 1500),
            (0, 3, 0),
            (4990, 5000, 5),
        ];
        for (first, last, new_len) in edits {
            let last = last.min(model.len());
            let new_rows = rows_of_len(new_len, 3);
            index.replace_rows(first, last, new_rows.clone());
            model.splice(first..last, new_rows);
            let (flat_rows, flat_prefix) = flat(&index);
            assert_eq!(flat_rows, model);
            assert_eq!(flat_prefix.len(), model.len() + 1);
            for line in 0..=model.len() {
                let expected: u64 = model[..line.min(model.len())]
                    .iter()
                    .map(|r| r.len() as u64)
                    .sum();
                assert_eq!(index.line_prefix(line), expected, "riga {line}");
            }
            let total = index.total();
            for visual in 0..total {
                let (line, start) = index.line_at_visual(visual);
                assert!(line < model.len());
                assert!(visual >= start && visual < start + model[line].len() as u64);
            }
        }
    }
}
