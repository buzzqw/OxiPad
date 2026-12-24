//! 2048: tessere che scivolano e si fondono, con annulla.

use crate::Translate;
use crate::assets::Glow;
use crate::game::{
    Ctx, Game, Input, Key, Next, Stop, best_line, draw_stop, grouped, stat, stop_buttons, trf,
};
use crate::paint::{
    Align, Button, DIM, Floaters, GOLD, H, INK, Layer, Painter, RED, Sparks, W, hex, hexa, rect,
};
use crate::records::Records;
use crate::rng::Rng;

const N: usize = 4;
const CELL: f32 = 140.0;
const BOARD: (f32, f32) = (360.0, 130.0);
/// Durata dello scivolamento e del rimbalzo, in secondi.
const SLIDE: f32 = 0.10;
const POP: f32 = 0.16;

/// Esponenti: 0 vuoto, 1 = 2, 2 = 4…
type Grid = [[u8; N]; N];
type Cell = (usize, usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dir {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Slide {
    grid: Grid,
    /// `(valore, da, a)` per ogni tessera, ferme comprese.
    moves: Vec<(u8, Cell, Cell)>,
    merged: Vec<Cell>,
    points: u32,
}

/// Dove va ogni tessera; `None` se non si muove nulla.
fn slide(grid: &Grid, dir: Dir) -> Option<Slide> {
    let mut out = Slide::default();
    for lane in 0..N {
        // Le celle della corsia, dal bordo verso cui si spinge.
        let cell = |i: usize| match dir {
            Dir::Left => (i, lane),
            Dir::Right => (N - 1 - i, lane),
            Dir::Up => (lane, i),
            Dir::Down => (lane, N - 1 - i),
        };
        let mut next = 0;
        let mut open = false;
        for i in 0..N {
            let (x, y) = cell(i);
            let value = grid[y][x];
            if value == 0 {
                continue;
            }
            let last = cell(next.max(1) - 1);
            if open && out.grid[last.1][last.0] == value {
                out.grid[last.1][last.0] = value + 1;
                out.points += 1 << (value + 1);
                out.merged.push(last);
                out.moves.push((value, (x, y), last));
                open = false;
            } else {
                let to = cell(next);
                out.grid[to.1][to.0] = value;
                out.moves.push((value, (x, y), to));
                next += 1;
                open = true;
            }
        }
    }
    (out.grid != *grid).then_some(out)
}

fn stuck(grid: &Grid) -> bool {
    [Dir::Left, Dir::Right, Dir::Up, Dir::Down]
        .iter()
        .all(|dir| slide(grid, *dir).is_none())
}

fn highest(grid: &Grid) -> u8 {
    grid.iter().flatten().copied().max().unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Undo,
    New,
}

pub struct G2048 {
    grid: Grid,
    score: u32,
    best: u32,
    /// Fino a cinque mosse da annullare.
    past: Vec<(Grid, u32)>,
    moves: Vec<(u8, Cell, Cell)>,
    merged: Vec<Cell>,
    born: Vec<Cell>,
    age: f32,
    clock: f32,
    /// Una mossa arrivata durante lo scivolamento.
    queued: Option<Dir>,
    /// Il 2048 è già stato festeggiato.
    won: bool,
    paused: bool,
    lost: bool,
    ended_for: f32,
    new_record: bool,
    sparks: Sparks,
    floaters: Floaters,
    rng: Rng,
}

fn center(x: f32, y: f32) -> (f32, f32) {
    (BOARD.0 + (x + 0.5) * CELL, BOARD.1 + (y + 0.5) * CELL)
}

impl G2048 {
    pub fn new(best: u32) -> Self {
        let mut game = Self {
            grid: Grid::default(),
            score: 0,
            best,
            past: Vec::new(),
            moves: Vec::new(),
            merged: Vec::new(),
            born: Vec::new(),
            age: SLIDE,
            clock: 0.0,
            queued: None,
            won: false,
            paused: false,
            lost: false,
            ended_for: 0.0,
            new_record: false,
            sparks: Sparks::default(),
            floaters: Floaters::default(),
            rng: Rng::new(Rng::seed_now()),
        };
        game.spawn();
        game.spawn();
        game
    }

    fn spawn(&mut self) {
        let empty: Vec<Cell> = (0..N)
            .flat_map(|y| (0..N).map(move |x| (x, y)))
            .filter(|(x, y)| self.grid[*y][*x] == 0)
            .collect();
        if empty.is_empty() {
            return;
        }
        let at = empty[self.rng.below(empty.len())];
        self.grid[at.1][at.0] = if self.rng.unit() < 0.9 { 1 } else { 2 };
        self.born.push(at);
    }

    fn push(&mut self, dir: Dir, ctx: &mut Ctx) {
        if self.lost {
            return;
        }
        if self.age < SLIDE {
            self.queued = Some(dir);
            return;
        }
        let Some(moved) = slide(&self.grid, dir) else {
            return;
        };
        self.past.push((self.grid, self.score));
        if self.past.len() > 5 {
            self.past.remove(0);
        }
        self.grid = moved.grid;
        self.moves = moved.moves;
        self.merged = moved.merged;
        self.born.clear();
        self.score += moved.points;
        self.age = 0.0;
        for (x, y) in self.merged.clone() {
            let value = self.grid[y][x];
            let at = center(x as f32, y as f32);
            let count = 4 + 2 * value as usize;
            let speed = 110.0 + 14.0 * f32::from(value);
            let glow = if value >= 9 { Glow::Gold } else { Glow::White };
            self.sparks
                .burst(&mut self.rng, glow, at, count, speed, 11.0);
            if value == 11 && !self.won {
                self.won = true;
                self.sparks
                    .burst(&mut self.rng, Glow::Fire, at, 60, 420.0, 26.0);
                self.sparks
                    .burst(&mut self.rng, Glow::Gold, at, 80, 520.0, 20.0);
                self.floaters
                    .add((640.0, 360.0), (ctx.tr)("Hai fatto 2048!"), GOLD, 64.0);
            }
        }
        if moved.points > 0 {
            let text = format!("+{}", grouped(moved.points));
            self.floaters.add((218.0, 270.0), text, GOLD, 24.0);
        }
        self.spawn();
        self.new_record |= ctx.records.raise(|r| &mut r.g2048_best, self.score);
        ctx.records
            .raise(|r| &mut r.g2048_tile, 1 << highest(&self.grid));
        self.best = ctx.records.g2048_best;
        if stuck(&self.grid) {
            self.lost = true;
            ctx.records.save();
        }
    }

    fn undo(&mut self) {
        if let Some((grid, score)) = self.past.pop() {
            self.grid = grid;
            self.score = score;
            self.moves.clear();
            self.merged.clear();
            self.born.clear();
            self.age = SLIDE + POP;
            self.queued = None;
            self.lost = false;
            self.ended_for = 0.0;
        }
    }

    fn ended(&self) -> bool {
        self.lost && self.ended_for > 0.9
    }

    fn buttons(&self, tr: Translate) -> Vec<Button<Act>> {
        vec![
            Button::new(
                Act::Undo,
                rect(118.0, 480.0, 200.0, 46.0),
                tr("Annulla (U)"),
            )
            .enabled(!self.past.is_empty()),
            Button::new(
                Act::New,
                rect(118.0, 538.0, 200.0, 46.0),
                tr("Nuova partita"),
            ),
        ]
    }

    fn stop(&mut self, act: Stop, ctx: &mut Ctx) {
        match act {
            Stop::Resume => self.paused = false,
            Stop::Again => *self = Self::new(self.best),
            Stop::Menu => ctx.next = Next::Menu,
            Stop::Close => ctx.next = Next::Close,
        }
    }
}

impl Game for G2048 {
    fn tick(&mut self, dt: f32, ctx: &mut Ctx) {
        self.clock += dt;
        if self.paused {
            return;
        }
        self.age += dt;
        self.sparks.tick(dt);
        self.floaters.tick(dt);
        if self.lost {
            self.ended_for += dt;
        }
        if self.age >= SLIDE
            && let Some(dir) = self.queued.take()
        {
            self.push(dir, ctx);
        }
    }

    fn input(&mut self, input: &Input, ctx: &mut Ctx) {
        let stopped = self.paused || self.ended();
        match input {
            Input::Click if stopped => {
                let hit = stop_buttons(ctx.tr, self.paused)
                    .into_iter()
                    .find(|b| b.r.has(ctx.mouse));
                if let Some(b) = hit {
                    self.stop(b.id, ctx);
                }
            }
            Input::Click => {
                let hit = self
                    .buttons(ctx.tr)
                    .into_iter()
                    .find(|b| b.enabled && b.r.has(ctx.mouse));
                match hit.map(|b| b.id) {
                    Some(Act::Undo) => self.undo(),
                    Some(Act::New) => self.stop(Stop::Again, ctx),
                    None => {}
                }
            }
            Input::Key(Key::Space | Key::Enter) if stopped => {
                let act = if self.paused {
                    Stop::Resume
                } else {
                    Stop::Again
                };
                self.stop(act, ctx);
            }
            Input::Key(Key::Char('p')) if !self.lost => self.paused = !self.paused,
            Input::Key(Key::Char('u' | 'z')) if !self.paused => self.undo(),
            Input::Key(key) if !stopped => match key {
                Key::Left | Key::A => self.push(Dir::Left, ctx),
                Key::Right | Key::D => self.push(Dir::Right, ctx),
                Key::Up | Key::W => self.push(Dir::Up, ctx),
                Key::Down | Key::S => self.push(Dir::Down, ctx),
                _ => {}
            },
            _ => {}
        }
    }

    fn escape(&mut self) -> bool {
        let live = !self.paused && !self.lost;
        self.paused |= live;
        live
    }

    fn moving(&self) -> bool {
        !self.paused
            && (self.age < SLIDE + POP
                || !self.sparks.is_empty()
                || !self.floaters.is_empty()
                || (self.lost && !self.ended()))
    }

    fn pointing(&self, mouse: (f32, f32), tr: Translate) -> bool {
        if self.paused || self.ended() {
            stop_buttons(tr, self.paused).iter().any(|b| b.r.has(mouse))
        } else {
            self.buttons(tr).iter().any(|b| b.enabled && b.r.has(mouse))
        }
    }

    fn over(&self) -> bool {
        self.lost
    }

    fn draw(
        &self,
        layer: Layer,
        p: &mut Painter,
        tr: Translate,
        mouse: (f32, f32),
        records: &Records,
    ) {
        let board = rect(BOARD.0, BOARD.1, CELL * N as f32, CELL * N as f32);
        match layer {
            Layer::Ground => {
                p.flood_gradient(hex(0x5A_3A_2C), hex(0x24_18_22));
                for (i, glow) in [Glow::Amber, Glow::Violet, Glow::Amber, Glow::Violet]
                    .iter()
                    .enumerate()
                {
                    let x = W * (0.12 + 0.26 * i as f32);
                    let y = H * if i % 2 == 0 { 0.2 } else { 0.85 };
                    p.glow(*glow, (x, y), 440.0, 360.0, 0.26);
                }
            }
            Layer::Marks => {
                p.panel(board.grow(16.0), 22.0);
                for y in 0..N {
                    for x in 0..N {
                        let c = center(x as f32, y as f32);
                        let r = rect(c.0 - CELL / 2.0, c.1 - CELL / 2.0, CELL, CELL).grow(-6.0);
                        p.round(r, 14.0, hexa(0, 0.35));
                        p.outline(r, 14.0, 1.0, hexa(0xFF_FF_FF, 0.06));
                    }
                }
            }
            Layer::Sprites => {
                if self.age < SLIDE && !self.moves.is_empty() {
                    let t = self.age / SLIDE;
                    let t = t * (2.0 - t);
                    for (value, from, to) in &self.moves {
                        let x = from.0 as f32 + (to.0 as f32 - from.0 as f32) * t;
                        let y = from.1 as f32 + (to.1 as f32 - from.1 as f32) * t;
                        draw_tile(p, *value, center(x, y), 1.0);
                    }
                    return;
                }
                let t = ((self.age - SLIDE) / POP).clamp(0.0, 1.0);
                for (y, row) in self.grid.iter().enumerate() {
                    for (x, value) in row.iter().enumerate().filter(|(_, v)| **v > 0) {
                        let size = if self.merged.contains(&(x, y)) {
                            1.0 + 0.16 * (t * std::f32::consts::PI).sin()
                        } else if self.born.contains(&(x, y)) {
                            0.2 + 0.8 * t * (2.0 - t)
                        } else {
                            1.0
                        };
                        draw_tile(p, *value, center(x as f32, y as f32), size);
                    }
                }
            }
            Layer::Effects => {
                self.sparks.draw(p);
                self.floaters.draw(p);
            }
            Layer::Panels => {
                p.text((640.0, 64.0), 52.0, hex(GOLD), Align::Center, true, "2048");
                p.panel(rect(118.0, 200.0, 200.0, 250.0), 14.0);
                stat(p, (218.0, 230.0), tr("Punti"), grouped(self.score), GOLD);
                stat(
                    p,
                    (218.0, 306.0),
                    tr("Primato"),
                    grouped(records.g2048_best),
                    INK,
                );
                stat(
                    p,
                    (218.0, 382.0),
                    tr("Tessera più alta"),
                    grouped(records.g2048_tile),
                    INK,
                );
                for b in self.buttons(tr) {
                    b.draw(p, mouse);
                }
                p.text(
                    (640.0, 744.0),
                    14.0,
                    hex(DIM),
                    Align::Center,
                    false,
                    tr("Frecce o WASD: spingi le tessere, unisci quelle uguali"),
                );
            }
            Layer::Dialog => {
                let line = (trf(tr, "Punti {}", &[&grouped(self.score)]), INK);
                if self.paused {
                    let best = best_line(tr, false, records.g2048_best);
                    draw_stop(p, tr, mouse, ("In pausa", INK), [line, best], true);
                } else if self.ended() {
                    let best = best_line(tr, self.new_record, records.g2048_best);
                    draw_stop(
                        p,
                        tr,
                        mouse,
                        ("Nessuna mossa rimasta", RED),
                        [line, best],
                        false,
                    );
                }
            }
        }
    }
}

fn draw_tile(p: &mut Painter, value: u8, at: (f32, f32), size: f32) {
    let frame = (value as usize - 1).min(12);
    p.sprite("tile", frame, at, (CELL - 10.0) * size, 1.0);
    let label = (1u32 << value).to_string();
    let body = [58.0, 58.0, 58.0, 50.0, 40.0, 33.0][label.len().min(6) - 1] * size;
    // Scritta scura sulle tessere chiare.
    let color = if value <= 2 || value == 12 {
        0x5A_44_34
    } else {
        0xFF_FF_FF
    };
    p.text(
        (at.0, at.1 - 4.0),
        body,
        hex(color),
        Align::Center,
        true,
        label,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_merge_once_per_move_from_the_pushed_edge() {
        let mut grid = Grid::default();
        grid[0] = [1, 1, 1, 1];
        grid[1] = [1, 1, 2, 0];
        grid[2] = [0, 3, 0, 3];
        let left = slide(&grid, Dir::Left).expect("si muove");
        assert_eq!(left.grid[0], [2, 2, 0, 0]);
        assert_eq!(left.grid[1], [2, 2, 0, 0], "fusione a catena");
        assert_eq!(left.grid[2], [4, 0, 0, 0]);
        assert_eq!(left.points, 4 + 4 + 4 + 16);
        let right = slide(&grid, Dir::Right).expect("si muove");
        assert_eq!(right.grid[1], [0, 0, 2, 2]);
        let mut tall = Grid::default();
        for (row, value) in tall.iter_mut().zip([1, 0, 1, 2]) {
            row[3] = value;
        }
        let down = slide(&tall, Dir::Down).expect("si muove");
        assert_eq!([down.grid[2][3], down.grid[3][3]], [2, 2]);
    }

    #[test]
    fn a_full_board_without_pairs_is_stuck() {
        let grid = [[1, 2, 1, 2], [2, 1, 2, 1], [1, 2, 1, 2], [2, 1, 2, 1]];
        assert!(stuck(&grid));
        let mut open = grid;
        open[0][0] = 2;
        assert!(!stuck(&open));
    }

    #[test]
    fn undo_gives_back_grid_and_score() {
        let mut game = G2048::new(0);
        game.grid = Grid::default();
        game.grid[0] = [1, 1, 0, 0];
        let before = game.grid;
        let mut records = Records::default();
        let mut ctx = Ctx::idle(|s| s.to_string(), &mut records);
        game.push(Dir::Left, &mut ctx);
        assert_eq!((game.score, game.grid[0][0]), (4, 2));
        game.undo();
        assert_eq!((game.score, game.grid), (0, before));
    }
}
