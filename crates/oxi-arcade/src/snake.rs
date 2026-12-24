//! Snake in un giardino recintato: movimento continuo, frutti speciali,
//! rocce che spuntano a ogni livello.

use crate::Translate;
use crate::assets::{Assets, Glow};
use crate::game::{
    Ctx, Game, Input, Key, Next, Stop, best_line, draw_stop, grouped, stop_buttons, trf,
};
use crate::paint::{
    Align, DIM, Floaters, GOLD, INK, LEAF, Layer, Painter, RED, Sparks, hex, hexa, rect,
};
use crate::records::Records;
use crate::rng::Rng;
use crate::terrain::{Ground, SQUASH};
use std::collections::VecDeque;
use std::f32::consts::TAU;

const COLS: i32 = 22;
const ROWS: i32 = 14;
/// Punti virtuali per riquadro e angolo del campo.
const CELL: f32 = 44.0;
const FIELD: (f32, f32) = (156.0, 130.0);
const GROUND_CELL: f32 = 64.0;
type Cell = (i32, i32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fruit {
    Apple,
    Golden,
    Mushroom,
    Gem,
    Grapes,
}

impl Fruit {
    fn frame(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone)]
struct Food {
    fruit: Fruit,
    cell: Cell,
    /// Secondi che restano; infinito per la mela.
    left: f32,
    age: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Event {
    Ate(Fruit, Cell, u32),
    LevelUp(u32),
    Died,
}

/// Regole, senza grafica.
struct Rules {
    /// Dalla testa alla coda; l'ultima cella lasciata sta in `left`.
    body: VecDeque<Cell>,
    left: Cell,
    dir: Cell,
    turns: VecDeque<Cell>,
    grow: u32,
    foods: Vec<Food>,
    rocks: Vec<Cell>,
    score: u32,
    eaten: u32,
    level: u32,
    /// Frazione di passo compiuta.
    t: f32,
    ghost: f32,
    double: f32,
    dead: bool,
    started: bool,
    rng: Rng,
}

impl Rules {
    fn new(seed: u64) -> Self {
        let mut rules = Self {
            body: (0..4).map(|i| (6 - i, ROWS / 2)).collect(),
            left: (2, ROWS / 2),
            dir: (1, 0),
            turns: VecDeque::new(),
            grow: 0,
            foods: Vec::new(),
            rocks: Vec::new(),
            score: 0,
            eaten: 0,
            level: 1,
            t: 0.0,
            ghost: 0.0,
            double: 0.0,
            dead: false,
            started: false,
            rng: Rng::new(seed),
        };
        rules.place(Fruit::Apple, f32::INFINITY);
        rules.foods[0].age = 1.0;
        rules
    }

    fn period(&self) -> f32 {
        (0.150 - 0.008 * self.level.min(10) as f32).max(0.07)
    }

    fn free(&self, cell: Cell) -> bool {
        !self.body.contains(&cell)
            && !self.rocks.contains(&cell)
            && self.foods.iter().all(|f| f.cell != cell)
    }

    /// Una cella libera a caso, lontana dalla testa se `far`.
    fn spot(&mut self, far: i32) -> Option<Cell> {
        let head = self.body[0];
        let cells: Vec<Cell> = (0..ROWS)
            .flat_map(|r| (0..COLS).map(move |c| (c, r)))
            .filter(|c| self.free(*c))
            .filter(|c| (c.0 - head.0).abs() + (c.1 - head.1).abs() >= far)
            .collect();
        (!cells.is_empty()).then(|| cells[self.rng.below(cells.len())])
    }

    fn place(&mut self, fruit: Fruit, left: f32) {
        if let Some(cell) = self.spot(3) {
            self.foods.push(Food {
                fruit,
                cell,
                left,
                age: 0.0,
            });
        }
    }

    /// Una roccia non deve mai chiudere un vicolo cieco: niente altre
    /// rocce né muri nelle otto celle attorno.
    fn add_rock(&mut self) {
        for _ in 0..60 {
            let Some(cell) = self.spot(6) else { return };
            let open = cell.0 > 1 && cell.1 > 1 && cell.0 < COLS - 2 && cell.1 < ROWS - 2;
            let alone = self
                .rocks
                .iter()
                .all(|r| (r.0 - cell.0).abs() > 1 || (r.1 - cell.1).abs() > 1);
            if open && alone {
                self.rocks.push(cell);
                return;
            }
        }
    }

    fn turn(&mut self, dir: Cell) {
        self.started = true;
        let last = self.turns.back().copied().unwrap_or(self.dir);
        let reverse = last.0 + dir.0 == 0 && last.1 + dir.1 == 0;
        if dir != last && !reverse && self.turns.len() < 3 {
            self.turns.push_back(dir);
        }
    }

    fn tick(&mut self, dt: f32) -> Vec<Event> {
        let mut events = Vec::new();
        if self.dead || !self.started {
            return events;
        }
        self.ghost = (self.ghost - dt).max(0.0);
        self.double = (self.double - dt).max(0.0);
        for food in &mut self.foods {
            food.left -= dt;
            food.age += dt;
        }
        self.foods.retain(|f| f.left > 0.0);
        self.t += dt / self.period();
        while self.t >= 1.0 && !self.dead {
            self.t -= 1.0;
            self.step(&mut events);
        }
        events
    }

    fn step(&mut self, events: &mut Vec<Event>) {
        if let Some(dir) = self.turns.pop_front() {
            self.dir = dir;
        }
        let next = (self.body[0].0 + self.dir.0, self.body[0].1 + self.dir.1);
        let outside = next.0 < 0 || next.1 < 0 || next.0 >= COLS || next.1 >= ROWS;
        // La coda si sposta: la sua cella è libera se non si cresce.
        let solid = self.body.len() - usize::from(self.grow == 0);
        let bites = self.ghost <= 0.0
            && (self.body.iter().take(solid).any(|c| *c == next) || self.rocks.contains(&next));
        if outside || bites {
            self.dead = true;
            self.t = 1.0;
            events.push(Event::Died);
            return;
        }
        self.body.push_front(next);
        if self.grow > 0 {
            self.grow -= 1;
            self.left = self.body[self.body.len() - 1];
        } else {
            self.left = self.body.pop_back().unwrap_or(next);
        }
        let Some(at) = self.foods.iter().position(|f| f.cell == next) else {
            return;
        };
        let fruit = self.foods.swap_remove(at).fruit;
        let twice = if self.double > 0.0 { 2 } else { 1 };
        let points = twice
            * match fruit {
                Fruit::Apple => 10 + 2 * (self.level - 1),
                Fruit::Golden => 60,
                Fruit::Mushroom => 15,
                Fruit::Gem => 25,
                Fruit::Grapes => 20,
            };
        self.score += points;
        events.push(Event::Ate(fruit, next, points));
        match fruit {
            Fruit::Apple => {
                self.grow += 1;
                self.eaten += 1;
                self.place(Fruit::Apple, f32::INFINITY);
                if self.eaten.is_multiple_of(4) {
                    let special = [Fruit::Golden, Fruit::Mushroom, Fruit::Gem, Fruit::Grapes];
                    let pick = special[self.rng.below(4)];
                    self.place(pick, 8.0);
                }
                if self.eaten.is_multiple_of(8) {
                    self.level += 1;
                    self.add_rock();
                    self.add_rock();
                    events.push(Event::LevelUp(self.level));
                }
            }
            Fruit::Golden => self.grow += 2,
            Fruit::Mushroom => {
                for _ in 0..4 {
                    if self.body.len() > 4 {
                        self.left = self.body.pop_back().unwrap_or(next);
                    }
                }
            }
            Fruit::Gem => self.ghost = 7.0,
            Fruit::Grapes => self.double = 12.0,
        }
    }

    /// Punto a `behind` celle dalla testa, lungo il corpo.
    fn along(&self, behind: f32) -> (f32, f32) {
        let t = if self.started { self.t.min(1.0) } else { 1.0 };
        let f = (1.0 - t + behind).max(0.0);
        let i = f.floor() as usize;
        let cell = |i: usize| {
            let c = self.body.get(i).copied().unwrap_or(self.left);
            (c.0 as f32 + 0.5, c.1 as f32 + 0.5)
        };
        let (a, b, k) = (cell(i), cell(i + 1), f.fract());
        (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)
    }
}

pub struct Snake {
    rules: Rules,
    paused: bool,
    clock: f32,
    shake: f32,
    angle: f32,
    /// Da quanto la serpe è morta: gli anelli scoppiano uno a uno.
    fallen: f32,
    sparks: Sparks,
    floaters: Floaters,
    new_record: bool,
    waiting: bool,
    rng: Rng,
}

fn garden() -> Ground {
    Ground::Garden {
        x: (FIELD.0 - 64.0) / GROUND_CELL,
        y: (FIELD.1 - 86.0) / (GROUND_CELL * SQUASH),
        cell: CELL / GROUND_CELL,
        cols: COLS,
        rows: ROWS,
    }
}

impl Snake {
    pub fn new() -> Self {
        Self {
            rules: Rules::new(Rng::seed_now()),
            paused: false,
            clock: 0.0,
            shake: 0.0,
            angle: 0.0,
            fallen: 0.0,
            sparks: Sparks::default(),
            floaters: Floaters::default(),
            new_record: false,
            waiting: true,
            rng: Rng::new(Rng::seed_now() ^ 5),
        }
    }

    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        let k = self.shake * self.shake * 9.0;
        (
            FIELD.0 + x * CELL + k * (self.clock * 70.0).sin(),
            FIELD.1 + y * CELL * SQUASH + k * (self.clock * 55.0).cos(),
        )
    }

    fn ended(&self) -> bool {
        self.rules.dead && self.fallen > 1.3
    }

    fn stop(&mut self, act: Stop, ctx: &mut Ctx) {
        match act {
            Stop::Resume => self.paused = false,
            Stop::Again => {
                let waiting = self.waiting;
                *self = Self {
                    waiting,
                    ..Self::new()
                };
            }
            Stop::Menu => ctx.next = Next::Menu,
            Stop::Close => ctx.next = Next::Close,
        }
    }
}

impl Game for Snake {
    fn tick(&mut self, dt: f32, ctx: &mut Ctx) {
        self.clock += dt;
        if self.paused {
            return;
        }
        self.sparks.tick(dt);
        self.floaters.tick(dt);
        self.shake = (self.shake - dt * 2.5).max(0.0);
        for event in self.rules.tick(dt) {
            match event {
                Event::Ate(fruit, cell, points) => {
                    let at = self.at(cell.0 as f32 + 0.5, cell.1 as f32 + 0.3);
                    let (glow, color) = match fruit {
                        Fruit::Apple => (Glow::Red, INK),
                        Fruit::Golden => (Glow::Gold, GOLD),
                        Fruit::Mushroom => (Glow::White, INK),
                        Fruit::Gem => (Glow::Ice, 0x8C_DC_FF),
                        Fruit::Grapes => (Glow::Arcane, 0xD8_A0_FF),
                    };
                    self.sparks.burst(&mut self.rng, glow, at, 16, 150.0, 12.0);
                    let text = match fruit {
                        Fruit::Gem => (ctx.tr)("Fantasma!"),
                        Fruit::Grapes => (ctx.tr)("Punti doppi!"),
                        Fruit::Mushroom => (ctx.tr)("Più corta!"),
                        _ => format!("+{points}"),
                    };
                    self.floaters.add((at.0, at.1 - 18.0), text, color, 21.0);
                }
                Event::LevelUp(level) => {
                    let text = trf(ctx.tr, "Livello {}", &[&level]);
                    self.floaters.add((640.0, 380.0), text, GOLD, 44.0);
                }
                Event::Died => {
                    self.shake = 1.0;
                    let score = self.rules.score;
                    self.new_record = ctx.records.raise(|r| &mut r.snake_best, score);
                    ctx.records.save();
                }
            }
        }
        if self.rules.dead {
            let before = self.fallen;
            self.fallen += dt;
            let n = self.rules.body.len() as f32;
            // Una scintilla per anello, dalla testa alla coda.
            let (from, to) = (before / 1.2 * n, (self.fallen / 1.2 * n).min(n));
            for i in from.ceil() as usize..to.ceil().max(0.0) as usize {
                let (x, y) = self.rules.along(i as f32);
                let at = self.at(x, y);
                self.sparks
                    .burst(&mut self.rng, Glow::Green, at, 7, 120.0, 13.0);
            }
        }
        let want = (self.rules.dir.1 as f32).atan2(self.rules.dir.0 as f32);
        let turn = crate::td::sim::wrap(want - self.angle);
        self.angle += turn * (dt * 18.0).min(1.0);
    }

    fn input(&mut self, input: &Input, ctx: &mut Ctx) {
        match input {
            Input::Blur if self.rules.started && !self.rules.dead => self.paused = true,
            Input::Click if self.paused || self.ended() => {
                let hit = stop_buttons(ctx.tr, self.paused)
                    .into_iter()
                    .find(|b| b.r.has(ctx.mouse));
                if let Some(b) = hit {
                    self.stop(b.id, ctx);
                }
            }
            Input::Key(Key::Space | Key::Enter | Key::Char('p')) => {
                if self.ended() {
                    self.stop(Stop::Again, ctx);
                } else if !self.rules.dead && self.rules.started {
                    self.paused = !self.paused;
                }
            }
            Input::Key(key) if !self.paused => {
                let dir = match key {
                    Key::Left | Key::A => (-1, 0),
                    Key::Right | Key::D => (1, 0),
                    Key::Up | Key::W => (0, -1),
                    Key::Down | Key::S => (0, 1),
                    _ => return,
                };
                self.rules.turn(dir);
            }
            _ => {}
        }
    }

    fn escape(&mut self) -> bool {
        let pause = !self.paused && !self.rules.dead && self.rules.started;
        self.paused |= pause;
        pause
    }

    fn moving(&self) -> bool {
        self.waiting || (!self.paused && !self.ended())
    }

    fn pointing(&self, mouse: (f32, f32), tr: Translate) -> bool {
        (self.paused || self.ended())
            && stop_buttons(tr, self.paused).iter().any(|b| b.r.has(mouse))
    }

    fn over(&self) -> bool {
        self.rules.dead
    }

    fn want(&mut self, assets: &mut Assets) {
        let key = garden().key();
        self.waiting = assets.ground(key).is_none();
        if self.waiting {
            assets.ask_ground(garden());
        } else {
            assets.keep_grounds(&[key]);
        }
    }

    fn draw(
        &self,
        layer: Layer,
        p: &mut Painter,
        tr: Translate,
        mouse: (f32, f32),
        records: &Records,
    ) {
        let rules = &self.rules;
        match layer {
            Layer::Ground => {
                p.flood(hex(0x2A_4A_24));
                let o = self.at(0.0, 0.0);
                let shift = (o.0 - FIELD.0, o.1 - FIELD.1);
                p.ground(
                    garden().key(),
                    (64.0 + shift.0, 86.0 + shift.1),
                    GROUND_CELL,
                );
            }
            Layer::Marks => {
                for f in &rules.foods {
                    let c = self.at(f.cell.0 as f32 + 0.5, f.cell.1 as f32 + 0.5);
                    if f.fruit != Fruit::Apple {
                        // Il cerchio si chiude col tempo che resta.
                        let r = CELL * 0.62 * (f.left / 8.0).clamp(0.0, 1.0);
                        p.oval_line(c.0, c.1, r, r * SQUASH, 2.5, hexa(GOLD, 0.8));
                    }
                }
            }
            Layer::Sprites => self.draw_sprites(p),
            Layer::Effects => {
                self.sparks.draw(p);
                self.floaters.draw(p);
            }
            Layer::Panels => {
                p.panel(rect(300.0, 14.0, 680.0, 50.0), 14.0);
                let slots = [
                    ("star", grouped(rules.score), 330.0, GOLD),
                    (
                        "heart",
                        trf(tr, "Lunghezza {}", &[&rules.body.len()]),
                        500.0,
                        INK,
                    ),
                    ("skull", trf(tr, "Livello {}", &[&rules.level]), 740.0, INK),
                ];
                for (icon, text, x, color) in slots {
                    p.sprite(icon, 0, (x, 39.0), 32.0, 1.0);
                    p.text((x + 24.0, 39.0), 19.0, hex(color), Align::Left, true, text);
                }
                let mut y = 90.0;
                for (left, most, label, color) in [
                    (rules.ghost, 7.0, "Fantasma!", 0x68_C8_FF),
                    (rules.double, 12.0, "Punti doppi!", 0xB8_70_FF),
                ] {
                    if left > 0.0 {
                        p.text(
                            (1130.0, y - 16.0),
                            14.0,
                            hex(INK),
                            Align::Center,
                            true,
                            tr(label),
                        );
                        p.bar(rect(1060.0, y, 140.0, 8.0), left / most, hex(color));
                        y += 44.0;
                    }
                }
                if !rules.started {
                    p.round(
                        rect(390.0, 486.0, 500.0, 92.0),
                        18.0,
                        hexa(0x10_14_10, 0.82),
                    );
                    p.text(
                        (640.0, 518.0),
                        26.0,
                        hex(GOLD),
                        Align::Center,
                        true,
                        tr("Premi una freccia per partire"),
                    );
                    p.text(
                        (640.0, 554.0),
                        14.0,
                        hex(DIM),
                        Align::Center,
                        false,
                        tr("Frecce o WASD · Spazio pausa"),
                    );
                }
            }
            Layer::Dialog => {
                let line = (trf(tr, "Punti {}", &[&grouped(rules.score)]), INK);
                if self.paused {
                    let best = best_line(tr, false, records.snake_best);
                    draw_stop(p, tr, mouse, ("In pausa", INK), [line, best], true);
                } else if self.ended() {
                    let best = best_line(tr, self.new_record, records.snake_best);
                    let color = if self.new_record { LEAF } else { RED };
                    draw_stop(
                        p,
                        tr,
                        mouse,
                        ("Fine della corsa", color),
                        [line, best],
                        false,
                    );
                }
            }
        }
    }
}

/// `(profondità, foglio, fotogramma, posizione, scala, opacità)`.
type Item = (f32, &'static str, usize, (f32, f32), f32, f32);

impl Snake {
    fn draw_sprites(&self, p: &mut Painter) {
        let rules = &self.rules;
        let mut items: Vec<Item> = Vec::new();
        for (i, rock) in rules.rocks.iter().enumerate() {
            let at = (rock.0 as f32 + 0.5, rock.1 as f32 + 0.62);
            items.push((at.1, "props", 4, at, 0.95 + 0.1 * (i % 3) as f32, 1.0));
        }
        for food in &rules.foods {
            let pop = 1.0 - (1.0 - food.age * 4.0).max(0.0).powi(2);
            let beat = 1.0 + 0.06 * (self.clock * 5.0 + food.cell.0 as f32).sin();
            let blink = if food.left < 2.0 && (self.clock * 8.0).sin() < 0.0 {
                0.35
            } else {
                1.0
            };
            let at = (food.cell.0 as f32 + 0.5, food.cell.1 as f32 + 0.72);
            items.push((
                at.1,
                "fruit",
                food.fruit.frame(),
                at,
                1.15 * pop * beat,
                blink,
            ));
        }
        let length = rules.body.len() as f32 - 1.0;
        let gone = if rules.dead {
            self.fallen / 1.2 * (length + 1.0)
        } else {
            -1.0
        };
        let ghost = if rules.ghost > 0.0 {
            0.45 + 0.15 * (self.clock * 9.0).sin()
        } else {
            1.0
        };
        let mut behind = 0.34;
        let mut n = 0;
        while behind <= length {
            if behind > gone {
                let at = rules.along(behind);
                // Gli ultimi due riquadri si assottigliano.
                let thin = ((2.2 - (length - behind)) / 2.2).clamp(0.0, 1.0);
                let size = (thin * 7.0).round() as usize;
                let dark = usize::from(n % 6 >= 3);
                let wave = 1.0 + 0.03 * (self.clock * 8.0 - behind * 2.0).sin();
                items.push((at.1, "snake_bead", size * 2 + dark, at, 1.12 * wave, ghost));
            }
            behind += 0.17;
            n += 1;
        }
        if gone < 0.0 {
            let at = rules.along(0.0);
            let frame = (self.angle / TAU * 16.0).round().rem_euclid(16.0) as usize % 16;
            items.push((at.1 + 0.12, "snake_head", frame, at, 1.12, ghost));
        }
        // Cespugli attorno al recinto.
        for i in 0..26 {
            let x = -3.4 + i as f32 * 1.13;
            for (y, k) in [(-2.1, i), (ROWS as f32 + 2.5, i + 3)] {
                let y = y + 0.35 * (i as f32 * 2.4).sin();
                items.push((y, "props", [0, 1, 5, 2, 3, 5][k % 6], (x, y), 1.35, 1.0));
            }
        }
        items.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, sheet, frame, at, scale, opacity) in items {
            p.sprite(sheet, frame, self.at(at.0, at.1), CELL * scale, opacity);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(rules: &mut Rules, steps: usize) -> Vec<Event> {
        let mut events = Vec::new();
        for _ in 0..steps {
            rules.step(&mut events);
        }
        events
    }

    #[test]
    fn it_waits_grows_and_never_turns_back() {
        let mut rules = Rules::new(1);
        assert!(rules.tick(1.0).is_empty());
        assert_eq!(rules.body[0], (6, 7), "ferma finché non si parte");
        rules.foods.clear();
        rules.foods.push(Food {
            fruit: Fruit::Apple,
            cell: (7, 7),
            left: f32::INFINITY,
            age: 0.0,
        });
        rules.turn((-1, 0));
        assert!(rules.turns.is_empty(), "inversione accettata");
        let events = run(&mut rules, 2);
        assert_eq!(events, [Event::Ate(Fruit::Apple, (7, 7), 10)]);
        assert_eq!(rules.body.len(), 5);
    }

    #[test]
    fn walls_and_its_own_body_are_deadly_but_the_moving_tail_is_not() {
        let mut rules = Rules::new(1);
        rules.foods.clear();
        run(&mut rules, COLS as usize);
        assert!(rules.dead);
        let mut rules = Rules::new(1);
        rules.foods.clear();
        // Un quadrato di quattro celle: la testa segue la coda.
        for dir in [(0, 1), (-1, 0), (0, -1), (1, 0), (0, 1)] {
            rules.turn(dir);
        }
        rules.turns = [(0, 1), (-1, 0), (0, -1), (1, 0), (0, 1)].into();
        run(&mut rules, 5);
        assert!(!rules.dead);
        rules.grow = 9;
        rules.turns = [(-1, 0), (0, -1), (1, 0)].into();
        run(&mut rules, 4);
        assert!(rules.dead);
    }

    #[test]
    fn rocks_never_make_a_dead_end() {
        let mut rules = Rules::new(3);
        for _ in 0..40 {
            rules.add_rock();
        }
        for (i, a) in rules.rocks.iter().enumerate() {
            assert!(a.0 > 1 && a.1 > 1 && a.0 < COLS - 2 && a.1 < ROWS - 2);
            for b in &rules.rocks[..i] {
                assert!((a.0 - b.0).abs() > 1 || (a.1 - b.1).abs() > 1);
            }
        }
    }
}
