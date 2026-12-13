//! Anteprima della formula al cursore (E-09, NotePadPQ 2.3.1:
//! `_arm_inline_math_preview` / `_show_inline_math_preview`).
//!
//! Fermando il cursore dentro una formula (`$…$`, `\(…\)`, `\[…\]`,
//! `$$…$$`, `equation`/`align`/… ) per 700 ms, sotto la riga compare la
//! formula disegnata; sparisce uscendo dalla formula o dopo 8 s.
//!
//! Meglio di upstream (matplotlib mathtext, solo la prima riga e senza
//! `\frac` annidati complessi): la formula si compone con LaTeX vero
//! (`pdflatex`, classe `standalone`, con le macro del preambolo) e il PDF
//! si disegna con hayro; tutte le righe di un `align` restano. Senza
//! `pdflatex` si ripiega su `typst`.

use iced::widget::{column, row};

use super::*;

/// Pausa del cursore prima dell'anteprima (come il QTimer upstream).
pub const DELAY: Duration = Duration::from_millis(700);
/// Il riquadro sparisce da solo dopo questo tempo.
pub const HIDE_AFTER: Duration = Duration::from_secs(8);
/// Righe esaminate attorno al cursore (`max_lines` di upstream).
const WINDOW_LINES: u64 = 30;
/// Fattore di disegno del PDF: l'immagine si mostra a metà, nitida.
const RENDER_SCALE: f32 = 3.0;
const SHOW_FACTOR: f32 = 0.5;
const CACHE_LIMIT: usize = 64;

#[derive(Debug, Clone)]
pub struct Rendered {
    pub handle: image::Handle,
    /// Dimensioni di visualizzazione (None: quelle naturali del PNG).
    pub size: Option<(f32, f32)>,
}

#[derive(Debug, Clone)]
pub struct InlineMath {
    pub tab: TabId,
    pub formula: String,
    pub image: Option<Rendered>,
    pub generation: u64,
}

/// Formula al cursore della scheda attiva, preparata per il disegno.
pub fn formula_at_cursor(editor: &Editor) -> Option<String> {
    let (line, column) = editor.cursor_position();
    let first = line.saturating_sub(WINDOW_LINES);
    let last = (line + WINDOW_LINES).min(editor.line_count().saturating_sub(1));
    let mut window = String::new();
    let mut offset = 0;
    for current in first..=last {
        let text = editor.line_text(current).trim_end_matches(['\r', '\n']);
        if current == line {
            let byte =
                editor.offset_for(line, column).0 as usize - editor.offset_for(line, 0).0 as usize;
            let byte = byte.min(text.len());
            offset = window.chars().count() + text[..byte].chars().count();
        }
        window.push_str(text);
        window.push('\n');
    }
    let raw = oxi_latex::structure::extract_math_at(&window, offset)?;
    let formula = prepare(&raw);
    (!formula.is_empty() && formula.chars().count() <= 2000).then_some(formula)
}

/// Toglie dalla formula ciò che LaTeX non accetta dentro `aligned`.
pub fn prepare(raw: &str) -> String {
    let mut text = raw.to_string();
    for command in ["label", "tag", "tag*"] {
        text = strip_command_with_argument(&text, command);
    }
    for command in ["\\nonumber", "\\notag"] {
        text = text.replace(command, "");
    }
    text.trim().to_string()
}

fn strip_command_with_argument(text: &str, name: &str) -> String {
    let needle = format!("\\{name}{{");
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(found) = rest.find(&needle) {
        out.push_str(&rest[..found]);
        let after = &rest[found + needle.len()..];
        let mut depth = 1usize;
        let mut end = after.len();
        for (index, ch) in after.char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = index + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        rest = &after[end.min(after.len())..];
    }
    out.push_str(rest);
    out
}

