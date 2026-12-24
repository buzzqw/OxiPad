//! Terreni procedurali: rilievo, luce radente, ombre, strada lastricata,
//! acqua. Un pixel dell'immagine è un punto del suolo.

use crate::render_math::ground_light;
use crate::td::map::{COLS, Map, ROWS, Theme, Tile};
use crate::v3::{V3, cells, fbm, hash2, noise, rgb, smooth, v3};

/// Pixel per cella e schiacciamento verticale della vista.
pub const PX: f32 = 76.0;
pub const SQUASH: f32 = 0.829;
/// Rettangolo di mondo coperto dall'immagine, in celle.
pub const X0: f32 = -6.0;
pub const X1: f32 = COLS as f32 + 6.0;
pub const Y0: f32 = -2.4;
pub const Y1: f32 = ROWS as f32 + 4.0;

pub enum Ground {
    /// Campo del Tower Defense.
    Battle(Box<Map>),
    /// Prato di Snake: `cols`×`rows` riquadri da `cell` celle, con
    /// l'angolo in `(x, y)`.
    Garden {
        x: f32,
        y: f32,
        cell: f32,
        cols: i32,
        rows: i32,
    },
}

impl Ground {
    pub fn key(&self) -> u64 {
        match self {
            Ground::Battle(map) => battle_key(map),
            Ground::Garden { .. } => 1,
        }
    }
}

pub fn battle_key(map: &Map) -> u64 {
    map.seed
        .wrapping_mul(32)
        .wrapping_add(2 + map.theme as u64 * 4 + map.length as u64)
}

struct Look {
    low: u32,
    high: u32,
    spot: u32,
    road: [u32; 2],
    mortar: u32,
    bank: u32,
    water: [u32; 2],
    flowers: [u32; 3],
    bloom: f32,
}

fn look(theme: Theme) -> Look {
    match theme {
        Theme::Meadow => Look {
            low: 0x46_7A_34,
            high: 0x74_9E_48,
            spot: 0x58_88_3C,
            road: [0xC9_A8_78, 0xA8_88_60],
            mortar: 0x7A_5C_3C,
            bank: 0x6E_4A_2C,
            water: [0x1C_78_A8, 0x54_C4_D8],
            flowers: [0xFF_F4_E0, 0xFF_D2_3C, 0xF0_70_90],
            bloom: 0.10,
        },
        Theme::Desert => Look {
            low: 0xC8_96_54,
            high: 0xEC_C8_86,
            spot: 0xDC_AE_6A,
            road: [0xA8_72_48, 0x8C_5C_3C],
            mortar: 0x6A_42_2A,
            bank: 0x9A_64_38,
            water: [0x18_80_90, 0x60_D8_C8],
            flowers: [0x8A_9A_48, 0xB8_80_48, 0xF6_E0_B0],
            bloom: 0.05,
        },
        Theme::Snow => Look {
            low: 0xB8_CC_E4,
            high: 0xF2_F7_FF,
            spot: 0xD6_E4_F4,
            road: [0x8C_94_A8, 0x70_78_90],
            mortar: 0x4C_54_6C,
            bank: 0x74_84_A0,
            water: [0x4A_9C_CC, 0xB0_E4_F8],
            flowers: [0xFF_FF_FF, 0xA8_C4_E4, 0x88_A8_D0],
            bloom: 0.06,
        },
        Theme::Volcano => Look {
            low: 0x34_2A_2E,
            high: 0x5E_4C_4C,
            spot: 0x46_38_3C,
            road: [0x8E_80_7C, 0x70_62_62],
            mortar: 0x34_28_2A,
            bank: 0x26_1C_20,
            water: [0xE8_48_08, 0xFF_C0_30],
            flowers: [0xFF_7A_20, 0x7A_6A_68, 0x20_18_1C],
            bloom: 0.035,
        },
    }
}

