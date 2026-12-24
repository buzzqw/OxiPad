//! Disegno in coordinate virtuali 1280×800, scalate e centrate nella
//! finestra vera. Le parti che escono dal rettangolo restano visibili:
//! i terreni riempiono qualunque proporzione.

use crate::assets::{Assets, Glow, Sprite};
use iced::widget::canvas::{self, Frame, Path, Stroke, gradient};
use iced::widget::image::FilterMethod;
use iced::{Color, Font, Point, Radians, Rectangle, Size, Vector};

pub const W: f32 = 1280.0;
pub const H: f32 = 800.0;

/// Strati della scena, dal basso: ciascuno è un canvas a sé, perché in
/// uno strato le immagini coprono sempre le forme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Ground,
    /// Segni sul terreno, sotto gli sprite.
    Marks,
    Sprites,
    /// Lampi, barre, numeri.
    Effects,
    Panels,
    /// Finestre sopra tutto il resto.
    Dialog,
}

impl Layer {
    pub const ALL: [Layer; 6] = [
        Layer::Ground,
        Layer::Marks,
        Layer::Sprites,
        Layer::Effects,
        Layer::Panels,
        Layer::Dialog,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn has(&self, p: (f32, f32)) -> bool {
        p.0 >= self.x && p.0 < self.x + self.w && p.1 >= self.y && p.1 < self.y + self.h
    }
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    pub fn grow(&self, d: f32) -> Rect {
        rect(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d)
    }
}

/// Scala e origine del rettangolo virtuale in una finestra.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    pub k: f32,
    pub x: f32,
    pub y: f32,
}

impl Fit {
    pub fn new(size: Size) -> Self {
        let k = (size.width / W).min(size.height / H).max(0.05);
        Self {
            k,
            x: (size.width - W * k) / 2.0,
            y: (size.height - H * k) / 2.0,
        }
    }
    pub fn to_virtual(self, p: Point) -> (f32, f32) {
        ((p.x - self.x) / self.k, (p.y - self.y) / self.k)
    }
}

pub fn hex(c: u32) -> Color {
    Color::from_rgb8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
pub fn hexa(c: u32, a: f32) -> Color {
    Color { a, ..hex(c) }
}

pub const INK: u32 = 0xF4_EC_DC;
pub const DIM: u32 = 0xB4_AC_A4;
pub const GOLD: u32 = 0xFF_CE_58;
pub const LEAF: u32 = 0x7C_DC_6C;
pub const RED: u32 = 0xFF_6C_5C;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
}

pub struct Painter<'a> {
    pub frame: &'a mut Frame,
    pub assets: &'a Assets,
    pub fit: Fit,
}

