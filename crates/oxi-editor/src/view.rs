//! Widget iced 0.14: un `canvas` che disegna solo le righe visibili.
//!
//! ```text
//! canvas
//! ├─ gutter: numeri di riga allineati a destra
//! └─ testo:  selezione (rettangoli) → testo monospace → cursore (barra)
//! ```
//!
//! Il canvas traduce mouse e tastiera in [`Message`]; tutta la logica sta
//! in [`Editor::handle`].

use iced::advanced::widget::{self, Widget};
use iced::advanced::{Shell, input_method};
use iced::keyboard::{self, key::Named};
use iced::mouse::{self, ScrollDelta};
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Text};
use iced::widget::text::{LineHeight, Shaping};
use iced::window;
use iced::{Color, Element, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Task, Theme};
use std::time::{Duration, Instant};

/// Font per la famiglia richiesta (`editor/font_family`); `None`
/// resta il monospace di sistema. `Family::Name` vuole `&'static str`:
/// i nomi sono pochi e vengono leakati una sola volta in cache.
/// Colori dei 5 marchi upstream (sfondo semitrasparente).
#[must_use]
pub fn mark_color(color: u8) -> Color {
    let (r, g, b) = match color {
        1 => (0xff, 0x63, 0x47),
        2 => (0x3c, 0xb3, 0x71),
        3 => (0x1e, 0x90, 0xff),
        4 => (0xff, 0xa5, 0x00),
        _ => (0xda, 0x70, 0xd6),
    };
    Color::from_rgba8(r, g, b, 0.43)
}

/// Intervallo byte delle righe visibili. Con il word wrap `top_line()`
/// è una riga visuale, non logica: usarlo in `offset_for` restringeva il
/// range a una riga molto più avanti e faceva sparire le diagnostiche.
fn visible_byte_range(editor: &Editor, rows: u64) -> (u64, u64) {
    let wrap = editor.word_wrap();
    let from = editor.offset_for(editor.top_logical_line(), 0).0;
    let last_line = if wrap {
        let last_visual =
            (editor.top_line() + rows + 1).min(editor.visual_line_count().saturating_sub(1));
        editor.line_at_visual_row(last_visual).0
    } else {
        (editor.top_line() + rows + 1).min(editor.line_count().saturating_sub(1))
    };
    let to = if last_line + 1 < editor.line_count() {
        editor.offset_for(last_line + 1, 0).0
    } else {
        editor.len_bytes() as u64
    };
    (from, to)
}

/// Squiggle diagnostici ed evidenziazione della coppia corrispondente
/// (parentesi/ambienti), disegnati sopra il testo in entrambi i rami.
fn paint_editor_overlays(
    editor: &Editor,
    frame: &mut Frame,
    bounds: Rectangle,
    text_x: f32,
    row_h: f32,
    cell_w: f32,
) {
    if editor.diagnostics().is_empty()
        && editor.match_highlights().is_empty()
        && editor.word_highlights().is_empty()
        && editor.find_highlights().is_empty()
    {
        return;
    }
    let rows = (bounds.height / row_h).floor() as u64;
    let left = editor.left_column();
    let wrap = editor.word_wrap();
    let row_index = |offset: u64| -> Option<(f32, u64, u64)> {
        let (line, col) = editor.cursor_position_of(ByteOffset(offset));
        // In wrap la colonna restituita è relativa alla riga visuale
        // (come il disegno del testo), altrimenti assoluta nella logica.
        let col = if wrap {
            let visual = editor.visual_row_of(ByteOffset(offset));
            let within = visual - editor.visual_row_for_line(line);
            col.saturating_sub(editor.visual_row_start(line, within))
        } else {
            col
        };
        let index = if wrap {
            let visual = editor.visual_row_of(ByteOffset(offset));
            let top = editor.top_line();
            if visual < top {
                return None;
            }
            visual - top
        } else {
            let top = editor.top_line();
            if line < top {
                return None;
            }
            (top..line)
                .filter(|row| !editor.is_line_folded(*row as usize))
                .count() as u64
        };
        (index < rows).then_some((index as f32 * row_h, line, col))
    };
    let x_of = |col: u64| {
        if wrap {
            text_x + col as f32 * cell_w
        } else {
            text_x + (col.saturating_sub(left) as f32) * cell_w
        }
    };
    // Parola sotto il cursore: solo le occorrenze nelle righe visibili.
    let (visible_from, visible_to) = visible_byte_range(editor, rows);
    let word_color = Color::from_rgba(0.35, 0.6, 0.95, 0.28);
    let find_color = Color::from_rgba(0.55, 0.8, 0.3, 0.32);
    let words = editor.word_highlights().iter().map(|hit| (hit, word_color));
    let found = editor.find_highlights().iter().map(|hit| (hit, find_color));
    for (&(start, stop), color) in words.chain(found) {
        if stop < visible_from || start > visible_to.max(visible_from) {
            continue;
        }
        let (Some((y, _, col1)), Some((stop_y, _, col2))) = (row_index(start), row_index(stop))
        else {
            continue;
        };
        if stop_y == y && col2 > col1 {
            frame.fill_rectangle(
                Point::new(x_of(col1), y),
                Size::new(x_of(col2) - x_of(col1), row_h),
                color,
            );
        }
    }
    // Evidenziazione coppia corrispondente (dietro/sopra il glifo).
    for &(start, stop) in editor.match_highlights() {
        let Some((y, start_line, col1)) = row_index(start) else {
            continue;
        };
        let x1 = x_of(col1);
        let x2 = match row_index(stop) {
            Some((stop_y, stop_line, col2)) if stop_y == y && stop_line == start_line => x_of(col2),
            _ => bounds.width,
        };
        if x2 > x1 {
            frame.fill_rectangle(
                Point::new(x1, y),
                Size::new(x2 - x1, row_h),
                Color::from_rgba(0.95, 0.75, 0.2, 0.35),
            );
        }
    }
    for diag in editor.diagnostics() {
        // Con documenti lunghi le diagnostiche possono essere migliaia:
        // scarta subito quelle fuori dallo schermo prima di risolvere la riga.
        if diag.end < visible_from || diag.start > visible_to.max(visible_from) {
            continue;
        }
        let Some((y, _, col1)) = row_index(diag.start) else {
            continue;
        };
        let Some((_, end_line, col2)) = row_index(diag.end) else {
            continue;
        };
        let start_line = editor.cursor_position_of(ByteOffset(diag.start)).0;
        let x1 = x_of(col1);
        let x2 = if end_line == start_line {
            x_of(col2)
        } else {
            bounds.width
        };
        let (color, width) = match diag.kind {
            crate::DiagKind::Error => (Color::from_rgb8(0xd9, 0x26, 0x26), 1.8),
            crate::DiagKind::Spell => (Color::from_rgb8(0xe5, 0x39, 0x35), 2.0),
            crate::DiagKind::Warning => (Color::from_rgb8(0xe6, 0x84, 0x00), 1.6),
            crate::DiagKind::Info => (Color::from_rgb8(0x2e, 0x86, 0xde), 1.6),
            crate::DiagKind::Grammar => (Color::from_rgb8(0xdc, 0xa0, 0x28), 1.8),
        };
        // Ondulata continua (zig-zag) ben visibile, invece di puntini
        // chiari larghi 2 px separati da 2 px di vuoto.
        let base_y = y + row_h - 2.2;
        let amplitude = 1.15;
        let half_period = 2.2;
        let path = canvas::Path::new(|builder| {
            builder.move_to(Point::new(x1, base_y));
            let mut x = x1;
            let mut up = true;
            let mut steps = 0usize;
            while x < x2 && steps < 2048 {
                x = (x + half_period).min(x2);
                let wave_y = if up {
                    base_y - amplitude
                } else {
                    base_y + amplitude
                };
                builder.line_to(Point::new(x, wave_y));
                up = !up;
                steps += 1;
            }
        });
        frame.stroke(
            &path,
            canvas::Stroke::default()
                .with_color(color)
                .with_width(width)
                .with_line_cap(canvas::LineCap::Round)
                .with_line_join(canvas::LineJoin::Round),
        );
    }
}

/// Monospace preferiti su Linux, nell'ordine dell'upstream
/// (`core/platform.py::_MONOSPACE_PREFERENCES`).
const MONOSPACE_PREFERENCES: [&str; 6] = [
    "JetBrains Mono",
    "Fira Code",
    "Hack",
    "DejaVu Sans Mono",
    "Liberation Mono",
    "Courier New",
];

/// Primo monospace preferito installato, cercato una volta sola nel
/// database dei font già caricato da iced (nessun I/O in più).
///
/// Serve una famiglia concreta: con la generica `Monospace` cosmic-text
/// non trova le varianti corsive (DejaVu ha solo «Oblique») e i token
/// in corsivo del tema (commenti) uscivano dritti.
fn preferred_monospace() -> Option<&'static str> {
    static PREFERRED: std::sync::OnceLock<Option<&'static str>> = std::sync::OnceLock::new();
    *PREFERRED.get_or_init(|| {
        let mut system = iced::advanced::graphics::text::font_system().write().ok()?;
        let installed: std::collections::HashSet<String> = system
            .raw()
            .db()
            .faces()
            .flat_map(|face| face.families.iter().map(|(name, _)| name.to_lowercase()))
            .collect();
        pick_monospace(&installed)
    })
}

fn pick_monospace(installed: &std::collections::HashSet<String>) -> Option<&'static str> {
    MONOSPACE_PREFERENCES
        .into_iter()
        .find(|name| installed.contains(&name.to_lowercase()))
}

fn font_for_family(family: Option<&str>) -> Font {
    let Some(name) = family
        .filter(|name| !name.trim().is_empty())
        .or_else(|| preferred_monospace())
    else {
        return Font::MONOSPACE;
    };
    static CACHE: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<String, &'static str>>,
    > = std::sync::OnceLock::new();
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let leaked = {
        let mut map = cache.lock().unwrap();
        if let Some(existing) = map.get(name) {
            *existing
        } else {
            let leaked: &'static str = Box::leak(name.to_string().into_boxed_str());
            map.insert(name.to_string(), leaked);
            leaked
        }
    };
    Font {
        family: iced::font::Family::Name(leaked),
        ..Font::MONOSPACE
    }
}

/// Font di un tratto sintattico: peso/stile dal tema, invariato se
/// entrambi spenti (rendering di default identico a prima).
#[cfg(feature = "highlight")]
fn styled_font(base: Font, bold: bool, italic: bool) -> Font {
    if !bold && !italic {
        return base;
    }
    Font {
        weight: if bold {
            iced::font::Weight::Bold
        } else {
            base.weight
        },
        style: if italic {
            iced::font::Style::Italic
        } else {
            base.style
        },
        ..base
    }
}

use crate::ByteOffset;
use crate::editor::{Editor, GitMarkKind, Key, KeyInput, Message, Selection};
#[cfg(feature = "highlight")]
use crate::highlight::HighlightClass;

/// Pixel per unità di `ScrollDelta::Lines`, come lo `scrollable` di iced.
const WHEEL_LINE_PX: f32 = 60.0;

/// Larghezza della barra di scorrimento (Qt/Scintilla: ~12 px).
const SCROLLBAR_W: f32 = 12.0;
/// Lunghezza minima del cursore della barra.
const SCROLLBAR_MIN: f32 = 24.0;

