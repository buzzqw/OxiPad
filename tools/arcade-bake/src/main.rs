//! Prepara gli sprite di `oxi-arcade`. Vedi README.md.

mod mesh;
mod models;
mod sdf;
mod trace;
#[path = "../../../crates/oxi-arcade/src/v3.rs"]
mod v3;

use mesh::{Anim, Model, Place, Tri, animation, load};
use sdf::{Hit, Mat};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use trace::{FRONT, Image, Scene, TILT, View, render};
use v3::{V3, rgb, v3};

/// Pixel per cella del campo di gioco.
const CELL: f32 = 96.0;
/// Direzioni e fotogrammi: gli stessi numeri stanno in `oxi-arcade`.
const DIRS: usize = 8;
const STEPS: usize = 8;
const TURRET: usize = 16;

type Draw = Box<dyn Fn() -> Image + Send + Sync>;

struct Sheet {
    name: String,
    scale: f32,
    anchor: (f32, f32),
    frames: Vec<Draw>,
}

struct Pack {
    root: PathBuf,
    cache: Mutex<HashMap<String, &'static Model>>,
}

impl Pack {
    /// I modelli vivono quanto il programma, che dura una cottura.
    fn get(&self, path: &str) -> &'static Model {
        let mut cache = self.cache.lock().expect("cache");
        *cache
            .entry(path.to_string())
            .or_insert_with(|| Box::leak(Box::new(load(&self.root.join(path)))))
    }
}

const HEX: &str = "KayKit_Medieval_Hexagon_Pack_1.0_FREE/Assets/gltf";
const FOREST: &str = "KayKit_Forest_Nature_Pack_1.0_FREE/Assets/gltf";
const BONES: &str = "KayKit_Skeletons_1.1_FREE";
const HEROES: &str = "KayKit_Adventurers_2.0_FREE";

fn view(w: u32, h: u32, scale: f32, anchor: (f32, f32), samples: u32) -> View {
    View {
        w,
        h,
        scale,
        anchor,
        tilt: TILT,
        ground: true,
        samples,
    }
}

fn place(at: V3, scale: f32, turn: f32) -> Place {
    Place {
        at,
        scale,
        turn,
        ..Place::default()
    }
}

fn towers(pack: &Pack, out: &mut Vec<Sheet>) {
    type Head = fn(V3, u8, f32) -> Hit;
    let kinds: [(&str, &str, fn(u8) -> Vec<Mat>, Head, bool); 6] = [
        (
            "ballista",
            "tower_base_blue",
            models::ballista_mats,
            |p, l, _| models::ballista(p, l),
            true,
        ),
        (
            "cannon",
            "tower_base_red",
            models::cannon_mats,
            |p, l, _| models::cannon(p, l),
            true,
        ),
        (
            "frost",
            "tower_base_blue",
            models::frost_mats,
            models::frost,
            false,
        ),
        (
            "storm",
            "tower_base_yellow",
            models::storm_mats,
            models::storm,
            false,
        ),
        (
            "arcane",
            "tower_base_green",
            models::arcane_mats,
            models::arcane,
            false,
        ),
        (
            "dragon",
            "tower_base_red",
            models::dragon_mats,
            |p, l, _| models::dragon(p, l),
            true,
        ),
    ];
    for (name, base, mats, head, turret) in kinds {
        let color = base.rsplit('_').next().expect("colore");
        let model = pack.get(&format!("{HEX}/buildings/{color}/building_{base}.gltf"));
        for level in 1..=3u8 {
            let count = if turret { TURRET } else { STEPS };
            let frames = (0..count)
                .map(|i| -> Draw {
                    Box::new(move || {
                        let grow = 0.60 + 0.035 * f32::from(level);
                        let mut tris = model.bake(place(V3::default(), grow, 0.0), None, &[], &[]);
                        // Ogni livello alza la torre schiacciata.
                        let squash = 0.52 + 0.10 * f32::from(level);
                        for p in tris.iter_mut().flat_map(|t| &mut t.p) {
                            p.z *= squash;
                        }
                        let top = tris
                            .iter()
                            .flat_map(|t| t.p)
                            .fold(0.0f32, |z, p| z.max(p.z));
                        let deck = top - 0.075;
                        let mut mats = mats(level);
                        let crown = mats.len() as u8;
                        mats.push(models::crown_mat(level));
                        let angle = i as f32 / count as f32 * TAU;
                        let spin = i as f32 / count as f32 * TAU / 6.0;
                        let radius = 0.50 * grow;
                        let sdf = move |p: V3| {
                            let up = p - v3(0.0, 0.0, deck);
                            // Fuori dalla testa basta una stima.
                            let far = up.len() - 0.95;
                            let mut hit = if far > 0.25 {
                                Hit::new(far, 0)
                            } else if turret {
                                head(models::turned(up, angle), level, 0.0)
                            } else {
                                head(up, level, spin)
                            };
                            hit = hit.or(models::crown(p, level, top * 0.55, radius), crown);
                            hit
                        };
                        let scene = Scene::new(tris, Some(Box::new(sdf)), mats);
                        render(&scene, view(150, 190, CELL, (66.0, 140.0), 36))
                    })
                })
                .collect();
            out.push(Sheet {
                name: format!("{name}{level}"),
                scale: CELL,
                anchor: (66.0, 140.0),
                frames,
            });
        }
    }
}