impl Painter<'_> {
    fn p(&self, x: f32, y: f32) -> Point {
        Point::new(self.fit.x + x * self.fit.k, self.fit.y + y * self.fit.k)
    }

    /// Tutta la finestra, anche fuori dal rettangolo virtuale.
    pub fn flood(&mut self, color: Color) {
        let size = self.frame.size();
        self.frame.fill_rectangle(Point::ORIGIN, size, color);
    }

    pub fn flood_gradient(&mut self, top: Color, bottom: Color) {
        let size = self.frame.size();
        let fill = gradient::Linear::new(Point::ORIGIN, Point::new(0.0, size.height))
            .add_stop(0.0, top)
            .add_stop(1.0, bottom);
        self.frame.fill_rectangle(Point::ORIGIN, size, fill);
    }

    pub fn block(&mut self, r: Rect, color: Color) {
        let k = self.fit.k;
        self.frame
            .fill_rectangle(self.p(r.x, r.y), Size::new(r.w * k, r.h * k), color);
    }

    fn round_path(&self, r: Rect, radius: f32) -> Path {
        let k = self.fit.k;
        Path::rounded_rectangle(
            self.p(r.x, r.y),
            Size::new(r.w * k, r.h * k),
            (radius * k).into(),
        )
    }

    pub fn round(&mut self, r: Rect, radius: f32, color: Color) {
        let path = self.round_path(r, radius);
        self.frame.fill(&path, color);
    }

    pub fn round_gradient(&mut self, r: Rect, radius: f32, top: Color, bottom: Color) {
        let path = self.round_path(r, radius);
        let fill = gradient::Linear::new(self.p(r.x, r.y), self.p(r.x, r.y + r.h))
            .add_stop(0.0, top)
            .add_stop(1.0, bottom);
        self.frame.fill(&path, fill);
    }

    pub fn outline(&mut self, r: Rect, radius: f32, width: f32, color: Color) {
        let path = self.round_path(r, radius);
        let stroke = Stroke::default()
            .with_color(color)
            .with_width(width * self.fit.k);
        self.frame.stroke(&path, stroke);
    }

    /// Pannello: ombra, sfumatura, filo dorato e luce in alto.
    pub fn panel(&mut self, r: Rect, radius: f32) {
        for (d, a) in [(7.0, 0.10), (4.0, 0.16), (1.5, 0.25)] {
            let shade = rect(r.x - d, r.y - d + 4.0, r.w + 2.0 * d, r.h + 2.0 * d);
            self.round(shade, radius + d, Color::from_rgba(0.0, 0.0, 0.0, a));
        }
        self.round_gradient(r, radius, hexa(0x3A_34_48, 0.96), hexa(0x1C_19_28, 0.97));
        self.outline(r, radius, 1.6, hexa(0xC8_9C_50, 0.75));
        self.outline(r.grow(-2.5), radius - 2.0, 1.0, hexa(0xFF_FF_FF, 0.07));
    }

    pub fn disc(&mut self, x: f32, y: f32, r: f32, color: Color) {
        let path = Path::circle(self.p(x, y), r * self.fit.k);
        self.frame.fill(&path, color);
    }

    fn oval_path(&self, x: f32, y: f32, rx: f32, ry: f32) -> Path {
        let (c, k) = (self.p(x, y), self.fit.k);
        Path::new(|b| {
            b.ellipse(canvas::path::arc::Elliptical {
                center: c,
                radii: Vector::new(rx * k, ry * k),
                rotation: Radians(0.0),
                start_angle: Radians(0.0),
                end_angle: Radians(std::f32::consts::TAU),
            });
            b.close();
        })
    }

    pub fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32, color: Color) {
        let path = self.oval_path(x, y, rx, ry);
        self.frame.fill(&path, color);
    }

    pub fn oval_line(&mut self, x: f32, y: f32, rx: f32, ry: f32, width: f32, color: Color) {
        let path = self.oval_path(x, y, rx, ry);
        let stroke = Stroke::default()
            .with_color(color)
            .with_width(width * self.fit.k);
        self.frame.stroke(&path, stroke);
    }

    /// Settore circolare che copre l'attesa di una magia (1 = tutta).
    pub fn pie(&mut self, x: f32, y: f32, r: f32, part: f32, color: Color) {
        if part <= 0.0 {
            return;
        }
        let (c, k) = (self.p(x, y), self.fit.k);
        let start = -std::f32::consts::FRAC_PI_2;
        let steps = 40;
        let path = Path::new(|b| {
            b.move_to(c);
            for i in 0..=steps {
                let a = start - std::f32::consts::TAU * part.min(1.0) * i as f32 / steps as f32;
                b.line_to(Point::new(c.x + a.cos() * r * k, c.y + a.sin() * r * k));
            }
            b.close();
        });
        self.frame.fill(&path, color);
    }

    pub fn polyline(&mut self, points: &[(f32, f32)], width: f32, color: Color) {
        let points: Vec<Point> = points.iter().map(|p| self.p(p.0, p.1)).collect();
        let Some(first) = points.first().copied() else {
            return;
        };
        let path = Path::new(|b| {
            b.move_to(first);
            for p in &points[1..] {
                b.line_to(*p);
            }
        });
        let stroke = Stroke::default()
            .with_color(color)
            .with_width(width * self.fit.k)
            .with_line_cap(canvas::LineCap::Round)
            .with_line_join(canvas::LineJoin::Round);
        self.frame.stroke(&path, stroke);
    }

    pub fn bar(&mut self, r: Rect, part: f32, color: Color) {
        self.round(
            r.grow(1.5),
            r.h / 2.0 + 1.5,
            Color::from_rgba(0.05, 0.04, 0.08, 0.85),
        );
        let w = r.w * part.clamp(0.0, 1.0);
        if w > 0.5 {
            let fill = rect(r.x, r.y, w, r.h);
            self.round(fill, (r.h / 2.0).min(w / 2.0), color);
            let shine = rect(r.x, r.y, w, r.h * 0.4);
            self.round(
                shine,
                (r.h * 0.2).min(w / 2.0),
                Color::from_rgba(1.0, 1.0, 1.0, 0.25),
            );
        }
    }

    pub fn text(
        &mut self,
        at: (f32, f32),
        size: f32,
        color: Color,
        align: Align,
        bold: bool,
        content: impl Into<String>,
    ) {
        let content = content.into();
        let k = self.fit.k;
        let font = Font {
            weight: if bold {
                iced::font::Weight::Bold
            } else {
                iced::font::Weight::Normal
            },
            ..Font::DEFAULT
        };
        let mut put = |dx: f32, dy: f32, color: Color| {
            let position = self.p(at.0 + dx, at.1 + dy);
            self.frame.fill_text(canvas::Text {
                content: content.clone(),
                position,
                color,
                size: (size * k).into(),
                font,
                align_x: match align {
                    Align::Left => iced::widget::text::Alignment::Left,
                    Align::Center => iced::widget::text::Alignment::Center,
                },
                align_y: iced::alignment::Vertical::Center,
                shaping: iced::widget::text::Shaping::Advanced,
                ..canvas::Text::default()
            });
        };
        let d = (size * 0.055).max(1.0);
        put(d, d * 1.3, Color::from_rgba(0.0, 0.0, 0.0, 0.65 * color.a));
        put(0.0, 0.0, color);
    }

    fn image(&mut self, sprite: &Sprite, r: Rect, opacity: f32) {
        let k = self.fit.k;
        let bounds = Rectangle::new(self.p(r.x, r.y), Size::new(r.w * k, r.h * k));
        // Fuori dalla finestra non si carica nulla.
        let size = self.frame.size();
        if opacity <= 0.01
            || bounds.x > size.width
            || bounds.y > size.height
            || bounds.x + bounds.width < 0.0
            || bounds.y + bounds.height < 0.0
        {
            return;
        }
        let image = canvas::Image::new(sprite.handle.clone())
            .filter_method(FilterMethod::Linear)
            .opacity(opacity.min(1.0));
        self.frame.draw_image(bounds, image);
    }

    /// Sprite con l'origine del modello in `(x, y)`; `unit` è quanti
    /// punti virtuali misura un'unità del modello.
    pub fn sprite(&mut self, sheet: &str, index: usize, at: (f32, f32), unit: f32, opacity: f32) {
        let assets = self.assets;
        if let Some((s, scale)) = assets.frame(sheet, index) {
            let k = unit / scale;
            let r = rect(at.0 + s.ox * k, at.1 + s.oy * k, s.w * k, s.h * k);
            self.image(s, r, opacity);
        }
    }

    /// Sprite colorato: stessa immagine con una tinta diversa, per
    /// distinguere mostri che condividono lo stesso foglio.
    pub fn sprite_tinted(
        &mut self,
        sheet: &'static str,
        index: usize,
        at: (f32, f32),
        unit: f32,
        opacity: f32,
        tint: u32,
    ) {
        let assets = self.assets;
        if let Some((s, scale)) = assets.tinted_frame(sheet, index, tint) {
            let k = unit / scale;
            let r = rect(at.0 + s.ox * k, at.1 + s.oy * k, s.w * k, s.h * k);
            self.image(&s, r, opacity);
        }
    }

    pub fn glow(&mut self, kind: Glow, at: (f32, f32), rx: f32, ry: f32, opacity: f32) {
        let assets = self.assets;
        let r = rect(at.0 - rx, at.1 - ry, rx * 2.0, ry * 2.0);
        self.image(assets.glow(kind), r, opacity);
    }

    /// Terreno steso con la cella `(0, 0)` del mondo in `origin`.
    pub fn ground(&mut self, key: u64, origin: (f32, f32), cell: f32) -> bool {
        use crate::terrain::{SQUASH, X0, X1, Y0, Y1};
        let assets = self.assets;
        let Some(s) = assets.ground(key) else {
            return false;
        };
        let r = rect(
            origin.0 + X0 * cell,
            origin.1 + Y0 * cell * SQUASH,
            (X1 - X0) * cell,
            (Y1 - Y0) * cell * SQUASH,
        );
        self.image(s, r, 1.0);
        true
    }
}