/// Colori del widget.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub background: Color,
    pub gutter_background: Color,
    pub gutter_text: Color,
    pub text: Color,
    pub selection: Color,
    pub cursor: Color,
    /// Testo fuori dal paragrafo del cursore (focus paragrafo).
    pub dim_text: Color,
    /// Sfondo della riga del cursore e guide di indentazione.
    pub current_line: Color,
    pub guide: Color,
    /// Indicatori git nel gutter: aggiunta, modifica, cancellazione.
    pub git_added: Color,
    pub git_modified: Color,
    pub git_deleted: Color,
    /// Testo secondario (autore del blame, marker EOL).
    pub subtle: Color,
    /// Colori dei token (tema Dark 2.3.0); usato dall'highlighter.
    #[cfg(feature = "highlight")]
    pub syntax: SyntaxPalette,
}

/// Colori dei token, nell'ordine di [`HighlightClass`].
///
/// I valori di default sono quelli del tema **Dark** della 2.3.0
/// (`fixtures/ui/themes.json`, chiavi `tokens`).
#[cfg(feature = "highlight")]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SyntaxPalette {
    colors: [Color; HighlightClass::COUNT],
    /// Sfondo per token (temi Zed/VS Code); `None` = sfondo editor.
    backgrounds: [Option<Color>; HighlightClass::COUNT],
    /// Grassetto per token (temi Zed/VS Code); `false` = normale.
    bold: [bool; HighlightClass::COUNT],
    /// Corsivo per token (temi Zed/VS Code); `false` = normale.
    italic: [bool; HighlightClass::COUNT],
}

#[cfg(feature = "highlight")]
impl SyntaxPalette {
    const fn rgb(value: u32) -> Color {
        Color::from_rgb8(
            ((value >> 16) & 0xff) as u8,
            ((value >> 8) & 0xff) as u8,
            (value & 0xff) as u8,
        )
    }

    pub fn dark() -> Self {
        let mut colors = [Self::rgb(0xd4d4d4); HighlightClass::COUNT];
        let mut set = |class: HighlightClass, value: u32| {
            colors[class.index()] = Self::rgb(value);
        };
        set(HighlightClass::Default, 0xd4d4d4);
        set(HighlightClass::Command, 0x569cd6);
        set(HighlightClass::Environment, 0xc586c0);
        set(HighlightClass::MathCommand, 0x4ec9b0);
        set(HighlightClass::Comment, 0x6a9955);
        set(HighlightClass::Math, 0xd7ba7d);
        set(HighlightClass::Operator, 0xd4d4d4);
        set(HighlightClass::Option, 0xce9178);
        set(HighlightClass::RefArg, 0x9cdcfe);
        set(HighlightClass::Special, 0xd4d4d4);
        set(HighlightClass::Verbatim, 0xce9178);
        set(HighlightClass::Keyword, 0x569cd6);
        set(HighlightClass::KeywordType, 0xc586c0);
        set(HighlightClass::Builtin, 0x9cdcfe);
        set(HighlightClass::CommentBlock, 0x6a9955);
        set(HighlightClass::String, 0xce9178);
        set(HighlightClass::Number, 0xb5cea8);
        set(HighlightClass::Function, 0xdcdcaa);
        set(HighlightClass::Class, 0x4ec9b0);
        set(HighlightClass::Decorator, 0xc586c0);
        set(HighlightClass::Namespace, 0x569cd6);
        set(HighlightClass::Preprocessor, 0xc586c0);
        set(HighlightClass::Escape, 0xce9178);
        set(HighlightClass::Error, 0xce9178);
        set(HighlightClass::CommentLine, 0x6a9955);
        set(HighlightClass::Heading, 0x569cd6);
        set(HighlightClass::Bold, 0xdcdcaa);
        set(HighlightClass::Italic, 0xc586c0);
        set(HighlightClass::Code, 0xce9178);
        set(HighlightClass::Link, 0x569cd6);
        set(HighlightClass::List, 0xd4d4d4);
        set(HighlightClass::Quote, 0x6a9955);
        set(HighlightClass::Bracket1, 0x569cd6);
        set(HighlightClass::Bracket2, 0xc586c0);
        set(HighlightClass::Bracket3, 0x4ec9b0);
        set(HighlightClass::Bracket4, 0xd7ba7d);
        set(HighlightClass::Bracket5, 0xce9178);
        Self {
            colors,
            backgrounds: [None; HighlightClass::COUNT],
            bold: [false; HighlightClass::COUNT],
            italic: [false; HighlightClass::COUNT],
        }
    }

    /// Colori del tema Light 2.3.0.
    pub fn light() -> Self {
        let mut colors = [Self::rgb(0x000000); HighlightClass::COUNT];
        let mut set = |class: HighlightClass, value: u32| {
            colors[class.index()] = Self::rgb(value);
        };
        set(HighlightClass::Default, 0x000000);
        set(HighlightClass::Command, 0x0000ff);
        set(HighlightClass::Environment, 0xaf00db);
        set(HighlightClass::MathCommand, 0x267f99);
        set(HighlightClass::Comment, 0x008000);
        set(HighlightClass::Math, 0x795e26);
        set(HighlightClass::Operator, 0x000000);
        set(HighlightClass::Option, 0xa31515);
        set(HighlightClass::RefArg, 0x001080);
        set(HighlightClass::Special, 0x000000);
        set(HighlightClass::Verbatim, 0xa31515);
        set(HighlightClass::Keyword, 0x0000ff);
        set(HighlightClass::KeywordType, 0xaf00db);
        set(HighlightClass::Builtin, 0x001080);
        set(HighlightClass::CommentBlock, 0x008000);
        set(HighlightClass::String, 0xa31515);
        set(HighlightClass::Number, 0x098658);
        set(HighlightClass::Function, 0x795e26);
        set(HighlightClass::Class, 0x267f99);
        set(HighlightClass::Decorator, 0xaf00db);
        set(HighlightClass::Namespace, 0x0000ff);
        set(HighlightClass::Preprocessor, 0xaf00db);
        set(HighlightClass::Escape, 0xa31515);
        set(HighlightClass::Error, 0xa31515);
        set(HighlightClass::CommentLine, 0x008000);
        set(HighlightClass::Heading, 0x0000ff);
        set(HighlightClass::Bold, 0x795e26);
        set(HighlightClass::Italic, 0xaf00db);
        set(HighlightClass::Code, 0xa31515);
        set(HighlightClass::Link, 0x0000ff);
        set(HighlightClass::List, 0x000000);
        set(HighlightClass::Quote, 0x008000);
        set(HighlightClass::Bracket1, 0x0451a5);
        set(HighlightClass::Bracket2, 0xaf00db);
        set(HighlightClass::Bracket3, 0x267f99);
        set(HighlightClass::Bracket4, 0x795e26);
        set(HighlightClass::Bracket5, 0xa31515);
        Self {
            colors,
            backgrounds: [None; HighlightClass::COUNT],
            bold: [false; HighlightClass::COUNT],
            italic: [false; HighlightClass::COUNT],
        }
    }

    pub fn color(&self, class: HighlightClass) -> Color {
        self.colors[class.index()]
    }

    pub fn set(&mut self, class: HighlightClass, color: Color) {
        self.colors[class.index()] = color;
    }

    /// Colore di sfondo del token, se il tema ne dichiara uno.
    pub fn background(&self, class: HighlightClass) -> Option<Color> {
        self.backgrounds[class.index()]
    }

    pub fn set_background(&mut self, class: HighlightClass, background: Option<Color>) {
        self.backgrounds[class.index()] = background;
    }

    /// Grassetto dichiarato dal tema per il token.
    pub fn bold(&self, class: HighlightClass) -> bool {
        self.bold[class.index()]
    }

    /// Corsivo dichiarato dal tema per il token.
    pub fn italic(&self, class: HighlightClass) -> bool {
        self.italic[class.index()]
    }

    /// Imposta grassetto/corsivo del token (usato dall'applicazione
    /// dei temi esterni).
    pub fn set_style(&mut self, class: HighlightClass, bold: bool, italic: bool) {
        self.bold[class.index()] = bold;
        self.italic[class.index()] = italic;
    }
}

#[cfg(feature = "highlight")]
impl Default for SyntaxPalette {
    fn default() -> Self {
        Self::dark()
    }
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            background: Color::from_rgb(0.12, 0.14, 0.18),
            gutter_background: Color::from_rgb(0.10, 0.12, 0.15),
            gutter_text: Color::from_rgb(0.45, 0.50, 0.58),
            text: Color::from_rgb(0.86, 0.88, 0.92),
            selection: Color::from_rgb(0.22, 0.32, 0.48),
            current_line: Color::from_rgb8(0x2a, 0x2d, 0x2e),
            guide: Color::from_rgb8(0x40, 0x40, 0x40),
            cursor: Color::from_rgb(0.95, 0.80, 0.30),
            dim_text: Color::from_rgb(0.42, 0.44, 0.48),
            git_added: Color::from_rgb8(0x3f, 0xb9, 0x50),
            git_modified: Color::from_rgb8(0xd7, 0xa0, 0x43),
            git_deleted: Color::from_rgb8(0xe0, 0x5a, 0x5a),
            subtle: Color::from_rgb(0.52, 0.56, 0.63),
            #[cfg(feature = "highlight")]
            syntax: SyntaxPalette::dark(),
        }
    }
}

impl Palette {
    /// Tavolozza chiara, dal tema Light 2.3.0.
    pub fn light() -> Self {
        Self {
            background: Color::from_rgb8(0xff, 0xff, 0xff),
            gutter_background: Color::from_rgb8(0xf0, 0xf0, 0xf0),
            gutter_text: Color::from_rgb8(0x80, 0x80, 0x80),
            text: Color::from_rgb8(0x00, 0x00, 0x00),
            selection: Color::from_rgb8(0x33, 0x99, 0xff),
            current_line: Color::from_rgb8(0xff, 0xfb, 0xdd),
            guide: Color::from_rgb8(0xd0, 0xd0, 0xd0),
            cursor: Color::from_rgb8(0x00, 0x00, 0x00),
            dim_text: Color::from_rgb8(0xb9, 0xb9, 0xb9),
            git_added: Color::from_rgb8(0x1a, 0x7f, 0x37),
            git_modified: Color::from_rgb8(0xb5, 0x7f, 0x00),
            git_deleted: Color::from_rgb8(0xc0, 0x39, 0x2b),
            subtle: Color::from_rgb8(0x80, 0x80, 0x80),
            #[cfg(feature = "highlight")]
            syntax: SyntaxPalette::light(),
        }
    }
}

impl Editor {
    /// Il widget con la tavolozza di default.
    pub fn view(&self) -> Element<'_, Message> {
        self.view_with(Palette::default())
    }

    /// Il widget con una tavolozza scelta dal chiamante.
    pub fn view_with(&self, palette: Palette) -> Element<'_, Message> {
        Element::new(EditorWidget::new(self, palette))
    }

    /// Rettangolo del caret primario in coordinate finestra (assolute,
    /// come vuole `InputMethod::Enabled.cursor`): serve all'overlay IME
    /// per ancorare la finestrella di composizione. Larghezza 1.0 come
    /// in `text_input`/`text_editor` di iced 0.14; il risultato è
    /// clampato dentro `bounds` (con scroll orizzontale il caret può
    /// stare fuori a sinistra: meglio la finestrella al bordo che
    /// coordinate negative).
    /// Caret in coordinate finestra secondo l'ultimo disegno del widget.
    #[must_use]
    pub fn caret_anchor(&self) -> Option<Rectangle> {
        let (x, y, width, height) = self.screen_bounds()?;
        Some(self.caret_rect(Rectangle {
            x,
            y,
            width,
            height,
        }))
    }

    pub fn caret_rect(&self, bounds: Rectangle) -> Rectangle {
        let metrics = self.metrics();
        let head = self.selection().head;
        let (line, column) = self.cursor_position_of(head);
        let row = if self.word_wrap() {
            self.visual_row_of(head).saturating_sub(self.top_line())
        } else {
            (self.top_line()..line)
                .filter(|r| !self.is_line_folded(*r as usize))
                .count() as u64
        };
        // In wrap la colonna è assoluta nella riga logica: la x va
        // calcolata rispetto all'inizio della riga visuale, come fa
        // il disegno del testo (il caret disegnato usa invece la
        // colonna assoluta: invariato, è comportamento esistente).
        let relative = if self.word_wrap() {
            let within = self.visual_row_of(head) - self.visual_row_for_line(line);
            column.saturating_sub(self.visual_row_start(line, within))
        } else {
            column.saturating_sub(self.left_column())
        };
        let x = bounds.x + self.text_origin_x() + relative as f32 * metrics.char_width;
        let y = bounds.y + row as f32 * metrics.row_height;
        let max_x = bounds.x + (bounds.width - metrics.char_width).max(0.0);
        let max_y = bounds.y + (bounds.height - metrics.row_height).max(0.0);
        Rectangle::new(
            Point::new(
                x.clamp(bounds.x, max_x.max(bounds.x)),
                y.clamp(bounds.y, max_y.max(bounds.y)),
            ),
            Size::new(1.0, metrics.row_height),
        )
    }

    /// Gestisce un messaggio del componente.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        self.handle(message);
        Task::none()
    }
}

