//! Componente iced 0.14: [`EditorView`].
//!
//! Struttura del widget (dentro uno `scrollable` verticale):
//!
//! ```text
//! scrollable
//! └─ column
//!    ├─ Space (spacer superiore)
//!    ├─ righe visibili: [gutter numeri | testo]  (2 `text` multilinea)
//!    └─ Space (spacer inferiore)
//! ```
//!
//! L'altezza totale è sempre [`Geometry::content_height`]: la barra è
//! proporzionale al file, ma vengono costruite solo le righe visibili.

use std::cell::Cell;
use std::io;
use std::path::Path;

use iced::mouse::ScrollDelta;
use iced::widget::scrollable::{AbsoluteOffset, Viewport};
use iced::widget::text::{LineHeight, Wrapping};
use iced::widget::{
    Id, Space, column, container, mouse_area, operation, responsive, row, scrollable, text,
};
use iced::{Background, Color, Element, Font, Length, Padding, Pixels, Size, Task};

use crate::geometry::Geometry;
use crate::index::{TextFile, display_line};

/// Messaggi del componente. L'applicazione li inoltra a [`EditorView::update`].
#[derive(Debug, Clone, Copy)]
pub enum Message {
    /// Lo `scrollable` si è mosso (rotella in modalità esatta, barra, resize).
    Scrolled(Viewport),
    /// Rotella intercettata in modalità scalata.
    Wheel(ScrollDelta),
}

/// Aspetto e limiti di resa.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewStyle {
    pub font_size: f32,
    /// Altezza fissa di una riga, in pixel.
    pub row_height: f32,
    /// Colonne per tab (2.3.0: `editor/tab_width`, default 4).
    pub tab_width: usize,
    /// Byte massimi mostrati per riga (righe enormi vengono troncate).
    pub max_line_bytes: usize,
    /// Pixel per unità di `ScrollDelta::Lines`: 60 come lo `scrollable` di
    /// iced, così la rotella si comporta uguale nelle due modalità.
    pub wheel_line_px: f32,
    pub background: Color,
    pub gutter_background: Color,
    pub gutter_text: Color,
    pub text: Color,
}

impl Default for ViewStyle {
    fn default() -> Self {
        Self {
            font_size: 14.0,
            row_height: 18.0,
            tab_width: 4,
            max_line_bytes: 4096,
            wheel_line_px: 60.0,
            background: Color::from_rgb(0.12, 0.14, 0.18),
            gutter_background: Color::from_rgb(0.10, 0.12, 0.15),
            gutter_text: Color::from_rgb(0.45, 0.50, 0.58),
            text: Color::from_rgb(0.86, 0.88, 0.92),
        }
    }
}

/// Vista in sola lettura di un file di testo arbitrariamente grande.
///
/// ```no_run
/// use oxi_editor_view::{EditorView, Message};
///
/// struct App { editor: EditorView }
///
/// fn update(app: &mut App, msg: Message) -> iced::Task<Message> {
///     app.editor.update(msg)
/// }
///
/// fn view(app: &App) -> iced::Element<'_, Message> {
///     app.editor.view()
/// }
///
/// let editor = EditorView::open("grande.log").unwrap();
/// ```
pub struct EditorView {
    file: TextFile,
    style: ViewStyle,
    geometry: Geometry,
    id: Id,
    /// Prima riga visibile: la verità in modalità scalata.
    top_line: u64,
    /// Ultimo offset verticale noto dello `scrollable`.
    offset: f32,
    /// Scarto di rotella in pixel non ancora diventato righe.
    wheel_rest: f32,
    /// Altezza del viewport, aggiornata durante il layout (`responsive`).
    viewport: Cell<f32>,
}

impl std::fmt::Debug for EditorView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EditorView")
            .field("file", &self.file)
            .field("top_line", &self.top_line)
            .field("offset", &self.offset)
            .field("scaled", &self.geometry.is_scaled())
            .finish()
    }
}

