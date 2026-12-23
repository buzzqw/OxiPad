//! Widget su canvas: barra di scorrimento, clic nel PDF, minimappa, vista editor.
//!
//! Spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;
use std::hash::{Hash, Hasher};

/// Disegno di un canvas tenuto finché non cambia ciò che mostra. Senza,
/// ogni fotogramma ne creava uno nuovo e il renderer ridisegnava quell'area
/// anche se identica.
#[derive(Default)]
pub(crate) struct KeptDrawing {
    cache: canvas::Cache,
    key: std::cell::Cell<Option<u64>>,
}

impl KeptDrawing {
    /// Il disegno per `key`, che deve comprendere tutto ciò che `draw` usa
    /// tranne la dimensione.
    pub(crate) fn draw(
        &self,
        renderer: &Renderer,
        size: Size,
        key: impl Hash,
        draw: impl FnOnce(&mut Frame),
    ) -> Geometry {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        key.hash(&mut hasher);
        let key = Some(hasher.finish());
        if self.key.replace(key) != key {
            self.cache.clear();
        }
        self.cache.draw(renderer, size, draw)
    }
}

fn color_key(color: Color) -> [u32; 4] {
    [color.r, color.g, color.b, color.a].map(f32::to_bits)
}

#[derive(Default)]
pub(crate) struct ScrollbarState {
    /// (Distanza puntatore-bordo cursore, ultima prima riga pubblicata).
    /// L'ultimo target pubblicato sta nello stato così gli eventi
    /// CursorMoved ravvicinati (mouse veloci, più eventi per frame)
    /// non ripubblicano lo stesso delta calcolato sul `top` fermo
    /// del widget: era la causa dei salti durante il trascinamento.
    grab: Option<(f32, f32)>,
    drawing: KeptDrawing,
}

/// Barra di scorrimento verticale dell'editor: clic sulla traccia per
/// saltare, trascinamento del cursore, rotella. Scorre con
/// `EditorMsg::Scroll`, come la rotella del mouse.
pub(crate) struct ScrollbarProgram {
    /// Righe visuali totali, visibili e prima visibile.
    pub(crate) total: f32,
    pub(crate) visible: f32,
    pub(crate) top: f32,
    pub(crate) track: Color,
    pub(crate) thumb: Color,
    pub(crate) thumb_active: Color,
    /// Pannello della vista divisa che riceve lo scorrimento.
    pub(crate) panel: Option<usize>,
}

impl ScrollbarProgram {
    pub(crate) fn thumb(&self, height: f32) -> (f32, f32) {
        if self.total <= self.visible || self.total <= 0.0 {
            return (0.0, height);
        }
        let size = (height * self.visible / self.total).clamp(24.0_f32.min(height), height);
        let range = (self.total - self.visible).max(1.0);
        let y = (height - size) * (self.top / range).clamp(0.0, 1.0);
        (y, size)
    }

    /// Prima riga per il cursore della barra con il bordo superiore in `y`.
    pub(crate) fn top_for(&self, y: f32, height: f32) -> f32 {
        let (_, size) = self.thumb(height);
        let span = (height - size).max(1.0);
        ((y / span).clamp(0.0, 1.0) * (self.total - self.visible).max(0.0)).round()
    }

    pub(crate) fn publish_delta(&self, delta: f32) -> Option<canvas::Action<Msg>> {
        (delta.abs() >= 1.0).then(|| {
            canvas::Action::publish(self.message(EditorMsg::Scroll { lines: delta })).and_capture()
        })
    }

    pub(crate) fn message(&self, action: EditorMsg) -> Msg {
        match self.panel {
            Some(panel) => Msg::PanelEditor(panel, action),
            None => Msg::Editor(action),
        }
    }
}

