//! Sprite dei giochi: immagini preparate da `tools/arcade-bake`, decodificati
//! su un thread all'apertura e liberati alla chiusura.

use crate::terrain::{self, Ground};
use iced::widget::image::Handle;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc;

const INDEX: &str = include_str!("../assets/index.txt");

macro_rules! sheets {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../assets/", $name, ".webp")))),*]
    };
}

const FILES: &[(&str, &[u8])] = sheets![
    "ballista1",
    "ballista2",
    "ballista3",
    "cannon1",
    "cannon2",
    "cannon3",
    "frost1",
    "frost2",
    "frost3",
    "storm1",
    "storm2",
    "storm3",
    "arcane1",
    "arcane2",
    "arcane3",
    "dragon1",
    "dragon2",
    "dragon3",
    "skeleton",
    "raider",
    "brute",
    "knight",
    "shaman",
    "warlord",
    "slime",
    "bat",
    "wyrm",
    "props",
    "castle",
    "portal",
    "snake_head",
    "snake_bead",
    "fruit",
    "gem",
    "tile",
    "coin",
    "heart",
    "star",
    "star_off",
    "skull",
    "meteor",
    "freeze",
    "ball",
];

/// Aloni di luce generati, per particelle e lampi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glow {
    Fire,
    Gold,
    Ice,
    Bolt,
    Arcane,
    Green,
    Smoke,
    Shadow,
    White,
    Red,
    /// Nebbie degli sfondi, senza cuore bianco.
    Violet,
    Azure,
    Amber,
}

const GLOWS: [(u32, f32, bool); 13] = [
    (0xFF_78_18, 1.0, false),
    (0xFF_CC_40, 1.0, false),
    (0x68_C8_FF, 0.9, false),
    (0x90_D0_FF, 1.3, false),
    (0xB8_58_FF, 1.0, false),
    (0x60_F0_70, 0.8, false),
    (0x8A_84_80, 0.0, true),
    (0x06_08_14, 0.0, true),
    (0xFF_FF_FF, 0.6, false),
    (0xFF_30_30, 0.5, false),
    (0x90_48_F0, 0.0, false),
    (0x38_80_F0, 0.0, false),
    (0xF0_90_30, 0.0, false),
];

#[derive(Debug, Clone)]
pub struct Sprite {
    pub handle: Handle,
    pub w: f32,
    pub h: f32,
    /// Dall'origine del modello all'angolo dell'immagine.
    pub ox: f32,
    pub oy: f32,
}

#[derive(Debug, Clone, Default)]
pub struct Sheet {
    /// Pixel per unità.
    pub scale: f32,
    pub frames: Vec<Sprite>,
}

enum Ready {
    Sheet(&'static str, Sheet),
    Ground(u64, Sprite),
}

pub struct Assets {
    sheets: HashMap<&'static str, Sheet>,
    glows: Vec<Sprite>,
    grounds: HashMap<u64, Sprite>,
    asked: Vec<u64>,
    send: mpsc::Sender<Ready>,
    incoming: mpsc::Receiver<Ready>,
    tinted: RefCell<HashMap<(&'static str, usize, u32), Sprite>>,
}

fn glow(hex: u32, core: f32, soft: bool) -> Sprite {
    const SIZE: u32 = 64;
    let half = SIZE as f32 / 2.0;
    let color = [(hex >> 16) & 255, (hex >> 8) & 255, hex & 255].map(|v| v as f32 / 255.0);
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (dx, dy) = (
                (x as f32 + 0.5 - half) / half,
                (y as f32 + 0.5 - half) / half,
            );
            let fall = (1.0 - (dx * dx + dy * dy).sqrt()).max(0.0);
            let a = if soft {
                (fall * 1.7).min(1.0) * 0.8
            } else {
                (fall * fall * (1.0 + core * fall)).min(1.0)
            };
            let white = (fall * core).powi(2).min(1.0);
            data.extend(color.map(|c| ((c + (1.0 - c) * white) * 255.0) as u8));
            data.push((a * 255.0) as u8);
        }
    }
    Sprite {
        handle: Handle::from_rgba(SIZE, SIZE, data),
        w: SIZE as f32,
        h: SIZE as f32,
        ox: -half,
        oy: -half,
    }
}