/// Traduce un evento tastiera iced in [`KeyInput`]; `None` se l'editor non
/// lo usa. Pubblica perché un guscio possa inoltrare i tasti da sé.
/// Filtro dei tasti che l'applicazione vuole per sé anche quando l'editor
/// li userebbe (profili di scorciatoie: Ctrl+Shift+↑ di Notepad++ sposta la
/// riga invece di estendere la selezione). `None`: l'editor cattura tutto
/// come sempre.
pub type AppKeyFilter = std::rc::Rc<dyn Fn(&keyboard::Key, keyboard::Modifiers) -> bool>;

// Per thread: widget e `update` girano sul thread della UI, e i test
// paralleli non si pestano i piedi.
thread_local! {
    static APP_KEYS: std::cell::RefCell<Option<AppKeyFilter>> =
        const { std::cell::RefCell::new(None) };
}

/// Installa (o toglie) il filtro dei tasti applicativi.
pub fn set_app_keys(filter: Option<AppKeyFilter>) {
    APP_KEYS.with(|slot| *slot.borrow_mut() = filter);
}

/// Vero se il tasto va lasciato all'applicazione (non catturato).
#[must_use]
pub fn is_app_key(key: &keyboard::Key, modifiers: keyboard::Modifiers) -> bool {
    APP_KEYS.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_some_and(|filter| filter(key, modifiers))
    })
}

/// Tasto effettivo, tenendo conto di Bloc Num. In `key` iced mette il tasto
/// senza modificatori, e Bloc Num conta come tale: il 7 del tastierino arriva
/// sempre come `Home`. Se il tasto premuto produce un carattere
/// (`modified_key`), sul tastierino numerico vale quello.
#[must_use]
pub fn effective_key<'a>(
    key: &'a keyboard::Key,
    modified_key: &'a keyboard::Key,
    location: keyboard::Location,
) -> &'a keyboard::Key {
    if location == keyboard::Location::Numpad && matches!(modified_key, keyboard::Key::Character(_))
    {
        modified_key
    } else {
        key
    }
}

pub fn key_input(event: &keyboard::Event) -> Option<KeyInput> {
    let keyboard::Event::KeyPressed {
        key,
        modified_key,
        location,
        modifiers,
        text,
        ..
    } = event
    else {
        return None;
    };
    let key = effective_key(key, modified_key, *location);
    let named = |key| KeyInput {
        key,
        shift: modifiers.shift(),
        ctrl: modifiers.control(),
    };
    match key {
        // Alt+Su/Giù sono scorciatoie dell'applicazione (sposta riga).
        keyboard::Key::Named(Named::ArrowUp | Named::ArrowDown) if modifiers.alt() => None,
        // Alt+lettera/cifra (es. Alt+Z): scorciatoia, non testo. AltGr produce
        // simboli (`[`, `@`, `€`) e passa.
        keyboard::Key::Character(c)
            if modifiers.alt()
                && !modifiers.control()
                && c.chars().count() == 1
                && c.chars().all(|ch| ch.is_ascii_alphanumeric()) =>
        {
            None
        }
        keyboard::Key::Named(name) => {
            let key = match name {
                Named::Enter => Key::Enter,
                Named::Tab if !modifiers.control() => Key::Tab,
                Named::Backspace => Key::Backspace,
                Named::Delete => Key::Delete,
                Named::ArrowLeft => Key::Left,
                Named::ArrowRight => Key::Right,
                Named::ArrowUp => Key::Up,
                Named::ArrowDown => Key::Down,
                Named::Home => Key::Home,
                Named::End => Key::End,
                Named::PageUp => Key::PageUp,
                Named::PageDown => Key::PageDown,
                Named::Insert => Key::Insert,
                Named::Space if !modifiers.control() => Key::Text(" ".into()),
                _ => return None,
            };
            Some(named(key))
        }
        // Ctrl+Alt è il prefisso delle scorciatoie applicative (multi-cursore,
        // data/ora, linguaggio…): non è mai testo da inserire.
        keyboard::Key::Character(_) if modifiers.control() && modifiers.alt() => None,
        keyboard::Key::Character(c) if modifiers.control() && !modifiers.alt() => {
            // Solo le scorciatoie dell'editor vengono catturate; Ctrl+S/N/W/Q...
            // devono arrivare alla subscription globale dell'applicazione.
            match c.to_lowercase().as_str() {
                // c/x/v/s: passano al desktop (clipboard/salvataggio
                // gestiti in Msg::Editor); l'editor li ignora.
                "z" | "y" | "a" | "c" | "x" | "v" | "s" => Some(named(Key::Text(c.to_string()))),
                _ => None,
            }
        }
        _ => {
            let text = text.as_ref()?;
            if modifiers.control() && !modifiers.alt() || text.chars().any(char::is_control) {
                return None;
            }
            Some(KeyInput::text(text.to_string()))
        }
    }
}

/// Passi di zoom per un evento rotella: un punto font per tacca,
/// segno positivo = rotella verso l'alto (ingrandire).
fn wheel_zoom_steps(delta: &ScrollDelta) -> i32 {
    let y = match delta {
        ScrollDelta::Lines { y, .. } => *y,
        ScrollDelta::Pixels { y, .. } => *y,
    };
    if y > 0.0 {
        1
    } else if y < 0.0 {
        -1
    } else {
        0
    }
}

/// Conteggio click ravvicinati: pressione entro 450 ms dalla
/// precedente e a meno di 8 px di distanza (posizione nei bounds),
/// con tetto 4 (parola, frase, paragrafo).
fn click_count(last: Option<(Instant, Point, u32)>, now: Instant, position: Point) -> u32 {
    let Some((at, previous, count)) = last else {
        return 1;
    };
    let Some(elapsed) = now.checked_duration_since(at) else {
        return 1;
    };
    if elapsed <= Duration::from_millis(450)
        && (position.x - previous.x).hypot(position.y - previous.y) < 8.0
    {
        (count + 1).min(4)
    } else {
        1
    }
}

struct Program<'a> {
    editor: &'a Editor,
    palette: Palette,
}

/// Stato del canvas tra un evento e l'altro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScrollAxis {
    Vertical,
    Horizontal,
}

struct State {
    focused: bool,
    dragging: bool,
    /// Trascinamento della barra di scorrimento in corso.
    scroll_drag: Option<ScrollAxis>,
    /// Il trascinamento in corso è rettangolare (Alt).
    rectangle: bool,
    modifiers: keyboard::Modifiers,
    /// Testo in composizione IME (v1: disegnato dall'overlay di
    /// `iced_winit`, passthrough come in `text_input` iced).
    preedit: Option<input_method::Preedit>,
    /// Focus della finestra; senza, l'IME resterebbe abilitato con la
    /// finestrella appesa dopo un alt-tab.
    window_focused: bool,
    /// Ultimo click sinistro (istante, posizione nei bounds, conteggio):
    /// serve a riconoscere doppio/triplo/quadruplo click.
    last_click: Option<(Instant, Point, u32)>,
    /// Ultima cella sorvolata: evita un messaggio per ogni pixel.
    hover_cell: Option<(u64, u64)>,
    /// Clic dentro la selezione: punto di partenza di un possibile
    /// trascinamento del testo, e se il mouse si è già mosso.
    text_drag: Option<(Point, bool)>,
    /// Ultima richiesta di fuoco dell'app già onorata
    /// ([`Editor::request_focus`]).
    focus_seen: u64,
    /// Cache della geometria del canvas, invalidata dall'impronta del frame.
    draw_cache: canvas::Cache,
    draw_key: std::cell::Cell<Option<u64>>,
}

impl Default for State {
    fn default() -> Self {
        // A fuoco all'avvio: l'editor è il widget principale della finestra.
        Self {
            focused: true,
            dragging: false,
            scroll_drag: None,
            rectangle: false,
            modifiers: keyboard::Modifiers::default(),
            preedit: None,
            window_focused: true,
            last_click: None,
            hover_cell: None,
            text_drag: None,
            focus_seen: 0,
            draw_cache: canvas::Cache::new(),
            draw_key: std::cell::Cell::new(None),
        }
    }
}

/// Applica un evento IME allo stato; `Some(messaggio)` solo per `Commit`
/// (mappato 1:1 sul percorso tastiera esistente, nessuna variante nuova
/// di [`Message`]). Funzione pura (niente `Shell`/`Tree`): testabile
/// headless. Il gate replica quello di `text_input`: widget a fuoco,
/// finestra a fuoco, tastiera editor abilitata — altrimenti un `Commit`
/// destinato a un campo di dialogo finirebbe anche nel documento
/// (gli eventi IME sono broadcast a tutto il widget tree).
fn apply_ime(
    state: &mut State,
    enabled: bool,
    event: &input_method::Event,
    font_size: f32,
) -> Option<Message> {
    if !state.focused || !state.window_focused || !enabled {
        return None;
    }
    match event {
        input_method::Event::Opened => {
            state.preedit = Some(input_method::Preedit::new());
        }
        input_method::Event::Closed => state.preedit = None,
        input_method::Event::Preedit(content, selection) => {
            state.preedit = Some(input_method::Preedit {
                content: content.clone(),
                selection: selection.clone(),
                text_size: Some(Pixels(font_size)),
            });
        }
        input_method::Event::Commit(text) => {
            state.preedit = None;
            if !text.is_empty() {
                return Some(Message::Key(KeyInput::text(text.clone())));
            }
        }
    }
    None
}

/// Strategia IME da richiedere al runtime a ogni redraw. Pura (niente
/// `Shell`/`Tree`): testabile headless. `Disabled` se l'editor non è a
/// fuoco, la finestra non è a fuoco o la tastiera è disattivata (dialogo
/// aperto): è la difesa contro il merge first-wins di `InputMethod`
/// quando un campo di dialogo chiede anch'esso `Enabled`.
fn ime_for<'a>(
    editor: &Editor,
    state: &'a State,
    bounds: Rectangle,
) -> input_method::InputMethod<&'a str> {
    if !state.focused
        || !state.window_focused
        || !editor.keyboard_enabled()
        || editor.is_read_only()
    {
        return input_method::InputMethod::Disabled;
    }
    input_method::InputMethod::Enabled {
        cursor: editor.caret_rect(bounds),
        purpose: input_method::Purpose::Normal,
        preedit: state.preedit.as_ref().map(input_method::Preedit::as_ref),
    }
}