struct Walker {
    name: &'static str,
    file: String,
    scale: f32,
    anim: &'static str,
    tint: V3,
    metal: f32,
    hold: Vec<(&'static str, String)>,
}

fn walkers(pack: &Pack, out: &mut Vec<Sheet>) {
    let moves = pack.root.join(format!(
        "{BONES}/Animations/gltf/Rig_Medium/Rig_Medium_MovementBasic.glb"
    ));
    let anims: HashMap<&str, &'static Anim> = ["Walking_A", "Walking_C", "Running_A", "Running_B"]
        .into_iter()
        .map(|n| (n, &*Box::leak(Box::new(animation(&moves, n)))))
        .collect();
    let white = v3(1.0, 1.0, 1.0);
    let bone = |n: &str| format!("{BONES}/characters/gltf/{n}.glb");
    let hero = |n: &str| format!("{HEROES}/Characters/gltf/{n}.glb");
    let arm = |n: &str| format!("{BONES}/assets/gltf/{n}.gltf");
    let gear = |n: &str| format!("{HEROES}/Assets/gltf/{n}.gltf");
    let list = [
        Walker {
            name: "skeleton",
            file: bone("Skeleton_Minion"),
            scale: 0.34,
            anim: "Walking_A",
            tint: white,
            metal: 0.0,
            hold: vec![("handslot.r", arm("Skeleton_Blade"))],
        },
        Walker {
            name: "raider",
            file: bone("Skeleton_Rogue"),
            scale: 0.33,
            anim: "Running_A",
            tint: white,
            metal: 0.0,
            hold: vec![("handslot.r", arm("Skeleton_Crossbow"))],
        },
        Walker {
            name: "brute",
            file: hero("Barbarian"),
            scale: 0.43,
            anim: "Walking_C",
            tint: v3(0.86, 0.95, 0.80),
            metal: 0.0,
            hold: vec![("handslot.r", gear("axe_2handed"))],
        },
        Walker {
            name: "knight",
            file: hero("Knight"),
            scale: 0.36,
            anim: "Walking_A",
            tint: v3(0.42, 0.40, 0.58),
            metal: 0.35,
            hold: vec![
                ("handslot.r", gear("sword_1handed")),
                ("handslot.l", gear("shield_spikes_color")),
            ],
        },
        Walker {
            name: "shaman",
            file: bone("Skeleton_Mage"),
            scale: 0.35,
            anim: "Walking_A",
            tint: white,
            metal: 0.0,
            hold: vec![("handslot.r", arm("Skeleton_Staff"))],
        },
        Walker {
            name: "warlord",
            file: bone("Skeleton_Warrior"),
            scale: 0.66,
            anim: "Walking_C",
            tint: v3(1.0, 0.86, 0.84),
            metal: 0.1,
            hold: vec![
                ("handslot.r", arm("Skeleton_Axe")),
                ("handslot.l", arm("Skeleton_Shield_Large_A")),
            ],
        },
    ];
    for w in list {
        let model = pack.get(&w.file);
        let hold: Vec<(&'static str, &'static Model)> = w
            .hold
            .iter()
            .map(|(slot, file)| (*slot, pack.get(file)))
            .collect();
        let anim = anims[w.anim];
        let size = (w.scale * 3.6 * CELL) as u32;
        let anchor = (size as f32 * 0.5, size as f32 * 0.70);
        let mut frames: Vec<Draw> = Vec::new();
        for dir in 0..DIRS {
            for step in 0..STEPS {
                let hold = hold.clone();
                frames.push(Box::new(move || {
                    let t = step as f32 / STEPS as f32 * anim.length;
                    let turn = dir as f32 / DIRS as f32 * TAU - TAU / 4.0;
                    let at = Place {
                        tint: w.tint,
                        metal: w.metal,
                        rough: 0.6,
                        ..place(V3::default(), w.scale, turn)
                    };
                    let tris = model.bake(at, Some((anim, t)), &[], &hold);
                    render(
                        &Scene::new(tris, None, vec![]),
                        view(size, size, CELL, anchor, 49),
                    )
                }));
            }
        }
        out.push(Sheet {
            name: w.name.into(),
            scale: CELL,
            anchor,
            frames,
        });
    }
}

fn beasts(out: &mut Vec<Sheet>) {
    type Beast = (
        &'static str,
        u32,
        f32,
        fn(V3, f32) -> Hit,
        fn() -> Vec<Mat>,
        bool,
    );
    let list: [Beast; 3] = [
        ("slime", 116, 1.0, models::slime, models::slime_mats, true),
        ("bat", 128, 0.80, models::bat, models::bat_mats, false),
        ("wyrm", 250, 1.05, models::wyrm, models::wyrm_mats, false),
    ];
    for (name, size, k, sdf, mats, ground) in list {
        let anchor = (
            size as f32 * 0.5,
            size as f32 * if ground { 0.62 } else { 0.52 },
        );
        let mut frames: Vec<Draw> = Vec::new();
        for dir in 0..DIRS {
            for step in 0..STEPS {
                frames.push(Box::new(move || {
                    let angle = dir as f32 / DIRS as f32 * TAU;
                    let t = step as f32 / STEPS as f32;
                    let f = move |p: V3| sdf(models::turned(p, angle), t);
                    let v = View {
                        ground,
                        ..view(size, size, CELL * k, anchor, 36)
                    };
                    render(&Scene::new(vec![], Some(Box::new(f)), mats()), v)
                }));
            }
        }
        out.push(Sheet {
            name: name.into(),
            scale: CELL,
            anchor,
            frames,
        });
    }
}

/// Neve sulle facce rivolte in alto.
fn snow(tris: &mut [Tri], amount: f32) {
    for t in tris {
        let up = (t.n[0] + t.n[1] + t.n[2]).norm().z;
        if up > 1.0 - amount {
            t.tex = None;
            t.tint = v3(0.86, 0.92, 1.0);
        }
    }
}

fn scenery(pack: &Pack, out: &mut Vec<Sheet>) {
    let f = |n: &str| format!("{FOREST}/{n}_Color1.gltf");
    let h = |n: &str| format!("{HEX}/decoration/nature/{n}.gltf");
    let green = v3(0.72, 0.86, 0.62);
    let sand = v3(1.05, 0.78, 0.50);
    let ash = v3(0.34, 0.27, 0.28);
    let white = v3(0.95, 1.0, 1.05);
    // Sei varianti per tema, nell'ordine di `Theme::ALL`.
    let sets: [[(String, f32, V3, f32); 6]; 4] = [
        [
            (f("Tree_1_A"), 0.29, green, 0.0),
            (f("Tree_2_A"), 0.27, green, 0.0),
            (f("Tree_4_A"), 0.26, green, 0.0),
            (h("tree_single_A"), 1.15, v3(1.25, 0.92, 0.75), 0.0),
            (f("Rock_3_J"), 0.36, white, 0.0),
            (f("Bush_2_A"), 0.95, green, 0.0),
        ],
        [
            (String::new(), 0.95, white, 0.0),
            (f("Rock_1_J"), 0.17, sand, 0.0),
            (f("Tree_Bare_1_A"), 0.36, v3(0.9, 0.8, 0.7), 0.0),
            (String::new(), 0.70, white, 0.0),
            (f("Rock_3_J"), 0.38, sand, 0.0),
            (f("Rock_1_A"), 0.75, sand, 0.0),
        ],
        [
            (h("tree_single_A"), 1.25, v3(0.9, 0.9, 1.1), 0.80),
            (h("tree_single_B"), 1.15, v3(0.9, 0.9, 1.1), 0.72),
            (h("tree_single_A"), 0.95, v3(0.9, 0.9, 1.1), 0.80),
            (f("Tree_Bare_2_A"), 0.29, v3(0.7, 0.75, 0.9), 0.35),
            (f("Rock_3_J"), 0.38, v3(0.8, 0.9, 1.1), 0.45),
            (f("Rock_1_J"), 0.16, v3(0.8, 0.9, 1.1), 0.40),
        ],
        [
            (f("Tree_Bare_1_A"), 0.38, ash, 0.0),
            (f("Rock_1_J"), 0.18, ash, 0.0),
            (f("Tree_Bare_2_A"), 0.29, ash, 0.0),
            (f("Rock_3_J"), 0.40, ash, 0.0),
            (h("mountain_A"), 0.42, ash, 0.0),
            (f("Rock_1_A"), 0.80, ash, 0.0),
        ],
    ];
    let anchor = (70.0, 128.0);
    let mut frames: Vec<Draw> = Vec::new();
    for (file, scale, tint, frost) in sets.into_iter().flatten() {
        let i = frames.len();
        let model = (!file.is_empty()).then(|| pack.get(&file));
        frames.push(Box::new(move || {
            let scene = match model {
                Some(model) => {
                    let at = Place {
                        tint,
                        rough: 0.8,
                        ..place(V3::default(), scale, i as f32 * 1.7)
                    };
                    let mut tris = model.bake(at, None, &[], &[]);
                    if frost > 0.0 {
                        snow(&mut tris, frost);
                    }
                    Scene::new(tris, None, vec![])
                }
                None => {
                    let k = scale;
                    let f = move |p: V3| {
                        let hit = models::cactus(models::turned(p * (1.0 / k), i as f32 * 0.5));
                        Hit {
                            d: hit.d * k,
                            ..hit
                        }
                    };
                    Scene::new(vec![], Some(Box::new(f)), models::cactus_mats())
                }
            };
            render(&scene, view(160, 170, CELL, anchor, 64))
        }));
    }
    out.push(Sheet {
        name: "props".into(),
        scale: CELL,
        anchor,
        frames,
    });

    let castle = pack.get(&format!("{HEX}/buildings/blue/building_castle_blue.gltf"));
    let anchor = (110.0, 215.0);
    out.push(Sheet {
        name: "castle".into(),
        scale: CELL,
        anchor,
        frames: vec![Box::new(move || {
            // Il portone guarda la strada, che arriva da sinistra.
            let tris = castle.bake(place(V3::default(), 0.74, -TAU / 12.0), None, &[], &[]);
            render(
                &Scene::new(tris, None, vec![]),
                view(240, 290, CELL, anchor, 64),
            )
        })],
    });
    let anchor = (75.0, 135.0);
    out.push(Sheet {
        name: "portal".into(),
        scale: CELL,
        anchor,
        frames: (0..12)
            .map(|i| -> Draw {
                Box::new(move || {
                    let t = i as f32 / 12.0;
                    let f = move |p: V3| models::portal(models::turned(p, 0.55), t);
                    render(
                        &Scene::new(vec![], Some(Box::new(f)), models::portal_mats()),
                        view(190, 210, CELL, anchor, 36),
                    )
                })
            })
            .collect(),
    });
}

fn snake(out: &mut Vec<Sheet>) {
    // La serpe vive su celle più piccole: 56 pixel.
    let cell = 56.0;
    let anchor = (52.0, 58.0);
    out.push(Sheet {
        name: "snake_head".into(),
        scale: cell,
        anchor,
        frames: (0..16)
            .map(|i| -> Draw {
                Box::new(move || {
                    let a = i as f32 / 16.0 * TAU;
                    let f = move |p: V3| models::snake_head(models::turned(p, a));
                    render(
                        &Scene::new(vec![], Some(Box::new(f)), models::snake_mats()),
                        view(108, 96, cell, anchor, 49),
                    )
                })
            })
            .collect(),
    });
    // Anelli dal collo alla coda, chiari e scuri.
    let anchor = (32.0, 36.0);
    out.push(Sheet {
        name: "snake_bead".into(),
        scale: cell,
        anchor,
        frames: (0..16)
            .map(|i| -> Draw {
                Box::new(move || {
                    let r = 0.36 - 0.031 * (i / 2) as f32;
                    let f = move |p: V3| models::snake_bead(p, r, i % 2 == 1);
                    render(
                        &Scene::new(vec![], Some(Box::new(f)), models::snake_mats()),
                        view(68, 60, cell, anchor, 49),
                    )
                })
            })
            .collect(),
    });
    let anchor = (32.0, 52.0);
    out.push(Sheet {
        name: "fruit".into(),
        scale: cell,
        anchor,
        frames: (0..5u8)
            .map(|k| -> Draw {
                Box::new(move || {
                    let f = move |p: V3| models::fruit(p, k);
                    render(
                        &Scene::new(vec![], Some(Box::new(f)), models::fruit_mats()),
                        view(76, 70, cell, anchor, 81),
                    )
                })
            })
            .collect(),
    });
}

fn fronts(out: &mut Vec<Sheet>) {
    let flat = |size: u32, k: f32, samples: u32| View {
        w: size,
        h: size,
        scale: size as f32 * k,
        anchor: (size as f32 / 2.0, size as f32 / 2.0),
        tilt: FRONT,
        ground: false,
        samples,
    };
    out.push(Sheet {
        name: "gem".into(),
        scale: 64.0,
        anchor: (32.0, 32.0),
        frames: models::GEMS
            .into_iter()
            .map(|c| -> Draw {
                Box::new(move || {
                    render(
                        &Scene::new(vec![], Some(Box::new(models::gem)), models::gem_mats(c))
                            .front(),
                        flat(64, 1.0, 100),
                    )
                })
            })
            .collect(),
    });
    out.push(Sheet {
        name: "tile".into(),
        scale: 160.0,
        anchor: (80.0, 80.0),
        frames: (0..13)
            .map(|i| -> Draw {
                Box::new(move || {
                    let f = |p: V3| Hit::new(models::tile(p, 0.06, 0.09) * 0.9, 0);
                    render(
                        &Scene::new(vec![], Some(Box::new(f)), models::tile_mats(i)).front(),
                        flat(160, 1.0, 81),
                    )
                })
            })
            .collect(),
    });
    for icon in models::icons() {
        let mats = icon.mats;
        out.push(Sheet {
            name: icon.name.into(),
            scale: 80.0,
            anchor: (40.0, 40.0),
            frames: vec![Box::new(move || {
                render(
                    &Scene::new(vec![], Some(Box::new(icon.sdf)), mats.clone()).front(),
                    flat(80, 1.0, 144),
                )
            })],
        });
    }
}

/// Ritaglia il vuoto: `(x, y, larghezza, altezza)`.
fn trim(img: &Image) -> (u32, u32, u32, u32) {
    let (mut x0, mut y0, mut x1, mut y1) = (img.w, img.h, 0, 0);
    for y in 0..img.h {
        for x in 0..img.w {
            if img.data[((y * img.w + x) * 4 + 3) as usize] > 5 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x1 == 0 {
        (0, 0, 1, 1)
    } else {
        (x0, y0, x1 - x0, y1 - y0)
    }
}

/// Impacca un foglio a ripiani e ne scrive PNG e righe d'indice.
fn write_sheet(sheet: &Sheet, images: &[Image], out: &Path, index: &mut String) {
    const WIDTH: u32 = 1024;
    let rects: Vec<_> = images.iter().map(trim).collect();
    let mut order: Vec<usize> = (0..rects.len()).collect();
    order.sort_by_key(|i| std::cmp::Reverse(rects[*i].3));
    let mut spots = vec![(0, 0); rects.len()];
    let (mut x, mut y, mut shelf, mut width) = (0, 0, 0, 1);
    for i in order {
        let (_, _, w, h) = rects[i];
        if x + w > WIDTH {
            (x, y, shelf) = (0, y + shelf, 0);
        }
        spots[i] = (x, y);
        x += w;
        width = width.max(x);
        shelf = shelf.max(h);
    }
    let mut atlas = image::RgbaImage::new(width, y + shelf);
    let _ = writeln!(
        index,
        "@{} {} {} {}",
        sheet.name, sheet.scale, sheet.anchor.0, sheet.anchor.1
    );
    for ((img, (tx, ty, w, h)), (px, py)) in images.iter().zip(rects).zip(spots) {
        for dy in 0..h {
            for dx in 0..w {
                let at = (((ty + dy) * img.w + tx + dx) * 4) as usize;
                let mut c: [u8; 4] = img.data[at..at + 4].try_into().expect("pixel");
                // Sotto i 5/255 non si vede: azzerato comprime meglio.
                if c[3] <= 5 {
                    c = [0; 4];
                }
                atlas.put_pixel(px + dx, py + dy, image::Rgba(c));
            }
        }
        let _ = writeln!(index, "{px} {py} {w} {h} {tx} {ty}");
    }
    let file = std::fs::File::create(out.join(format!("{}.png", sheet.name))).expect("scrittura");
    let encoder = image::codecs::png::PngEncoder::new_with_quality(
        std::io::BufWriter::new(file),
        image::codecs::png::CompressionType::Best,
        image::codecs::png::FilterType::Adaptive,
    );
    atlas.write_with_encoder(encoder).expect("png");
}

fn bake(packs: &str, out: &str, only: &[String], threads: usize) {
    let pack = Pack {
        root: packs.into(),
        cache: Mutex::default(),
    };
    let mut sheets = Vec::new();
    towers(&pack, &mut sheets);
    walkers(&pack, &mut sheets);
    beasts(&mut sheets);
    scenery(&pack, &mut sheets);
    snake(&mut sheets);
    fronts(&mut sheets);
    sheets.retain(|s| only.is_empty() || only.iter().any(|o| s.name.starts_with(o.as_str())));
    let out = Path::new(out);
    std::fs::create_dir_all(out).expect("cartella");
    let jobs: Vec<(usize, usize)> = sheets
        .iter()
        .enumerate()
        .flat_map(|(s, sheet)| (0..sheet.frames.len()).map(move |f| (s, f)))
        .collect();
    let next = AtomicUsize::new(0);
    let done: Mutex<HashMap<(usize, usize), Image>> = Mutex::default();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(&(s, f)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let img = (sheets[s].frames[f])();
                    done.lock().expect("immagini").insert((s, f), img);
                }
            });
        }
    });
    let mut done = done.into_inner().expect("immagini");
    let mut index = String::new();
    for (s, sheet) in sheets.iter().enumerate() {
        let images: Vec<Image> = (0..sheet.frames.len())
            .map(|f| done.remove(&(s, f)).expect("fotogramma"))
            .collect();
        write_sheet(sheet, &images, out, &mut index);
    }
    std::fs::write(out.join("index.txt"), index).expect("indice");
}

