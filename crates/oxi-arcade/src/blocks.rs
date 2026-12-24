//! Blocchi che cadono: sette pezzi di gemme, rotazioni con calci,
//! riserva, anteprima, combo.

use crate::Translate;
use crate::assets::Glow;
use crate::game::{
    Ctx, Game, Input, Key, Next, Stop, best_line, draw_stop, grouped, stat, stop_buttons, trf,
};
use crate::paint::{
    Align, Button, DIM, Floaters, GOLD, H, INK, LEAF, Layer, Painter, RED, Rect, Sparks, W, hex,
    hexa, rect,
};
use crate::records::Records;
use crate::rng::Rng;
use std::collections::VecDeque;

const COLS: usize = 10;
/// Righe visibili e righe nascoste sopra, dove nascono i pezzi.
const ROWS: usize = 20;
const HIDDEN: usize = 3;
const ALL: usize = ROWS + HIDDEN;
const CELL: f32 = 34.0;
const BOARD: (f32, f32) = (470.0, 64.0);
/// Livello massimo selezionabile prima di iniziare.
const MAX_START_LEVEL: u32 = 10;

/// Celle di ogni pezzo nelle quattro rotazioni, da una maschera 4×4.
/// Ordine: I O T S Z J L.
const SHAPES: [[u16; 4]; 7] = [
    [0x0F00, 0x2222, 0x00F0, 0x4444],
    [0x6600, 0x6600, 0x6600, 0x6600],
    [0x4E00, 0x4640, 0x0E40, 0x4C40],
    [0x6C00, 0x4620, 0x06C0, 0x8C40],
    [0xC600, 0x2640, 0x0C60, 0x4C80],
    [0x8E00, 0x6440, 0x0E20, 0x44C0],
    [0x2E00, 0x4460, 0x0E80, 0xC440],
];

fn cells(kind: usize, turn: usize) -> impl Iterator<Item = (i32, i32)> {
    let mask = SHAPES[kind][turn];
    (0..16)
        .filter(move |i| mask & (0x8000 >> i) != 0)
        .map(|i| (i % 4, i / 4))
}

