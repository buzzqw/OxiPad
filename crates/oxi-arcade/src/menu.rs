//! La scelta dei giochi e la schermata di caricamento.

use crate::Translate;
use crate::assets::{Assets, Glow};
use crate::game::{Ctx, Game, Id, Input, Key, Next, grouped, trf};
use crate::paint::{
    Align, Button, DIM, GOLD, H, INK, LEAF, Layer, Painter, Rect, W, hex, hexa, rect,
};
use crate::records::Records;
use crate::rng::Rng;
use crate::td::map::{Map, Theme};
use crate::terrain::{self, Ground};

const GAMES: [(Id, &str, &str); 4] = [
    (
        Id::Tower,
        "La difesa del castello",
        "Torri, orde e magie su mappe sempre nuove",
    ),
    (
        Id::Snake,
        "Il serpente",
        "Frutti magici in un giardino pieno di rocce",
    ),
    (
        Id::Blocks,
        "Il pozzo di gemme",
        "Incastra i pezzi, riempi le righe",
    ),
    (Id::G2048, "2048", "Unisci le tessere uguali"),
];

pub struct Menu {
    map: Map,
    /// Partite lasciate a metà.
    parked: Vec<Id>,
    /// Quanto è sollevata ogni carta, 0..1.
    lift: [f32; 4],
    keyed: Option<usize>,
    clock: f32,
}

fn card(i: usize) -> Rect {
    rect(66.0 + 292.0 * i as f32, 226.0, 272.0, 396.0)
}

fn close_button(tr: Translate) -> Button<()> {
    Button::new((), rect(520.0, 700.0, 240.0, 48.0), tr("Torna all'editor"))
}

impl Menu {
    pub fn new(parked: Vec<Id>) -> Self {
        let mut rng = Rng::new(Rng::seed_now());
        let theme = Theme::ALL[rng.below(4)];
        Self {
            map: Map::generate(rng.next(), theme),
            parked,
            lift: [0.0; 4],
            keyed: None,
            clock: 0.0,
        }
    }
}

impl Game for Menu {
    fn tick(&mut self, dt: f32, ctx: &mut Ctx) {
        self.clock += dt;
        for (i, lift) in self.lift.iter_mut().enumerate() {
            let on = card(i).has(ctx.mouse) || self.keyed == Some(i);
            let goal = if on { 1.0 } else { 0.0 };
            *lift += (goal - *lift) * (dt * 14.0).min(1.0);
        }
    }

    fn input(&mut self, input: &Input, ctx: &mut Ctx) {
        match input {
            Input::Move => self.keyed = None,
            Input::Click => {
                if let Some(i) = (0..4).find(|i| card(*i).has(ctx.mouse)) {
                    ctx.next = Next::Play(GAMES[i].0);
                } else if close_button(ctx.tr).r.has(ctx.mouse) {
                    ctx.next = Next::Close;
                }
            }
            Input::Key(Key::Left | Key::A) => {
                self.keyed = Some(self.keyed.map_or(3, |i| (i + 3) % 4));
            }
            Input::Key(Key::Right | Key::D) => {
                self.keyed = Some(self.keyed.map_or(0, |i| (i + 1) % 4));
            }
            Input::Key(Key::Enter | Key::Space) => {
                if let Some(i) = self.keyed {
                    ctx.next = Next::Play(GAMES[i].0);
                }
            }
            Input::Key(Key::Char(c @ '1'..='4')) => {
                ctx.next = Next::Play(GAMES[*c as usize - '1' as usize].0);
            }
            _ => {}
        }
    }

    fn escape(&mut self) -> bool {
        false
    }

    fn moving(&self) -> bool {
        true
    }

    fn pointing(&self, mouse: (f32, f32), tr: Translate) -> bool {
        (0..4).any(|i| card(i).has(mouse)) || close_button(tr).r.has(mouse)
    }

    fn over(&self) -> bool {
        true
    }

