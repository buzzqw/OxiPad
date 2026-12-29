//! Righe fissate in cima alla vista: le intestazioni che contengono il
//! testo mostrato. Titoli in Markdown, sezioni in LaTeX, blocchi per
//! rientro (funzioni, classi, chiavi JSON…) nel codice.

use crate::editor::Editor;
#[cfg(feature = "highlight")]
use crate::highlight::HighlightMode;

/// Righe fissate al massimo; le più interne oltre questa soglia non si vedono.
const MAX_ROWS: usize = 5;
/// Quante righe risalire in cerca del blocco che contiene il testo: oltre,
/// ogni ridisegno di un file enorme e piatto costerebbe troppo.
const REACH: u64 = 10_000;

/// Titoli `(riga, livello)` di un documento, con la versione da cui sono presi.
#[derive(Debug, Clone)]
pub(crate) struct Sections {
    revision: u64,
    latex: bool,
    items: std::rc::Rc<Vec<(u64, u8)>>,
}

impl Editor {
    /// Intestazioni da fissare, dalla più esterna: la riga `r` della vista
    /// mostra l'antenato numero `r` del testo che copre, così ciascuna
    /// esce di scena quando finisce la sua sezione.
    #[must_use]
    pub fn sticky_lines(&self) -> Vec<u64> {
        let mut pinned = Vec::new();
        if !self.sticky_scroll() || self.top_line() == 0 || self.is_piecewise() {
            return pinned;
        }
        let max = MAX_ROWS.min(self.viewport().0 / 3);
        for line in self.lines_in_view().take(max) {
            match self.enclosing_headers(line).get(pinned.len()) {
                Some(&header) => pinned.push(header),
                None => break,
            }
        }
        pinned
    }

    /// Riga logica di ogni riga della vista, dall'alto.
    fn lines_in_view(&self) -> impl Iterator<Item = u64> + '_ {
        let top = self.top_line();
        let wrap = self.word_wrap();
        let end = if wrap {
            self.visual_line_count()
        } else {
            self.line_count()
        };
        (top..end)
            .map(|row| self.line_at_visual_row(row).0)
            .filter(move |line| wrap || !self.is_line_folded(*line as usize))
    }

    #[cfg(not(feature = "highlight"))]
    fn enclosing_headers(&self, _line: u64) -> Vec<u64> {
        Vec::new()
    }

    /// Intestazioni sopra `line` che la contengono, dalla più esterna.
    #[cfg(feature = "highlight")]
    fn enclosing_headers(&self, line: u64) -> Vec<u64> {
        match self.highlight_mode() {
            HighlightMode::Markdown => self.enclosing_sections(line, false),
            HighlightMode::Latex => self.enclosing_sections(line, true),
            HighlightMode::Code(_) => self.enclosing_blocks(line),
            HighlightMode::Plain | HighlightMode::Typst => Vec::new(),
        }
    }

    fn enclosing_sections(&self, line: u64, latex: bool) -> Vec<u64> {
        let mut open: Vec<(u64, u8)> = Vec::new();
        for &(at, level) in self.sections(latex).iter() {
            if at > line {
                break;
            }
            while open.last().is_some_and(|(_, last)| *last >= level) {
                open.pop();
            }
            if at < line {
                open.push((at, level));
            }
        }
        open.into_iter().map(|(at, _)| at).collect()
    }

    fn sections(&self, latex: bool) -> std::rc::Rc<Vec<(u64, u8)>> {
        let revision = self.revision();
        if let Some(cache) = self.section_cache.borrow().as_ref()
            && cache.revision == revision
            && cache.latex == latex
        {
            return cache.items.clone();
        }
        let text = self.text();
        let items = std::rc::Rc::new(if latex {
            latex_sections(text)
        } else {
            markdown_headings(text)
        });
        self.section_cache.replace(Some(Sections {
            revision,
            latex,
            items: items.clone(),
        }));
        items
    }

    /// Risale verso rientri sempre minori. Le righe che chiudono o aprono
    /// soltanto (`) -> T {`, `{`, `} else {`) rimandano all'istruzione
    /// allo stesso rientro che le precede.
    fn enclosing_blocks(&self, line: u64) -> Vec<u64> {
        let mut limit = (line..self.line_count().min(line + 100))
            .map(|at| self.line_text(at))
            .find(|text| !text.trim().is_empty())
            .map_or(0, indent);
        let mut continues = false;
        let mut headers = Vec::new();
        for at in (line.saturating_sub(REACH)..line).rev() {
            if limit == 0 && !continues {
                break;
            }
            let text = self.line_text(at);
            let body = text.trim();
            let depth = indent(text);
            // Direttive e commenti in prima colonna non chiudono i blocchi.
            if body.is_empty() || (depth == 0 && body.starts_with('#')) {
                continue;
            }
            if depth < limit || (continues && depth == limit) {
                limit = depth;
                continues = body.starts_with([')', ']', '}', '{'])
                    || matches!(body, "where" | "public:" | "private:" | "protected:");
                if !continues {
                    headers.push(at);
                }
            }
        }
        headers.reverse();
        headers
    }
}

fn indent(line: &str) -> usize {
    line.chars()
        .take_while(|c| matches!(c, ' ' | '\t'))
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum()
}