/// Riga d'indice: numeri separati da spazi.
fn numbers(line: &str) -> Vec<f32> {
    line.split(' ').filter_map(|v| v.parse().ok()).collect()
}

fn decode(name: &str, bytes: &[u8]) -> Sheet {
    let Ok(atlas) = image::load_from_memory_with_format(bytes, image::ImageFormat::WebP) else {
        return Sheet::default();
    };
    let atlas = atlas.into_rgba8();
    let mut lines = INDEX.lines().skip_while(|line| {
        line.strip_prefix('@')
            .and_then(|rest| rest.split(' ').next())
            != Some(name)
    });
    let head = numbers(lines.next().unwrap_or(""));
    let [scale, ax, ay] = head[..] else {
        return Sheet::default();
    };
    let frames = lines
        .take_while(|line| !line.starts_with('@'))
        .filter_map(|line| {
            let [x, y, w, h, tx, ty] = numbers(line)[..] else {
                return None;
            };
            let part = image::imageops::crop_imm(&atlas, x as u32, y as u32, w as u32, h as u32);
            Some(Sprite {
                handle: Handle::from_rgba(w as u32, h as u32, part.to_image().into_raw()),
                w,
                h,
                ox: tx - ax,
                oy: ty - ay,
            })
        })
        .collect();
    Sheet { scale, frames }
}

fn tint_pixels(pixels: &mut [u8], tint: u32) {
    let tr = ((tint >> 16) & 255) as f32 / 255.0;
    let tg = ((tint >> 8) & 255) as f32 / 255.0;
    let tb = (tint & 255) as f32 / 255.0;
    for px in pixels.as_chunks_mut::<4>().0 {
        let r = px[0] as f32 / 255.0;
        let g = px[1] as f32 / 255.0;
        let b = px[2] as f32 / 255.0;
        let lum = (0.30 * r + 0.59 * g + 0.11 * b).clamp(0.0, 1.0);
        let c = 0.82 * 1.28 * lum;
        px[0] = ((r * 0.18 + c * tr).clamp(0.0, 1.0) * 255.0) as u8;
        px[1] = ((g * 0.18 + c * tg).clamp(0.0, 1.0) * 255.0) as u8;
        px[2] = ((b * 0.18 + c * tb).clamp(0.0, 1.0) * 255.0) as u8;
    }
}

impl Default for Assets {
    fn default() -> Self {
        Self::load()
    }
}

impl Assets {
    pub fn load() -> Self {
        let (send, incoming) = mpsc::channel();
        let sender = send.clone();
        std::thread::spawn(move || {
            for (name, bytes) in FILES {
                if sender
                    .send(Ready::Sheet(name, decode(name, bytes)))
                    .is_err()
                {
                    return;
                }
            }
        });
        Self {
            sheets: HashMap::new(),
            glows: GLOWS.iter().map(|(c, k, s)| glow(*c, *k, *s)).collect(),
            grounds: HashMap::new(),
            asked: Vec::new(),
            send,
            incoming,
            tinted: RefCell::new(HashMap::new()),
        }
    }

    /// Nessuna immagine: la sala è chiusa.
    pub fn empty() -> Self {
        let (send, incoming) = mpsc::channel();
        Self {
            sheets: HashMap::new(),
            glows: Vec::new(),
            grounds: HashMap::new(),
            asked: Vec::new(),
            send,
            incoming,
            tinted: RefCell::new(HashMap::new()),
        }
    }

    /// Prende il terreno in uso da `other`; più d'uno (la scelta della
    /// mappa) non vale la memoria.
    pub fn with_ground_of(mut self, other: &mut Self) -> Self {
        if other.grounds.len() == 1 {
            self.grounds = std::mem::take(&mut other.grounds);
            self.asked = self.grounds.keys().copied().collect();
        }
        self
    }

    /// Raccoglie il lavoro pronto.
    pub fn poll(&mut self) {
        for ready in self.incoming.try_iter() {
            match ready {
                Ready::Sheet(name, sheet) => {
                    self.sheets.insert(name, sheet);
                }
                Ready::Ground(key, sprite) => {
                    self.grounds.insert(key, sprite);
                }
            }
        }
    }

