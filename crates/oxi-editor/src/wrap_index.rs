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
    rows: Vec<Vec<usize>>,
    /// Righe visuali prima di questo blocco.
    prefix: u64,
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

    fn block_total(block: &Block) -> u64 {
        block.rows.iter().map(|starts| starts.len() as u64).sum()
    }

    pub(crate) fn total(&self) -> u64 {
        self.blocks
            .last()
            .map_or(0, |block| block.prefix + Self::block_total(block))
    }

    fn block_for_line(&self, line: usize) -> Option<(usize, usize)> {
        if self.blocks.is_empty() || line >= self.len {
            return None;
        }
        let mut offset = 0usize;
        for (index, block) in self.blocks.iter().enumerate() {
            let end = offset + block.rows.len();
            if line < end {
                return Some((index, line - offset));
            }
            offset = end;
        }
        None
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
        block.prefix
            + block.rows[..offset]
                .iter()
                .map(|starts| starts.len() as u64)
                .sum::<u64>()
    }

    /// Riga visuale `visual` -> `(linea logica, prefisso visuale)`.
    pub(crate) fn line_at_visual(&self, visual: u64) -> (usize, u64) {
        if self.blocks.is_empty() {
            return (0, 0);
        }
        let mut block_index = 0usize;
        for (index, block) in self.blocks.iter().enumerate() {
            if block.prefix <= visual {
                block_index = index;
            } else {
                break;
            }
        }
        let block = &self.blocks[block_index];
        let mut line_count = 0usize;
        for block in self.blocks.iter().take(block_index) {
            line_count += block.rows.len();
        }
        let mut acc = block.prefix;
        for (offset, starts) in block.rows.iter().enumerate() {
            let count = starts.len() as u64;
            if visual < acc + count || offset + 1 == block.rows.len() {
                return (line_count + offset, acc);
            }
            acc += count;
        }
        (line_count.saturating_sub(1), acc)
    }

    pub(crate) fn rows_of(&self, line: usize) -> Option<&Vec<usize>> {
        let (index, offset) = self.block_for_line(line)?;
        Some(&self.blocks[index].rows[offset])
    }

    pub(crate) fn rebuild(&mut self, line_count: usize, rows: impl Iterator<Item = Vec<usize>>) {
        self.blocks.clear();
        self.len = 0;
        let mut prefix = 0u64;
        let mut current: Vec<Vec<usize>> = Vec::with_capacity(BLOCK);
        let mut count = 0usize;
        for starts in rows.take(line_count) {
            count += 1;
            current.push(starts);
            if current.len() == BLOCK {
                let total = current
                    .iter()
                    .map(|starts| starts.len() as u64)
                    .sum::<u64>();
                self.blocks.push(Block {
                    rows: std::mem::take(&mut current),
                    prefix,
                });
                prefix += total;
            }
        }
        if !current.is_empty() {
            self.blocks.push(Block {
                rows: current,
                prefix,
            });
        }
        self.len = count;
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
        let tail = self.blocks[index].rows.split_off(offset);
        let prefix = self.blocks[index].prefix
            + self.blocks[index]
                .rows
                .iter()
                .map(|starts| starts.len() as u64)
                .sum::<u64>();
        self.blocks.insert(index + 1, Block { rows: tail, prefix });
        index + 1
    }

    fn recompute_prefixes(&mut self, from: usize) {
        let mut running = if from == 0 {
            0
        } else {
            let previous = &self.blocks[from - 1];
            previous.prefix + Self::block_total(previous)
        };
        for block in self.blocks.iter_mut().skip(from) {
            block.prefix = running;
            running += Self::block_total(block);
        }
    }

    /// Sostituisce le righe logiche `[first, last)` con `new_rows`.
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
        let mut prefix = 0u64;
        let mut chunk: Vec<Vec<usize>> = Vec::with_capacity(BLOCK.min(new_rows.len()));
        for row in new_rows {
            chunk.push(row);
            if chunk.len() == BLOCK {
                let total = chunk.iter().map(|starts| starts.len() as u64).sum::<u64>();
                inserted.push(Block {
                    rows: std::mem::take(&mut chunk),
                    prefix,
                });
                prefix += total;
            }
        }
        if !chunk.is_empty() {
            inserted.push(Block {
                rows: chunk,
                prefix,
            });
        }
        self.blocks.splice(start_block..start_block, inserted);
        self.len = self.len - (last - first) + new_count;
        self.recompute_prefixes(start_block);
        // Blocchi troppo numerosi dopo molte modifiche sparse: ricompatta.
        if self.blocks.len() > self.len / BLOCK * 4 + 64 {
            let mut rows = Vec::with_capacity(self.len);
            for block in self.blocks.drain(..) {
                rows.extend(block.rows);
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
            rows.push(index.rows_of(line).cloned().unwrap_or_default());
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
            assert_eq!(index.rows_of(line), Some(&rows[line]));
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