impl EditorView {
    /// Apre `path` (mmap + indice) con lo stile di default.
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        Ok(Self::new(TextFile::open(path)?, ViewStyle::default()))
    }

    /// Vista su un [`TextFile`] già aperto.
    pub fn new(file: TextFile, style: ViewStyle) -> Self {
        let geometry = Geometry::new(file.line_count(), style.row_height);
        Self {
            file,
            style,
            geometry,
            id: Id::unique(),
            top_line: 0,
            offset: 0.0,
            wheel_rest: 0.0,
            viewport: Cell::new(600.0),
        }
    }

    pub fn file(&self) -> &TextFile {
        &self.file
    }

    pub fn style(&self) -> &ViewStyle {
        &self.style
    }

    pub fn geometry(&self) -> &Geometry {
        &self.geometry
    }

    /// Prima riga visibile (0-based).
    pub fn top_line(&self) -> u64 {
        self.top_line
    }

    /// Righe interamente o parzialmente visibili, `[prima, ultima)`.
    pub fn visible_lines(&self) -> std::ops::Range<u64> {
        let rows = (self.viewport.get() / self.style.row_height).ceil() as u64 + 1;
        self.top_line..(self.top_line + rows).min(self.file.line_count())
    }

    /// Gestisce un messaggio del componente.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Scrolled(viewport) => {
                let height = viewport.bounds().height;
                self.viewport.set(height);
                let offset = viewport.absolute_offset().y;
                self.offset = offset;
                if self.geometry.is_scaled() {
                    // Se l'offset è quello che la riga corrente produce, la
                    // riga (esatta, `u64`) resta la verità: l'`f32` non basta.
                    let expected = self.geometry.offset_for_line(self.top_line, height);
                    if (offset - expected).abs() > 0.75 {
                        self.top_line = self.geometry.line_for_offset(offset, height).0;
                    }
                } else {
                    self.top_line = self.geometry.line_for_offset(offset, height).0;
                }
                Task::none()
            }
            Message::Wheel(delta) => {
                let lines = match delta {
                    ScrollDelta::Lines { y, .. } => {
                        -y * self.style.wheel_line_px / self.style.row_height
                    }
                    ScrollDelta::Pixels { y, .. } => -y / self.style.row_height,
                } + self.wheel_rest;
                let step = lines.trunc();
                self.wheel_rest = lines - step;
                let target = if step < 0.0 {
                    self.top_line.saturating_sub((-step) as u64)
                } else {
                    self.top_line.saturating_add(step as u64)
                };
                self.scroll_to_line(target)
            }
        }
    }

    /// Porta `line` (0-based) in cima al viewport.
    pub fn scroll_to_line(&mut self, line: u64) -> Task<Message> {
        let height = self.viewport.get();
        let line = line.min(self.geometry.max_top_line(height));
        self.top_line = line;
        self.offset = self.geometry.offset_for_line(line, height);
        operation::scroll_to(
            self.id.clone(),
            AbsoluteOffset {
                x: 0.0,
                y: self.offset,
            },
        )
    }

    /// Porta in vista la riga che contiene il byte `offset`.
    pub fn scroll_to_offset(&mut self, offset: u64) -> Task<Message> {
        let line = self.file.line_of_offset(offset);
        self.scroll_to_line(line)
    }

    /// Il widget. Costruisce solo le righe visibili.
    pub fn view(&self) -> Element<'_, Message> {
        responsive(move |size| self.body(size)).into()
    }

    fn body(&self, size: Size) -> Element<'_, Message> {
        let height = size.height.max(self.style.row_height);
        self.viewport.set(height);
        let geometry = &self.geometry;
        let total = geometry.content_height();
        let row_h = self.style.row_height;
        let scaled = geometry.is_scaled();

        let (first, top) = if scaled {
            (
                self.top_line.min(geometry.max_top_line(height)),
                self.offset.min(geometry.max_offset(height)),
            )
        } else {
            let (line, _) = geometry.line_for_offset(self.offset, height);
            (line, (line as f64 * row_h as f64) as f32)
        };
        let rows =
            ((height / row_h).ceil() as usize + 2).min((self.file.line_count() - first) as usize);

        let digits = self.file.line_count().to_string().len().max(3);
        let mut numbers = String::with_capacity(rows * (digits + 1));
        let mut lines = String::with_capacity(rows * 80);
        for (i, bytes) in self.file.lines_from(first, rows).enumerate() {
            if i > 0 {
                numbers.push('\n');
                lines.push('\n');
            }
            numbers.push_str(&(first + i as u64 + 1).to_string());
            lines.push_str(&display_line(
                bytes,
                self.style.max_line_bytes,
                self.style.tab_width,
            ));
        }

        let line_height = LineHeight::Absolute(Pixels(row_h));
        let gutter_w = digits as f32 * self.style.font_size * 0.62 + 16.0;
        let gutter_bg = self.style.gutter_background;
        let gutter = container(
            text(numbers)
                .font(Font::MONOSPACE)
                .size(self.style.font_size)
                .line_height(line_height)
                .wrapping(Wrapping::None)
                .color(self.style.gutter_text)
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Right),
        )
        .width(Length::Fixed(gutter_w))
        .padding(Padding::default().right(8.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(gutter_bg)),
            ..Default::default()
        });
        let body = container(
            text(lines)
                .font(Font::MONOSPACE)
                .size(self.style.font_size)
                .line_height(line_height)
                .wrapping(Wrapping::None)
                .color(self.style.text),
        )
        .width(Length::Fill)
        .padding(Padding::default().left(8.0))
        .clip(true);

        let rows_h = if scaled { height } else { rows as f32 * row_h };
        let visible = container(row![gutter, body].height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fixed(rows_h))
            .clip(true);
        let bottom = (total - top - rows_h).max(0.0);

        let content = column![
            Space::new().height(Length::Fixed(top)),
            visible,
            Space::new().height(Length::Fixed(bottom)),
        ]
        .width(Length::Fill);

        // In modalità scalata la rotella va in righe, non in pixel virtuali.
        let content: Element<'_, Message> = if scaled {
            mouse_area(content).on_scroll(Message::Wheel).into()
        } else {
            content.into()
        };

        let background = self.style.background;
        container(
            scrollable(content)
                .id(self.id.clone())
                .on_scroll(Message::Scrolled)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(background)),
            ..Default::default()
        })
        .into()
    }
}