/// Titoli `#`…`######` fuori dai blocchi di codice.
fn markdown_headings(text: &str) -> Vec<(u64, u8)> {
    let mut items = Vec::new();
    let mut fence: Option<&str> = None;
    for (at, line) in text.lines().enumerate() {
        let body = line.trim_start();
        let mark = ["```", "~~~"].into_iter().find(|m| body.starts_with(m));
        match (fence, mark) {
            (Some(open), Some(mark)) if open == mark => fence = None,
            (None, Some(mark)) => fence = Some(mark),
            (None, None) => {
                let level = line.bytes().take_while(|b| *b == b'#').count();
                if (1..=6).contains(&level) && line[level..].starts_with([' ', '\t']) {
                    items.push((at as u64, level as u8));
                }
            }
            _ => {}
        }
    }
    items
}

fn latex_sections(text: &str) -> Vec<(u64, u8)> {
    const COMMANDS: [&str; 7] = [
        "part",
        "chapter",
        "section",
        "subsection",
        "subsubsection",
        "paragraph",
        "subparagraph",
    ];
    let level = |line: &str| {
        let name = line.trim_start().strip_prefix('\\')?;
        COMMANDS.iter().position(|command| {
            name.strip_prefix(command)
                .is_some_and(|rest| rest.starts_with(['{', '[', '*']))
        })
    };
    text.lines()
        .enumerate()
        .filter_map(|(at, line)| Some((at as u64, level(line)? as u8)))
        .collect()
}

#[cfg(all(test, feature = "highlight"))]
mod tests {
    use super::*;
    use crate::editor::{Message, Selection};

    fn view(text: &str, name: &str, top: u64) -> Editor {
        let mut editor = Editor::from_text(text);
        editor.set_highlight_mode(HighlightMode::for_path(name));
        editor.set_viewport(15, 80);
        editor.set_sticky_scroll(true);
        editor.scroll_to_row(top);
        editor
    }

    fn filler(lines: usize) -> String {
        "testo\n".repeat(lines)
    }

    #[test]
    fn markdown_headings_nest_and_leave_with_their_section() {
        // 0 `# A`, 1-10, 11 `## B`, 12-21, 22 `# C`, 23-52
        let text = format!("# A\n{}## B\n{}# C\n{}", filler(10), filler(10), filler(30));
        assert_eq!(view(&text, "a.md", 0).sticky_lines(), [] as [u64; 0]);
        assert_eq!(view(&text, "a.md", 3).sticky_lines(), [0]);
        assert_eq!(view(&text, "a.md", 11).sticky_lines(), [0, 11]);
        // La riga 1 della vista copre già `# C`: resta solo A.
        assert_eq!(view(&text, "a.md", 21).sticky_lines(), [0]);
        assert_eq!(view(&text, "a.md", 24).sticky_lines(), [22]);
        assert_eq!(view(&text, "a.txt", 3).sticky_lines(), [] as [u64; 0]);
    }

    #[test]
    fn headings_inside_code_fences_do_not_count() {
        assert_eq!(
            markdown_headings("# A\n```sh\n# commento\n```\n#tag\n### B\n"),
            [(0, 1), (5, 3)]
        );
    }

    #[test]
    fn latex_sections_follow_the_command_levels() {
        assert_eq!(
            latex_sections(
                "\\chapter{A}\n% \\section{no}\n \\section*{B}\n\\sectionmark{x}\n\\subsection[b]{C}"
            ),
            [(0, 1), (2, 2), (4, 3)]
        );
    }

    #[test]
    fn code_blocks_pin_the_statement_that_opens_them() {
        let text = format!(
            "impl Foo {{\n    fn a(\n        x: u8,\n    ) -> u8 {{\n{}    }}\n\n    fn b() {{\n{}    }}\n}}\n",
            "        uno();\n".repeat(20),
            "        due();\n".repeat(20)
        );
        assert_eq!(view(&text, "a.rs", 6).sticky_lines(), [0, 1]);
        let second = text.lines().position(|l| l.contains("fn b")).unwrap() as u64;
        assert_eq!(view(&text, "a.rs", second + 4).sticky_lines(), [0, second]);
    }

    #[test]
    fn python_and_wrapped_views_pin_too() {
        let text = format!(
            "class A:\n    def f(self):\n{}",
            "        riga_abbastanza_lunga()\n".repeat(30)
        );
        let mut editor = view(&text, "a.py", 5);
        assert_eq!(editor.sticky_lines(), [0, 1]);
        editor.set_word_wrap(true);
        editor.set_viewport(15, 20);
        editor.scroll_to_row(9);
        assert_eq!(editor.sticky_lines(), [0, 1]);
    }

    /// Il cursore non resta mai coperto dalle righe fissate.
    #[test]
    fn caret_is_never_hidden_by_the_pinned_lines() {
        let text = format!("# A\n## B\n{}", filler(60));
        let mut editor = view(&text, "a.md", 30);
        assert_eq!(editor.sticky_lines().len(), 2);
        let _ = editor.handle(Message::Click {
            line: 30,
            column: 0,
            extend: false,
        });
        assert_eq!(editor.top_line(), 28);
        // Una modifica sopra sposta le intestazioni senza aggiornamenti esterni.
        editor.set_selection(Selection::caret(crate::ByteOffset(0)));
        editor.insert("nuova\n");
        editor.scroll_to_row(30);
        assert_eq!(editor.sticky_lines(), [1, 2]);
    }
}