    fn want(&mut self, assets: &mut Assets) {
        let key = terrain::battle_key(&self.map);
        if assets.ground(key).is_none() {
            assets.ask_ground(Ground::Battle(Box::new(self.map.clone())));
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
        match layer {
            Layer::Ground => {
                p.flood_gradient(hex(0x26_30_48), hex(0x14_12_1E));
                let sway = 18.0 * (self.clock * 0.12).sin();
                p.ground(terrain::battle_key(&self.map), (64.0 + sway, 86.0), 64.0);
            }
            Layer::Marks => {
                p.flood(hexa(0x0A_08_14, 0.74));
                for (i, lift) in self.lift.iter().enumerate() {
                    let r = card(i);
                    let r = rect(r.x, r.y - 12.0 * lift, r.w, r.h);
                    p.panel(r, 20.0);
                    let art = rect(r.x + 14.0, r.y + 14.0, r.w - 28.0, 230.0);
                    let (top, bottom) = [
                        (0x6E_A8_D8, 0x5C_90_3C),
                        (0x9C_D4_6A, 0x3E_7A_30),
                        (0x3A_2A_6C, 0x16_10_30),
                        (0xC8_7C_48, 0x5A_30_28),
                    ][i];
                    p.round_gradient(art, 12.0, hex(top), hex(bottom));
                    if *lift > 0.02 {
                        p.outline(r, 20.0, 3.0, hexa(GOLD, *lift));
                    }
                }
            }
            Layer::Sprites => {
                for (i, lift) in self.lift.iter().enumerate() {
                    let r = card(i);
                    self.draw_art(p, i, (r.center().0, r.y + 129.0 - 12.0 * lift));
                }
            }
            Layer::Effects => {}
            Layer::Panels => {
                p.text(
                    (640.0, 96.0),
                    54.0,
                    hex(GOLD),
                    Align::Center,
                    true,
                    tr("La sala giochi segreta"),
                );
                p.text(
                    (640.0, 154.0),
                    18.0,
                    hex(INK),
                    Align::Center,
                    false,
                    tr("Il testo aspetta qui sotto, esattamente com'era"),
                );
                for (i, (id, name, about)) in GAMES.into_iter().enumerate() {
                    let r = card(i);
                    let (x, y) = (r.center().0, r.y - 12.0 * self.lift[i]);
                    let title = tr(name);
                    let size = (330.0 / title.chars().count().max(1) as f32 * 1.35).min(24.0);
                    p.text((x, y + 272.0), size, hex(INK), Align::Center, true, title);
                    for (k, line) in wrap(&tr(about), 32).into_iter().enumerate() {
                        p.text(
                            (x, y + 302.0 + 19.0 * k as f32),
                            14.0,
                            hex(DIM),
                            Align::Center,
                            false,
                            line,
                        );
                    }
                    let best = match id {
                        Id::Tower => records.tower_score,
                        Id::Snake => records.snake_best,
                        Id::Blocks => records.blocks_best,
                        Id::G2048 => records.g2048_best,
                    };
                    if best > 0 {
                        let line = trf(tr, "Primato: {}", &[&grouped(best)]);
                        p.text((x, y + 350.0), 15.0, hex(GOLD), Align::Center, true, line);
                    }
                    if self.parked.contains(&id) {
                        p.text(
                            (x, y + 375.0),
                            14.0,
                            hex(LEAF),
                            Align::Center,
                            true,
                            tr("Partita in sospeso: riprendi"),
                        );
                    }
                }
                close_button(tr).draw(p, mouse);
            }
            Layer::Dialog => {}
        }
    }
}

impl Menu {
    fn draw_art(&self, p: &mut Painter, game: usize, c: (f32, f32)) {
        let t = self.clock;
        match game {
            0 => {
                p.sprite("castle", 0, (c.0 + 8.0, c.1 + 62.0), 76.0, 1.0);
                let aim = ((t * 0.8).sin() * 1.6 + 6.0).rem_euclid(16.0) as usize % 16;
                p.sprite("dragon3", aim, (c.0 - 78.0, c.1 + 88.0), 58.0, 1.0);
                p.sprite(
                    "ballista3",
                    (aim + 14) % 16,
                    (c.0 + 82.0, c.1 + 92.0),
                    54.0,
                    1.0,
                );
                let step = (t * 9.0) as usize % 8;
                p.sprite("skeleton", 16 + step, (c.0 - 14.0, c.1 + 104.0), 52.0, 1.0);
                p.sprite(
                    "knight",
                    16 + (step + 3) % 8,
                    (c.0 + 28.0, c.1 + 100.0),
                    52.0,
                    1.0,
                );
            }
            1 => {
                for i in (1..26).rev() {
                    let f = i as f32;
                    let at = |f: f32| {
                        let x = c.0 + 74.0 - f * 6.6;
                        (x, c.1 + 26.0 + 44.0 * (f * 0.30 - t * 2.2).sin())
                    };
                    let size = (f - 14.0).max(0.0) as usize * 7 / 12;
                    let frame = size.min(7) * 2 + usize::from(i % 6 >= 3);
                    p.sprite("snake_bead", frame, at(f), 66.0, 1.0);
                }
                let y = c.1 + 26.0 + 44.0 * (-t * 2.2).sin();
                p.sprite("snake_head", 0, (c.0 + 76.0, y), 66.0, 1.0);
                p.sprite("fruit", 0, (c.0 + 88.0, c.1 - 46.0), 78.0, 1.0);
                p.sprite("fruit", 4, (c.0 - 84.0, c.1 - 50.0), 64.0, 1.0);
            }
            2 => {
                p.glow(Glow::Violet, c, 130.0, 120.0, 0.7);
                const WALL: [&str; 7] = [
                    "...22...", "...22...", "........", "0...4...", "03.144.6", "0331146.",
                    "0315566.",
                ];
                for (y, row) in WALL.iter().enumerate() {
                    let fall = if y < 2 { 10.0 * (t * 1.6).sin() } else { 0.0 };
                    for (x, cell) in row.chars().enumerate() {
                        if let Some(color) = cell.to_digit(10) {
                            let at = (
                                c.0 + (x as f32 - 3.5) * 28.0,
                                c.1 + (y as f32 - 3.0) * 28.0 + fall,
                            );
                            p.sprite("gem", color as usize, at, 28.0, 1.0);
                        }
                    }
                }
            }
            _ => {
                for (i, (dx, dy)) in [(-52.0, -52.0), (52.0, -52.0), (-52.0, 52.0), (52.0, 52.0)]
                    .into_iter()
                    .enumerate()
                {
                    let beat = 1.0 + 0.03 * (t * 2.0 + i as f32 * 1.5).sin();
                    let at = (c.0 + dx, c.1 + dy);
                    p.sprite("tile", [0, 3, 6, 10][i], at, 94.0 * beat, 1.0);
                    let ink = if i == 0 { 0x5A_44_34 } else { 0xFF_FF_FF };
                    let label = ["2", "16", "128", "2048"][i];
                    p.text(
                        (at.0, at.1 - 2.0),
                        40.0 - 4.0 * label.len() as f32,
                        hex(ink),
                        Align::Center,
                        true,
                        label,
                    );
                }
            }
        }
    }
}

/// Va a capo per parole; le lingue senza spazi si spezzano a metà.
fn wrap(text: &str, most: usize) -> Vec<String> {
    let wide = |s: &str| {
        s.chars()
            .map(|c| {
                if c.is_ascii() {
                    1
                } else {
                    1 + usize::from(c as u32 > 0x2E80)
                }
            })
            .sum::<usize>()
    };
    let mut lines = vec![String::new()];
    let words: Vec<String> = if text.contains(' ') {
        text.split_inclusive(' ').map(str::to_string).collect()
    } else {
        text.chars().map(String::from).collect()
    };
    for word in words {
        let last = lines.len() - 1;
        if !lines[last].is_empty() && wide(&lines[last]) + wide(word.trim_end()) > most {
            lines.push(word);
        } else {
            lines[last].push_str(&word);
        }
    }
    lines
}

/// Mentre gli sprite si decodificano: un attimo.
pub fn loading(layer: Layer, p: &mut Painter, tr: Translate) {
    match layer {
        Layer::Ground => p.flood_gradient(hex(0x26_30_48), hex(0x14_12_1E)),
        Layer::Panels => {
            p.text(
                (W / 2.0, H / 2.0 - 40.0),
                26.0,
                hex(GOLD),
                Align::Center,
                true,
                tr("Si aprono le porte…"),
            );
            let done = p.assets.progress();
            p.bar(rect(W / 2.0 - 160.0, H / 2.0, 320.0, 10.0), done, hex(GOLD));
        }
        _ => {}
    }
}
