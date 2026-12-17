//! Indice degli inizi riga dell'editor.
//!
//! `Flat` è il vettore di sempre (documenti normali, e l'evidenziatore che
//! vuole una slice). `Blocks` serve ai documenti enormi in modifica: gli
//! inizi riga stanno in blocchi di circa [`BLOCK`] voci con uno scostamento
//! per blocco, così una modifica costa O(blocco + numero di blocchi) invece
//! di riscrivere tutte le righe successive (134 M righe: 1 GB di memoria
//! spostata a ogni tasto).

/// Voci per blocco (dopo una ricostruzione; tra `BLOCK / 4` e `2 * BLOCK`
/// durante le modifiche).
const BLOCK: usize = 4096;

#[derive(Debug, Clone)]
pub(crate) struct Block {
    /// Numero della prima riga del blocco.
    first_line: usize,
    /// Scostamento da sommare a ogni voce (`starts[i] + shift`).
    shift: isize,
    starts: Vec<usize>,
}

impl Block {
    fn first(&self) -> usize {
        self.starts[0].wrapping_add_signed(self.shift)
    }

    fn get(&self, index: usize) -> usize {
        self.starts[index].wrapping_add_signed(self.shift)
    }
}

#[derive(Debug, Clone)]
pub(crate) enum LineIndex {
    Flat(Vec<usize>),
    Blocks { blocks: Vec<Block>, len: usize },
}

impl Default for LineIndex {
    fn default() -> Self {
        Self::Flat(vec![0])
    }
}