/// Pulsante: `id` è scelto da chi lo mostra.
#[derive(Debug, Clone)]
pub struct Button<I> {
    pub id: I,
    pub r: Rect,
    pub label: String,
    pub enabled: bool,
    pub primary: bool,
}

impl<I> Button<I> {
    pub fn new(id: I, r: Rect, label: impl Into<String>) -> Self {
        Self {
            id,
            r,
            label: label.into(),
            enabled: true,
            primary: false,
        }
    }
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }

    pub fn draw(&self, p: &mut Painter, mouse: (f32, f32)) {
        let hover = self.enabled && self.r.has(mouse);
        let (top, bottom, ink) = match (self.enabled, self.primary) {
            (false, _) => (0x35_32_3E, 0x28_26_30, 0x80_7A_80),
            (true, true) => (0xF0_B0_40, 0xB8_6C_18, 0xFF_FA_EC),
            (true, false) => (0x5C_54_74, 0x3A_34_4C, INK),
        };
        let lift = if hover { 1.0 } else { 0.0 };
        let r = rect(self.r.x, self.r.y - lift, self.r.w, self.r.h);
        p.round(rect(r.x, r.y + 3.0 + lift, r.w, r.h), 9.0, hexa(0, 0.4));
        p.round_gradient(r, 9.0, hex(top), hex(bottom));
        if hover {
            p.round(r, 9.0, hexa(0xFF_FF_FF, 0.14));
        }
        p.outline(
            r.grow(-1.0),
            8.0,
            1.0,
            hexa(0xFF_FF_FF, if self.enabled { 0.25 } else { 0.08 }),
        );
        // Il corpo scende finché l'etichetta entra, in ogni lingua.
        let wide = self
            .label
            .chars()
            .map(|c| if c.is_ascii() { 0.56 } else { 0.8 })
            .sum::<f32>();
        let size = (self.r.h * 0.42)
            .min((self.r.w - 14.0) / wide.max(1.0))
            .max(9.0);
        p.text(
            (r.center().0, r.center().1),
            size,
            hex(ink),
            Align::Center,
            true,
            self.label.clone(),
        );
    }
}