impl canvas::Program<Msg> for ScrollbarProgram {
    type State = ScrollbarState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Option<canvas::Action<Msg>> {
        use iced::mouse::{Button, Event as Mouse, ScrollDelta};
        let height = bounds.height;
        let grab = &mut state.grab;
        match event {
            iced::Event::Mouse(Mouse::ButtonPressed(Button::Left)) => {
                let position = cursor.position_in(bounds)?;
                let (y, size) = self.thumb(height);
                if position.y >= y && position.y <= y + size {
                    *grab = Some((position.y - y, self.top));
                    return Some(canvas::Action::request_redraw().and_capture());
                }
                // Clic sulla traccia: il cursore si centra sul punto.
                let target = self.top_for(position.y - size / 2.0, height);
                *grab = Some((size / 2.0, target));
                self.publish_delta(target - self.top)
            }
            iced::Event::Mouse(Mouse::CursorMoved { .. }) => {
                let (offset, last_target) = (*grab)?;
                let position = cursor.position()?;
                let target = self.top_for(position.y - bounds.y - offset, height);
                let delta = target - last_target;
                if delta.abs() < 1.0 {
                    return None;
                }
                *grab = Some((offset, target));
                self.publish_delta(delta)
            }
            iced::Event::Mouse(Mouse::ButtonReleased(Button::Left)) => {
                grab.take().map(|_| canvas::Action::request_redraw())
            }
            iced::Event::Mouse(Mouse::WheelScrolled { delta }) => {
                cursor.position_in(bounds)?;
                let lines = match delta {
                    ScrollDelta::Lines { y, .. } => -y * 3.0,
                    ScrollDelta::Pixels { y, .. } => -y / 18.0,
                };
                Some(
                    canvas::Action::publish(self.message(EditorMsg::Scroll { lines }))
                        .and_capture(),
                )
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let thumb = (self.total > self.visible).then(|| {
            let (y, size) = self.thumb(bounds.height);
            let hovered = cursor
                .position_in(bounds)
                .is_some_and(|p| p.y >= y && p.y <= y + size);
            let color = if state.grab.is_some() || hovered {
                self.thumb_active
            } else {
                self.thumb
            };
            (y, size, color)
        });
        let key = (
            color_key(self.track),
            thumb.map(|(y, size, color)| (y.to_bits(), size.to_bits(), color_key(color))),
        );
        vec![state.drawing.draw(renderer, bounds.size(), key, |frame| {
            frame.fill_rectangle(Point::ORIGIN, bounds.size(), self.track);
            if let Some((y, size, color)) = thumb {
                let path = canvas::Path::rounded_rectangle(
                    Point::new(2.0, y + 1.0),
                    Size::new(bounds.width - 4.0, (size - 2.0).max(4.0)),
                    3.0.into(),
                );
                frame.fill(&path, color);
            }
        })]
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> iced::mouse::Interaction {
        if state.grab.is_some() {
            return iced::mouse::Interaction::Grabbing;
        }
        let (y, size) = self.thumb(bounds.height);
        let over_thumb = cursor
            .position_in(bounds)
            .is_some_and(|p| p.y >= y && p.y <= y + size);
        if over_thumb {
            iced::mouse::Interaction::Grab
        } else {
            iced::mouse::Interaction::Pointer
        }
    }
}

pub(crate) fn scrollbar_view(editor: &Editor, dark: bool) -> Element<'_, Msg> {
    scrollbar_view_for(editor, dark, None)
}

pub(crate) fn scrollbar_view_for(
    editor: &Editor,
    dark: bool,
    panel: Option<usize>,
) -> Element<'_, Msg> {
    let (track, thumb, thumb_active) = if dark {
        (
            Color::from_rgb(0.11, 0.13, 0.16),
            Color::from_rgb(0.30, 0.34, 0.40),
            Color::from_rgb(0.42, 0.47, 0.55),
        )
    } else {
        (
            Color::from_rgb(0.95, 0.95, 0.96),
            Color::from_rgb(0.75, 0.76, 0.79),
            Color::from_rgb(0.58, 0.60, 0.64),
        )
    };
    Canvas::new(ScrollbarProgram {
        total: editor.visual_line_count() as f32,
        visible: editor.viewport().0 as f32,
        top: editor.top_line() as f32,
        track,
        thumb,
        thumb_active,
        panel,
    })
    .width(Length::Fixed(16.0))
    .height(Length::Fill)
    .into()
}

pub(crate) fn minimap_view(
    editor: &Editor,
    background: Color,
    line: Color,
    hover: bool,
) -> Element<'_, Msg> {
    Canvas::new(MinimapProgram {
        editor,
        background,
        line,
        hover,
    })
    .width(Length::Fixed(120.0))
    .height(Length::Fill)
    .into()
}