/// Foglio di provini: primo e altri fotogrammi scelti, su prato.
fn contact(dir: &str, out: &str) {
    let index = std::fs::read_to_string(Path::new(dir).join("index.txt")).expect("indice");
    let mut picks = Vec::new();
    let (mut name, mut n) = (String::new(), 0);
    let total: HashMap<String, usize> = {
        let mut m = HashMap::new();
        let mut cur = String::new();
        for l in index.lines() {
            if let Some(h) = l.strip_prefix('@') {
                cur = h.split(' ').next().unwrap_or("").to_string();
            } else {
                *m.entry(cur.clone()).or_insert(0) += 1;
            }
        }
        m
    };
    for l in index.lines() {
        if let Some(h) = l.strip_prefix('@') {
            name = h.split(' ').next().unwrap_or("").to_string();
            n = 0;
            continue;
        }
        let every = (total[&name] / 6).max(1);
        if total[&name] <= 24 && (total[&name] != 16 && total[&name] != 8 && total[&name] != 12)
            || n % every == 0
        {
            let v: Vec<u32> = l.split(' ').map(|v| v.parse().expect("numero")).collect();
            picks.push((name.clone(), v[0], v[1], v[2], v[3]));
        }
        n += 1;
    }
    let mut sheet = image::RgbaImage::from_pixel(1500, 1500, image::Rgba([104, 140, 78, 255]));
    let (mut x, mut y, mut shelf) = (0, 0, 0);
    let mut loaded: HashMap<String, image::RgbaImage> = HashMap::new();
    for (name, px, py, w, h) in picks {
        let img = loaded.entry(name.clone()).or_insert_with(|| {
            image::open(Path::new(dir).join(format!("{name}.png")))
                .expect("png")
                .to_rgba8()
        });
        if x + w > 1500 {
            (x, y, shelf) = (0, y + shelf + 4, 0);
        }
        let part = image::imageops::crop_imm(img, px, py, w, h).to_image();
        image::imageops::overlay(&mut sheet, &part, i64::from(x), i64::from(y));
        x += w + 4;
        shelf = shelf.max(h);
    }
    let _ = rgb(0);
    image::imageops::crop_imm(&sheet, 0, 0, 1500, (y + shelf).min(1500))
        .to_image()
        .save(out)
        .expect("scrittura");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let threads = std::env::var("BAKE_THREADS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["bake", packs, out, ..] => bake(packs, out, &args[3..], threads),
        ["contact", dir, out] => contact(dir, out),
        _ => eprintln!(
            "uso: arcade-bake bake PACCHETTI USCITA [FOGLIO...]\n     arcade-bake contact CARTELLA OUT.png"
        ),
    }
}
