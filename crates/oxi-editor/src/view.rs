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

use iced::keyboard::{self, key::Named};
use iced::mouse::{self, ScrollDelta};
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Text};
use iced::widget::text::{LineHeight, Shaping};
use iced::{Color, Element, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Task, Theme};

/// Font per la famiglia richiesta (`editor/font_family`); `None`
/// resta il monospace di sistema. `Family::Name` vuole `&'static str`:
/// i nomi sono pochi e vengono leakati una sola volta in cache.
/// Colori dei 5 marchi upstream (sfondo semitrasparente).
fn mark_color_paint(color: u8) -> Color {
    let (r, g, b) = match color {
        1 => (0xff, 0x63, 0x47),
        2 => (0x3c, 0xb3, 0x71),
        3 => (0x1e, 0x90, 0xff),
        4 => (0xff, 0xa5, 0x00),
        _ => (0xda, 0x70, 0xd6),
    };
    Color::from_rgba8(r, g, b, 0.43)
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
    if editor.diagnostics().is_empty() && editor.match_highlights().is_empty() {
        return;
    }
    let rows = (bounds.height / row_h).floor() as u64;
    let left = editor.left_column();
    let wrap = editor.word_wrap();
    let row_index = |offset: u64| -> Option<(f32, u64, u64)> {
        let (line, col) = editor.cursor_position_of(ByteOffset(offset));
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
    let x_of = |col: u64| text_x + (col.saturating_sub(left) as f32) * cell_w;
    // Evidenziazione coppia corrispondente (dietro/sopra il glifo).
    for &(start, stop) in editor.match_highlights() {
        let Some((y, _, col1)) = row_index(start) else {
            continue;
        };
        let (_, col2) = editor.cursor_position_of(ByteOffset(stop));
        let x1 = x_of(col1);
        let x2 = if cursor_line_of(editor, stop) == cursor_line_of(editor, start) {
            x_of(col2)
        } else {
            bounds.width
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
        let color = match diag.kind {
            crate::DiagKind::Error => Color::from_rgb(0.9, 0.25, 0.25),
            crate::DiagKind::Warning => Color::from_rgb(0.95, 0.65, 0.15),
            crate::DiagKind::Info => Color::from_rgb(0.3, 0.6, 0.95),
        };
        let mut x = x1;
        let mut phase = 0usize;
        while x < x2 {
            frame.fill_rectangle(
                Point::new(x, y + row_h - 2.5 + (phase % 2) as f32),
                Size::new(2.0, 1.0),
                color,
            );
            x += 4.0;
            phase += 1;
            if phase > 4096 {
                break;
            }
        }
    }
}

fn cursor_line_of(editor: &Editor, offset: u64) -> u64 {
    editor.cursor_position_of(ByteOffset(offset)).0
}

fn font_for_family(family: Option<&str>) -> Font {
    let Some(name) = family.filter(|name| !name.trim().is_empty()) else {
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

use crate::ByteOffset;
use crate::editor::{Editor, GitMarkKind, Key, KeyInput, Message, Selection};
#[cfg(feature = "highlight")]
use crate::highlight::HighlightClass;

/// Pixel per unità di `ScrollDelta::Lines`, come lo `scrollable` di iced.
const WHEEL_LINE_PX: f32 = 60.0;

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
        Self { colors }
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
        Self { colors }
    }

    pub fn color(&self, class: HighlightClass) -> Color {
        self.colors[class.index()]
    }

    pub fn set(&mut self, class: HighlightClass, color: Color) {
        self.colors[class.index()] = color;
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
        Canvas::new(Program {
            editor: self,
            palette,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    /// Gestisce un messaggio del componente.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        self.handle(message);
        Task::none()
    }
}

/// Traduce un evento tastiera iced in [`KeyInput`]; `None` se l'editor non
/// lo usa. Pubblica perché un guscio possa inoltrare i tasti da sé.
pub fn key_input(event: &keyboard::Event) -> Option<KeyInput> {
    let keyboard::Event::KeyPressed {
        key,
        modifiers,
        text,
        ..
    } = event
    else {
        return None;
    };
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
                "z" | "y" | "a" => Some(named(Key::Text(c.to_string()))),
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

struct Program<'a> {
    editor: &'a Editor,
    palette: Palette,
}

/// Stato del canvas tra un evento e l'altro.
#[derive(Debug)]
struct State {
    focused: bool,
    dragging: bool,
    modifiers: keyboard::Modifiers,
}

impl Default for State {
    fn default() -> Self {
        // A fuoco all'avvio: l'editor è il widget principale della finestra.
        Self {
            focused: true,
            dragging: false,
            modifiers: keyboard::Modifiers::default(),
        }
    }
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
                    return None;
                };
                state.focused = true;
                // Clic sul margine di piegatura: piega/espande la regione.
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
                state.dragging = true;
                let (line, column) = editor.cell_at(position.x, position.y);
                Some(
                    canvas::Action::publish(Message::Click {
                        line,
                        column,
                        extend: state.modifiers.shift(),
                    })
                    .and_capture(),
                )
            }
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                let position = cursor.position_in(bounds)?;
                Some(
                    canvas::Action::publish(Message::ContextMenu {
                        x: position.x,
                        y: position.y,
                    })
                    .and_capture(),
                )
            }
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.dragging = false;
                None
            }
            iced::Event::Mouse(mouse::Event::CursorMoved { position }) if state.dragging => {
                let (line, column) = editor.cell_at(position.x - bounds.x, position.y - bounds.y);
                Some(canvas::Action::publish(Message::Drag { line, column }))
            }
            iced::Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                cursor.position_in(bounds)?;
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
            iced::Event::Keyboard(event) if state.focused && editor.keyboard_enabled() => {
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
        let bench = crate::bench::draw_begin();
        let editor = self.editor;
        let palette = &self.palette;
        let metrics = editor.metrics().clone();
        let font = font_for_family(metrics.font_family.as_deref());
        let row_h = metrics.row_height;
        let cell_w = metrics.char_width;
        let gutter_w = editor.gutter_width();
        let text_x = editor.text_origin_x();
        let dim_range = editor.paragraph_focus().then(|| editor.cursor_paragraph());

        let rows = (bounds.height / row_h).floor() as usize;
        let columns = ((bounds.width - text_x).max(0.0) / cell_w).floor() as usize;
        editor.set_viewport(rows, columns);

        let mut frame = Frame::new(renderer, bounds.size());
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), palette.background);
        if gutter_w > 0.0 {
            frame.fill_rectangle(
                Point::ORIGIN,
                Size::new(gutter_w, bounds.height),
                palette.gutter_background,
            );
        }

        let left = editor.left_column();
        let text = |content: String, x: f32, y: f32, color: Color| Text {
            content,
            position: Point::new(x, y),
            color,
            size: Pixels(metrics.font_size),
            line_height: LineHeight::Absolute(Pixels(row_h)),
            font,
            shaping: Shaping::Advanced,
            ..Text::default()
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
        let fold_state = |line: u64| {
            fold_markers
                .iter()
                .find(|(header, _)| *header as u64 == line)
                .map(|(_, folded)| *folded)
        };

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
            for visual in top..end {
                let (line, row_in_line) = editor.line_at_visual_row(visual);
                let y = (visual - top) as f32 * row_h;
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
                for &(mark_start, mark_end, mark_color) in editor.marks() {
                    let mark = Selection {
                        anchor: ByteOffset(mark_start),
                        head: ByteOffset(mark_end),
                    };
                    if let Some((first, last)) =
                        editor.selection_columns_for_row_of(mark, line, row_in_line)
                    {
                        let x0 = column_x(first);
                        frame.fill_rectangle(
                            Point::new(x0, y),
                            Size::new(column_x(last) - x0, row_h),
                            mark_color_paint(mark_color),
                        );
                    }
                }
                for selection in std::iter::once(editor.selection())
                    .chain(editor.extra_selections().iter().copied())
                {
                    if let Some((first, last)) =
                        editor.selection_columns_for_row_of(selection, line, row_in_line)
                    {
                        let x0 = column_x(first);
                        frame.fill_rectangle(
                            Point::new(x0, y),
                            Size::new(column_x(last) - x0, row_h),
                            palette.selection,
                        );
                    }
                }
                let start_column = left.max(editor.visual_row_start(line, row_in_line));
                #[cfg(feature = "highlight")]
                let drawn = if let Some(spans) =
                    highlighted.get((line.saturating_sub(first_highlighted_line)) as usize)
                    && !spans.is_empty()
                {
                    for run in editor.styled_runs_for_row(
                        line,
                        row_in_line,
                        left as usize,
                        columns + 1,
                        spans,
                    ) {
                        frame.fill_text(text(
                            run.text,
                            column_x(run.column),
                            y,
                            palette.syntax.color(run.class),
                        ));
                    }
                    true
                } else {
                    false
                };
                #[cfg(not(feature = "highlight"))]
                let drawn = false;
                if !drawn {
                    let content = editor.visible_segment_for_row(
                        line,
                        row_in_line,
                        left as usize,
                        columns + 1,
                    );
                    if !content.is_empty() {
                        frame.fill_text(text(content, column_x(start_column), y, palette.text));
                    }
                }
                if visual == last_visual_row(line) {
                    let content_end = editor.line_content_columns(line);
                    if editor.show_eol()
                        && content_end >= left
                        && content_end < left + columns as u64
                    {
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
            }

            if state.focused {
                for selection in editor.all_selections() {
                    let (_, column) = editor.cursor_position_of(selection.head);
                    let visual = editor.visual_row_of(selection.head);
                    if (top..end).contains(&visual) && column >= left {
                        frame.fill_rectangle(
                            Point::new(column_x(column) - 1.0, (visual - top) as f32 * row_h),
                            Size::new(2.0, row_h),
                            palette.cursor,
                        );
                    }
                }
            }
            paint_editor_overlays(editor, &mut frame, bounds, text_x, row_h, cell_w);
            crate::bench::draw_done(bench);
            return vec![frame.into_geometry()];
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
        for line in top..end {
            if editor.is_line_folded(line as usize) {
                continue;
            }
            let y = drawn_rows as f32 * row_h;
            drawn_rows += 1;
            let dim =
                dim_range.is_some_and(|(first, last)| line < first as u64 || line > last as u64);
            let text_color = if dim { palette.dim_text } else { palette.text };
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
                for run in editor.styled_runs(line, left as usize, columns + 1, spans) {
                    frame.fill_text(text(
                        run.text,
                        column_x(run.column),
                        y,
                        if dim {
                            palette.dim_text
                        } else {
                            palette.syntax.color(run.class)
                        },
                    ));
                }
                true
            } else {
                false
            };
            #[cfg(not(feature = "highlight"))]
            let drawn = false;
            if !drawn {
                frame.fill_text(text(
                    editor.visible_segment(line, left as usize, columns + 1),
                    text_x,
                    y,
                    text_color,
                ));
            }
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

        if state.focused {
            for selection in editor.all_selections() {
                let (line, column) = editor.cursor_position_of(selection.head);
                if (top..end).contains(&line)
                    && !editor.is_line_folded(line as usize)
                    && column >= left
                {
                    let cursor_y = (top..line)
                        .filter(|row| !editor.is_line_folded(*row as usize))
                        .count() as f32
                        * row_h;
                    frame.fill_rectangle(
                        Point::new(column_x(column) - 1.0, cursor_y),
                        Size::new(2.0, row_h),
                        palette.cursor,
                    );
                }
            }
        }

        paint_editor_overlays(editor, &mut frame, bounds, text_x, row_h, cell_w);
        crate::bench::draw_done(bench);
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _state: &State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if cursor.is_over(bounds) {
            mouse::Interaction::Text
        } else {
            mouse::Interaction::default()
        }
    }
}