/// Rettangolo di un link in frazioni dell'immagine renderizzata.
#[derive(Debug, Clone)]
pub(crate) struct PdfLinkHit {
    pub(crate) x0: f32,
    pub(crate) y0: f32,
    pub(crate) x1: f32,
    pub(crate) y1: f32,
    pub(crate) uri: Option<String>,
    pub(crate) dest_page: Option<usize>,
}

pub(crate) struct PdfClickProgram {
    pub(crate) page: usize,
    /// Marker SyncTeX in frazioni della pagina (x, y in 0..1).
    pub(crate) marker: Option<(f32, f32)>,
    /// Link cliccabili in frazioni dell'immagine (overlay upstream).
    pub(crate) links: Vec<PdfLinkHit>,
    /// Evidenzia i link; il clic funziona anche quando è spento.
    pub(crate) highlight_links: bool,
}

impl canvas::Program<Msg> for PdfClickProgram {
    type State = KeptDrawing;

    fn update(
        &self,
        _state: &mut Self::State,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Option<canvas::Action<Msg>> {
        if matches!(
            event,
            iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left))
        ) {
            let position = cursor.position_in(bounds)?;
            let x = if bounds.width > 0.0 {
                position.x / bounds.width
            } else {
                0.0
            };
            let y = if bounds.height > 0.0 {
                position.y / bounds.height
            } else {
                0.0
            };
            if let Some(hit) = self
                .links
                .iter()
                .find(|hit| x >= hit.x0 && x <= hit.x1 && y >= hit.y0 && y <= hit.y1)
            {
                return Some(
                    canvas::Action::publish(Msg::PdfLinkOpen(hit.uri.clone(), hit.dest_page))
                        .and_capture(),
                );
            }
            return Some(canvas::Action::publish(Msg::PdfClick(self.page, x, y)).and_capture());
        }
        None
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        // Niente da disegnare: nessun Frame (allocazione+blit di un
        // pixmap a pagina intera per pagina, a ogni frame, era il
        // collo principale della preview continua a CPU 100%).
        let draw_links = self.highlight_links && !self.links.is_empty();
        if !draw_links && self.marker.is_none() {
            return Vec::new();
        }
        let marker = self.marker.map(|(x, y)| (x.to_bits(), y.to_bits()));
        let links: Vec<[u32; 4]> = if draw_links {
            self.links
                .iter()
                .map(|hit| [hit.x0, hit.y0, hit.x1, hit.y1].map(f32::to_bits))
                .collect()
        } else {
            Vec::new()
        };
        vec![
            state.draw(renderer, bounds.size(), (marker, links), |frame| {
                self.draw_overlay(frame, bounds, draw_links);
            }),
        ]
    }
}

impl PdfClickProgram {
    fn draw_overlay(&self, frame: &mut Frame, bounds: Rectangle, draw_links: bool) {
        if draw_links {
            // Un solo path per tutti i rettangoli: prima un fill+stroke
            // per link (centinaia per pagina-indice) costava ~0.7s/frame.
            let path = canvas::Path::new(|builder| {
                for hit in &self.links {
                    builder.rectangle(
                        Point::new(hit.x0 * bounds.width, hit.y0 * bounds.height),
                        Size::new(
                            ((hit.x1 - hit.x0) * bounds.width).max(2.0),
                            ((hit.y1 - hit.y0) * bounds.height).max(2.0),
                        ),
                    );
                }
            });
            frame.fill(
                &path,
                Color::from_rgba(30.0 / 255.0, 120.0 / 255.0, 1.0, 0.16),
            );
            frame.stroke(
                &path,
                canvas::Stroke::default().with_color(Color::from_rgba(
                    30.0 / 255.0,
                    120.0 / 255.0,
                    1.0,
                    0.82,
                )),
            );
        }
        if let Some((mx, my)) = self.marker {
            let x = (mx * bounds.width).clamp(0.0, (bounds.width - 10.0).max(0.0));
            let y = (my * bounds.height).clamp(0.0, (bounds.height - 10.0).max(0.0));
            frame.fill_rectangle(
                Point::new(x, y),
                Size::new(10.0, 10.0),
                Color::from_rgba8(255, 60, 60, 0.85),
            );
        }
    }
}