    pub fn progress(&self) -> f32 {
        self.sheets.len() as f32 / FILES.len() as f32
    }

    pub fn ready(&self) -> bool {
        self.sheets.len() == FILES.len()
    }

    pub fn frame(&self, sheet: &str, index: usize) -> Option<(&Sprite, f32)> {
        let sheet = self.sheets.get(sheet)?;
        Some((sheet.frames.get(index)?, sheet.scale))
    }

    /// Copia colorata di un fotogramma, calcolata una volta e riusata:
    /// serve a distinguere mostri diversi che condividono lo stesso sprite.
    pub fn tinted_frame(
        &self,
        sheet: &'static str,
        index: usize,
        tint: u32,
    ) -> Option<(Sprite, f32)> {
        let (base, scale) = self.frame(sheet, index)?;
        let key = (sheet, index, tint);
        if let Some(sprite) = self.tinted.borrow().get(&key) {
            return Some((sprite.clone(), scale));
        }
        let Handle::Rgba {
            width,
            height,
            pixels,
            ..
        } = &base.handle
        else {
            return None;
        };
        let mut data = pixels.as_ref().to_vec();
        tint_pixels(&mut data, tint);
        let sprite = Sprite {
            handle: Handle::from_rgba(*width, *height, data),
            w: base.w,
            h: base.h,
            ox: base.ox,
            oy: base.oy,
        };
        self.tinted.borrow_mut().insert(key, sprite.clone());
        Some((sprite, scale))
    }

    pub fn glow(&self, glow: Glow) -> &Sprite {
        &self.glows[glow as usize]
    }

    /// Prepara in disparte un terreno; `ground` lo dà quando è pronto.
    pub fn ask_ground(&mut self, ground: Ground) {
        let key = ground.key();
        if self.asked.contains(&key) {
            return;
        }
        self.asked.push(key);
        let send = self.send.clone();
        std::thread::spawn(move || {
            let (w, h, data) = terrain::paint(&ground);
            let sprite = Sprite {
                handle: Handle::from_rgba(w, h, data),
                w: w as f32,
                h: h as f32,
                ox: 0.0,
                oy: 0.0,
            };
            let _ = send.send(Ready::Ground(key, sprite));
        });
    }

    pub fn ground(&self, key: u64) -> Option<&Sprite> {
        self.grounds.get(&key)
    }

    /// Libera i terreni che non servono più.
    pub fn keep_grounds(&mut self, keep: &[u64]) {
        self.grounds.retain(|key, _| keep.contains(key));
        self.asked.retain(|key| keep.contains(key));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ogni foglio si decodifica con tutti i fotogrammi che i giochi
    /// indicizzano.
    #[test]
    fn every_sheet_has_its_frames() {
        for (name, bytes) in FILES {
            let sheet = decode(name, bytes);
            let want = match *name {
                "skeleton" | "raider" | "brute" | "knight" | "shaman" | "warlord" | "slime"
                | "bat" | "wyrm" => 64,
                "props" => 24,
                "portal" => 12,
                "snake_head" | "snake_bead" => 16,
                "fruit" => 5,
                "gem" => 8,
                "tile" => 13,
                n if n.starts_with("ballista") || n.starts_with("cannon") => 16,
                n if n.starts_with("dragon") => 16,
                n if n.starts_with("frost") || n.starts_with("storm") => 8,
                n if n.starts_with("arcane") => 8,
                _ => 1,
            };
            assert_eq!(sheet.frames.len(), want, "{name}");
            assert!(sheet.scale > 0.0, "{name}");
        }
    }

    #[test]
    fn tint_pixels_changes_colour_and_keeps_alpha() {
        let original = vec![200, 200, 200, 255, 40, 40, 40, 128];
        let mut red = original.clone();
        let mut blue = original.clone();
        tint_pixels(&mut red, 0xFF_40_40);
        tint_pixels(&mut blue, 0x40_40_FF);
        assert_ne!(red, original);
        assert_ne!(red, blue);
        assert_eq!(red[3], 255);
        assert_eq!(red[7], 128);
        assert_eq!(blue[3], 255);
        assert_eq!(blue[7], 128);
    }
}