/// Distanza dalla strada, campionata su una griglia rada e interpolata.
struct Field {
    w: usize,
    step: f32,
    data: Vec<f32>,
}

impl Field {
    fn new(line: &[(f32, f32)]) -> Self {
        Self::new_lines(std::slice::from_ref(&line.to_vec()))
    }

    fn new_lines(lines: &[Vec<(f32, f32)>]) -> Self {
        let step = 0.125;
        let w = ((X1 - X0) / step) as usize + 2;
        let h = ((Y1 - Y0) / step) as usize + 2;
        let mut data = Vec::with_capacity(w * h);
        for j in 0..h {
            for i in 0..w {
                let p = (X0 + i as f32 * step, Y0 + j as f32 * step);
                let mut best = 99.0f32;
                for line in lines {
                    for s in line.windows(2) {
                        let (ab, ap) = (
                            (s[1].0 - s[0].0, s[1].1 - s[0].1),
                            (p.0 - s[0].0, p.1 - s[0].1),
                        );
                        let t = ((ap.0 * ab.0 + ap.1 * ab.1)
                            / (ab.0 * ab.0 + ab.1 * ab.1).max(1e-9))
                        .clamp(0.0, 1.0);
                        let d = (ap.0 - ab.0 * t).powi(2) + (ap.1 - ab.1 * t).powi(2);
                        best = best.min(d);
                    }
                }
                data.push(best.sqrt());
            }
        }
        Self { w, step, data }
    }

    fn at(&self, x: f32, y: f32) -> f32 {
        let (u, v) = ((x - X0) / self.step, (y - Y0) / self.step);
        let (i, j) = (u.max(0.0) as usize, v.max(0.0) as usize);
        let (fu, fv) = (u - i as f32, v - j as f32);
        let g = |i: usize, j: usize| self.data.get(j * self.w + i).copied().unwrap_or(9.0);
        let top = g(i, j) + (g(i + 1, j) - g(i, j)) * fu;
        let low = g(i, j + 1) + (g(i + 1, j + 1) - g(i, j + 1)) * fu;
        top + (low - top) * fv
    }
}

/// Un punto del suolo: quota, colore, lucentezza, luce propria.
#[derive(Clone, Copy, Default)]
struct Spot {
    h: f32,
    color: V3,
    gloss: f32,
    glow: f32,
}