impl LineIndex {
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Flat(starts) => starts.len(),
            Self::Blocks { len, .. } => *len,
        }
    }

    /// Inizio della riga `line` (deve esistere).
    pub(crate) fn get(&self, line: usize) -> usize {
        match self {
            Self::Flat(starts) => starts[line],
            Self::Blocks { blocks, .. } => {
                let block = blocks.partition_point(|block| block.first_line <= line) - 1;
                blocks[block].get(line - blocks[block].first_line)
            }
        }
    }

    /// Numero di inizi riga `<= offset` (come `partition_point(|&s| s <= offset)`).
    pub(crate) fn count_le(&self, offset: usize) -> usize {
        match self {
            Self::Flat(starts) => starts.partition_point(|&start| start <= offset),
            Self::Blocks { blocks, .. } => {
                let block = blocks.partition_point(|block| block.first() <= offset);
                if block == 0 {
                    return 0;
                }
                let block = &blocks[block - 1];
                block.first_line
                    + block
                        .starts
                        .partition_point(|&start| start.wrapping_add_signed(block.shift) <= offset)
            }
        }
    }

    /// Riga che contiene `offset`.
    pub(crate) fn line_of(&self, offset: usize) -> usize {
        self.count_le(offset).saturating_sub(1)
    }

    /// Slice contigua, solo per l'indice piatto (evidenziatore).
    pub(crate) fn as_flat(&self) -> Option<&[usize]> {
        match self {
            Self::Flat(starts) => Some(starts),
            Self::Blocks { .. } => None,
        }
    }

    /// Passa alla forma a blocchi (prima modifica di un documento enorme).
    pub(crate) fn into_blocks(self) -> Self {
        match self {
            Self::Flat(starts) => Self::from_starts(starts),
            blocks => blocks,
        }
    }

    fn from_starts(starts: Vec<usize>) -> Self {
        let len = starts.len();
        let mut blocks = Vec::with_capacity(len / BLOCK + 1);
        let mut first_line = 0;
        // Si consuma il vettore a pezzi: la memoria di picco resta quella
        // di un blocco, non di una seconda copia intera.
        let mut rest = starts;
        rest.reverse();
        while !rest.is_empty() {
            let take = BLOCK.min(rest.len());
            let mut chunk: Vec<usize> = rest.split_off(rest.len() - take);
            chunk.reverse();
            rest.shrink_to(rest.len());
            blocks.push(Block {
                first_line,
                shift: 0,
                starts: chunk,
            });
            first_line += take;
        }
        Self::Blocks { blocks, len }
    }

    /// Una modifica `[start, end)` → `inserted` in coordinate pre-modifica:
    /// gli inizi `<= start` restano, quelli in `(start, end]` cadono, i
    /// successivi si spostano di `inserted.len() - (end - start)`, e i
    /// nuovi vengono dai `\n` del testo inserito.
    pub(crate) fn splice(&mut self, start: usize, end: usize, inserted: &str) {
        let delta = inserted.len() as isize - (end - start) as isize;
        let new_starts = inserted
            .bytes()
            .enumerate()
            .filter(|&(_, byte)| byte == b'\n')
            .map(|(index, _)| start + index + 1);
        match self {
            Self::Flat(starts) => {
                let keep_up_to = starts.partition_point(|&s| s <= start);
                let tail_from = starts.partition_point(|&s| s <= end);
                if delta != 0 {
                    for entry in &mut starts[tail_from..] {
                        *entry = entry.wrapping_add_signed(delta);
                    }
                }
                let new_starts: Vec<usize> = new_starts.collect();
                starts.splice(keep_up_to..tail_from, new_starts);
            }
            Self::Blocks { .. } => {
                let keep_up_to = self.count_le(start);
                let tail_from = self.count_le(end);
                let Self::Blocks { blocks, len } = self else {
                    unreachable!()
                };
                // Blocchi toccati: da quello della voce `keep_up_to - 1`
                // (sempre esistente: la riga 0 inizia a 0 <= start) a quello
                // della voce `tail_from` (o l'ultimo).
                let block_of = |line: usize| {
                    blocks
                        .partition_point(|block| block.first_line <= line)
                        .saturating_sub(1)
                };
                let first = block_of(keep_up_to.saturating_sub(1));
                let last = block_of(tail_from.min(*len - 1));
                let base_line = blocks[first].first_line;
                let mut merged: Vec<usize> = Vec::new();
                for block in &blocks[first..=last] {
                    merged.extend(
                        block
                            .starts
                            .iter()
                            .map(|&s| s.wrapping_add_signed(block.shift)),
                    );
                }
                let keep = keep_up_to - base_line;
                let tail = tail_from - base_line;
                let mut rebuilt: Vec<usize> = Vec::with_capacity(merged.len() + 1);
                rebuilt.extend_from_slice(&merged[..keep]);
                rebuilt.extend(new_starts);
                rebuilt.extend(merged[tail..].iter().map(|&s| s.wrapping_add_signed(delta)));
                let removed = tail - keep;
                let added = rebuilt.len() + removed - merged.len();
                *len = *len - removed + added;
                // Ricomposizione: blocchi di dimensione `BLOCK` (l'ultimo può
                // essere più corto), poi gli scostamenti di quelli successivi.
                let replacement: Vec<Block> = rebuilt
                    .chunks(BLOCK)
                    .map(|chunk| Block {
                        first_line: 0,
                        shift: 0,
                        starts: chunk.to_vec(),
                    })
                    .collect();
                blocks.splice(first..=last, replacement);
                let mut line = base_line;
                for (index, block) in blocks.iter_mut().enumerate().skip(first) {
                    block.first_line = line;
                    line += block.starts.len();
                    if delta != 0 && index >= first + rebuilt.len().div_ceil(BLOCK) {
                        block.shift += delta;
                    }
                }
                blocks.retain(|block| !block.starts.is_empty());
            }
        }
    }

    /// Lunghezza in byte della riga più lunga (fine = inizio successivo).
    ///
    /// It walks the stored starts directly: `get` on the block form does a
    /// binary search per line, which made this O(lines · log blocks) on the
    /// huge files where it is called (opening a 64 MB+ document).
    pub(crate) fn longest_span(&self, total: usize) -> usize {
        let mut longest = 0usize;
        let mut previous: Option<usize> = None;
        let mut visit = |start: usize| {
            if let Some(previous) = previous {
                longest = longest.max(start.saturating_sub(previous));
            }
            previous = Some(start);
        };
        match self {
            Self::Flat(starts) => {
                for &start in starts {
                    visit(start);
                }
            }
            Self::Blocks { blocks, .. } => {
                for block in blocks {
                    for index in 0..block.starts.len() {
                        visit(block.get(index));
                    }
                }
            }
        }
        if let Some(previous) = previous {
            longest = longest.max(total.saturating_sub(previous));
        }
        longest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_of(text: &str) -> Vec<usize> {
        std::iter::once(0)
            .chain(text.match_indices('\n').map(|(index, _)| index + 1))
            .collect()
    }

    fn collect(index: &LineIndex) -> Vec<usize> {
        (0..index.len()).map(|line| index.get(line)).collect()
    }

    /// Modifiche casuali: la forma a blocchi resta identica a quella piatta
    /// e al ricalcolo da zero, anche attraversando più blocchi.
    #[test]
    fn blocks_match_flat_under_random_edits() {
        let mut state = 0x1234_5678_9abc_def0u64;
        let mut next = |bound: usize| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((state >> 33) as usize) % bound.max(1)
        };
        let mut text = "riga\n".repeat(3 * BLOCK + 17);
        let mut flat = LineIndex::Flat(flat_of(&text));
        let mut blocks = LineIndex::Flat(flat_of(&text)).into_blocks();
        let pieces = [
            "",
            "x",
            "\n",
            "ab\ncd\n",
            "\n\n\n",
            &"y\n".repeat(BLOCK + 5),
        ];
        for step in 0..600 {
            let a = next(text.len() + 1);
            // Ogni tanto una cancellazione lunga che attraversa blocchi.
            let span = if step % 50 == 0 { 40_000 } else { next(12) };
            let b = (a + span).min(text.len());
            let inserted = pieces[next(pieces.len())];
            text.replace_range(a..b, inserted);
            flat.splice(a, b, inserted);
            blocks.splice(a, b, inserted);
            let expected = flat_of(&text);
            assert_eq!(collect(&flat), expected, "piatto, passo {step}");
            assert_eq!(collect(&blocks), expected, "blocchi, passo {step}");
            for probe in [0, a, b.min(text.len()), text.len(), next(text.len() + 1)] {
                assert_eq!(
                    blocks.count_le(probe),
                    expected.partition_point(|&s| s <= probe),
                    "count_le({probe}), passo {step}"
                );
            }
        }
        assert_eq!(
            blocks.longest_span(text.len()),
            flat.longest_span(text.len())
        );
    }

    #[test]
    fn empty_text_has_one_line() {
        let mut index = LineIndex::Flat(vec![0]).into_blocks();
        assert_eq!(index.len(), 1);
        index.splice(0, 0, "a\nb");
        assert_eq!(collect(&index), vec![0, 2]);
        index.splice(0, 3, "");
        assert_eq!(collect(&index), vec![0]);
        assert_eq!(index.line_of(0), 0);
    }
}