/// Wrapper attorno al `Canvas<Program>` di sempre: aggiunge solo ciò che
/// `canvas::Program` non può esprimere — la richiesta IME al runtime
/// (`Shell::request_input_method`, onorata solo su `RedrawRequested`) e
/// l'intercettazione degli eventi `InputMethod` in ingresso (che lo
/// scrivono nello `State` condiviso col `Program`). Layout, disegno,
/// tag/stato del tree e mouse restano delegati al canvas interno, così
/// il nodo `Tree` è identico a prima del wrapper.
///
/// Impl concreta su `Theme`/`Renderer` di default di iced: è ciò che usa
/// l'applicazione (`Element<'_, Msg>` ovunque); un tema custom
/// tipizzato richiederebbe di rendere generico anche `Program` (§7.6
/// del design IME).
pub struct EditorWidget<'a> {
    canvas: Canvas<Program<'a>, Message>,
    editor: &'a Editor,
}

impl<'a> EditorWidget<'a> {
    pub fn new(editor: &'a Editor, palette: Palette) -> Self {
        Self {
            canvas: Canvas::new(Program { editor, palette })
                .width(Length::Fill)
                .height(Length::Fill),
            editor,
        }
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.canvas = self.canvas.width(width);
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.canvas = self.canvas.height(height);
        self
    }
}

impl Widget<Message, Theme, Renderer> for EditorWidget<'_> {
    fn tag(&self) -> widget::tree::Tag {
        <Canvas<Program<'_>, Message> as Widget<Message, Theme, Renderer>>::tag(&self.canvas)
    }

    fn state(&self) -> widget::tree::State {
        <Canvas<Program<'_>, Message> as Widget<Message, Theme, Renderer>>::state(&self.canvas)
    }

    fn size(&self) -> Size<Length> {
        <Canvas<Program<'_>, Message> as Widget<Message, Theme, Renderer>>::size(&self.canvas)
    }

    fn layout(
        &mut self,
        tree: &mut widget::Tree,
        renderer: &Renderer,
        limits: &iced::advanced::layout::Limits,
    ) -> iced::advanced::layout::Node {
        <Canvas<Program<'_>, Message> as Widget<Message, Theme, Renderer>>::layout(
            &mut self.canvas,
            tree,
            renderer,
            limits,
        )
    }

    fn draw(
        &self,
        tree: &widget::Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        self.editor
            .set_screen_bounds(bounds.x, bounds.y, bounds.width, bounds.height);
        <Canvas<Program<'_>, Message> as Widget<Message, Theme, Renderer>>::draw(
            &self.canvas,
            tree,
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        )
    }

    fn mouse_interaction(
        &self,
        tree: &widget::Tree,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        <Canvas<Program<'_>, Message> as Widget<Message, Theme, Renderer>>::mouse_interaction(
            &self.canvas,
            tree,
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn update(
        &mut self,
        tree: &mut widget::Tree,
        event: &iced::Event,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let enabled = self.editor.keyboard_enabled();
        {
            // L'app ha chiesto il fuoco (salto da un pannello): il clic
            // fuori dall'editor che l'aveva tolto non conta più.
            let state = tree.state.downcast_mut::<State>();
            let request = self.editor.focus_request();
            if state.focus_seen != request {
                state.focus_seen = request;
                state.focused = true;
            }
        }
        match event {
            // IME in ingresso: intercettato prima della delega (il
            // `Program` non lo consumerebbe); il Commit diventa
            // `Message::Key` e viene catturato, come in `text_input`.
            iced::Event::InputMethod(ime_event) => {
                let (message, active) = {
                    let state = tree.state.downcast_mut::<State>();
                    let active = state.focused && state.window_focused && enabled;
                    let message = apply_ime(
                        state,
                        enabled,
                        ime_event,
                        self.editor.metrics().pixel_size(),
                    );
                    (message, active)
                };
                if active {
                    // Serve un redraw subito dopo ogni cambio di
                    // composizione perché la richiesta IME venga
                    // riaffermata (onora solo su RedrawRequested).
                    shell.request_redraw();
                }
                if let Some(message) = message {
                    shell.publish(message);
                    shell.capture_event();
                }
                return;
            }
            iced::Event::Window(window::Event::Unfocused) => {
                let state = tree.state.downcast_mut::<State>();
                state.window_focused = false;
                state.preedit = None;
            }
            iced::Event::Window(window::Event::Focused) => {
                tree.state.downcast_mut::<State>().window_focused = true;
            }
            // Unico punto in cui la richiesta IME viene onorata:
            // delegare prima, poi rileggere lo stato dal tree.
            iced::Event::Window(window::Event::RedrawRequested(_)) => {
                <Canvas<Program<'_>, Message> as Widget<Message, Theme, Renderer>>::update(
                    &mut self.canvas,
                    tree,
                    event,
                    layout,
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
                let bounds = layout.bounds();
                let state = tree.state.downcast_mut::<State>();
                // Gate chiuso (dialogo o sola lettura): niente preedit
                // stantio da riproporre alla riapertura.
                if !self.editor.keyboard_enabled() || self.editor.is_read_only() {
                    state.preedit = None;
                }
                shell.request_input_method(&ime_for(self.editor, state, bounds));
                return;
            }
            _ => {}
        }
        <Canvas<Program<'_>, Message> as Widget<Message, Theme, Renderer>>::update(
            &mut self.canvas,
            tree,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }
}

/// Alt+Shift+freccia (senza Ctrl): selezione rettangolare da tastiera.
fn rectangle_key(event: &keyboard::Event) -> Option<Key> {
    let keyboard::Event::KeyPressed {
        key,
        modified_key,
        location,
        modifiers,
        ..
    } = event
    else {
        return None;
    };
    let keyboard::Key::Named(named) = effective_key(key, modified_key, *location) else {
        return None;
    };
    if !(modifiers.alt() && modifiers.shift()) || modifiers.control() {
        return None;
    }
    match named {
        Named::ArrowUp => Some(Key::Up),
        Named::ArrowDown => Some(Key::Down),
        Named::ArrowLeft => Some(Key::Left),
        Named::ArrowRight => Some(Key::Right),
        _ => None,
    }
}

/// Il canvas cattura i tasti solo se ha il fuoco **e** l'editor è abilitato.
/// Con un menu o un dialogo aperto la tastiera è disattivata e i tasti
/// devono restare disponibili alla subscription globale (`keyboard::listen`
/// vede solo gli eventi `Ignored`).
fn captures_keyboard(focused: bool, keyboard_enabled: bool) -> bool {
    focused && keyboard_enabled
}

/// `(traccia, cursore, posizione)` della barra verticale, in pixel.
fn vertical_thumb(editor: &Editor, bounds: Rectangle) -> (f32, f32, f32) {
    let track = (bounds.height - SCROLLBAR_W).max(1.0);
    let total = editor.visual_line_count().max(1) as f32;
    let view = editor.viewport().0.max(1) as f32;
    let thumb = (track * view / total).clamp(SCROLLBAR_MIN.min(track), track);
    let max_top = (total - view).max(1.0);
    let y = (track - thumb) * editor.top_line() as f32 / max_top;
    (track, thumb, y.clamp(0.0, track - thumb))
}

/// `(traccia, cursore, posizione)` della barra orizzontale, in pixel.
fn horizontal_thumb(editor: &Editor, bounds: Rectangle) -> (f32, f32, f32) {
    let track = (bounds.width - SCROLLBAR_W).max(1.0);
    let total = editor.max_columns().max(1) as f32;
    let view = editor.viewport().1.max(1) as f32;
    let thumb = (track * view / total).clamp(SCROLLBAR_MIN.min(track), track);
    let max_left = (total - view).max(1.0);
    let x = (track - thumb) * editor.left_column() as f32 / max_left;
    (track, thumb, x.clamp(0.0, track - thumb))
}

fn vertical_target(editor: &Editor, bounds: Rectangle, y: f32) -> u64 {
    let (track, thumb, _) = vertical_thumb(editor, bounds);
    let span = (track - thumb).max(1.0);
    let frac = ((y - thumb / 2.0) / span).clamp(0.0, 1.0);
    let total = editor.visual_line_count();
    let view = editor.viewport().0 as u64;
    (frac * total.saturating_sub(view) as f32).round() as u64
}

fn horizontal_target(editor: &Editor, bounds: Rectangle, x: f32) -> u64 {
    let (track, thumb, _) = horizontal_thumb(editor, bounds);
    let span = (track - thumb).max(1.0);
    let frac = ((x - thumb / 2.0) / span).clamp(0.0, 1.0);
    let total = editor.max_columns() as u64;
    let view = editor.viewport().1 as u64;
    (frac * total.saturating_sub(view) as f32).round() as u64
}

/// Segnalibro o breakpoint sulla riga: cerchio rosso per il breakpoint,
/// altrimenti ambra per il segnalibro, nel margine a sinistra dei numeri.
fn bookmark_glyph(frame: &mut Frame, editor: &Editor, line: u64, y: f32, row_h: f32) {
    if editor.breakpoints().contains(&line) {
        frame.fill(
            &canvas::Path::circle(Point::new(4.5, y + row_h / 2.0), 3.5),
            Color::from_rgb8(0xe0, 0x3a, 0x3a),
        );
    } else if editor.bookmarks().contains(&line) {
        frame.fill(
            &canvas::Path::circle(Point::new(4.5, y + row_h / 2.0), 3.0),
            Color::from_rgb8(0xe0, 0x8a, 0x1e),
        );
    }
}

fn paint_scrollbars(editor: &Editor, palette: &Palette, frame: &mut Frame, bounds: Rectangle) {
    let thumb_color = Color {
        a: 0.65,
        ..palette.gutter_text
    };
    // Niente track pieno: con il divisore dei pannelli a fianco si
    // leggeva come una seconda barra di scorrimento. Resta il thumb.
    let (_, thumb, y) = vertical_thumb(editor, bounds);
    frame.fill_rectangle(
        Point::new(bounds.width - SCROLLBAR_W + 2.0, y + 1.0),
        Size::new(SCROLLBAR_W - 4.0, (thumb - 2.0).max(1.0)),
        thumb_color,
    );
    let (_, thumb, x) = horizontal_thumb(editor, bounds);
    frame.fill_rectangle(
        Point::new(x + 1.0, bounds.height - SCROLLBAR_W + 2.0),
        Size::new((thumb - 2.0).max(1.0), SCROLLBAR_W - 4.0),
        thumb_color,
    );
}