fn battle(map: &Map, look: &Look, road: &Field, ponds: &[(f32, f32)], x: f32, y: f32) -> Spot {
    let seed = map.seed as u32;
    let broad = fbm(x * 0.55, y * 0.55, seed, 4);
    let fine = fbm(x * 5.0, y * 5.0, seed ^ 7, 3);
    // Fili d'erba: rumore allungato in verticale.
    let blades = noise(x * 34.0, y * 13.0, seed ^ 9);
    let mut h = 0.16 * broad + 0.035 * fine + 0.022 * blades;
    let base = rgb(look.low).mix(
        rgb(look.high),
        smooth(0.25, 0.75, broad * 0.75 + fine * 0.25),
    );
    let patch = smooth(0.52, 0.66, fbm(x * 1.3 + 40.0, y * 1.3, seed ^ 3, 3));
    let mut color = base.mix(rgb(look.spot), patch * 0.7) * (0.80 + 0.40 * blades);
    let mut gloss = 0.0;
    let mut glow = 0.0;
    if map.theme == Theme::Desert {
        // Increspature del vento.
        let wave = (x * 7.0 + y * 16.0 + 5.0 * noise(x * 0.9, y * 0.9, seed)).sin();
        h += 0.016 * wave;
    }
    if map.theme == Theme::Volcano {
        // Crepe incandescenti lontano dalla strada.
        let (edge, _) = cells(x * 0.75, y * 0.75, seed ^ 21);
        let vein =
            (1.0 - smooth(0.0, 0.05, edge)) * smooth(0.55, 0.7, fbm(x * 0.4, y * 0.4, seed ^ 5, 3));
        color = color.mix(rgb(0xFF_60_10), vein);
        glow += vein * 1.6;
        h -= vein * 0.05;
    }
    // Fiori, sassolini, ciuffi: un seme per casella da un quarto.
    let (gx, gy) = ((x * 4.0).floor(), (y * 4.0).floor());
    let roll = hash2(gx as i32, gy as i32, seed ^ 31);
    if roll < look.bloom {
        let cx = (gx + 0.3 + 0.4 * hash2(gx as i32, gy as i32, seed ^ 32)) / 4.0;
        let cy = (gy + 0.3 + 0.4 * hash2(gx as i32, gy as i32, seed ^ 33)) / 4.0;
        let (dx, dy) = (x - cx, y - cy);
        let r = (dx * dx + dy * dy).sqrt();
        let petals = 0.040 + 0.012 * (dy.atan2(dx) * 5.0).cos();
        let pick = (roll / look.bloom * 3.0) as usize;
        if r < petals {
            color = if r < 0.014 && map.theme == Theme::Meadow {
                rgb(0xF0_A0_20)
            } else {
                rgb(look.flowers[pick.min(2)])
            };
            h += 0.05;
        }
    }

    // Strada: lastre consumate con bordo di pietre.
    let ragged = 0.05 * (noise(x * 4.0, y * 4.0, seed ^ 11) - 0.5);
    let d = road.at(x, y) + ragged;
    let inside = 1.0 - smooth(0.36, 0.44, d);
    if inside > 0.0 {
        let (edge, id) = cells(x * 4.2, y * 4.2, seed ^ 13);
        let slab = smooth(0.03, 0.16, edge);
        let stone = rgb(look.road[0]).mix(rgb(look.road[1]), id) * (0.82 + 0.36 * fine);
        let worn = smooth(0.32, 0.05, d) * 0.35;
        let paving = rgb(look.mortar)
            .mix(stone, slab)
            .mix(rgb(look.road[0]) * 0.95, worn);
        color = color.mix(paving, inside);
        h = h * (1.0 - inside) + inside * (0.02 + 0.045 * slab + 0.018 * id);
        gloss = 0.12 * inside * slab;
    }
    // Scarpata e cordolo.
    let rim = smooth(0.36, 0.42, d) * (1.0 - smooth(0.46, 0.54, d));
    let (edge, id) = cells(x * 5.5 + 9.0, y * 5.5, seed ^ 17);
    let kerb = rim * smooth(0.05, 0.15, edge);
    color = color.mix(rgb(look.bank).mix(rgb(look.road[1]), id * 0.8), rim * 0.85);
    h += 0.07 * kerb;
    // Erba calpestata accanto alla strada.
    color = color * (1.0 - 0.22 * (1.0 - smooth(0.5, 0.95, d)) * (1.0 - inside));

    // Laghetti (lava nel vulcano, ghiaccio fra le nevi).
    if !ponds.is_empty() {
        // Le caselle si fondono in un solo specchio: la somma cresce verso
        // il centro del lago, non di ogni casella.
        let sum: f32 = ponds
            .iter()
            .map(|(px, py)| (-2.2 * ((x - px).powi(2) + (y - py).powi(2))).exp())
            .sum();
        let mut shore = (0.52 - sum) * 0.6;
        shore += 0.10 * (fbm(x * 2.2, y * 2.2, seed ^ 19, 3) - 0.5);
        let wet = 1.0 - smooth(-0.03, 0.02, shore);
        let sand = (1.0 - smooth(0.02, 0.16, shore)) * (1.0 - wet);
        color = color.mix(rgb(look.bank) * 1.3, sand * 0.8);
        h -= 0.10 * (1.0 - smooth(-0.05, 0.15, shore));
        if wet > 0.0 {
            let deep = smooth(0.0, -0.45, shore);
            let ripple = fbm(x * 6.0, y * 9.0, seed ^ 23, 2);
            let mut water = rgb(look.water[1]).mix(rgb(look.water[0]), deep);
            if map.theme == Theme::Volcano {
                let (edge, _) = cells(x * 2.6, y * 2.6, seed ^ 25);
                let crust = smooth(0.06, 0.25, edge);
                water = rgb(0xFF_A0_20).mix(rgb(0x5A_18_0C), crust * 0.85);
                glow = 1.3 * (1.0 - crust) + 0.15;
            } else {
                gloss = 0.9;
            }
            let foam = 1.0 - smooth(0.0, -0.06, shore);
            if map.theme != Theme::Volcano {
                water = water.mix(v3(0.9, 0.95, 1.0), foam * 0.6);
            }
            color = color.mix(water, wet);
            h = h * (1.0 - wet) + wet * (-0.06 + 0.02 * ripple);
        }
    }
    Spot {
        h,
        color,
        gloss,
        glow,
    }
}

