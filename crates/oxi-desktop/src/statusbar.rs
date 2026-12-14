//! Barra di stato: i campi dell'upstream (`ui/statusbar.py`), nello stesso
//! ordine.

/// Ciò che la barra deve mostrare del documento attivo.
#[derive(Debug, Clone)]
pub(crate) struct Info {
    pub read_only: bool,
    pub overwrite: bool,
    pub vim: &'static str,
    /// Punti in più o in meno rispetto alla dimensione predefinita.
    pub zoom: i64,
    pub line_ending: &'static str,
    pub encoding: String,
    pub language: String,
    /// `(parole, obiettivo)`.
    pub word_goal: Option<(usize, usize)>,
    /// `(caratteri, righe, byte)` della selezione.
    pub selection: Option<(usize, usize, usize)>,
    pub line: usize,
    pub column: usize,
    /// Scheda PDF: `(pagina 1-based, pagine, zoom %)`.
    pub pdf: Option<(usize, usize, u32)>,
}

/// Colore della barra dell'obiettivo di scrittura.
pub(crate) fn goal_color(words: usize, goal: usize) -> (u8, u8, u8) {
    match percent(words, goal) {
        100.. => (0x73, 0xc9, 0x91),
        60.. => (0xdc, 0xdc, 0xaa),
        _ => (0x88, 0x88, 0x88),
    }
}

pub(crate) fn percent(words: usize, goal: usize) -> usize {
    (words.saturating_mul(100) / goal.max(1)).min(100)
}

/// Posizione, nell'elenco di [`fields`], dell'obiettivo di scrittura.
pub(crate) const GOAL_FIELD: usize = 7;

/// Campi a destra, nell'ordine dell'upstream; quelli vuoti restano (i loro
/// separatori si vedono).
pub(crate) fn fields(info: &Info) -> Vec<String> {
    // Scheda PDF: niente cursore, codifica o modalità di inserimento.
    if let Some((page, pages, zoom)) = info.pdf {
        return vec![
            "SOLA LETTURA".into(),
            "PDF".into(),
            format!("Zoom {zoom}%"),
            format!("Pagina {page} di {pages}"),
        ];
    }
    let zoom = if info.zoom == 0 {
        String::new()
    } else {
        format!("Zoom {:+}", info.zoom)
    };
    let goal = info.word_goal.map_or_else(String::new, |(words, goal)| {
        let full = percent(words, goal) / 10;
        format!(
            "{words}/{goal}  {}{}",
            "█".repeat(full),
            "░".repeat(10 - full)
        )
    });
    let selection = info
        .selection
        .map_or_else(String::new, |(chars, lines, bytes)| {
            let size = if bytes == chars {
                format!("{chars} caratteri")
            } else {
                format!("{chars} caratteri / {bytes} byte")
            };
            format!("(selezione: {size}, {lines} righe)")
        });
    vec![
        if info.read_only {
            "SOLA LETTURA".into()
        } else {
            String::new()
        },
        if info.overwrite { "OVR" } else { "INS" }.into(),
        info.vim.into(),
        zoom,
        info.line_ending.into(),
        info.encoding.clone(),
        info.language.clone(),
        goal,
        selection,
        format!("Riga {}, Col {}", info.line, info.column),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info() -> Info {
        Info {
            read_only: false,
            overwrite: false,
            vim: "",
            zoom: 0,
            line_ending: "LF",
            encoding: "UTF-8".into(),
            language: "LaTeX".into(),
            word_goal: None,
            selection: None,
            line: 1,
            column: 1,
            pdf: None,
        }
    }

    #[test]
    fn fields_follow_the_upstream_order() {
        assert_eq!(
            fields(&info()),
            [
                "",
                "INS",
                "",
                "",
                "LF",
                "UTF-8",
                "LaTeX",
                "",
                "",
                "Riga 1, Col 1"
            ]
        );
    }

    #[test]
    fn every_optional_field_has_the_upstream_text() {
        let full = Info {
            read_only: true,
            overwrite: true,
            vim: "NORMAL",
            zoom: 2,
            word_goal: Some((30, 100)),
            selection: Some((4, 2, 5)),
            line: 12,
            column: 3,
            ..info()
        };
        assert_eq!(
            fields(&full),
            [
                "SOLA LETTURA",
                "OVR",
                "NORMAL",
                "Zoom +2",
                "LF",
                "UTF-8",
                "LaTeX",
                "30/100  ███░░░░░░░",
                "(selezione: 4 caratteri / 5 byte, 2 righe)",
                "Riga 12, Col 3"
            ]
        );
        let ascii = Info {
            selection: Some((4, 1, 4)),
            zoom: -1,
            ..info()
        };
        assert_eq!(fields(&ascii)[3], "Zoom -1");
        assert_eq!(fields(&ascii)[8], "(selezione: 4 caratteri, 1 righe)");
        let pdf = Info {
            pdf: Some((3, 67, 125)),
            ..info()
        };
        assert_eq!(
            fields(&pdf),
            ["SOLA LETTURA", "PDF", "Zoom 125%", "Pagina 3 di 67"]
        );
    }

    #[test]
    fn goal_colour_changes_with_progress() {
        assert_eq!(goal_color(10, 100), (0x88, 0x88, 0x88));
        assert_eq!(goal_color(60, 100), (0xdc, 0xdc, 0xaa));
        assert_eq!(goal_color(120, 100), (0x73, 0xc9, 0x91));
    }
}