impl Program<'_> {
    fn draw_body(
        &self,
        frame: &mut Frame,
        state: &State,
        bounds: Rectangle,
        rows: usize,
        columns: usize,
    ) {
        let editor = self.editor;
        let palette = &self.palette;
        let metrics = editor.metrics();
        let font = font_for_family(metrics.font_family.as_deref());
        let row_h = metrics.row_height;
        let cell_w = metrics.char_width;
        let gutter_w = editor.gutter_width();
        let text_x = editor.text_origin_x();
        let dim_range = editor.paragraph_focus().then(|| editor.cursor_paragraph());
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), palette.background);
        if gutter_w > 0.0 {
            frame.fill_rectangle(
                Point::ORIGIN,
                Size::new(gutter_w, bounds.height),
                palette.gutter_background,
            );
        }

        let left = editor.left_column();
        let caret_line = editor.cursor_position_of(editor.selection().head).0;
        let text_with_font = |content: String, x: f32, y: f32, color: Color, run_font: Font| Text {
            content,
            position: Point::new(x, y),
            color,
            size: Pixels(metrics.pixel_size()),
            line_height: LineHeight::Absolute(Pixels(row_h)),
            font: run_font,
            shaping: Shaping::Advanced,
            ..Text::default()
        };
        let text = |content: String, x: f32, y: f32, color: Color| {
            text_with_font(content, x, y, color, font)
        };
        let column_x = |column: u64| text_x + column.saturating_sub(left) as f32 * cell_w;
        // Riga guida verticale (`editor/edge_column`), se attiva e visibile.
        let edge = editor.edge_column();
        if edge > 0 && !editor.word_wrap() {
            let edge_x = column_x(edge as u64);
            if edge_x >= text_x && edge_x < bounds.width {
                frame.fill_rectangle(
                    Point::new(edge_x, 0.0),
                    Size::new(1.0, bounds.height),
                    Color {
                        a: 0.5,
                        ..palette.gutter_text
                    },
                );
            }
        }
        let git_color = |kind: GitMarkKind| match kind {
            GitMarkKind::Added => palette.git_added,
            GitMarkKind::Modified => palette.git_modified,
            GitMarkKind::Deleted => palette.git_deleted,
        };
        let last_visual_row = |line: u64| {
            if !editor.word_wrap() {
                return line;
            }
            if line + 1 < editor.line_count() {
                editor.visual_row_for_line(line + 1).saturating_sub(1)
            } else {
                editor.visual_line_count().saturating_sub(1)
            }
        };
        // Le regioni piegabili servono solo se il margine è visibile.
        let fold_markers = if editor.show_fold_margin() {
            editor.fold_markers()
        } else {
            Vec::new()
        };
        // Marcatori ordinati per riga: ricerca binaria per riga visibile.
        let fold_state = |line: u64| {
            fold_markers
                .binary_search_by_key(&line, |(header, _)| *header as u64)
                .ok()
                .map(|index| fold_markers[index].1)
        };

        let pinned = editor.sticky_lines();
        if editor.word_wrap() && editor.wrap_width() > 0 {
            let top = editor.top_line();
            let total = editor.visual_line_count();
            let end = (top + rows as u64 + 1).min(total);
            let digits = editor.gutter_digits();
            #[cfg(feature = "highlight")]
            let highlighted = if end > top {
                let first_line = editor.top_logical_line();
                let last_line = editor.line_at_visual_row(end.saturating_sub(1)).0;
                editor.highlight_lines(first_line, last_line)
            } else {
                Vec::new()
            };
            let first_highlighted_line = editor.top_logical_line();
            let mut indent_guides = Vec::new();
            for visual in top..end {
                // Coperta da una riga fissata: il canvas disegna i testi
                // sopra i fondi, quindi non basta dipingerci sopra.
                if visual - top < pinned.len() as u64 {
                    continue;
                }
                let (line, row_in_line) = editor.line_at_visual_row(visual);
                let y = (visual - top) as f32 * row_h;
                // Colonne assolute -> x relative alla riga visuale:
                // la continuazione di una riga lungawrap inizia a
                // text_x, non alla sua colonna assoluta nella logica.
                let row_start = editor.visual_row_start(line, row_in_line);
                let dim = dim_range
                    .is_some_and(|(first, last)| line < first as u64 || line > last as u64);
                let row_column_x =
                    |column: u64| text_x + column.saturating_sub(row_start) as f32 * cell_w;
                if line == caret_line {
                    frame.fill_rectangle(
                        Point::new(gutter_w, y),
                        Size::new(bounds.width - gutter_w, row_h),
                        palette.current_line,
                    );
                }
                if row_in_line == 0 {
                    editor.indent_guides_into(line, &mut indent_guides);
                    for &column in &indent_guides {
                        frame.fill_rectangle(
                            Point::new(row_column_x(column), y),
                            Size::new(1.0, row_h),
                            palette.guide,
                        );
                    }
                }
                if row_in_line == 0 && gutter_w > 0.0 {
                    if editor.show_git_gutter()
                        && let Some(kind) = editor.git_marks().kind(line)
                    {
                        frame.fill_rectangle(
                            Point::new(2.0, y + 2.0),
                            Size::new(3.0, row_h - 4.0),
                            git_color(kind),
                        );
                    }
                    bookmark_glyph(frame, editor, line, y, row_h);
                    frame.fill_text(text(
                        format!("{:>digits$}", line + 1),
                        metrics.padding,
                        y,
                        palette.gutter_text,
                    ));
                    if let Some(folded) = fold_state(line) {
                        frame.fill_text(text(
                            if folded { "▸" } else { "▾" }.to_string(),
                            editor.fold_margin_left(),
                            y,
                            palette.gutter_text,
                        ));
                    }
                }
                for &(mark_start, mark_end, kind) in editor.marks() {
                    let mark = Selection {
                        anchor: ByteOffset(mark_start),
                        head: ByteOffset(mark_end),
                    };
                    if let Some((first, last)) =
                        editor.selection_columns_for_row_of(mark, line, row_in_line)
                    {
                        let x0 = row_column_x(first);
                        frame.fill_rectangle(
                            Point::new(x0, y),
                            Size::new(row_column_x(last) - x0, row_h),
                            mark_color(kind),
                        );
                    }
                }
                for selection in std::iter::once(editor.selection())
                    .chain(editor.extra_selections().iter().copied())
                {
                    if let Some((first, last)) =
                        editor.selection_columns_for_row_of(selection, line, row_in_line)
                    {
                        let x0 = row_column_x(first);
                        frame.fill_rectangle(
                            Point::new(x0, y),
                            Size::new(row_column_x(last) - x0, row_h),
                            palette.selection,
                        );
                    }
                }
                #[cfg(feature = "highlight")]
                let drawn = if let Some(spans) =
                    highlighted.get((line.saturating_sub(first_highlighted_line)) as usize)
                    && !spans.is_empty()
                {
                    let mut runs = editor
                        .styled_runs_for_row(line, row_in_line, left as usize, columns + 1, spans)
                        .into_iter()
                        .peekable();
                    while let Some(run) = runs.next() {
                        let x = row_column_x(run.column);
                        if let Some(background) = palette.syntax.background(run.class) {
                            let cells = runs.peek().map_or_else(
                                || crate::cells::text_width(&run.text) as u64,
                                |next| next.column.saturating_sub(run.column),
                            );
                            if cells > 0 {
                                frame.fill_rectangle(
                                    Point::new(x, y),
                                    Size::new(cells as f32 * cell_w, row_h),
                                    background,
                                );
                            }
                        }
                        let run_font = styled_font(
                            font,
                            palette.syntax.bold(run.class),
                            palette.syntax.italic(run.class),
                        );
                        frame.fill_text(text_with_font(
                            run.text,
                            x,
                            y,
                            if dim {
                                palette.dim_text
                            } else {
                                palette.syntax.color(run.class)
                            },
                            run_font,
                        ));
                    }
                    true
                } else {
                    false
                };
                #[cfg(not(feature = "highlight"))]
                let drawn = false;
                if !drawn {
                    for (column, content) in
                        editor.plain_runs_for_row(line, row_in_line, left as usize, columns + 1)
                    {
                        frame.fill_text(text(
                            content,
                            row_column_x(column),
                            y,
                            if dim { palette.dim_text } else { palette.text },
                        ));
                    }
                }
                if visual == last_visual_row(line) && (editor.show_eol() || editor.show_git_blame())
                {
                    let content_end = editor.line_content_columns(line);
                    let relative_end = content_end.saturating_sub(row_start);
                    if editor.show_eol() && relative_end < columns as u64 {
                        frame.fill_text(text(
                            "¶".to_string(),
                            row_column_x(content_end),
                            y,
                            palette.subtle,
                        ));
                    }
                    if editor.show_git_blame()
                        && let Some(author) = editor.blame_author(line)
                    {
                        frame.fill_text(text(
                            author.to_string(),
                            row_column_x(content_end + 2),
                            y,
                            palette.subtle,
                        ));
                    }
                }
                if visual == last_visual_row(line)
                    && let Some(hint) = editor.inlay_hint(line)
                {
                    let content_end = editor.line_content_columns(line);
                    let relative_end = content_end.saturating_sub(row_start);
                    if relative_end + 2 < columns as u64 {
                        frame.fill_text(text(
                            format!("  {hint}"),
                            row_column_x(content_end + 2),
                            y,
                            palette.subtle,
                        ));
                    }
                }
            }

            if state.focused && editor.keyboard_enabled() {
                for selection in std::iter::once(editor.selection())
                    .chain(editor.extra_selections().iter().copied())
                {
                    let (caret_line, column) = editor.cursor_position_of(selection.head);
                    let visual = editor.visual_row_of(selection.head);
                    if (top + pinned.len() as u64..end).contains(&visual) {
                        let within = visual - editor.visual_row_for_line(caret_line);
                        let row_start = editor.visual_row_start(caret_line, within);
                        let caret_x = text_x + column.saturating_sub(row_start) as f32 * cell_w;
                        frame.fill_rectangle(
                            Point::new(caret_x - 1.0, (visual - top) as f32 * row_h),
                            Size::new(2.0, row_h),
                            palette.cursor,
                        );
                    }
                }
            }
            paint_editor_overlays(editor, frame, bounds, text_x, row_h, cell_w);
            self.paint_sticky(frame, bounds, &pinned, columns);
            paint_scrollbars(editor, palette, frame, bounds);
            return;
        }

        let top = editor.top_line();
        let left = editor.left_column();
        let end = (top + rows as u64 + 1).min(editor.line_count());
        let digits = editor.gutter_digits();
        #[cfg(feature = "highlight")]
        let highlighted = if end > top {
            editor.highlight_lines(top, end - 1)
        } else {
            Vec::new()
        };

        let mut drawn_rows = 0usize;
        let mut indent_guides = Vec::new();
        for line in top..end {
            if editor.is_line_folded(line as usize) {
                continue;
            }
            let y = drawn_rows as f32 * row_h;
            drawn_rows += 1;
            if drawn_rows <= pinned.len() {
                continue;
            }
            let dim =
                dim_range.is_some_and(|(first, last)| line < first as u64 || line > last as u64);
            let text_color = if dim { palette.dim_text } else { palette.text };
            if line == caret_line {
                frame.fill_rectangle(
                    Point::new(gutter_w, y),
                    Size::new(bounds.width - gutter_w, row_h),
                    palette.current_line,
                );
            }
            editor.indent_guides_into(line, &mut indent_guides);
            for &column in &indent_guides {
                if column >= left {
                    frame.fill_rectangle(
                        Point::new(column_x(column), y),
                        Size::new(1.0, row_h),
                        palette.guide,
                    );
                }
            }
            for selection in
                std::iter::once(editor.selection()).chain(editor.extra_selections().iter().copied())
            {
                if let Some((first, last)) = editor.selection_columns_of(selection, line)
                    && last > left
                {
                    let x0 = column_x(first);
                    frame.fill_rectangle(
                        Point::new(x0, y),
                        Size::new(column_x(last) - x0, row_h),
                        palette.selection,
                    );
                }
            }
            if gutter_w > 0.0 {
                if editor.show_git_gutter()
                    && let Some(kind) = editor.git_marks().kind(line)
                {
                    frame.fill_rectangle(
                        Point::new(2.0, y + 2.0),
                        Size::new(3.0, row_h - 4.0),
                        git_color(kind),
                    );
                }
                bookmark_glyph(frame, editor, line, y, row_h);
                frame.fill_text(text(
                    format!("{:>digits$}", line + 1),
                    metrics.padding,
                    y,
                    palette.gutter_text,
                ));
                if let Some(folded) = fold_state(line) {
                    frame.fill_text(text(
                        if folded { "▸" } else { "▾" }.to_string(),
                        editor.fold_margin_left(),
                        y,
                        palette.gutter_text,
                    ));
                }
            }
            #[cfg(feature = "highlight")]
            let drawn = if let Some(spans) = highlighted.get((line - top) as usize)
                && !spans.is_empty()
            {
                let mut runs = editor
                    .styled_runs(line, left as usize, columns + 1, spans)
                    .into_iter()
                    .peekable();
                while let Some(run) = runs.next() {
                    let x = column_x(run.column);
                    if let Some(background) = palette.syntax.background(run.class) {
                        let cells = runs.peek().map_or_else(
                            || crate::cells::text_width(&run.text) as u64,
                            |next| next.column.saturating_sub(run.column),
                        );
                        if cells > 0 {
                            frame.fill_rectangle(
                                Point::new(x, y),
                                Size::new(cells as f32 * cell_w, row_h),
                                background,
                            );
                        }
                    }
                    let run_font = styled_font(
                        font,
                        palette.syntax.bold(run.class),
                        palette.syntax.italic(run.class),
                    );
                    frame.fill_text(text_with_font(
                        run.text,
                        x,
                        y,
                        if dim {
                            palette.dim_text
                        } else {
                            palette.syntax.color(run.class)
                        },
                        run_font,
                    ));
                }
                true
            } else {
                false
            };
            #[cfg(not(feature = "highlight"))]
            let drawn = false;
            if !drawn {
                for (column, content) in editor.plain_runs(line, left as usize, columns + 1) {
                    frame.fill_text(text(content, column_x(column), y, text_color));
                }
            }
            if editor.show_eol() || editor.show_git_blame() {
                let content_end = editor.line_content_columns(line);
                if editor.show_eol() && content_end >= left && content_end < left + columns as u64 {
                    frame.fill_text(text(
                        "¶".to_string(),
                        column_x(content_end),
                        y,
                        palette.subtle,
                    ));
                }
                if editor.show_git_blame()
                    && let Some(author) = editor.blame_author(line)
                {
                    frame.fill_text(text(
                        author.to_string(),
                        column_x(content_end + 2),
                        y,
                        palette.subtle,
                    ));
                }
            }
            let mut annotation_end = editor.line_content_columns(line);
            if let Some(hint) = editor.inlay_hint(line) {
                let shown = format!("  {hint}");
                if annotation_end + 2 < left + columns as u64 {
                    frame.fill_text(text(
                        shown.clone(),
                        column_x(annotation_end + 2),
                        y,
                        palette.subtle,
                    ));
                    annotation_end += 2 + crate::cells::text_width(&shown) as u64;
                }
            }
            if let Some((note, kind)) = editor.diagnostic_note(line)
                && annotation_end + 2 < left + columns as u64
            {
                let color = match kind {
                    crate::DiagKind::Error | crate::DiagKind::Spell => {
                        Color::from_rgb8(0xd9, 0x26, 0x26)
                    }
                    crate::DiagKind::Warning | crate::DiagKind::Grammar => {
                        Color::from_rgb8(0xb0, 0x70, 0x00)
                    }
                    crate::DiagKind::Info => Color::from_rgb8(0x2e, 0x86, 0xde),
                };
                frame.fill_text(text(
                    format!("  ▸ {note}"),
                    column_x(annotation_end + 2),
                    y,
                    color,
                ));
            }
        }

        if state.focused && editor.keyboard_enabled() {
            for selection in
                std::iter::once(editor.selection()).chain(editor.extra_selections().iter().copied())
            {
                let (line, column) = editor.cursor_position_of(selection.head);
                if (top..end).contains(&line)
                    && !editor.is_line_folded(line as usize)
                    && column >= left
                {
                    let cursor_y = (top..line)
                        .filter(|row| !editor.is_line_folded(*row as usize))
                        .count();
                    if cursor_y < pinned.len() {
                        continue;
                    }
                    let cursor_y = cursor_y as f32 * row_h;
                    frame.fill_rectangle(
                        Point::new(column_x(column) - 1.0, cursor_y),
                        Size::new(2.0, row_h),
                        palette.cursor,
                    );
                }
            }
        }

        paint_editor_overlays(editor, frame, bounds, text_x, row_h, cell_w);
        self.paint_sticky(frame, bounds, &pinned, columns);
        paint_scrollbars(editor, palette, frame, bounds);
    }

    /// Intestazioni fissate in cima, sul fondo del margine e con una linea
    /// che le separa dal testo.
    fn paint_sticky(&self, frame: &mut Frame, bounds: Rectangle, pinned: &[u64], columns: usize) {
        if pinned.is_empty() {
            return;
        }
        let editor = self.editor;
        let palette = &self.palette;
        let metrics = editor.metrics();
        let font = font_for_family(metrics.font_family.as_deref());
        let row_h = metrics.row_height;
        let text_x = editor.text_origin_x();
        let left = editor.left_column();
        let digits = editor.gutter_digits();
        let height = pinned.len() as f32 * row_h;
        frame.fill_rectangle(
            Point::ORIGIN,
            Size::new(bounds.width, height),
            palette.gutter_background,
        );
        frame.fill_rectangle(
            Point::new(0.0, height - 1.0),
            Size::new(bounds.width, 1.0),
            palette.guide,
        );
        for (row, &line) in pinned.iter().enumerate() {
            let y = row as f32 * row_h;
            let mut write = |content: String, x: f32, color: Color, font: Font| {
                frame.fill_text(Text {
                    content,
                    position: Point::new(x, y),
                    color,
                    size: Pixels(metrics.pixel_size()),
                    line_height: LineHeight::Absolute(Pixels(row_h)),
                    font,
                    shaping: Shaping::Advanced,
                    ..Text::default()
                });
            };
            if editor.show_line_numbers() {
                write(
                    format!("{:>digits$}", line + 1),
                    metrics.padding,
                    palette.gutter_text,
                    font,
                );
            }
            let column_x =
                |column: u64| text_x + column.saturating_sub(left) as f32 * metrics.char_width;
            #[cfg(feature = "highlight")]
            if let Some(spans) = editor.highlight_lines(line, line).first()
                && !spans.is_empty()
            {
                for run in editor.styled_runs(line, left as usize, columns, spans) {
                    write(
                        run.text,
                        column_x(run.column),
                        palette.syntax.color(run.class),
                        styled_font(
                            font,
                            palette.syntax.bold(run.class),
                            palette.syntax.italic(run.class),
                        ),
                    );
                }
                continue;
            }
            for (column, content) in editor.plain_runs(line, left as usize, columns) {
                write(content, column_x(column), palette.text, font);
            }
        }
    }

    /// Riga fissata sotto il puntatore.
    fn sticky_at(&self, position: Point) -> Option<u64> {
        let row = (position.y / self.editor.metrics().row_height).max(0.0) as usize;
        self.editor.sticky_lines().get(row).copied()
    }
}