pub(crate) struct MinimapProgram<'a> {
    pub(crate) editor: &'a Editor,
    pub(crate) background: Color,
    pub(crate) line: Color,
    pub(crate) hover: bool,
}

/// Posizione del mouse sulla minimappa, per l'anteprima della riga.
#[derive(Default)]
pub(crate) struct MinimapState {
    drawing: KeptDrawing,
    pub(crate) hover: Option<Point>,
    /// Trascinamento in corso (salto continuo mentre si tiene premuto).
    pub(crate) dragging: bool,
    /// Ultima riga pubblicata, per non ripubblicare lo stesso salto.
    pub(crate) last_row: Option<u64>,
}

impl MinimapProgram<'_> {
    /// Salta la vista sulla riga sotto `position` (una volta per riga).
    fn jump(
        &self,
        state: &mut MinimapState,
        position: Point,
        bounds: Rectangle,
    ) -> Option<canvas::Action<Msg>> {
        let row = minimap_visual_row_at(self.editor, position.y, bounds.height);
        if state.last_row == Some(row) {
            return Some(canvas::Action::request_redraw().and_capture());
        }
        state.last_row = Some(row);
        Some(canvas::Action::publish(Msg::Editor(EditorMsg::ScrollToRow(row))).and_capture())
    }
}

impl canvas::Program<Msg> for MinimapProgram<'_> {
    type State = MinimapState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Option<canvas::Action<Msg>> {
        match event {
            iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left)) => {
                let position = cursor.position_in(bounds)?;
                state.dragging = true;
                self.jump(state, position, bounds)
            }
            iced::Event::Mouse(iced::mouse::Event::CursorMoved { .. }) if state.dragging => {
                let position = cursor.position_in(bounds)?;
                self.jump(state, position, bounds)
            }
            iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) => {
                state.dragging = false;
                state.last_row = None;
                None
            }
            iced::Event::Mouse(iced::mouse::Event::CursorMoved { .. }) if self.hover => {
                state.hover = cursor.position_in(bounds);
                Some(canvas::Action::request_redraw())
            }
            iced::Event::Mouse(iced::mouse::Event::CursorLeft) => {
                if state.hover.take().is_some() {
                    Some(canvas::Action::request_redraw())
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        _bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> iced::mouse::Interaction {
        if state.dragging {
            iced::mouse::Interaction::Grabbing
        } else {
            iced::mouse::Interaction::Pointer
        }
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let hover = state
            .hover
            .filter(|_| self.hover)
            .map(|at| (at.x.to_bits(), at.y.to_bits()));
        let key = (
            self.editor.instance_id(),
            self.editor.revision(),
            color_key(self.background),
            color_key(self.line),
            hover,
        );
        vec![state.drawing.draw(renderer, bounds.size(), key, |frame| {
            let bench = oxi_editor::bench::minimap_begin();
            self.draw_lines(frame, state, bounds);
            oxi_editor::bench::minimap_done(bench);
        })]
    }
}

impl MinimapProgram<'_> {
    fn draw_lines(&self, frame: &mut Frame, state: &MinimapState, bounds: Rectangle) {
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), self.background);

        let line_count = self.editor.line_count().max(1);
        let row_h = (bounds.height / line_count as f32).max(1.0);
        let stride = ((line_count as f32 / bounds.height.max(1.0)).ceil() as u64).max(1);
        let mut y = 0.0_f32;
        let mut line_index = 0_u64;
        while line_index < line_count && y < bounds.height {
            let length = self.editor.line_text(line_index).chars().take(160).count();
            let width =
                (4.0 + (length as f32 / 160.0) * (bounds.width - 8.0)).clamp(4.0, bounds.width);
            frame.fill_rectangle(
                Point::new(2.0, y),
                Size::new(width, row_h.min(2.0)),
                self.line,
            );
            line_index += stride;
            y += row_h;
        }
        if self.hover
            && let Some(position) = state.hover
        {
            let line = minimap_line_at(position.y, bounds.height, line_count);
            let excerpt = minimap_excerpt(self.editor.line_text(line), 26);
            let box_h = 30.0_f32;
            let box_y = (position.y + 6.0).min(bounds.height - box_h).max(0.0);
            frame.fill_rectangle(
                Point::new(0.0, box_y),
                Size::new(bounds.width, box_h),
                Color::from_rgba(0.10, 0.12, 0.15, 0.94),
            );
            frame.fill_rectangle(Point::new(0.0, box_y), Size::new(2.0, box_h), self.line);
            frame.fill_text(iced::widget::canvas::Text {
                content: format!("Ln {}", line + 1),
                position: Point::new(5.0, box_y + 2.0),
                color: Color::from_rgb(0.70, 0.76, 0.84),
                size: Pixels(9.0),
                ..Default::default()
            });
            frame.fill_text(iced::widget::canvas::Text {
                content: excerpt,
                position: Point::new(5.0, box_y + 14.0),
                color: Color::from_rgb(0.86, 0.88, 0.92),
                size: Pixels(9.0),
                font: Font::MONOSPACE,
                ..Default::default()
            });
        }
    }
}