/// Particella: vive, cade, svanisce.
#[derive(Debug, Clone)]
pub struct Spark {
    pub glow: Glow,
    pub at: (f32, f32),
    pub speed: (f32, f32),
    pub fall: f32,
    pub size: f32,
    pub grow: f32,
    pub life: f32,
    pub age: f32,
}

#[derive(Debug, Default)]
pub struct Sparks(Vec<Spark>);

impl Sparks {
    /// Limite: oltre, le più vecchie lasciano il posto.
    const MOST: usize = 420;

    pub fn add(&mut self, spark: Spark) {
        if self.0.len() >= Self::MOST {
            self.0.swap_remove(0);
        }
        self.0.push(spark);
    }

    pub fn burst(
        &mut self,
        rng: &mut crate::rng::Rng,
        glow: Glow,
        at: (f32, f32),
        count: usize,
        speed: f32,
        size: f32,
    ) {
        for _ in 0..count {
            let a = rng.range(0.0, std::f32::consts::TAU);
            let v = speed * rng.range(0.25, 1.0);
            self.add(Spark {
                glow,
                at,
                speed: (a.cos() * v, a.sin() * v * 0.8 - speed * 0.35),
                fall: speed * 1.6,
                size: size * rng.range(0.6, 1.2),
                grow: -0.6,
                life: rng.range(0.3, 0.75),
                age: 0.0,
            });
        }
    }

    pub fn tick(&mut self, dt: f32) {
        for s in &mut self.0 {
            s.age += dt;
            s.speed.1 += s.fall * dt;
            s.at.0 += s.speed.0 * dt;
            s.at.1 += s.speed.1 * dt;
        }
        self.0.retain(|s| s.age < s.life);
    }

    pub fn draw(&self, p: &mut Painter) {
        for s in &self.0 {
            let t = s.age / s.life;
            let r = (s.size * (1.0 + s.grow * t)).max(0.5);
            let a = (1.0 - t).min(t * 8.0 + 0.3);
            p.glow(s.glow, s.at, r, r, a);
        }
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Scritta che sale e svanisce (+oro, combo).
#[derive(Debug, Clone)]
pub struct Floater {
    pub at: (f32, f32),
    pub text: String,
    pub color: u32,
    pub size: f32,
    pub age: f32,
}

#[derive(Debug, Default)]
pub struct Floaters(Vec<Floater>);

impl Floaters {
    const LIFE: f32 = 1.1;

    pub fn add(&mut self, at: (f32, f32), text: impl Into<String>, color: u32, size: f32) {
        if self.0.len() < 40 {
            self.0.push(Floater {
                at,
                text: text.into(),
                color,
                size,
                age: 0.0,
            });
        }
    }
    pub fn tick(&mut self, dt: f32) {
        for f in &mut self.0 {
            f.age += dt;
        }
        self.0.retain(|f| f.age < Self::LIFE);
    }
    pub fn draw(&self, p: &mut Painter) {
        for f in &self.0 {
            let t = f.age / Self::LIFE;
            let pop = 1.0 + 0.35 * (1.0 - t * 5.0).max(0.0);
            let a = ((1.0 - t) * 2.0).min(1.0);
            let y = f.at.1 - 34.0 * (1.0 - (1.0 - t).powi(2));
            p.text(
                (f.at.0, y),
                f.size * pop,
                hexa(f.color, a),
                Align::Center,
                true,
                f.text.clone(),
            );
        }
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
}