fn garden(area: (f32, f32, f32, i32, i32), x: f32, y: f32) -> Spot {
    let (gx, gy, cell, cols, rows) = area;
    let (u, v) = ((x - gx) / cell, (y - gy) / cell);
    let (w, hh) = (cols as f32, rows as f32);
    let blades = noise(x * 36.0, y * 14.0, 5);
    let fine = fbm(x * 5.0, y * 5.0, 7, 3);
    let broad = fbm(x * 0.5, y * 0.5, 3, 3);
    // Distanza dal bordo del campo, positiva fuori.
    let out = (-u).max(u - w).max(-v).max(v - hh);
    if out < 0.0 {
        // Prato rasato a scacchi.
        let light = (u.floor() + v.floor()).rem_euclid(2.0) < 0.5;
        let base = if light {
            rgb(0x7C_A8_40)
        } else {
            rgb(0x68_98_36)
        };
        return Spot {
            h: 0.02 * blades + 0.02 * fine,
            color: base * (0.88 + 0.2 * blades + 0.08 * fine),
            ..Spot::default()
        };
    }
    if out < 0.95 {
        // Muretto di pietre squadrate.
        let along = if (-u).max(u - w) > (-v).max(v - hh) {
            v
        } else {
            u
        };
        let (row, k) = (
            if out < 0.48 { 0.0 } else { 0.5 },
            if out < 0.48 { out } else { out - 0.48 },
        );
        let s = along * 0.62 + row;
        let id = hash2(s.floor() as i32, (row * 2.0) as i32, 77);
        let edge = (s - s.floor()).min(1.0 - (s - s.floor())) / 0.62;
        let joint = smooth(0.0, 0.10, edge.min(k).min(0.47 - k));
        let stone = rgb(0xB8_AE_A0).mix(rgb(0x8E_84_7A), id) * (0.85 + 0.3 * fine);
        return Spot {
            h: 0.26 * joint + 0.03 * fine,
            color: rgb(0x4E_44_3A).mix(stone, joint),
            gloss: 0.08,
            glow: 0.0,
        };
    }
    let color = rgb(0x35_70_28).mix(rgb(0x6A_9E_3A), smooth(0.25, 0.75, broad));
    Spot {
        h: 0.14 * broad + 0.03 * blades,
        color: color * (0.8 + 0.4 * blades),
        ..Spot::default()
    }
}