fn palette_hash(palette: &Palette) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let color = |value: Color, hasher: &mut std::collections::hash_map::DefaultHasher| {
        for channel in [value.r, value.g, value.b, value.a] {
            channel.to_bits().hash(hasher);
        }
    };
    for value in [
        palette.background,
        palette.gutter_background,
        palette.gutter_text,
        palette.text,
        palette.selection,
        palette.cursor,
        palette.dim_text,
        palette.current_line,
        palette.guide,
        palette.git_added,
        palette.git_modified,
        palette.git_deleted,
        palette.subtle,
    ] {
        color(value, &mut hasher);
    }
    #[cfg(feature = "highlight")]
    {
        for value in palette.syntax.colors {
            color(value, &mut hasher);
        }
        for value in palette.syntax.backgrounds {
            match value {
                Some(value) => {
                    1u8.hash(&mut hasher);
                    color(value, &mut hasher);
                }
                None => 0u8.hash(&mut hasher),
            }
        }
        palette.syntax.bold.hash(&mut hasher);
        palette.syntax.italic.hash(&mut hasher);
    }
    hasher.finish()
}

impl canvas::Program<Message> for Program<'_> {
    type State = State;

    fn update(
        &self,
        state: &mut State,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let editor = self.editor;
        match event {
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(position) = cursor.position_in(bounds) else {
                    state.focused = false;
                    state.preedit = None;
                    return None;
                };
                state.focused = true;
                state.preedit = None;
                if position.x >= bounds.width - SCROLLBAR_W {
                    state.scroll_drag = Some(ScrollAxis::Vertical);
                    let row = vertical_target(editor, bounds, position.y);
                    return Some(canvas::Action::publish(Message::ScrollToRow(row)).and_capture());
                }
                if position.y >= bounds.height - SCROLLBAR_W {
                    state.scroll_drag = Some(ScrollAxis::Horizontal);
                    let column = horizontal_target(editor, bounds, position.x);
                    return Some(
                        canvas::Action::publish(Message::ScrollToColumn(column)).and_capture(),
                    );
                }
                // Clic su un'intestazione fissata: porta il cursore lì.
                if let Some(line) = self.sticky_at(position) {
                    state.last_click = None;
                    return Some(
                        canvas::Action::publish(Message::Click {
                            line,
                            column: 0,
                            extend: false,
                        })
                        .and_capture(),
                    );
                }
                // Clic nel margine di piegatura: piega/espande la regione.
                if editor.show_fold_margin()
                    && position.x >= editor.fold_margin_left()
                    && position.x < editor.gutter_width()
                {
                    let (line, _) = editor.cell_at(position.x, position.y);
                    if editor.is_fold_header(line as usize) {
                        return Some(
                            canvas::Action::publish(Message::ToggleFold { line }).and_capture(),
                        );
                    }
                }
                // Clic nel resto del gutter (numeri/margine sinistro):
                // attiva/disattiva il breakpoint alla riga.
                if position.x < editor.gutter_width()
                    && !(editor.show_fold_margin() && position.x >= editor.fold_margin_left())
                {
                    let (line, _) = editor.cell_at(position.x, position.y);
                    return Some(
                        canvas::Action::publish(Message::ToggleBreakpoint { line }).and_capture(),
                    );
                }
                state.dragging = true;
                state.rectangle = state.modifiers.alt();
                let (line, column) = editor.cell_at(position.x, position.y);
                if state.rectangle {
                    state.last_click = None;
                    return Some(
                        canvas::Action::publish(Message::RectStart {
                            line,
                            column,
                            extend: state.modifiers.shift(),
                        })
                        .and_capture(),
                    );
                }
                let now = Instant::now();
                let clicks = click_count(state.last_click, now, position);
                state.last_click = Some((now, position, clicks));
                // Clic dentro la selezione: forse un trascinamento del
                // testo; si decide al rilascio (fermo = cursore nel punto).
                if clicks < 2 && !state.modifiers.shift() && editor.is_in_selection(line, column) {
                    state.dragging = false;
                    state.text_drag = Some((position, false));
                    return Some(canvas::Action::request_redraw().and_capture());
                }
                match clicks {
                    2 => {
                        return Some(
                            canvas::Action::publish(Message::SelectWord { line, column })
                                .and_capture(),
                        );
                    }
                    3 => {
                        return Some(
                            canvas::Action::publish(Message::SelectSentence { line, column })
                                .and_capture(),
                        );
                    }
                    4 => {
                        return Some(
                            canvas::Action::publish(Message::SelectParagraph { line, column })
                                .and_capture(),
                        );
                    }
                    _ => {}
                }
                Some(
                    canvas::Action::publish(Message::Click {
                        line,
                        column,
                        extend: state.modifiers.shift(),
                    })
                    .and_capture(),
                )
            }
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Middle)) => {
                let position = cursor.position_in(bounds)?;
                // Il testo coperto dalle righe fissate non si può indicare.
                if self.sticky_at(position).is_some() {
                    return None;
                }
                state.focused = true;
                let (line, column) = editor.cell_at(position.x, position.y);
                Some(canvas::Action::publish(Message::MiddleClick { line, column }).and_capture())
            }
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                let position = cursor.position_in(bounds)?;
                // Il testo coperto dalle righe fissate non si può indicare.
                if self.sticky_at(position).is_some() {
                    return None;
                }
                Some(
                    canvas::Action::publish(Message::ContextMenu {
                        x: position.x,
                        y: position.y,
                    })
                    .and_capture(),
                )
            }
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let was_dragging = state.dragging;
                state.dragging = false;
                state.scroll_drag = None;
                if let Some((start, moved)) = state.text_drag.take() {
                    let point = cursor.position_in(bounds).unwrap_or(start);
                    let (line, column) = editor.cell_at(point.x, point.y);
                    return Some(canvas::Action::publish(if moved {
                        Message::DropText {
                            line,
                            column,
                            copy: state.modifiers.control(),
                        }
                    } else {
                        Message::Click {
                            line,
                            column,
                            extend: false,
                        }
                    }));
                }
                was_dragging.then(|| canvas::Action::publish(Message::MouseUp))
            }
            iced::Event::Mouse(mouse::Event::CursorMoved { position })
                if state.text_drag.is_some() =>
            {
                if let Some((start, moved)) = state.text_drag.as_mut() {
                    let local = Point::new(position.x - bounds.x, position.y - bounds.y);
                    if !*moved && local.distance(*start) > 4.0 {
                        *moved = true;
                    }
                }
                Some(canvas::Action::request_redraw())
            }
            iced::Event::Mouse(mouse::Event::CursorMoved { position })
                if state.scroll_drag.is_some() =>
            {
                let position = cursor.position_in(bounds)?;
                Some(canvas::Action::publish(match state.scroll_drag {
                    Some(ScrollAxis::Vertical) => {
                        Message::ScrollToRow(vertical_target(editor, bounds, position.y))
                    }
                    _ => Message::ScrollToColumn(horizontal_target(editor, bounds, position.x)),
                }))
            }
            iced::Event::Mouse(mouse::Event::CursorMoved { position }) if !state.dragging => {
                let cell = cursor
                    .position_in(bounds)
                    .map(|point| editor.cell_at(point.x, point.y));
                if cell == state.hover_cell {
                    return None;
                }
                state.hover_cell = cell;
                Some(canvas::Action::publish(match cell {
                    Some((line, column)) => Message::Hover { line, column },
                    None => Message::Hover {
                        line: u64::MAX,
                        column: 0,
                    },
                }))
            }
            iced::Event::Mouse(mouse::Event::CursorMoved { position }) if state.dragging => {
                let (line, column) = editor.cell_at(position.x - bounds.x, position.y - bounds.y);
                Some(canvas::Action::publish(if state.rectangle {
                    Message::RectDrag { line, column }
                } else {
                    Message::Drag { line, column }
                }))
            }
            iced::Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                cursor.position_in(bounds)?;
                // Ctrl+rotella: zoom del carattere invece dello scroll.
                if state.modifiers.control() && editor.keyboard_enabled() {
                    let steps = wheel_zoom_steps(delta);
                    if steps == 0 {
                        return None;
                    }
                    return Some(canvas::Action::publish(Message::Zoom(steps)).and_capture());
                }
                let row = editor.metrics().row_height;
                let lines = match delta {
                    ScrollDelta::Lines { y, .. } => -y * WHEEL_LINE_PX / row,
                    ScrollDelta::Pixels { y, .. } => -y / row,
                };
                Some(canvas::Action::publish(Message::Scroll { lines }).and_capture())
            }
            iced::Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                state.modifiers = *modifiers;
                None
            }
            // Con la tastiera dell'editor disattivata (menu, palette e
            // dialoghi aperti) il canvas non deve catturare i tasti: la
            // menubar li riceve da `keyboard::listen` solo se restano
            // `Ignored`. Senza questo controllo F10 apriva il menu ma le
            // frecce continuavano a muovere il cursore dell'editor.
            iced::Event::Keyboard(event)
                if captures_keyboard(state.focused, editor.keyboard_enabled()) =>
            {
                // Vim: Esc è consumato dal motore (torna a Normal);
                // senza Vim (o tastiera spenta dai dialoghi) resta
                // libero e sale alla shell, che chiude i dialoghi.
                if editor.vim_enabled()
                    && matches!(
                        event,
                        keyboard::Event::KeyPressed {
                            key: keyboard::Key::Named(Named::Escape),
                            ..
                        }
                    )
                {
                    return Some(
                        canvas::Action::publish(Message::Key(KeyInput::new(Key::Escape)))
                            .and_capture(),
                    );
                }
                // Tasto di una scorciatoia del profilo attivo: resta
                // `Ignored` e arriva a `keyboard::listen` dell'applicazione.
                if let keyboard::Event::KeyPressed {
                    key,
                    modified_key,
                    location,
                    modifiers,
                    ..
                } = event
                    && is_app_key(effective_key(key, modified_key, *location), *modifiers)
                {
                    return None;
                }
                if let Some(key) = rectangle_key(event) {
                    return Some(canvas::Action::publish(Message::RectKey(key)).and_capture());
                }
                let input = key_input(event)?;
                Some(canvas::Action::publish(Message::Key(input)).and_capture())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        state: &State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let editor = self.editor;
        let metrics = editor.metrics();
        let row_h = metrics.row_height;
        let cell_w = metrics.char_width;
        let text_x = editor.text_origin_x();
        let rows = ((bounds.height - SCROLLBAR_W) / row_h).floor() as usize;
        let columns = ((bounds.width - SCROLLBAR_W - text_x).max(0.0) / cell_w).floor() as usize;
        editor.set_viewport(rows, columns);
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        {
            use std::hash::Hash;
            editor.render_fingerprint().hash(&mut hasher);
            palette_hash(&self.palette).hash(&mut hasher);
            [
                bounds.x.to_bits(),
                bounds.y.to_bits(),
                bounds.width.to_bits(),
                bounds.height.to_bits(),
            ]
            .hash(&mut hasher);
            [state.focused, editor.keyboard_enabled()].hash(&mut hasher);
        }
        let key = {
            use std::hash::Hasher as _;
            hasher.finish()
        };
        if state.draw_key.get() != Some(key) {
            state.draw_cache.clear();
            state.draw_key.set(Some(key));
        }
        let bench = crate::bench::draw_begin();
        let geometry = state.draw_cache.draw(renderer, bounds.size(), |frame| {
            self.draw_body(frame, state, bounds, rows, columns);
        });
        crate::bench::draw_done(bench);
        vec![geometry]
    }

    fn mouse_interaction(
        &self,
        _state: &State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if _state.text_drag.is_some_and(|(_, moved)| moved) {
            mouse::Interaction::Grabbing
        } else if let Some(position) = cursor.position_in(bounds)
            && self.sticky_at(position).is_some()
        {
            mouse::Interaction::Pointer
        } else if cursor.is_over(bounds) {
            mouse::Interaction::Text
        } else {
            mouse::Interaction::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ByteOffset;
    use crate::editor::{Editor, KeyInput, Message, Selection};

    /// Bounds con origine non nulla: il rettangolo IME deve essere in
    /// coordinate finestra (bounds già assolute dal layout).
    fn bounds() -> Rectangle {
        Rectangle::new(Point::new(10.0, 20.0), Size::new(400.0, 200.0))
    }

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn caret_rect_senza_wrap_segue_riga_e_colonna() {
        let mut e = Editor::from_text("ab\ncd\n");
        let origin_x = e.text_origin_x();
        let rect = e.caret_rect(bounds());
        assert!(approx(rect.x, 10.0 + origin_x), "{rect:?}");
        assert!(approx(rect.y, 20.0), "{rect:?}");
        assert!(approx(rect.width, 1.0), "{rect:?}");
        assert!(approx(rect.height, e.metrics().row_height), "{rect:?}");

        // Riga 2, colonna 1 (offset 4 = 'd').
        e.set_selection(Selection::caret(ByteOffset(4)));
        let rect = e.caret_rect(bounds());
        assert!(
            approx(rect.x, 10.0 + origin_x + e.metrics().char_width),
            "{rect:?}"
        );
        assert!(approx(rect.y, 20.0 + e.metrics().row_height), "{rect:?}");
    }

    #[test]
    fn visible_byte_range_in_wrap_include_le_righe_visibili() {
        let mut e = Editor::from_text(&"parola ".repeat(50).repeat(100));
        e.set_viewport(20, 20);
        e.set_word_wrap(true);
        e.scroll_to_row(1000);
        let (line, _) = e.line_at_visual_row(e.top_line());
        let offset = e.offset_for(line, 0).0;
        let (from, to) = visible_byte_range(&e, 20);
        assert!(
            offset >= from && offset < to,
            "riga visibile {line} fuori range {from}..{to} (offset {offset})"
        );
    }

    #[test]
    fn caret_rect_in_wrap_usa_la_riga_visuale_e_lo_start_di_riga() {
        let mut e = Editor::from_text("abcdefgh\n");
        e.set_viewport(10, 4);
        e.set_word_wrap(true);
        // Offset 6: seconda riga visuale (start 4), colonna relativa 2.
        e.set_selection(Selection::caret(ByteOffset(6)));
        let rect = e.caret_rect(Rectangle {
            x: 0.0,
            y: 0.0,
            width: 400.0,
            height: 200.0,
        });
        assert!(
            approx(rect.x, e.text_origin_x() + 2.0 * e.metrics().char_width),
            "{rect:?}"
        );
        assert!(approx(rect.y, e.metrics().row_height), "{rect:?}");
    }

    #[test]
    fn caret_rect_salta_le_righe_piegate() {
        let mut e = Editor::from_text("a\n  b\n  c\nd\n");
        e.fold_all();
        assert!(e.is_line_folded(1) && e.is_line_folded(2));
        // Caret sulla riga logica 3 ("d", offset 10): è la seconda
        // riga disegnata (le righe 1-2 sono piegate).
        e.set_selection(Selection::caret(ByteOffset(10)));
        let rect = e.caret_rect(Rectangle {
            x: 0.0,
            y: 0.0,
            width: 400.0,
            height: 200.0,
        });
        assert!(approx(rect.y, e.metrics().row_height), "{rect:?}");
    }

    #[test]
    fn caret_rect_clampa_dentro_i_bounds_con_scroll_orizzontale() {
        let mut e = Editor::from_text(&"x".repeat(300));
        e.set_viewport(10, 80);
        e.handle(Message::Key(KeyInput::new(Key::End)));
        assert!(e.left_column() > 0);
        let rect = e.caret_rect(Rectangle {
            x: 0.0,
            y: 0.0,
            width: 400.0,
            height: 200.0,
        });
        assert!(
            rect.x >= 0.0 && rect.x <= 400.0 - e.metrics().char_width,
            "{rect:?}"
        );
        assert!(approx(rect.x, 400.0 - e.metrics().char_width), "{rect:?}");
    }

    #[test]
    fn ime_for_gate_su_focus_e_tastiera() {
        let mut e = Editor::from_text("ab\n");
        let state = State::default();
        assert!(matches!(
            ime_for(&e, &state, bounds()),
            input_method::InputMethod::Enabled {
                purpose: input_method::Purpose::Normal,
                preedit: None,
                ..
            }
        ));

        e.set_keyboard_enabled(false);
        assert_eq!(
            ime_for(&e, &state, bounds()),
            input_method::InputMethod::Disabled
        );
        e.set_keyboard_enabled(true);

        let unfocused = State {
            focused: false,
            ..State::default()
        };
        assert_eq!(
            ime_for(&e, &unfocused, bounds()),
            input_method::InputMethod::Disabled
        );

        let window_blurred = State {
            window_focused: false,
            ..State::default()
        };
        assert_eq!(
            ime_for(&e, &window_blurred, bounds()),
            input_method::InputMethod::Disabled
        );

        // Sola lettura: niente finestra candidati per un commit scartato.
        e.set_read_only(true);
        assert_eq!(
            ime_for(&e, &state, bounds()),
            input_method::InputMethod::Disabled
        );
    }

    #[test]
    fn ime_for_passa_il_preedit_e_il_rettangolo_del_caret() {
        let e = Editor::from_text("ab\n");
        let state = State {
            preedit: Some(input_method::Preedit {
                content: "ni".to_string(),
                selection: Some(0..2),
                text_size: Some(Pixels(14.0)),
            }),
            ..State::default()
        };
        match ime_for(&e, &state, bounds()) {
            input_method::InputMethod::Enabled {
                cursor,
                purpose,
                preedit,
            } => {
                assert_eq!(cursor, e.caret_rect(bounds()));
                assert_eq!(purpose, input_method::Purpose::Normal);
                let preedit = preedit.expect("preedit presente");
                assert_eq!(preedit.content, "ni");
                assert_eq!(preedit.selection, Some(0..2));
                assert_eq!(preedit.text_size, Some(Pixels(14.0)));
            }
            other => panic!("atteso Enabled, ottenuto {other:?}"),
        }
    }

    #[test]
    fn apply_ime_preedit_open_close_e_commit() {
        let mut e = Editor::from_text("ab");
        e.set_selection(Selection::caret(ByteOffset(2)));
        let mut state = State::default();

        assert_eq!(
            apply_ime(&mut state, true, &input_method::Event::Opened, 14.0),
            None
        );
        assert_eq!(state.preedit.as_ref().map(|p| p.content.as_str()), Some(""));

        assert_eq!(
            apply_ime(
                &mut state,
                true,
                &input_method::Event::Preedit("ni".to_string(), Some(0..2)),
                14.0,
            ),
            None
        );
        let preedit = state.preedit.as_ref().expect("preedit impostato");
        assert_eq!(preedit.content, "ni");
        assert_eq!(preedit.selection, Some(0..2));
        assert_eq!(preedit.text_size, Some(Pixels(14.0)));

        let message = apply_ime(
            &mut state,
            true,
            &input_method::Event::Commit("日本".to_string()),
            14.0,
        );
        assert_eq!(message, Some(Message::Key(KeyInput::text("日本"))));
        assert!(state.preedit.is_none());
        // Il commit entra dal percorso tastiera esistente: una sola
        // transazione, caret dopo l'ultimo carattere.
        assert!(e.handle(message.unwrap()));
        assert_eq!(e.text(), "ab日本");
        assert_eq!(e.cursor(), ByteOffset(2 + "日本".len() as u64));

        // Commit vuoto: niente messaggio.
        state.preedit = Some(input_method::Preedit::new());
        assert_eq!(
            apply_ime(
                &mut state,
                true,
                &input_method::Event::Commit(String::new()),
                14.0
            ),
            None
        );
        assert!(state.preedit.is_none());

        // Closed azzera il preedit.
        state.preedit = Some(input_method::Preedit::new());
        assert_eq!(
            apply_ime(&mut state, true, &input_method::Event::Closed, 14.0),
            None
        );
        assert!(state.preedit.is_none());
    }

    #[test]
    fn apply_ime_ignorato_se_non_a_fuoco_o_tastiera_spenta() {
        let mut state = State {
            preedit: Some(input_method::Preedit {
                content: "ni".to_string(),
                selection: None,
                text_size: None,
            }),
            ..State::default()
        };
        // Tastiera spenta (dialogo aperto): un Commit destinato al
        // campo del dialogo non deve raggiungere il documento.
        assert_eq!(
            apply_ime(
                &mut state,
                false,
                &input_method::Event::Commit("x".to_string()),
                14.0,
            ),
            None
        );
        assert!(state.preedit.is_some(), "stato invariato se il gate blocca");

        state.focused = false;
        assert_eq!(
            apply_ime(
                &mut state,
                true,
                &input_method::Event::Commit("x".to_string()),
                14.0,
            ),
            None
        );

        state.focused = true;
        state.window_focused = false;
        assert_eq!(
            apply_ime(
                &mut state,
                true,
                &input_method::Event::Preedit("x".to_string(), None),
                14.0,
            ),
            None
        );
    }

    #[test]
    fn wheel_zoom_steps_segno_dalla_rotella() {
        use iced::mouse::ScrollDelta;
        assert_eq!(wheel_zoom_steps(&ScrollDelta::Lines { x: 0.0, y: 1.0 }), 1);
        assert_eq!(
            wheel_zoom_steps(&ScrollDelta::Lines { x: 0.0, y: -2.0 }),
            -1
        );
        assert_eq!(
            wheel_zoom_steps(&ScrollDelta::Pixels { x: 0.0, y: 120.0 }),
            1
        );
        assert_eq!(wheel_zoom_steps(&ScrollDelta::Pixels { x: 0.0, y: 0.0 }), 0);
    }

    #[test]
    fn apply_ime_commit_in_read_only_non_modifica() {
        let mut e = Editor::from_text("ab");
        e.set_read_only(true);
        let mut state = State::default();
        let message = apply_ime(
            &mut state,
            true,
            &input_method::Event::Commit("x".to_string()),
            14.0,
        )
        .expect("il wrapper pubblica comunque il messaggio");
        assert!(!e.handle(message), "read_only: handle deve scartare");
        assert_eq!(e.text(), "ab");
    }

    #[test]
    fn doppio_click_entro_tempo_e_distanza() {
        let now = Instant::now();
        let pos = Point::new(10.0, 10.0);
        // Primo click: conteggio 1; entro 450 ms e 8 px: sale a 2, 3, 4 (tetto).
        assert_eq!(click_count(None, now, pos), 1);
        assert_eq!(
            click_count(
                Some((now, pos, 1)),
                now + Duration::from_millis(450),
                Point::new(17.0, 10.0)
            ),
            2
        );
        assert_eq!(
            click_count(Some((now, pos, 2)), now, Point::new(13.0, 14.0)),
            3
        );
        assert_eq!(click_count(Some((now, pos, 4)), now, pos), 4);
        // Troppo tardi, troppo lontano (8 px non sono `< 8`): riparte da 1.
        assert_eq!(
            click_count(Some((now, pos, 3)), now + Duration::from_millis(451), pos),
            1
        );
        assert_eq!(
            click_count(Some((now, pos, 2)), now, Point::new(18.0, 10.0)),
            1
        );
    }

    #[cfg(feature = "highlight")]
    #[test]
    fn syntax_palette_default_senza_sfondo_ne_stili() {
        use crate::highlight::HighlightClass;
        for palette in [SyntaxPalette::dark(), SyntaxPalette::light()] {
            for class in [
                HighlightClass::Default,
                HighlightClass::Keyword,
                HighlightClass::Bold,
                HighlightClass::Bracket5,
            ] {
                assert_eq!(palette.background(class), None, "{class:?}");
                assert!(!palette.bold(class), "{class:?}");
                assert!(!palette.italic(class), "{class:?}");
            }
        }
    }

    #[cfg(feature = "highlight")]
    #[test]
    fn syntax_palette_sfondo_e_stili_round_trip() {
        use crate::highlight::HighlightClass;
        let mut palette = SyntaxPalette::dark();
        let background = Color::from_rgb8(0x11, 0x22, 0x33);
        palette.set_background(HighlightClass::Comment, Some(background));
        palette.set_style(HighlightClass::Comment, true, true);
        palette.set_style(HighlightClass::Keyword, true, false);
        assert_eq!(
            palette.background(HighlightClass::Comment),
            Some(background)
        );
        assert!(palette.bold(HighlightClass::Comment));
        assert!(palette.italic(HighlightClass::Comment));
        assert!(palette.bold(HighlightClass::Keyword));
        assert!(!palette.italic(HighlightClass::Keyword));
        assert_eq!(palette.background(HighlightClass::Keyword), None);
        // Si può azzerare di nuovo.
        palette.set_background(HighlightClass::Comment, None);
        palette.set_style(HighlightClass::Comment, false, false);
        assert_eq!(palette.background(HighlightClass::Comment), None);
        assert!(!palette.bold(HighlightClass::Comment));
        assert!(!palette.italic(HighlightClass::Comment));
    }

    #[test]
    fn default_font_is_the_first_installed_upstream_monospace() {
        let installed = |names: &[&str]| -> std::collections::HashSet<String> {
            names.iter().map(|name| name.to_lowercase()).collect()
        };
        assert_eq!(
            pick_monospace(&installed(&["liberation mono", "dejavu sans mono"])),
            Some("DejaVu Sans Mono")
        );
        assert_eq!(
            pick_monospace(&installed(&["Hack", "JetBrains Mono"])),
            Some("JetBrains Mono")
        );
        assert_eq!(pick_monospace(&installed(&["Noto Sans"])), None);
        // Senza preferenza e senza monospace noti resta il generico.
        assert!(matches!(
            font_for_family(Some("Iosevka")).family,
            iced::font::Family::Name("Iosevka")
        ));
    }

    #[cfg(feature = "highlight")]
    #[test]
    fn styled_font_applica_peso_e_stile_solo_se_richiesti() {
        let base = Font::MONOSPACE;
        assert_eq!(styled_font(base, false, false), base);
        let bold = styled_font(base, true, false);
        assert_eq!(bold.weight, iced::font::Weight::Bold);
        assert_eq!(bold.style, base.style);
        assert_eq!(bold.family, base.family);
        let italic = styled_font(base, false, true);
        assert_eq!(italic.weight, base.weight);
        assert_eq!(italic.style, iced::font::Style::Italic);
        let both = styled_font(base, true, true);
        assert_eq!(both.weight, iced::font::Weight::Bold);
        assert_eq!(both.style, iced::font::Style::Italic);
    }

    use super::captures_keyboard;

    #[test]
    fn numpad_types_digits_with_num_lock_and_moves_without() {
        use keyboard::key::{Code, Physical};
        let press = |named, code, typed: Option<&str>| {
            let key = keyboard::Key::Named(named);
            keyboard::Event::KeyPressed {
                modified_key: typed.map_or(key.clone(), |t| keyboard::Key::Character(t.into())),
                key,
                physical_key: Physical::Code(code),
                location: keyboard::Location::Numpad,
                modifiers: keyboard::Modifiers::empty(),
                text: typed.map(Into::into),
                repeat: false,
            }
        };
        for (named, code, typed, moves) in [
            (Named::Insert, Code::Numpad0, "0", Key::Insert),
            (Named::End, Code::Numpad1, "1", Key::End),
            (Named::ArrowDown, Code::Numpad2, "2", Key::Down),
            (Named::PageDown, Code::Numpad3, "3", Key::PageDown),
            (Named::ArrowLeft, Code::Numpad4, "4", Key::Left),
            (Named::ArrowRight, Code::Numpad6, "6", Key::Right),
            (Named::Home, Code::Numpad7, "7", Key::Home),
            (Named::ArrowUp, Code::Numpad8, "8", Key::Up),
            (Named::PageUp, Code::Numpad9, "9", Key::PageUp),
            (Named::Delete, Code::NumpadDecimal, ".", Key::Delete),
        ] {
            let on = key_input(&press(named, code, Some(typed))).expect("cifra");
            assert_eq!(on.key, Key::Text(typed.into()));
            let off = key_input(&press(named, code, None)).expect("movimento");
            assert_eq!(off.key, moves);
        }
    }

    #[test]
    fn keyboard_is_not_captured_while_a_menu_has_it() {
        assert!(captures_keyboard(true, true));
        assert!(!captures_keyboard(true, false));
        assert!(!captures_keyboard(false, true));
    }
}
