//! Celle della griglia: quanto è largo ogni carattere percepito.
//!
//! L'editor disegna su una griglia a passo fisso. L'unità di cursore,
//! selezione e cancellazione è il grafema (`é` scomposta, un'emoji con
//! modificatori, una sillaba devanagari), largo una o due celle come nei
//! terminali. Il testo ASCII e latino resta sul percorso veloce: un
//! `char`, una cella.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// Da qui in su esistono segni combinanti e caratteri larghi.
const FIRST_COMPLEX: char = '\u{300}';

/// Un grafema: posizione in byte nel testo, contenuto e larghezza.
/// Il tab vale una cella: lo espande chi conosce la colonna.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cell<'a> {
    pub at: usize,
    pub text: &'a str,
    pub width: usize,
}

impl Cell<'_> {
    /// Primo carattere (un grafema non è mai vuoto).
    pub fn first(&self) -> char {
        self.text.chars().next().unwrap_or('\0')
    }

    /// Vero se il font principale di solito ha il glifo con il passo della
    /// griglia, o se spezzare il tratto romperebbe le legature (arabo). Gli
    /// altri si disegnano da soli, ciascuno alla propria colonna: il font di
    /// riserva ha un passo diverso e lo scarto si sommerebbe.
    pub fn flows(&self) -> bool {
        self.width == 1
            && matches!(
                self.first(),
                '\0'..='\u{8ff}'
                    | '\u{10a0}'..='\u{10ff}'
                    | '\u{1e00}'..='\u{218f}'
                    | '\u{2500}'..='\u{259f}'
                    | '\u{fb1d}'..='\u{fdff}'
                    | '\u{fe70}'..='\u{fefe}'
            )
    }
}

/// Grafemi di `text`, che deve cominciare su un confine di grafema.
pub(crate) fn cells(text: &str) -> Cells<'_> {
    Cells { text, at: 0 }
}

pub(crate) struct Cells<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Iterator for Cells<'a> {
    type Item = Cell<'a>;

    fn next(&mut self) -> Option<Cell<'a>> {
        let rest = &self.text[self.at..];
        let mut chars = rest.chars();
        let first = chars.next()?;
        let simple = first < FIRST_COMPLEX && chars.next().is_none_or(|next| next < FIRST_COMPLEX);
        let (len, width) = if simple {
            (first.len_utf8(), 1)
        } else {
            let cluster = rest.graphemes(true).next().unwrap_or(rest);
            // Zero celle nasconderebbero il cursore, più di due non
            // esistono: i controlli e gli invisibili ne occupano una.
            (cluster.len(), cluster.width().clamp(1, 2))
        };
        let cell = Cell {
            at: self.at,
            text: &rest[..len],
            width,
        };
        self.at += len;
        Some(cell)
    }
}

/// Celle occupate da `text`, con il tab contato una volta.
pub(crate) fn text_width(text: &str) -> usize {
    if text.is_ascii() {
        text.len()
    } else if text.chars().all(|c| c < FIRST_COMPLEX) {
        text.chars().count()
    } else {
        cells(text).map(|cell| cell.width).sum()
    }
}

/// Inizio dell'ultimo grafema di `text`.
pub(crate) fn last_start(text: &str) -> usize {
    cells(text).last().map_or(0, |cell| cell.at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widths(text: &str) -> Vec<(&str, usize)> {
        cells(text).map(|cell| (cell.text, cell.width)).collect()
    }

    #[test]
    fn one_cell_for_latin_two_for_wide() {
        assert_eq!(widths("aè"), [("a", 1), ("è", 1)]);
        assert_eq!(widths("a中b"), [("a", 1), ("中", 2), ("b", 1)]);
        assert_eq!(widths("😀x"), [("😀", 2), ("x", 1)]);
    }

    #[test]
    fn clusters_stay_whole() {
        assert_eq!(widths("e\u{301}x"), [("e\u{301}", 1), ("x", 1)]);
        assert_eq!(widths("👨‍👩‍👧!"), [("👨‍👩‍👧", 2), ("!", 1)]);
        assert_eq!(widths("🇮🇹🇫🇷"), [("🇮🇹", 2), ("🇫🇷", 2)]);
        assert_eq!(cells("नमस्ते").count(), 3);
    }

    #[test]
    fn invisible_characters_keep_a_cell() {
        assert_eq!(widths("\u{200b}"), [("\u{200b}", 1)]);
        assert_eq!(widths("\u{1}"), [("\u{1}", 1)]);
    }

    #[test]
    fn width_shortcuts_agree_with_the_scan() {
        for text in ["", "abc", "perché\tno", "中文 mix", "e\u{301}😀", "نص"] {
            let slow: usize = cells(text).map(|cell| cell.width).sum();
            assert_eq!(text_width(text), slow, "{text:?}");
        }
        assert_eq!(last_start("ab👨‍👩‍👧"), 2);
        assert_eq!(last_start(""), 0);
    }
}