/// Larghezza, altezza e RGBA del terreno.
pub fn paint(ground: &Ground) -> (u32, u32, Vec<u8>) {
    let w = ((X1 - X0) * PX) as usize;
    let h = ((Y1 - Y0) * PX * SQUASH) as usize;
    let (map, field, ponds) = match ground {
        Ground::Battle(map) => {
            let mut lines = Vec::new();
            let mut line = map.line.clone();
            // La strada prosegue fuori dal campo, oltre il portale.
            line.insert(0, (X0 - 1.0, line[0].1));
            lines.push(line);
            if let Some(mut branch) = map.branch_line.clone() {
                branch.insert(0, (X0 - 1.0, branch[0].1));
                lines.push(branch);
            }
            let ponds = (0..ROWS)
                .flat_map(|r| (0..COLS).map(move |c| (c, r)))
                .filter(|cell| map.tile(*cell) == Some(Tile::Water))
                .map(|(c, r)| (c as f32 + 0.5, r as f32 + 0.5))
                .collect();
            (Some(map), Field::new_lines(&lines), ponds)
        }
        Ground::Garden { .. } => (None, Field::new(&[]), Vec::new()),
    };
    let look = look(map.map_or(Theme::Meadow, |m| m.theme));
    let spot = |i: usize, j: usize| {
        let (x, y) = (
            X0 + (i as f32 + 0.5) / PX,
            Y0 + (j as f32 + 0.5) / (PX * SQUASH),
        );
        match ground {
            Ground::Battle(map) => battle(map, &look, &field, &ponds, x, y),
            Ground::Garden {
                x: gx,
                y: gy,
                cell,
                cols,
                rows,
            } => garden((*gx, *gy, *cell, *cols, *rows), x, y),
        }
    };
    let mut spots = vec![Spot::default(); w * h];
    in_bands(&mut spots, w, |j, row| {
        for (i, out) in row.iter_mut().enumerate() {
            *out = spot(i, j);
        }
    });
    let height = |i: usize, j: usize| spots[j.min(h - 1) * w + i.min(w - 1)].h;
    let mut data = vec![[0u8; 4]; w * h];
    in_bands(&mut data, w, |j, row| {
        for (i, out) in row.iter_mut().enumerate() {
            let s = spots[j * w + i];
            let dx = (height(i + 1, j) - height(i.saturating_sub(1), j)) * PX * 0.5;
            let dy = (height(i, j + 1) - height(i, j.saturating_sub(1))) * PX * SQUASH * 0.5;
            let n = v3(-dx, -dy, 1.0).norm();
            // Ombra: si cammina verso il sole finché qualcosa lo copre.
            let mut shadow = 1.0f32;
            for step in 1..=10 {
                let far = step as f32 * 2.2;
                let (si, sj) = (i as f32 - 0.86 * far, j as f32 + 0.36 * far);
                if si < 0.0 || sj >= h as f32 {
                    break;
                }
                let over = height(si as usize, sj as usize) - s.h - far / PX * 1.35;
                shadow = shadow.min(1.0 - (over * 22.0).clamp(0.0, 0.75));
            }
            // Conca: quanto stanno più in alto i dintorni.
            let around = [(5, 0), (-5, 0), (0, 4), (0, -4)]
                .iter()
                .map(|(a, b)| {
                    height(
                        i.saturating_add_signed(*a as isize),
                        j.saturating_add_signed(*b as isize),
                    )
                })
                .sum::<f32>()
                / 4.0;
            let ao = (1.0 - (around - s.h).max(0.0) * 7.0).clamp(0.35, 1.0);
            let c = ground_light(s.color, n, shadow, ao, s.gloss) + s.color * s.glow;
            let c = crate::render_math::encode(c);
            *out = [c[0], c[1], c[2], 255];
        }
    });
    (w as u32, h as u32, data.into_flattened())
}

/// Righe divise fra pochi thread.
fn in_bands<T: Send>(data: &mut [T], w: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    let threads = std::thread::available_parallelism()
        .map_or(2, |n| n.get() / 2)
        .clamp(1, 6);
    let rows = data.len() / w;
    let band = rows.div_ceil(threads);
    std::thread::scope(|scope| {
        for (b, chunk) in data.chunks_mut(band * w).enumerate() {
            let f = &f;
            scope.spawn(move || {
                for (j, row) in chunk.chunks_mut(w).enumerate() {
                    f(b * band + j, row);
                }
            });
        }
    });
}