/// Macro di una riga del preambolo (`\newcommand`, `\DeclareMathOperator`,
/// `\def`…), da ripetere nel documento della formula.
pub fn preamble_macros(text: &str) -> String {
    let mut limit = text.len().min(200_000);
    while !text.is_char_boundary(limit) {
        limit -= 1;
    }
    let mut head = &text[..limit];
    if let Some(end) = head.find("\\begin{document}") {
        head = &head[..end];
    }
    head.lines()
        .map(str::trim)
        .filter(|line| {
            [
                "\\newcommand",
                "\\renewcommand",
                "\\providecommand",
                "\\DeclareMathOperator",
                "\\def\\",
                "\\newcommand*",
            ]
            .iter()
            .any(|prefix| line.starts_with(prefix))
                && line.matches('{').count() == line.matches('}').count()
        })
        .map(|line| line.split_once(" %").map_or(line, |(code, _)| code))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Documento `standalone` per la formula: un `aligned` regge sia le
/// formule su una riga sia quelle di `align` con `&` e `\\`.
pub fn standalone_source(formula: &str, macros: &str) -> String {
    format!(
        "\\documentclass[border=2pt]{{standalone}}\n\
         \\usepackage{{amsmath,amssymb,amsfonts}}\n\
         \\IfFileExists{{mathtools.sty}}{{\\usepackage{{mathtools}}}}{{}}\n\
         \\IfFileExists{{bm.sty}}{{\\usepackage{{bm}}}}{{}}\n\
         {macros}\n\
         \\begin{{document}}\n\
         $\\displaystyle\\begin{{aligned}}{formula}\\end{{aligned}}$\n\
         \\end{{document}}\n"
    )
}

/// Disegna la formula: `pdflatex` + hayro, altrimenti `typst`.
pub fn render(formula: &str, macros: &str) -> Result<Rendered, String> {
    match render_pdflatex(formula, macros) {
        Ok(page) => Ok(Rendered {
            size: Some((
                page.width as f32 * SHOW_FACTOR,
                page.height as f32 * SHOW_FACTOR,
            )),
            handle: image::Handle::from_rgba(page.width, page.height, page.pixels),
        }),
        Err(RenderError::Missing) => {
            let normalized = oxi_latex::structure::normalize_math_for_preview(formula);
            latex_tools::render_math_png_typst(&normalized).map(|png| Rendered {
                handle: image::Handle::from_bytes(png),
                size: None,
            })
        }
        Err(RenderError::Failed(error)) => Err(error),
    }
}

enum RenderError {
    Missing,
    Failed(String),
}

fn render_pdflatex(formula: &str, macros: &str) -> Result<oxi_pdf::RgbaPage, RenderError> {
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir =
        std::env::temp_dir().join(format!("oxipad-inline-math-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|error| RenderError::Failed(error.to_string()))?;
    let result = (|| {
        fs::write(dir.join("f.tex"), standalone_source(formula, macros))
            .map_err(|error| RenderError::Failed(error.to_string()))?;
        let args = [
            "-interaction=nonstopmode",
            "-halt-on-error",
            "-no-shell-escape",
            "f.tex",
        ]
        .map(String::from);
        let output = process::run("pdflatex", &args, Some(&dir), Duration::from_secs(15)).map_err(
            |error| {
                if error.kind() == std::io::ErrorKind::NotFound {
                    RenderError::Missing
                } else {
                    RenderError::Failed(error.to_string())
                }
            },
        )?;
        if !output.success() {
            let log = output.combined();
            let first_error = log
                .lines()
                .find(|line| line.starts_with('!'))
                .unwrap_or("errore di compilazione");
            return Err(RenderError::Failed(first_error.to_string()));
        }
        let bytes =
            fs::read(dir.join("f.pdf")).map_err(|error| RenderError::Failed(error.to_string()))?;
        let document = oxi_pdf::PdfDocument::open(bytes)
            .map_err(|error| RenderError::Failed(error.to_string()))?;
        document
            .render_window(&[0], RENDER_SCALE, (0.0, 0.0, 0.0, 0.0), false)
            .map_err(|error| RenderError::Failed(error.to_string()))?
            .into_iter()
            .next()
            .map(|(_, page, _)| page)
            .ok_or_else(|| RenderError::Failed("pagina vuota".to_string()))
    })();
    let _ = fs::remove_dir_all(&dir);
    result
}

fn enabled_for(state: &State) -> Option<TabId> {
    if !state.settings.inline_math_preview() {
        return None;
    }
    let tab = state.active()?;
    let editor = state.documents.get(&tab)?;
    matches!(
        editor.highlight_mode(),
        HighlightMode::Latex | HighlightMode::Markdown
    )
    .then_some(tab)
}

/// Il cursore si è mosso: riparte l'attesa (come `_arm_inline_math_preview`).
pub fn arm(state: &mut State) -> Task<Msg> {
    state.inline_math_generation = state.inline_math_generation.wrapping_add(1);
    if enabled_for(state).is_none() {
        state.inline_math = None;
        return Task::none();
    }
    let generation = state.inline_math_generation;
    Task::perform(async { tokio::time::sleep(DELAY).await }, move |()| {
        Msg::InlineMathCheck(generation)
    })
}

/// Fine dell'attesa: formula al cursore, dalla cache o da disegnare.
pub fn check(state: &mut State, generation: u64) -> Task<Msg> {
    if generation != state.inline_math_generation {
        return Task::none();
    }
    let Some(tab) = enabled_for(state) else {
        state.inline_math = None;
        return Task::none();
    };
    let Some(editor) = state.documents.get(&tab) else {
        return Task::none();
    };
    let Some(formula) = formula_at_cursor(editor) else {
        state.inline_math = None;
        return Task::none();
    };
    let hide = Task::perform(async { tokio::time::sleep(HIDE_AFTER).await }, move |()| {
        Msg::InlineMathHide(generation)
    });
    if let Some(shown) = &mut state.inline_math
        && shown.tab == tab
        && shown.formula == formula
    {
        shown.generation = generation;
        return hide;
    }
    let cached = state.inline_math_cache.get(&formula).cloned();
    let pending = cached.is_none();
    state.inline_math = Some(InlineMath {
        tab,
        formula: formula.clone(),
        image: cached,
        generation,
    });
    if !pending {
        return hide;
    }
    let macros = preamble_macros(editor.text());
    let (sender, receiver) = futures::channel::oneshot::channel();
    let key = formula.clone();
    std::thread::spawn(move || {
        let _ = sender.send(render(&key, &macros));
    });
    let render_task = Task::perform(receiver, move |result| {
        Msg::InlineMathRendered(
            formula.clone(),
            result.unwrap_or_else(|_| Err("rendering interrotto".to_string())),
        )
    });
    Task::batch([render_task, hide])
}

pub fn rendered(state: &mut State, formula: String, result: Result<Rendered, String>) {
    match result {
        Ok(image) => {
            if state.inline_math_cache.len() >= CACHE_LIMIT {
                state.inline_math_cache.clear();
            }
            state
                .inline_math_cache
                .insert(formula.clone(), image.clone());
            if let Some(shown) = &mut state.inline_math
                && shown.formula == formula
            {
                shown.image = Some(image);
            }
        }
        Err(error) => {
            // Formula con errori (o a metà mentre si scrive): niente
            // riquadro, solo una nota discreta.
            if state
                .inline_math
                .as_ref()
                .is_some_and(|shown| shown.formula == formula)
            {
                state.inline_math = None;
                state.status = format!("Anteprima formula: {error}");
            }
        }
    }
}

pub fn hide(state: &mut State, generation: u64) {
    if state
        .inline_math
        .as_ref()
        .is_some_and(|shown| shown.generation == generation)
    {
        state.inline_math = None;
    }
}

/// Riquadro sotto la riga del cursore (sopra se in fondo non c'è posto).
pub fn overlay(state: &State) -> Option<Element<'_, Msg>> {
    let shown = state.inline_math.as_ref()?;
    let rendered = shown.image.as_ref()?;
    if state.active() != Some(shown.tab) {
        return None;
    }
    let editor = state.active_editor()?;
    let caret = editor.caret_anchor()?;
    let (area_x, area_y, area_width, area_height) = editor.screen_bounds()?;
    let picture: Element<'_, Msg> = match rendered.size {
        Some((width, height)) => image(rendered.handle.clone())
            .width(Length::Fixed(width))
            .height(Length::Fixed(height))
            .into(),
        None => image(rendered.handle.clone()).into(),
    };
    let (width, height) = rendered.size.unwrap_or((240.0, 60.0));
    let c = chrome(state);
    let panel = container(picture)
        .padding(Padding::from([6.0, 8.0]))
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::WHITE)),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        });
    let total_h = height + 14.0;
    let total_w = width + 18.0;
    let below = caret.y + caret.height + 4.0;
    let bottom = area_y + area_height;
    let y = if below + total_h <= bottom || caret.y - total_h < area_y {
        below.min((bottom - total_h).max(area_y))
    } else {
        caret.y - total_h - 4.0
    };
    let x = caret
        .x
        .min((area_x + area_width - total_w - 4.0).max(area_x))
        .max(0.0);
    Some(
        column![
            Space::new().height(Length::Fixed(y)),
            row![Space::new().width(Length::Fixed(x)), panel],
        ]
        .into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_formula_around_the_cursor_and_prepares_it() {
        let mut editor = Editor::from_text(
            "Testo $a^2+b^2$ fine.\n\\begin{align}\n x &= 1 \\label{eq:x}\\\\\n y &= 2 \\nonumber\n\\end{align}\n",
        );
        editor.set_selection(Selection::caret(editor.offset_for(0, 8)));
        assert_eq!(formula_at_cursor(&editor).as_deref(), Some("a^2+b^2"));
        editor.set_selection(Selection::caret(editor.offset_for(0, 2)));
        assert_eq!(formula_at_cursor(&editor), None);
        editor.set_selection(Selection::caret(editor.offset_for(2, 3)));
        let formula = formula_at_cursor(&editor).expect("formula in align");
        assert!(formula.contains("x &= 1"), "{formula}");
        assert!(formula.contains("y &= 2"), "{formula}");
        assert!(!formula.contains("label") && !formula.contains("nonumber"));
    }

    /// Composizione vera con `pdflatex` (TeX Live): saltato se manca.
    #[test]
    fn renders_a_multiline_formula_with_pdflatex() {
        if !latex_tools::probe_tool("pdflatex").available {
            eprintln!("pdflatex assente: test saltato");
            return;
        }
        let one = render_pdflatex("x^2", "").ok().expect("formula semplice");
        let two = render_pdflatex(
            "a &= \\frac{1}{2} \\\\ \\R &= b",
            "\\newcommand{\\R}{\\mathbb{R}}",
        )
        .ok()
        .expect("align con macro del preambolo");
        // Due righe: più alta della formula di una riga.
        assert!(
            two.height > one.height * 3 / 2,
            "{} vs {}",
            two.height,
            one.height
        );
        assert!(
            two.pixels.chunks(4).any(|px| px[0] < 100),
            "inchiostro presente"
        );
        assert!(matches!(
            render_pdflatex("\\frac{", ""),
            Err(RenderError::Failed(_))
        ));
    }

    #[test]
    fn standalone_document_carries_the_preamble_macros() {
        let text = "\\documentclass{article}\n\\newcommand{\\R}{\\mathbb{R}}\n\\DeclareMathOperator{\\tr}{tr}\n\\usepackage{geometry}\n\\begin{document}\n\\newcommand{\\dopo}{x}\n";
        let macros = preamble_macros(text);
        assert_eq!(
            macros,
            "\\newcommand{\\R}{\\mathbb{R}}\n\\DeclareMathOperator{\\tr}{tr}"
        );
        let source = standalone_source("\\tr A \\in \\R", &macros);
        assert!(source.contains("standalone"));
        assert!(source.contains("\\begin{aligned}\\tr A \\in \\R\\end{aligned}"));
    }
}