/// Spostamenti da provare ruotando in senso orario da `turn` (SRS, con
/// `y` verso il basso); il senso opposto usa gli stessi cambiati di segno.
fn kicks(kind: usize, from: usize, clockwise: bool) -> [(i32, i32); 5] {
    let turn = if clockwise { from } else { (from + 3) % 4 };
    let table = if kind == 0 {
        [
            [(0, 0), (-2, 0), (1, 0), (-2, 1), (1, -2)],
            [(0, 0), (-1, 0), (2, 0), (-1, -2), (2, 1)],
            [(0, 0), (2, 0), (-1, 0), (2, -1), (-1, 2)],
            [(0, 0), (1, 0), (-2, 0), (1, 2), (-2, -1)],
        ][turn]
    } else {
        [
            [(0, 0), (-1, 0), (-1, -1), (0, 2), (-1, 2)],
            [(0, 0), (1, 0), (1, 1), (0, -2), (1, -2)],
            [(0, 0), (1, 0), (1, -1), (0, 2), (1, 2)],
            [(0, 0), (-1, 0), (-1, 1), (0, -2), (-1, -2)],
        ][turn]
    };
    if clockwise {
        table
    } else {
        table.map(|(x, y)| (-x, -y))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Piece {
    kind: usize,
    turn: usize,
    x: i32,
    y: i32,
}

impl Piece {
    fn new(kind: usize) -> Self {
        Self {
            kind,
            turn: 0,
            x: 3,
            y: HIDDEN as i32 - 2,
        }
    }
    fn cells(self) -> impl Iterator<Item = (i32, i32)> {
        cells(self.kind, self.turn).map(move |(x, y)| (self.x + x, self.y + y))
    }
}

type Grid = [[Option<u8>; COLS]; ALL];

#[derive(Debug, Clone, PartialEq, Eq)]
enum Event {
    Locked(Piece),
    Dropped(Piece, i32),
    /// Righe piene (con i colori) e punti.
    Cleared(Vec<(usize, [u8; COLS])>, u32, u32, bool),
    LevelUp(u32),
    Over,
}

struct Rules {
    grid: Grid,
    start_level: u32,
    piece: Piece,
    bag: Vec<usize>,
    next: VecDeque<usize>,
    hold: Option<usize>,
    held: bool,
    score: u32,
    lines: u32,
    combo: u32,
    /// L'ultima pulizia valeva quattro righe o un giro di T.
    hot: bool,
    fall: f32,
    lock: f32,
    resets: u32,
    spun: bool,
    over: bool,
    rng: Rng,
}

impl Rules {
    #[cfg(test)]
    fn new(seed: u64) -> Self {
        Self::with_level(seed, 1)
    }

    fn with_level(seed: u64, start_level: u32) -> Self {
        let mut rules = Self {
            grid: [[None; COLS]; ALL],
            start_level: start_level.clamp(1, MAX_START_LEVEL),
            piece: Piece::new(0),
            bag: Vec::new(),
            next: VecDeque::new(),
            hold: None,
            held: false,
            score: 0,
            lines: 0,
            combo: 0,
            hot: false,
            fall: 0.0,
            lock: 0.0,
            resets: 0,
            spun: false,
            over: false,
            rng: Rng::new(seed),
        };
        let first = rules.draw();
        rules.piece = Piece::new(first);
        rules
    }

    /// Il prossimo pezzo, da sacchetti che li contengono tutti e sette.
    fn draw(&mut self) -> usize {
        while self.next.len() < 6 {
            if self.bag.is_empty() {
                self.bag = (0..7).collect();
                self.rng.shuffle(&mut self.bag);
            }
            self.next.extend(self.bag.pop());
        }
        self.next.pop_front().unwrap_or(0)
    }

    fn level(&self) -> u32 {
        self.start_level + self.lines / 10
    }

    /// Secondi per riga.
    fn pace(&self) -> f32 {
        let n = (self.level().min(20) - 1) as f32;
        (0.8 - n * 0.007).powf(n).max(0.02)
    }

    fn fits(&self, piece: Piece) -> bool {
        piece.cells().all(|(x, y)| {
            (0..COLS as i32).contains(&x)
                && y < ALL as i32
                && (y < 0 || self.grid[y as usize][x as usize].is_none())
        })
    }

    fn try_move(&mut self, dx: i32, dy: i32) -> bool {
        let moved = Piece {
            x: self.piece.x + dx,
            y: self.piece.y + dy,
            ..self.piece
        };
        let ok = self.fits(moved);
        if ok {
            self.piece = moved;
            self.spun = false;
            self.touched();
        }
        ok
    }

    /// Un pezzo appoggiato guadagna tempo a ogni mossa, ma non per
    /// sempre.
    fn touched(&mut self) {
        if self.lock > 0.0 && self.resets < 15 {
            self.lock = 0.0;
            self.resets += 1;
        }
    }

    fn rotate(&mut self, clockwise: bool) -> bool {
        let from = self.piece.turn;
        let turn = (from + if clockwise { 1 } else { 3 }) % 4;
        for (dx, dy) in kicks(self.piece.kind, from, clockwise) {
            let turned = Piece {
                turn,
                x: self.piece.x + dx,
                y: self.piece.y + dy,
                ..self.piece
            };
            if self.fits(turned) {
                self.piece = turned;
                self.spun = true;
                self.touched();
                return true;
            }
        }
        false
    }

    fn ghost(&self) -> Piece {
        let mut ghost = self.piece;
        while self.fits(Piece {
            y: ghost.y + 1,
            ..ghost
        }) {
            ghost.y += 1;
        }
        ghost
    }

    fn swap(&mut self) {
        if self.held {
            return;
        }
        let kind = match self.hold.replace(self.piece.kind) {
            Some(kind) => kind,
            None => self.draw(),
        };
        self.enter(kind);
        self.held = true;
    }

    fn enter(&mut self, kind: usize) {
        self.piece = Piece::new(kind);
        self.fall = 0.0;
        self.lock = 0.0;
        self.resets = 0;
        self.spun = false;
        self.held = false;
        self.over |= !self.fits(self.piece);
    }

    fn slam(&mut self) -> Vec<Event> {
        let ghost = self.ghost();
        let far = ghost.y - self.piece.y;
        self.score += 2 * far as u32;
        self.spun &= far == 0;
        self.piece = ghost;
        let mut events = vec![Event::Dropped(ghost, far)];
        self.settle(&mut events);
        events
    }

    /// Giro di T: almeno tre angoli attorno al perno sono occupati.
    fn t_spin(&self) -> bool {
        self.spun
            && self.piece.kind == 2
            && [(0, 0), (2, 0), (0, 2), (2, 2)]
                .iter()
                .filter(|(x, y)| {
                    let (x, y) = (self.piece.x + x, self.piece.y + y);
                    x < 0
                        || x >= COLS as i32
                        || y >= ALL as i32
                        || (y >= 0 && self.grid[y as usize][x as usize].is_some())
                })
                .count()
                >= 3
    }

    fn settle(&mut self, events: &mut Vec<Event>) {
        let spin = self.t_spin();
        for (x, y) in self.piece.cells() {
            if y >= 0 {
                self.grid[y as usize][x as usize] = Some(self.piece.kind as u8);
            }
        }
        events.push(Event::Locked(self.piece));
        let full: Vec<(usize, [u8; COLS])> = (0..ALL)
            .filter(|y| self.grid[*y].iter().all(Option::is_some))
            .map(|y| (y, self.grid[y].map(|c| c.unwrap_or(0))))
            .collect();
        let before = self.level();
        if full.is_empty() {
            self.combo = 0;
        } else {
            let n = full.len();
            let base = if spin {
                [0, 800, 1200, 1600, 1600][n]
            } else {
                [0, 100, 300, 500, 800][n]
            };
            let hard = spin || n == 4;
            let bonus = if hard && self.hot { 3 } else { 2 };
            let points = base * before * bonus / 2 + 50 * self.combo * before;
            self.hot = hard;
            self.combo += 1;
            self.score += points;
            self.lines += n as u32;
            for (y, _) in &full {
                for row in (1..=*y).rev() {
                    self.grid[row] = self.grid[row - 1];
                }
                self.grid[0] = [None; COLS];
            }
            events.push(Event::Cleared(full, points, self.combo, spin));
            if self.level() > before {
                events.push(Event::LevelUp(self.level()));
            }
        }
        let next = self.draw();
        self.enter(next);
        if self.over {
            events.push(Event::Over);
        }
    }

    fn tick(&mut self, dt: f32, soft: bool) -> Vec<Event> {
        let mut events = Vec::new();
        if self.over {
            return events;
        }
        let pace = if soft {
            self.pace().min(0.035)
        } else {
            self.pace()
        };
        self.fall += dt / pace.max(0.001);
        while self.fall >= 1.0 {
            self.fall -= 1.0;
            if self.try_move(0, 1) {
                self.score += u32::from(soft);
            } else {
                self.fall = 0.0;
                break;
            }
        }
        let below = Piece {
            y: self.piece.y + 1,
            ..self.piece
        };
        if self.fits(below) {
            self.lock = 0.0;
        } else {
            self.lock += dt;
            if self.lock > 0.5 {
                self.settle(&mut events);
            }
        }
        events
    }
}

/// Primo scatto e ripetizione dello spostamento tenuto premuto.
const DELAY: f32 = 0.16;
const REPEAT: f32 = 0.035;

pub struct Blocks {
    rules: Rules,
    setup: bool,
    start_level: u32,
    paused: bool,
    clock: f32,
    shake: f32,
    /// Verso tenuto premuto e tempo al prossimo scatto.
    held: Option<(i32, f32)>,
    soft: bool,
    /// Di quante celle ogni riga deve ancora scendere dopo una pulizia.
    slide: [f32; ALL],
    /// Righe che lampeggiano: `(riga, età)`.
    flashes: Vec<(usize, f32)>,
    /// Scia della caduta: `(colonna, da, a, età)`.
    trails: Vec<(i32, i32, i32, f32)>,
    sparks: Sparks,
    floaters: Floaters,
    new_record: bool,
    rng: Rng,
}

const COLORS: [Glow; 7] = [
    Glow::Ice,
    Glow::Gold,
    Glow::Arcane,
    Glow::Green,
    Glow::Red,
    Glow::Bolt,
    Glow::Fire,
];

fn level_rect(level: u32) -> Rect {
    let i = level.saturating_sub(1);
    let (col, row) = ((i % 5) as f32, (i / 5) as f32);
    rect(392.0 + col * 102.0, 258.0 + row * 68.0, 88.0, 54.0)
}

fn start_rect() -> Rect {
    rect(520.0, 432.0, 240.0, 52.0)
}

impl Blocks {
    pub fn new(records: &Records) -> Self {
        let level = records.blocks_start_level.clamp(1, MAX_START_LEVEL);
        Self::new_state(level, true)
    }

    fn new_state(start_level: u32, setup: bool) -> Self {
        let seed = Rng::seed_now();
        Self {
            rules: Rules::with_level(seed, start_level),
            setup,
            start_level,
            paused: false,
            clock: 0.0,
            shake: 0.0,
            held: None,
            soft: false,
            slide: [0.0; ALL],
            flashes: Vec::new(),
            trails: Vec::new(),
            sparks: Sparks::default(),
            floaters: Floaters::default(),
            new_record: false,
            rng: Rng::new(seed ^ 3),
        }
    }

    fn begin(&mut self, records: &mut Records) {
        records.set_blocks_level(self.start_level);
        *self = Self::new_state(self.start_level, false);
    }

    fn draw_setup(&self, p: &mut Painter, tr: Translate, mouse: (f32, f32), records: &Records) {
        p.flood_gradient(hex(0x14_12_30), hex(0x3A_1E_48));
        for i in 0..9 {
            let f = i as f32;
            let x = W * (0.5 + 0.62 * (f * 1.9 + self.clock * 0.05).sin());
            let y = H * (0.5 + 0.5 * (f * 2.7 + self.clock * 0.04).cos());
            let glow = [Glow::Violet, Glow::Azure][i % 2];
            p.glow(glow, (x, y), 340.0, 290.0, 0.30);
        }
        p.panel(rect(320.0, 130.0, 640.0, 500.0), 20.0);
        p.text(
            (640.0, 180.0),
            36.0,
            hex(GOLD),
            Align::Center,
            true,
            tr("Il pozzo di gemme"),
        );
        p.text(
            (640.0, 224.0),
            16.0,
            hex(DIM),
            Align::Center,
            false,
            tr("Scegli il livello di partenza"),
        );
        for level in 1..=MAX_START_LEVEL {
            let b = Button::new((), level_rect(level), level.to_string());
            let b = if level == self.start_level {
                b.primary()
            } else {
                b
            };
            b.draw(p, mouse);
        }
        p.text(
            (640.0, 408.0),
            13.0,
            hex(DIM),
            Align::Center,
            false,
            tr("← → scegli · Invio inizia"),
        );
        Button::new((), start_rect(), tr("Inizia"))
            .primary()
            .draw(p, mouse);
        if records.blocks_best > 0 {
            let line = if records.blocks_best_level > 0 {
                trf(
                    tr,
                    "Primato: {} · livello {}",
                    &[&grouped(records.blocks_best), &records.blocks_best_level],
                )
            } else {
                trf(tr, "Primato: {}", &[&grouped(records.blocks_best)])
            };
            p.text((640.0, 516.0), 14.0, hex(GOLD), Align::Center, true, line);
        }
    }

    /// Centro di una cella della griglia, righe nascoste comprese.
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        let k = self.shake * self.shake * 8.0;
        (
            BOARD.0 + (x + 0.5) * CELL,
            BOARD.1 + (y - HIDDEN as f32 + 0.5) * CELL + k * (self.clock * 50.0).sin().abs(),
        )
    }

    fn react(&mut self, events: Vec<Event>, ctx: &mut Ctx) {
        for event in events {
            match event {
                Event::Locked(_) => {}
                Event::Dropped(piece, far) => {
                    self.shake = self.shake.max((far as f32 / 40.0).min(0.45));
                    for (x, y) in piece.cells() {
                        if !piece.cells().any(|c| c == (x, y - 1)) {
                            self.trails.push((x, y - far, y, 0.0));
                        }
                        if !piece.cells().any(|c| c == (x, y + 1)) {
                            let at = self.at(x as f32, y as f32 + 0.4);
                            self.sparks
                                .burst(&mut self.rng, Glow::White, at, 3, 90.0, 6.0);
                        }
                    }
                }
                Event::Cleared(rows, points, combo, spin) => {
                    for (y, colors) in &rows {
                        self.flashes.push((*y, 0.0));
                        for (x, color) in colors.iter().enumerate() {
                            let at = self.at(x as f32, *y as f32);
                            let glow = COLORS[*color as usize % 7];
                            self.sparks.burst(&mut self.rng, glow, at, 4, 190.0, 13.0);
                        }
                        // Ciò che stava sopra scivola giù.
                        for r in (1..=*y).rev() {
                            self.slide[r] = self.slide[r - 1] + 1.0;
                        }
                        self.slide[0] = 0.0;
                    }
                    self.shake = self.shake.max(0.25 * rows.len() as f32);
                    let y = rows[rows.len() / 2].0 as f32;
                    let at = self.at(4.5, y.max(HIDDEN as f32 + 1.0));
                    let name = match (spin, rows.len()) {
                        (true, _) => Some("Giro perfetto!"),
                        (_, 4) => Some("Quattro righe!"),
                        _ => None,
                    };
                    if let Some(name) = name {
                        self.floaters
                            .add((at.0, at.1 - 34.0), (ctx.tr)(name), GOLD, 32.0);
                    }
                    self.floaters
                        .add(at, format!("+{}", grouped(points)), INK, 24.0);
                    if combo > 1 {
                        let text = trf(ctx.tr, "Combo ×{}", &[&combo]);
                        self.floaters.add((at.0, at.1 + 28.0), text, LEAF, 20.0);
                    }
                }
                Event::LevelUp(level) => {
                    let text = trf(ctx.tr, "Livello {}", &[&level]);
                    self.floaters.add((640.0, 250.0), text, GOLD, 40.0);
                }
                Event::Over => {
                    let (score, lines) = (self.rules.score, self.rules.lines);
                    self.new_record = ctx.records.raise(|r| &mut r.blocks_best, score);
                    if self.new_record {
                        ctx.records.note_blocks_record_level(self.start_level);
                    }
                    ctx.records.raise(|r| &mut r.blocks_lines, lines);
                    ctx.records.save();
                    self.shake = 1.0;
                }
            }
        }
    }

    fn stop(&mut self, act: Stop, ctx: &mut Ctx) {
        match act {
            Stop::Resume => self.paused = false,
            Stop::Again => *self = Self::new_state(self.start_level, true),
            Stop::Menu => ctx.next = Next::Menu,
            Stop::Close => ctx.next = Next::Close,
        }
    }

    fn pause(&mut self) {
        self.paused = true;
        self.held = None;
        self.soft = false;
    }
}

impl Game for Blocks {
    fn tick(&mut self, dt: f32, ctx: &mut Ctx) {
        self.clock += dt;
        if self.setup || self.paused {
            return;
        }
        self.sparks.tick(dt);
        self.floaters.tick(dt);
        self.shake = (self.shake - dt * 3.0).max(0.0);
        for slide in &mut self.slide {
            *slide = (*slide - dt * 16.0).max(0.0);
        }
        for (_, age) in &mut self.flashes {
            *age += dt;
        }
        self.flashes.retain(|f| f.1 < 0.35);
        for trail in &mut self.trails {
            trail.3 += dt;
        }
        self.trails.retain(|t| t.3 < 0.25);
        if let Some((dir, wait)) = &mut self.held {
            *wait -= dt;
            while *wait <= 0.0 {
                *wait += REPEAT;
                self.rules.try_move(*dir, 0);
            }
        }
        let events = self.rules.tick(dt, self.soft);
        self.react(events, ctx);
    }

    fn input(&mut self, input: &Input, ctx: &mut Ctx) {
        if self.setup {
            match input {
                Input::Click => {
                    let mouse = ctx.mouse;
                    if let Some(level) = (1..=MAX_START_LEVEL).find(|l| level_rect(*l).has(mouse)) {
                        self.start_level = level;
                    } else if start_rect().has(mouse) {
                        self.begin(ctx.records);
                    }
                }
                Input::Key(Key::Left | Key::A) => {
                    self.start_level = self.start_level.saturating_sub(1).max(1);
                }
                Input::Key(Key::Right | Key::D) => {
                    self.start_level = (self.start_level + 1).min(MAX_START_LEVEL);
                }
                Input::Key(Key::Enter | Key::Space) => self.begin(ctx.records),
                Input::Key(Key::Char(c @ '1'..='9')) => {
                    self.start_level = (*c as u32 - '0' as u32).clamp(1, MAX_START_LEVEL);
                }
                _ => {}
            }
            return;
        }
        let live = !self.paused && !self.rules.over;
        match input {
            Input::Blur if live => self.pause(),
            Input::Click if !live => {
                let hit = stop_buttons(ctx.tr, self.paused)
                    .into_iter()
                    .find(|b| b.r.has(ctx.mouse));
                if let Some(b) = hit {
                    self.stop(b.id, ctx);
                }
            }
            Input::Key(Key::Char('p')) if !self.rules.over => {
                if self.paused {
                    self.paused = false;
                } else {
                    self.pause();
                }
            }
            Input::Key(Key::Enter | Key::Space) if !live => {
                let act = if self.paused {
                    Stop::Resume
                } else {
                    Stop::Again
                };
                self.stop(act, ctx);
            }
            Input::Key(key) if live => match key {
                Key::Left | Key::A => {
                    self.rules.try_move(-1, 0);
                    self.held = Some((-1, DELAY));
                }
                Key::Right | Key::D => {
                    self.rules.try_move(1, 0);
                    self.held = Some((1, DELAY));
                }
                Key::Down | Key::S => self.soft = true,
                Key::Up | Key::W | Key::Char('x') => {
                    self.rules.rotate(true);
                }
                Key::Char('z') => {
                    self.rules.rotate(false);
                }
                Key::Char('c') => self.rules.swap(),
                Key::Space => {
                    let events = self.rules.slam();
                    self.react(events, ctx);
                }
                _ => {}
            },
            Input::KeyUp(Key::Left | Key::A) if self.held.is_some_and(|h| h.0 < 0) => {
                self.held = None;
            }
            Input::KeyUp(Key::Right | Key::D) if self.held.is_some_and(|h| h.0 > 0) => {
                self.held = None;
            }
            Input::KeyUp(Key::Down | Key::S) => self.soft = false,
            _ => {}
        }
    }

    fn escape(&mut self) -> bool {
        if self.setup {
            return false;
        }
        let live = !self.paused && !self.rules.over;
        if live {
            self.pause();
        }
        live
    }

    fn moving(&self) -> bool {
        if self.setup {
            return false;
        }
        !self.paused && (!self.rules.over || !self.sparks.is_empty() || self.shake > 0.0)
    }

    fn pointing(&self, mouse: (f32, f32), tr: Translate) -> bool {
        if self.setup {
            return (1..=MAX_START_LEVEL).any(|l| level_rect(l).has(mouse))
                || start_rect().has(mouse);
        }
        (self.paused || self.rules.over)
            && stop_buttons(tr, self.paused).iter().any(|b| b.r.has(mouse))
    }

    fn over(&self) -> bool {
        self.rules.over
    }

    fn draw(
        &self,
        layer: Layer,
        p: &mut Painter,
        tr: Translate,
        mouse: (f32, f32),
        records: &Records,
    ) {
        if self.setup {
            if layer == Layer::Panels {
                self.draw_setup(p, tr, mouse, records);
            }
            return;
        }
        let rules = &self.rules;
        let well = rect(BOARD.0, BOARD.1, COLS as f32 * CELL, ROWS as f32 * CELL);
        match layer {
            Layer::Ground => {
                p.flood_gradient(hex(0x14_12_30), hex(0x3A_1E_48));
                // Nebulose lente dietro il pozzo.
                for i in 0..9 {
                    let f = i as f32;
                    let x = W * (0.5 + 0.62 * (f * 1.9 + self.clock * 0.05).sin());
                    let y = H * (0.5 + 0.5 * (f * 2.7 + self.clock * 0.04).cos());
                    let glow = [Glow::Violet, Glow::Azure][i % 2];
                    p.glow(glow, (x, y), 340.0, 290.0, 0.30);
                }
            }
            Layer::Marks => {
                p.panel(well.grow(12.0), 14.0);
                p.round(well, 4.0, hexa(0x08_08_14, 0.88));
                for x in 1..COLS {
                    p.block(
                        rect(well.x + x as f32 * CELL - 0.5, well.y, 1.0, well.h),
                        hexa(0xFF_FF_FF, 0.05),
                    );
                }
                for y in 1..ROWS {
                    p.block(
                        rect(well.x, well.y + y as f32 * CELL - 0.5, well.w, 1.0),
                        hexa(0xFF_FF_FF, 0.05),
                    );
                }
                for (x, from, to, age) in &self.trails {
                    let top = self.at(*x as f32, *from as f32).1.max(well.y);
                    let end = self.at(*x as f32, *to as f32).1;
                    let r = rect(
                        well.x + *x as f32 * CELL + 2.0,
                        top,
                        CELL - 4.0,
                        (end - top).max(0.0),
                    );
                    p.round_gradient(
                        r,
                        3.0,
                        hexa(0xFF_FF_FF, 0.0),
                        hexa(0xFF_FF_FF, 0.35 * (1.0 - age / 0.25)),
                    );
                }
                p.panel(rect(290.0, 78.0, 150.0, 140.0), 12.0);
                p.panel(rect(290.0, 240.0, 150.0, 250.0), 12.0);
                p.panel(rect(840.0, 78.0, 150.0, 480.0), 12.0);
            }
            Layer::Sprites => {
                for y in HIDDEN..ALL {
                    for x in 0..COLS {
                        if let Some(color) = rules.grid[y][x] {
                            let at = self.at(x as f32, y as f32 - self.slide[y]);
                            if at.1 > well.y {
                                let shade = if rules.over { 0.45 } else { 1.0 };
                                p.sprite("gem", color as usize, at, CELL, shade);
                            }
                        }
                    }
                }
                if !rules.over {
                    let ghost = rules.ghost();
                    for (x, y) in ghost.cells().filter(|c| c.1 >= HIDDEN as i32) {
                        p.sprite("gem", ghost.kind, self.at(x as f32, y as f32), CELL, 0.24);
                    }
                    for (x, y) in rules.piece.cells().filter(|c| c.1 >= HIDDEN as i32) {
                        p.sprite(
                            "gem",
                            rules.piece.kind,
                            self.at(x as f32, y as f32),
                            CELL,
                            1.0,
                        );
                    }
                }
                let show = |p: &mut Painter, kind: usize, at: (f32, f32), size: f32, a: f32| {
                    // Centrato secondo l'ingombro vero del pezzo.
                    let (w, h) = [(4.0, 1.0), (2.0, 2.0)]
                        .get(kind)
                        .copied()
                        .unwrap_or((3.0, 2.0));
                    let (ox, oy) = [(0.0, 1.0), (1.0, 0.0)]
                        .get(kind)
                        .copied()
                        .unwrap_or((0.0, 0.0));
                    for (x, y) in cells(kind, 0) {
                        let c = (
                            at.0 + (x as f32 - ox - w / 2.0 + 0.5) * size,
                            at.1 + (y as f32 - oy - h / 2.0 + 0.5) * size,
                        );
                        p.sprite("gem", kind, c, size, a);
                    }
                };
                if let Some(kind) = rules.hold {
                    show(
                        p,
                        kind,
                        (365.0, 160.0),
                        28.0,
                        if rules.held { 0.4 } else { 1.0 },
                    );
                }
                for (i, kind) in rules.next.iter().take(5).enumerate() {
                    let (y, size) = if i == 0 {
                        (156.0, 29.0)
                    } else {
                        (174.0 + 78.0 * i as f32, 23.0)
                    };
                    show(p, *kind, (915.0, y), size, 1.0);
                }
            }
            Layer::Effects => {
                for (y, age) in &self.flashes {
                    let t = 1.0 - age / 0.35;
                    let c = self.at(4.5, *y as f32);
                    let h = CELL * t;
                    let w = well.w * (1.0 + 0.15 * (1.0 - t));
                    p.block(
                        rect(c.0 - w / 2.0, c.1 - h / 2.0, w, h),
                        hexa(0xFF_FF_FF, 0.85 * t),
                    );
                }
                self.sparks.draw(p);
                self.floaters.draw(p);
            }
            Layer::Panels => {
                p.text(
                    (365.0, 100.0),
                    14.0,
                    hex(DIM),
                    Align::Center,
                    true,
                    tr("Riserva (C)"),
                );
                p.text(
                    (915.0, 100.0),
                    14.0,
                    hex(DIM),
                    Align::Center,
                    true,
                    tr("Prossimi"),
                );
                stat(p, (365.0, 268.0), tr("Punti"), grouped(rules.score), GOLD);
                stat(
                    p,
                    (365.0, 328.0),
                    tr("Livello"),
                    rules.level().to_string(),
                    INK,
                );
                stat(p, (365.0, 388.0), tr("Righe"), rules.lines.to_string(), INK);
                stat(
                    p,
                    (365.0, 444.0),
                    tr("Primato"),
                    grouped(records.blocks_best),
                    DIM,
                );
                p.text((640.0, 780.0), 12.5, hex(DIM), Align::Center, false, tr("← → muovi · ↑ ruota · Z ruota indietro · ↓ scendi · Spazio lascia cadere · C riserva"));
            }
            Layer::Dialog => {
                let line = (trf(tr, "Punti {}", &[&grouped(rules.score)]), INK);
                if self.paused {
                    let best = best_line(tr, false, records.blocks_best);
                    draw_stop(p, tr, mouse, ("In pausa", INK), [line, best], true);
                } else if rules.over {
                    let best = best_line(tr, self.new_record, records.blocks_best);
                    draw_stop(p, tr, mouse, ("Il pozzo è pieno", RED), [line, best], false);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shape_has_four_cells_in_every_turn() {
        for kind in 0..7 {
            for turn in 0..4 {
                assert_eq!(cells(kind, turn).count(), 4, "{kind}/{turn}");
            }
        }
    }

    #[test]
    fn each_bag_holds_all_seven_pieces() {
        let mut rules = Rules::new(4);
        let mut seen = vec![rules.piece.kind];
        for _ in 0..13 {
            seen.push(rules.draw());
        }
        for bag in seen.chunks(7) {
            let mut bag = bag.to_vec();
            bag.sort_unstable();
            assert_eq!(bag, (0..7).collect::<Vec<_>>());
        }
    }

    #[test]
    fn four_rows_clear_together_and_the_stack_falls() {
        let mut rules = Rules::new(1);
        for y in ALL - 4..ALL {
            for x in 1..COLS {
                rules.grid[y][x] = Some(1);
            }
        }
        rules.grid[ALL - 5][5] = Some(3);
        rules.piece = Piece::new(0);
        assert!(rules.rotate(true));
        while rules.try_move(-1, 0) {}
        let events = rules.slam();
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::Cleared(rows, 800, 1, false) if rows.len() == 4))
        );
        assert_eq!(rules.lines, 4);
        assert_eq!(rules.grid[ALL - 1][5], Some(3), "la pila non è scesa");
        assert!(rules.grid[ALL - 1][4].is_none());
    }

    #[test]
    fn rotation_kicks_off_the_wall_and_back() {
        let mut rules = Rules::new(1);
        rules.piece = Piece {
            kind: 0,
            turn: 1,
            x: -2,
            y: 8,
        };
        assert!(rules.fits(rules.piece));
        assert!(rules.rotate(true), "l'asta contro il muro non ruota");
        assert!(rules.fits(rules.piece));
        for kind in 0..7 {
            rules.piece = Piece {
                kind,
                turn: 0,
                x: 3,
                y: 8,
            };
            let start = rules.piece;
            assert!(rules.rotate(true) && rules.rotate(false));
            assert_eq!(rules.piece, start);
        }
    }

    #[test]
    fn a_resting_piece_locks_and_a_full_well_ends() {
        let mut rules = Rules::new(2);
        let mut over = false;
        for _ in 0..60 * 400 {
            over |= rules.tick(1.0 / 60.0, true).contains(&Event::Over);
        }
        assert!(over && rules.over);
    }

    #[test]
    fn hold_swaps_once_per_piece() {
        let mut rules = Rules::new(2);
        let first = rules.piece.kind;
        rules.swap();
        let second = rules.piece.kind;
        rules.swap();
        assert_eq!((rules.hold, rules.piece.kind), (Some(first), second));
        rules.slam();
        rules.swap();
        assert_eq!(rules.piece.kind, first);
    }

    #[test]
    fn starting_level_applies_to_level_score_and_pace() {
        let one = Rules::with_level(1, 1);
        let five = Rules::with_level(1, 5);
        assert_eq!((one.level(), five.level()), (1, 5));
        assert!(
            five.pace() < one.pace(),
            "il livello 5 deve cadere più in fretta"
        );
        let mut rules = Rules::with_level(2, 5);
        rules.lines = 10;
        assert_eq!(rules.level(), 6);
        assert!(Rules::with_level(2, 99).level() <= MAX_START_LEVEL);
    }

    #[test]
    fn new_game_asks_the_starting_level_again() {
        fn tr(text: &'static str) -> String {
            text.to_string()
        }
        let mut records = Records::default();
        let mut ctx = Ctx::idle(tr, &mut records);
        let mut blocks = Blocks::new_state(7, false);
        assert!(!blocks.setup);
        blocks.stop(Stop::Again, &mut ctx);
        assert!(
            blocks.setup,
            "nuova partita deve riaprire la scelta del livello"
        );
        assert_eq!(
            blocks.start_level, 7,
            "il livello precedente resta preselezionato"
        );
        assert!(!blocks.paused);
    }
}