/// Riga **visual** da portare in cima alla vista per un clic in `y`
/// sulla minimappa: la riga logica sotto il puntatore convertita con
/// `visual_row_for_line` (wrap e fold contano, come nella scrollbar).
pub(crate) fn minimap_visual_row_at(editor: &Editor, y: f32, height: f32) -> u64 {
    editor.visual_row_for_line(minimap_line_at(y, height, editor.line_count()))
}

/// Riga della minimappa sotto `y` (0-based, limitata al documento).
pub(crate) fn minimap_line_at(y: f32, height: f32, line_count: u64) -> u64 {
    let total = line_count.max(1);
    let ratio = (y / height.max(1.0)).clamp(0.0, 1.0);
    ((ratio * total as f32).floor() as u64).min(total - 1)
}

/// Riga della minimappa troncata per l'anteprima.
pub(crate) fn minimap_excerpt(line: &str, max: usize) -> String {
    let line = line.trim_end_matches(['\r', '\n']);
    if line.chars().count() > max {
        let mut text: String = line.chars().take(max).collect();
        text.push('…');
        text
    } else {
        line.to_string()
    }
}

pub(crate) fn editor_view(state: &State) -> Element<'_, Msg> {
    let tab = state.active();
    if let Some(tab) = tab
        && let Some(pdf) = state.pdf_tabs.get(&tab)
    {
        return pdf_tab::view(state, tab, pdf);
    }
    if let Some(tab) = tab
        && let Some(sheet) = state.sheet_tabs.get(&tab)
    {
        return sheet_tab::view(state, tab, sheet);
    }
    if let Some(tab) = tab
        && let Some(db) = state.db_tabs.get(&tab)
    {
        return db_tab::view(state, tab, db);
    }
    let readonly = tab.is_some_and(|tab| state.readonly.contains(&tab));
    if readonly {
        return text("File non UTF-8: la modifica arriva con D-15")
            .size(14)
            .into();
    }
    let palette = theme_palette(&state.settings);
    let background = palette.background;
    let line_color = if state.settings.is_dark() {
        Color::from_rgb(0.38, 0.46, 0.55)
    } else {
        Color::from_rgb(0.72, 0.76, 0.80)
    };
    let body: Element<'_, Msg> = match tab.and_then(|tab| state.documents.get(&tab)) {
        Some(editor) => {
            let editor_element = editor.view_with(palette).map(Msg::Editor);
            let mut body = row![
                container(editor_element)
                    .width(Length::Fill)
                    .height(Length::Fill),
                scrollbar_view(editor, state.settings.is_dark()),
            ]
            .height(Length::Fill);
            if state.settings.show_minimap() {
                body = body.push(minimap_view(
                    editor,
                    background,
                    line_color,
                    state.settings.minimap_hover_preview(),
                ));
            }
            body.into()
        }
        None => text("Nessun documento").size(14).into(),
    };
    let base: Element<'_, Msg> = container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(background)),
            ..Default::default()
        })
        .into();
    base
}
