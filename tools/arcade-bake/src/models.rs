//! Modelli propri, in SDF. Il davanti guarda verso `+x`.

use crate::sdf::{FAR, Hit, Mat, capsule, cone, cuboid, ellipsoid, smin, sphere, taper, torus};
use crate::v3::{V3, rgb, v3};
use std::f32::consts::{PI, TAU};

pub fn turned(p: V3, angle: f32) -> V3 {
    let (s, c) = angle.sin_cos();
    p.rot_z(-s, c)
}

fn mirror(p: V3) -> V3 {
    v3(p.x, p.y.abs(), p.z)
}

/// Ripete un dettaglio `n` volte attorno alla verticale.
fn around(p: V3, n: f32) -> V3 {
    let step = TAU / n;
    let a = p.y.atan2(p.x);
    let a = a - step * (a / step).round();
    let r = (p.x * p.x + p.y * p.y).sqrt();
    v3(r * a.cos(), r * a.sin(), p.z)
}

/// Cristallo sfaccettato alto `h` e largo `r`, centrato in `p`.
fn crystal(p: V3, r: f32, h: f32) -> f32 {
    let q = around(p, 6.0);
    let side = q.x - r * 0.86;
    let slope = r / (h * 0.42);
    let tip = (q.x + (p.z.abs() - h * 0.5) * slope) / (1.0 + slope * slope).sqrt();
    side.max(tip)
}

// ── Nemici ──────────────────────────────────────────────────────────

pub fn slime_mats() -> Vec<Mat> {
    vec![
        Mat {
            rough: 0.12,
            glow: 0.22,
            ..Mat::matte(0x4F_C8_3C)
        },
        Mat::shiny(0xF6_F8_EE),
        Mat::shiny(0x18_20_14),
        Mat::matte(0x1D_5A_1C),
        Mat {
            rough: 0.1,
            glow: 0.5,
            ..Mat::matte(0xA8_F0_70)
        },
    ]
}

pub fn slime(p: V3, t: f32) -> Hit {
    let k = 1.0 + 0.16 * (t * TAU).sin();
    let w = 1.0 / k.sqrt();
    let hop = 0.05 * (t * TAU).sin().max(0.0);
    let q = p - v3(0.0, 0.0, hop);
    let body = ellipsoid(q - v3(0.0, 0.0, 0.25 * k), v3(0.34 * w, 0.33 * w, 0.28 * k));
    let foot = ellipsoid(q - v3(0.0, 0.0, 0.07), v3(0.40 * w, 0.39 * w, 0.09));
    let mut hit = Hit::new(smin(body, foot, 0.12), 0);
    let e = mirror(q) - v3(0.27 * w, 0.12, 0.34 * k);
    hit = hit.or(sphere(e, 0.078), 1);
    hit = hit.or(sphere(e - v3(0.05, 0.0, 0.01), 0.045), 2);
    hit = hit.or(
        ellipsoid(q - v3(0.335 * w, 0.0, 0.17 * k), v3(0.04, 0.07, 0.03)),
        3,
    );
    // Bolle dentro la gelatina.
    hit.or(sphere(q - v3(-0.12, 0.20, 0.40 * k), 0.05), 4)
        .or(sphere(q - v3(0.02, -0.25, 0.34 * k), 0.035), 4)
}

pub fn bat_mats() -> Vec<Mat> {
    vec![
        Mat::matte(0x5B_3B_78),
        Mat {
            rough: 0.6,
            ..Mat::matte(0x8E_3F_8E)
        },
        Mat::glow(0xFF_D0_30, 2.5),
        Mat::shiny(0xF4_F0_E4),
        Mat::matte(0x2E_1C_40),
    ]
}

/// Ala membranosa: tre dita e una pelle tesa fra loro.
fn wing(p: V3, span: f32, chord: f32, flap: f32) -> (f32, f32) {
    let q = p.rot_x(-flap);
    let u = (q.y / span).clamp(0.0, 1.0);
    // Il bordo d'uscita è smerlato fra un dito e l'altro.
    let scallop = 0.16 * chord * (u * PI * 3.0).sin().abs();
    let front = chord * (0.45 - 0.35 * u * u);
    let back = -chord * (0.55 - 0.30 * u) + scallop;
    let sheet = (q.z.abs() - 0.012)
        .max(q.x - front)
        .max(back - q.x)
        .max(-q.y)
        .max(q.y - span);
    let mut bone = taper(
        q,
        v3(chord * 0.4, 0.0, 0.0),
        v3(chord * 0.1, span, 0.0),
        0.035,
        0.014,
    );
    for x in [-0.45, -0.2] {
        bone = bone.min(taper(
            q,
            v3(chord * 0.3, span * 0.25, 0.0),
            v3(chord * x, span * (0.95 + x), 0.0),
            0.022,
            0.01,
        ));
    }
    (sheet * 0.8, bone)
}

pub fn bat(p: V3, t: f32) -> Hit {
    let flap = 0.65 * (t * TAU).sin();
    let p = p - v3(0.0, 0.0, -0.04 * (t * TAU).sin());
    let q = mirror(p);
    let mut hit = Hit::new(ellipsoid(p, v3(0.17, 0.15, 0.16)), 0);
    hit = hit.blend(sphere(p - v3(0.12, 0.0, 0.08), 0.12), 0, 0.06);
    hit = hit.blend(
        taper(q, v3(0.10, 0.06, 0.15), v3(0.08, 0.12, 0.32), 0.05, 0.012),
        0,
        0.03,
    );
    let (sheet, bone) = wing(q - v3(0.0, 0.10, 0.03), 0.52, 0.42, flap);
    hit = hit.or(sheet, 1).or(bone, 4);
    hit = hit.or(sphere(q - v3(0.215, 0.05, 0.11), 0.028), 2);
    hit.or(
        taper(
            q,
            v3(0.225, 0.03, 0.035),
            v3(0.235, 0.03, -0.02),
            0.014,
            0.003,
        ),
        3,
    )
}

pub fn wyrm_mats() -> Vec<Mat> {
    vec![
        Mat {
            rough: 0.45,
            ..Mat::matte(0xA8_24_22)
        },
        Mat {
            rough: 0.6,
            ..Mat::matte(0xE8_A8_50)
        },
        Mat {
            rough: 0.6,
            ..Mat::matte(0xD8_5A_28)
        },
        Mat::shiny(0xF2_E4_C4),
        Mat::glow(0xFF_E0_40, 3.0),
        Mat::matte(0x5A_10_18),
    ]
}

pub fn wyrm(p: V3, t: f32) -> Hit {
    let a = t * TAU;
    let flap = 0.15 + 0.5 * a.sin();
    let p = p - v3(0.0, 0.0, -0.05 * a.sin());
    let q = mirror(p);
    let sway = 0.08 * a.cos();
    let mut hit = Hit::new(ellipsoid(p, v3(0.36, 0.19, 0.18)), 0);
    // Collo, testa, coda.
    hit = hit.blend(
        taper(p, v3(0.24, 0.0, 0.06), v3(0.52, 0.0, 0.26), 0.13, 0.085),
        0,
        0.08,
    );
    hit = hit.blend(
        ellipsoid(p - v3(0.62, 0.0, 0.28), v3(0.15, 0.10, 0.09)),
        0,
        0.05,
    );
    hit = hit.blend(
        ellipsoid(p - v3(0.75, 0.0, 0.25), v3(0.10, 0.065, 0.055)),
        0,
        0.04,
    );
    let tail = [
        v3(-0.25, 0.0, 0.0),
        v3(-0.55, sway * 0.6, 0.03),
        v3(-0.85, -sway, 0.10),
        v3(-1.08, sway, 0.20),
    ];
    for (i, w) in tail.windows(2).enumerate() {
        let r = [0.14, 0.085, 0.05, 0.02];
        hit = hit.blend(taper(p, w[0], w[1], r[i], r[i + 1]), 0, 0.05);
    }
    hit = hit.or(
        ellipsoid(p - v3(-1.10, sway, 0.21), v3(0.09, 0.02, 0.08)),
        2,
    );
    hit = hit.or(ellipsoid(p - v3(0.04, 0.0, -0.05), v3(0.33, 0.13, 0.16)), 1);
    // Cresta.
    for i in 0..7 {
        let x = 0.42 - i as f32 * 0.17;
        let z = if x > 0.2 {
            0.26
        } else {
            0.15 - 0.02 * i as f32
        };
        hit = hit.or(cone(p - v3(x, 0.0, z), 0.0, 0.11, 0.035, 0.002), 3);
    }
    let (sheet, bone) = wing(q - v3(0.06, 0.12, 0.10), 0.95, 0.72, flap);
    hit = hit.or(sheet, 2).or(bone, 5);
    hit = hit.or(
        taper(q, v3(0.55, 0.05, 0.35), v3(0.38, 0.13, 0.47), 0.032, 0.005),
        3,
    );
    hit = hit.or(sphere(q - v3(0.695, 0.066, 0.315), 0.022), 4);
    let leg = taper(
        q,
        v3(-0.12, 0.13, -0.08),
        v3(-0.02, 0.16, -0.28),
        0.07,
        0.03,
    );
    hit.blend(leg, 0, 0.04)
}

// ── Torri: teste, da posare su una base ─────────────────────────────

fn trim(level: u8) -> Mat {
    match level {
        1 => Mat {
            rough: 0.45,
            ..Mat::metal(0x8A_8F_99)
        },
        2 => Mat::metal(0xD4_DA_E4),
        _ => Mat {
            rough: 0.22,
            ..Mat::metal(0xFF_C2_3C)
        },
    }
}

pub fn ballista_mats(level: u8) -> Vec<Mat> {
    vec![
        Mat::matte(0x8A_52_28),
        trim(level),
        Mat::matte(0xE8_DE_C4),
        Mat::matte(0x5E_36_1A),
        Mat::matte([0x2F_7F_D8, 0x2F_7F_D8, 0xD8_30_40][level as usize - 1]),
    ]
}

pub fn ballista(p: V3, level: u8) -> Hit {
    let k = 0.92 + 0.10 * f32::from(level);
    let p = p * (1.0 / k) - v3(0.0, 0.0, 0.20);
    let q = mirror(p);
    let mut hit = Hit::new(cone(p, -0.20, -0.04, 0.13, 0.08), 3);
    hit = hit.or(
        cuboid(p - v3(0.02, 0.0, 0.0), v3(0.40, 0.055, 0.05), 0.02),
        0,
    );
    hit = hit.or(
        cuboid(p - v3(-0.32, 0.0, 0.02), v3(0.07, 0.09, 0.07), 0.02),
        3,
    );
    // Bracci ricurvi, più ampi al terzo livello.
    let arms: &[f32] = if level >= 3 { &[0.0, 0.10] } else { &[0.0] };
    for up in arms {
        let r = q - v3(0.0, 0.0, *up);
        let arm = taper(r, v3(0.27, 0.04, 0.02), v3(0.20, 0.24, 0.02), 0.045, 0.036).min(taper(
            r,
            v3(0.20, 0.24, 0.02),
            v3(0.04, 0.40, 0.02),
            0.036,
            0.018,
        ));
        hit = hit.or(arm, 0);
        hit = hit.or(sphere(r - v3(0.04, 0.40, 0.02), 0.032), 1);
        hit = hit.or(
            capsule(r, v3(0.04, 0.40, 0.02), v3(-0.20, 0.0, 0.06), 0.009),
            2,
        );
        hit = hit.or(
            capsule(r, v3(-0.18, 0.0, 0.065), v3(0.46, 0.0, 0.065), 0.016),
            2,
        );
        hit = hit.or(
            taper(r, v3(0.44, 0.0, 0.065), v3(0.58, 0.0, 0.065), 0.042, 0.003),
            1,
        );
        hit = hit.or(
            cuboid(r - v3(-0.13, 0.0, 0.065), v3(0.06, 0.045, 0.006), 0.004),
            4,
        );
    }
    hit = hit.or(
        cuboid(p - v3(0.27, 0.0, 0.0), v3(0.035, 0.075, 0.075), 0.015),
        1,
    );
    if level >= 2 {
        hit = hit.or(
            cuboid(p - v3(0.05, 0.0, 0.0), v3(0.03, 0.065, 0.06), 0.012),
            1,
        );
    }
    Hit {
        d: hit.d * k,
        ..hit
    }
}

pub fn cannon_mats(level: u8) -> Vec<Mat> {
    vec![
        Mat {
            rough: 0.32,
            ..Mat::metal([0x4A_4E_58, 0x5A_62_74, 0x3C_3C_4C][level as usize - 1])
        },
        trim(level),
        Mat::matte(0x7A_44_20),
        Mat::matte(0x0A_0A_0C),
        Mat::matte(0x4E_2A_14),
    ]
}

pub fn cannon(p: V3, level: u8) -> Hit {
    let k = 0.94 + 0.11 * f32::from(level);
    let p = p * (1.0 / k);
    let q = mirror(p);
    let mut hit = Hit::new(
        cuboid(q - v3(-0.04, 0.15, 0.12), v3(0.24, 0.035, 0.10), 0.02),
        2,
    );
    hit = hit.or(
        cuboid(p - v3(-0.05, 0.0, 0.05), v3(0.20, 0.15, 0.04), 0.02),
        4,
    );
    // Ruote con i raggi.
    let w = v3(q.x + 0.02, q.z - 0.13, q.y - 0.215);
    hit = hit
        .or(torus(w, 0.115, 0.026), 2)
        .or(torus(w, 0.142, 0.012), 1);
    let s = around(w, 6.0);
    hit = hit.or(capsule(s, v3(0.0, 0.0, 0.0), v3(0.11, 0.0, 0.0), 0.013), 4);
    hit = hit.or(sphere(w, 0.036), 1);
    // Canna, appena alzata.
    let b = (p - v3(-0.05, 0.0, 0.24)).rot_y(0.16);
    let axis = v3(b.z, b.y, b.x);
    let barrel = cone(axis, -0.24, 0.42, 0.145, 0.105) - 0.012;
    hit = hit
        .or(barrel, 0)
        .or(sphere(b - v3(-0.27, 0.0, 0.0), 0.10), 0);
    hit = hit.or(sphere(b - v3(-0.38, 0.0, 0.0), 0.04), 1);
    for (x, r) in [(-0.16, 0.155), (0.10, 0.138), (0.40, 0.118)] {
        hit = hit.or(torus(axis - v3(0.0, 0.0, x), r, 0.026), 1);
    }
    let bore = cone(axis, 0.20, 0.60, 0.072, 0.072);
    if -bore > hit.d {
        hit = Hit::new(-bore, 3);
    }
    Hit {
        d: hit.d * k * 0.9,
        ..hit
    }
}

pub fn frost_mats(level: u8) -> Vec<Mat> {
    let g = 0.35 + 0.12 * f32::from(level);
    vec![
        Mat {
            color: rgb(0x6F_CF_FF),
            rough: 0.08,
            metal: 0.15,
            glow: g,
        },
        Mat {
            color: rgb(0xC8_F2_FF),
            rough: 0.08,
            metal: 0.1,
            glow: g * 0.9,
        },
        Mat::matte(0xF0_F6_FF),
        trim(level),
    ]
}

pub fn frost(p: V3, level: u8, spin: f32) -> Hit {
    let k = 0.85 + 0.12 * f32::from(level);
    let p = p * (1.0 / k);
    let mut hit = Hit::new(ellipsoid(p - v3(0.0, 0.0, 0.0), v3(0.34, 0.34, 0.09)), 2);
    let c = turned(p, spin);
    hit = hit.or(crystal(p - v3(0.0, 0.0, 0.42), 0.15, 0.86), 0);
    let ring = around(turned(p, 0.4), 5.0);
    let lean = (ring - v3(0.17, 0.0, 0.10)).rot_y(-0.42);
    hit = hit.or(crystal(lean - v3(0.0, 0.0, 0.10), 0.075, 0.46), 1);
    if level >= 2 {
        let orbit = around(c, 3.0) - v3(0.34, 0.0, 0.46);
        hit = hit.or(crystal(orbit, 0.05, 0.22), 1);
    }
    if level >= 3 {
        hit = hit.or(torus(p - v3(0.0, 0.0, 0.30), 0.25, 0.022), 3);
    }
    Hit {
        d: hit.d * k * 0.85,
        ..hit
    }
}

pub fn storm_mats(level: u8) -> Vec<Mat> {
    vec![
        Mat {
            rough: 0.25,
            ..Mat::metal(0xE0_8A_48)
        },
        Mat {
            color: rgb(0x7C_C4_FF),
            rough: 0.1,
            metal: 0.0,
            glow: 0.95,
        },
        Mat::matte(0x4A_4F_66),
        trim(level),
        Mat {
            color: rgb(0x48_A8_FF),
            rough: 0.2,
            metal: 0.0,
            glow: 0.9,
        },
    ]
}

pub fn storm(p: V3, level: u8, spin: f32) -> Hit {
    let k = 0.86 + 0.12 * f32::from(level);
    let p = p * (1.0 / k);
    let mut hit = Hit::new(cone(p, 0.0, 0.12, 0.25, 0.20) - 0.01, 2);
    hit = hit.or(cone(p, 0.10, 0.62, 0.085, 0.05), 2);
    for i in 0..5 {
        let z = 0.17 + 0.085 * i as f32;
        hit = hit.or(
            torus(p - v3(0.0, 0.0, z), 0.155 - 0.017 * i as f32, 0.026),
            0,
        );
    }
    hit = hit.or(sphere(p - v3(0.0, 0.0, 0.74), 0.135), 1);
    let claws = around(turned(p, spin), 4.0);
    let claw = taper(
        claws,
        v3(0.10, 0.0, 0.56),
        v3(0.22, 0.0, 0.70),
        0.026,
        0.022,
    )
    .min(taper(
        claws,
        v3(0.22, 0.0, 0.70),
        v3(0.13, 0.0, 0.92),
        0.022,
        0.006,
    ));
    hit = hit.or(claw, 3);
    if level >= 2 {
        let posts = around(p, 4.0) - v3(0.28, 0.0, 0.0);
        hit = hit.or(cone(posts, 0.0, 0.26, 0.03, 0.02), 0);
        hit = hit.or(sphere(posts - v3(0.0, 0.0, 0.30), 0.048), 4);
    }
    Hit {
        d: hit.d * k * 0.9,
        ..hit
    }
}

pub fn arcane_mats(level: u8) -> Vec<Mat> {
    vec![
        Mat {
            rough: 0.35,
            ..Mat::matte(0x3A_2F_58)
        },
        Mat {
            color: rgb(0xB0_48_FF),
            rough: 0.1,
            metal: 0.0,
            glow: 0.7 + 0.12 * f32::from(level),
        },
        trim(level),
        Mat {
            color: rgb(0xE0_A0_FF),
            rough: 0.05,
            metal: 0.1,
            glow: 0.6,
        },
    ]
}

pub fn arcane(p: V3, level: u8, spin: f32) -> Hit {
    let k = 0.86 + 0.12 * f32::from(level);
    let p = p * (1.0 / k);
    let mut hit = Hit::new(
        cuboid(p - v3(0.0, 0.0, 0.05), v3(0.24, 0.24, 0.06), 0.02),
        0,
    );
    // Quattro zanne di pietra che reggono la gemma sospesa.
    let r = v3(p.x.abs(), p.y.abs(), p.z);
    let fang = taper(r, v3(0.18, 0.18, 0.08), v3(0.23, 0.23, 0.38), 0.065, 0.05).min(taper(
        r,
        v3(0.23, 0.23, 0.38),
        v3(0.12, 0.12, 0.70),
        0.05,
        0.012,
    ));
    hit = hit.or(fang, 0);
    hit = hit.or(
        taper(
            r,
            v3(0.235, 0.235, 0.18),
            v3(0.265, 0.265, 0.36),
            0.02,
            0.026,
        ),
        1,
    );
    let gem = turned(p, spin) - v3(0.0, 0.0, 0.52 + 0.02 * (spin * 6.0).sin());
    hit = hit.or(crystal(gem, 0.125, 0.40), 3);
    let halo = (p - v3(0.0, 0.0, 0.50)).rot_x(0.35 * (spin * 6.0).cos());
    if level >= 2 {
        hit = hit.or(torus(halo, 0.21, 0.014), 2);
    }
    if level >= 3 {
        let halo = (p - v3(0.0, 0.0, 0.50)).rot_y(0.6);
        hit = hit.or(torus(halo, 0.26, 0.014), 1);
    }
    Hit {
        d: hit.d * k * 0.9,
        ..hit
    }
}

pub fn dragon_mats(level: u8) -> Vec<Mat> {
    vec![
        Mat {
            rough: 0.4,
            ..Mat::matte([0xB8_30_24, 0xC0_28_20, 0x8A_14_24][level as usize - 1])
        },
        trim(level),
        Mat {
            color: rgb(0xFF_90_20),
            rough: 0.5,
            metal: 0.0,
            glow: 4.5,
        },
        Mat::shiny(0xF4_E8_CC),
        Mat::matte(0x38_12_12),
    ]
}

/// Testa di drago in bronzo smaltato, con le fauci accese.
pub fn dragon(p: V3, level: u8) -> Hit {
    let k = 0.90 + 0.12 * f32::from(level);
    let p = p * (1.0 / k);
    let q = mirror(p);
    let mut hit = Hit::new(cone(p, 0.0, 0.08, 0.24, 0.19), 1);
    hit = hit.or(
        taper(p, v3(-0.08, 0.0, 0.06), v3(-0.02, 0.0, 0.36), 0.17, 0.13),
        0,
    );
    hit = hit.blend(
        ellipsoid(p - v3(0.06, 0.0, 0.44), v3(0.22, 0.17, 0.15)),
        0,
        0.08,
    );
    hit = hit.blend(
        ellipsoid(p - v3(0.30, 0.0, 0.44), v3(0.18, 0.105, 0.065)),
        0,
        0.05,
    );
    let jaw = (p - v3(0.10, 0.0, 0.32)).rot_y(-0.32);
    hit = hit.blend(
        ellipsoid(jaw - v3(0.16, 0.0, 0.0), v3(0.19, 0.095, 0.04)),
        0,
        0.03,
    );
    hit = hit.or(
        ellipsoid(p - v3(0.20, 0.0, 0.365), v3(0.17, 0.075, 0.045)),
        2,
    );
    for x in [0.30, 0.38, 0.44] {
        hit = hit.or(
            taper(q, v3(x, 0.07, 0.40), v3(x, 0.07, 0.335), 0.018, 0.003),
            3,
        );
    }
    hit = hit.or(
        taper(q, v3(0.0, 0.10, 0.54), v3(-0.20, 0.17, 0.70), 0.05, 0.03),
        3,
    );
    hit = hit.or(
        taper(q, v3(-0.20, 0.17, 0.70), v3(-0.22, 0.16, 0.86), 0.03, 0.004),
        3,
    );
    hit = hit.or(sphere(q - v3(0.20, 0.12, 0.50), 0.034), 2);
    hit = hit.or(
        ellipsoid(q - v3(0.18, 0.12, 0.555), v3(0.08, 0.045, 0.025)),
        4,
    );
    for i in 0..4 {
        let z = 0.60 - 0.12 * i as f32;
        hit = hit.or(
            cone(
                (p - v3(-0.10 - 0.035 * i as f32, 0.0, z)).rot_y(0.7),
                0.0,
                0.13,
                0.04,
                0.003,
            ),
            1,
        );
    }
    if level >= 2 {
        hit = hit.or(torus(p - v3(-0.05, 0.0, 0.16), 0.17, 0.03), 1);
    }
    Hit {
        d: hit.d * k * 0.85,
        ..hit
    }
}

/// Corona sulla base: argento al secondo livello, oro al terzo.
pub fn crown(p: V3, level: u8, z: f32, r: f32) -> f32 {
    if level < 2 {
        return 9.0;
    }
    // Esagonale come le torri.
    let a = 3f32.sqrt() / 2.0;
    let hex = (p.x.abs() * a + p.y.abs() * 0.5).max(p.y.abs());
    let band = (hex - r).abs() - 0.018;
    let h = if level >= 3 { 0.055 } else { 0.035 };
    band.max((p.z - z).abs() - h) * 0.85
}

pub fn crown_mat(level: u8) -> Mat {
    trim(level.max(2))
}

// ── Scenografia e oggetti ───────────────────────────────────────────

pub fn portal_mats() -> Vec<Mat> {
    vec![
        Mat::matte(0x5C_58_6A),
        Mat {
            color: rgb(0x90_38_F0),
            rough: 0.3,
            metal: 0.0,
            glow: 1.2,
        },
        Mat {
            color: rgb(0xD0_80_FF),
            rough: 0.3,
            metal: 0.0,
            glow: 1.5,
        },
        Mat::matte(0x3E_3A_4C),
        Mat::shiny(0xE8_DC_C0),
    ]
}

/// Portale di pietra attraversato lungo `x`.
pub fn portal(p: V3, t: f32) -> Hit {
    let q = mirror(p);
    let ring = v3(p.y, p.z - 0.62, p.x);
    let r = (ring.x * ring.x + ring.y * ring.y).sqrt();
    let a = ring.y.atan2(ring.x);
    let notch = 0.02 * ((a * 14.0).sin().abs().powf(0.3));
    let q2 = v3((r - 0.56).abs() - 0.085 - notch, ring.z.abs() - 0.13, 0.0);
    let arch = v3(q2.x.max(0.0), q2.y.max(0.0), 0.0).len() + q2.x.max(q2.y).min(0.0) - 0.015;
    let mut hit = Hit::new(arch * 0.8, 0);
    let swirl = (a * 3.0 + r * 9.0 - t * TAU).sin();
    let disc = (ring.z.abs() - 0.02 - 0.015 * swirl).max(r - 0.50);
    hit = hit.or(disc * 0.7, if swirl > 0.35 { 2 } else { 1 });
    hit = hit.or(
        cuboid(q - v3(0.0, 0.62, 0.10), v3(0.22, 0.17, 0.14), 0.03),
        3,
    );
    hit = hit.or(
        cuboid(q - v3(0.0, 0.62, 0.30), v3(0.16, 0.12, 0.08), 0.02),
        0,
    );
    hit = hit.or(cone(p - v3(0.0, 0.0, 1.24), 0.0, 0.22, 0.09, 0.004), 4);
    hit.or(
        taper(q, v3(0.0, 0.16, 1.24), v3(0.0, 0.34, 1.44), 0.05, 0.006),
        4,
    )
}

pub fn cactus_mats() -> Vec<Mat> {
    vec![
        Mat::matte(0x4F_9A_48),
        Mat::matte(0xFF_6A_9A),
        Mat::matte(0x3A_7A_3A),
    ]
}

pub fn cactus(p: V3) -> Hit {
    let rib = |p: V3, r: f32| {
        let a = p.y.atan2(p.x);
        r + 0.012 * (a * 9.0).cos()
    };
    let body = capsule(p, v3(0.0, 0.0, 0.0), v3(0.0, 0.0, 0.85), 0.0) - rib(p, 0.13);
    let mut hit = Hit::new(body * 0.8, 0);
    for (s, z, up) in [(1.0, 0.38, 0.32), (-1.0, 0.52, 0.24)] {
        let elbow = v3(0.30 * s, 0.0, z);
        let arm = capsule(p, v3(0.0, 0.0, z), elbow, 0.075).min(capsule(
            p,
            elbow,
            elbow + v3(0.0, 0.0, up),
            0.08,
        ));
        hit = hit.blend(arm, 0, 0.04);
        hit = hit.or(sphere(p - elbow - v3(0.0, 0.0, up + 0.08), 0.035), 1);
    }
    hit.or(sphere(p - v3(0.03, 0.03, 0.99), 0.05), 1)
}

// ── Snake ───────────────────────────────────────────────────────────

pub fn snake_mats() -> Vec<Mat> {
    vec![
        Mat {
            rough: 0.22,
            ..Mat::matte(0x3F_B0_3A)
        },
        Mat {
            rough: 0.22,
            ..Mat::matte(0xF2_D0_3C)
        },
        Mat::shiny(0xFA_FA_F2),
        Mat::shiny(0x10_14_10),
        Mat::matte(0xE0_28_40),
        Mat {
            rough: 0.3,
            ..Mat::matte(0x2A_7E_30)
        },
    ]
}

pub fn snake_head(p: V3) -> Hit {
    let q = mirror(p);
    let p = p - v3(0.0, 0.0, 0.30);
    let q = q - v3(0.0, 0.0, 0.30);
    let mut hit = Hit::new(ellipsoid(p, v3(0.42, 0.36, 0.30)), 0);
    hit = hit.blend(
        ellipsoid(p - v3(0.28, 0.0, -0.05), v3(0.26, 0.28, 0.19)),
        0,
        0.10,
    );
    hit = hit.or(ellipsoid(p - v3(0.27, 0.0, -0.13), v3(0.27, 0.27, 0.13)), 1);
    let eye = q - v3(0.14, 0.20, 0.24);
    hit = hit.or(sphere(eye, 0.135), 2);
    hit = hit.or(sphere(eye - v3(0.06, 0.025, 0.045), 0.088), 3);
    hit = hit.or(sphere(eye - v3(0.095, 0.0, 0.115), 0.026), 2);
    hit = hit.or(sphere(q - v3(0.50, 0.08, 0.03), 0.022), 3);
    let tongue = capsule(p, v3(0.45, 0.0, -0.10), v3(0.68, 0.0, -0.13), 0.02).min(capsule(
        q,
        v3(0.68, 0.0, -0.13),
        v3(0.77, 0.06, -0.11),
        0.014,
    ));
    hit = hit.or(tongue, 4);
    hit.or(ellipsoid(p - v3(-0.18, 0.0, 0.20), v3(0.16, 0.16, 0.12)), 5)
}

pub fn snake_bead(p: V3, r: f32, dark: bool) -> Hit {
    let c = p - v3(0.0, 0.0, r * 0.85);
    let m = if dark { 5 } else { 0 };
    let mut hit = Hit::new(ellipsoid(c, v3(r, r, r * 0.86)), m);
    // Macchia gialla sul dorso.
    hit = hit.or(
        ellipsoid(c - v3(0.0, 0.0, r * 0.62), v3(r * 0.5, r * 0.5, r * 0.28)),
        1,
    );
    hit
}

pub fn fruit_mats() -> Vec<Mat> {
    vec![
        Mat {
            rough: 0.12,
            ..Mat::matte(0xD8_1C_24)
        },
        Mat::matte(0x6A_40_20),
        Mat {
            rough: 0.4,
            ..Mat::matte(0x50_B0_38)
        },
        Mat {
            rough: 0.16,
            glow: 0.25,
            ..Mat::metal(0xFF_BC_28)
        },
        Mat::matte(0xF6_EC_D8),
        Mat {
            color: rgb(0x40_B8_FF),
            rough: 0.04,
            metal: 0.25,
            glow: 0.45,
        },
        Mat {
            rough: 0.2,
            ..Mat::matte(0x90_30_C0)
        },
    ]
}

/// 0 mela, 1 mela d'oro, 2 fungo, 3 gemma, 4 uva.
pub fn fruit(p: V3, kind: u8) -> Hit {
    match kind {
        0 | 1 => {
            let c = p - v3(0.0, 0.0, 0.29);
            let r = (c.x * c.x + c.y * c.y).sqrt();
            let dip = 0.09 * (-r * r * 40.0).exp();
            let body = ellipsoid(c, v3(0.31, 0.31, 0.28)) + if c.z > 0.0 { dip } else { dip * 0.6 };
            let mut hit = Hit::new(body * 0.85, if kind == 0 { 0 } else { 3 });
            hit = hit.or(
                taper(c, v3(0.0, 0.0, 0.16), v3(0.05, 0.0, 0.40), 0.018, 0.026),
                1,
            );
            hit.or(
                ellipsoid((c - v3(0.15, 0.0, 0.36)).rot_y(0.35), v3(0.12, 0.06, 0.02)),
                2,
            )
        }
        2 => {
            let cap = ellipsoid(p - v3(0.0, 0.0, 0.30), v3(0.34, 0.34, 0.26)).max(0.27 - p.z);
            let mut hit = Hit::new(cone(p, 0.0, 0.32, 0.12, 0.10) - 0.02, 4);
            hit = hit.or(cap, 0);
            let s = around(p, 5.0);
            hit = hit.or(ellipsoid(s - v3(0.24, 0.0, 0.44), v3(0.06, 0.06, 0.04)), 4);
            hit.or(ellipsoid(p - v3(0.0, 0.0, 0.55), v3(0.09, 0.09, 0.03)), 4)
        }
        3 => {
            let q = around(p - v3(0.0, 0.0, 0.34), 8.0);
            let top = (q.x * 0.6 + q.z * 0.8 - 0.235).max(q.z - 0.13);
            let bottom = q.x * 0.72 - q.z * 0.69 - 0.215;
            Hit::new(top.max(bottom), 5)
        }
        _ => {
            let mut hit = FAR;
            for i in 0..11 {
                let a = i as f32 * 2.4;
                let layer = [0.48, 0.34, 0.20][(i / 4).min(2)];
                let r = [0.17, 0.13, 0.05][(i / 4).min(2)];
                hit = hit.or(sphere(p - v3(r * a.cos(), r * a.sin(), layer), 0.115), 6);
            }
            hit = hit.or(capsule(p, v3(0.0, 0.0, 0.5), v3(0.03, 0.0, 0.68), 0.02), 1);
            hit.or(ellipsoid(p - v3(0.12, 0.0, 0.62), v3(0.13, 0.09, 0.02)), 2)
        }
    }
}

// ── Vista di fronte: blocchi, tessere, icone ────────────────────────
// Qui lo schermo è `x`, `z`; `y` esce verso chi guarda.

/// Tessera con smusso: semilato 0.5.
pub fn tile(p: V3, bevel: f32, corner: f32) -> f32 {
    let q = v3(p.x, p.z, 0.0);
    let (ax, az) = (q.x.abs() - 0.485 + corner, q.y.abs() - 0.485 + corner);
    let flat = v3(ax.max(0.0), az.max(0.0), 0.0).len() + ax.max(az).min(0.0) - corner;
    let depth = p.y.abs() - 0.16;
    let slope = (flat + depth + bevel) * std::f32::consts::FRAC_1_SQRT_2;
    flat.max(depth).max(slope)
}

pub const GEMS: [u32; 8] = [
    0x22_C4_EA, 0xF6_C4_20, 0xA8_48_E8, 0x46_C8_40, 0xE8_34_40, 0x34_68_F0, 0xF4_86_20, 0x70_78_88,
];

pub fn gem_mats(color: u32) -> Vec<Mat> {
    vec![
        Mat {
            color: rgb(color),
            rough: 0.10,
            metal: 0.18,
            glow: 0.22,
        },
        Mat {
            color: rgb(color),
            rough: 0.05,
            metal: 0.10,
            glow: 0.62,
        },
    ]
}

/// Gemma del gioco dei blocchi: cornice smussata e cuore sfaccettato.
pub fn gem(p: V3) -> Hit {
    let frame = tile(p, 0.13, 0.05);
    let heart =
        (p.x.abs().max(p.z.abs()) * 0.55 + (p.x.abs() + p.z.abs()) * 0.12 + p.y * 0.8) - 0.31;
    let well = (p.x.abs().max(p.z.abs()) - 0.29).max(0.08 - p.y);
    let mut hit = Hit::new(frame.max(-well), 0);
    hit = hit.or(heart.max(p.x.abs().max(p.z.abs()) - 0.27).max(-p.y), 1);
    Hit {
        d: hit.d * 0.9,
        ..hit
    }
}

pub struct Icon {
    pub name: &'static str,
    pub mats: Vec<Mat>,
    pub sdf: fn(V3) -> Hit,
}

fn front(p: V3) -> V3 {
    // Da vista frontale a modello coricato: `z` del modello verso chi guarda.
    v3(p.x, p.z, p.y)
}

pub fn icons() -> Vec<Icon> {
    vec![
        Icon {
            name: "coin",
            mats: vec![
                Mat {
                    rough: 0.2,
                    ..Mat::metal(0xFF_BE_30)
                },
                Mat {
                    rough: 0.35,
                    ..Mat::metal(0xE0_90_18)
                },
            ],
            sdf: |p| {
                let q = front(p.rot_z(0.45f32.sin(), 0.45f32.cos()));
                let r = (q.x * q.x + q.y * q.y).sqrt();
                let mut hit = Hit::new(cone(q, -0.06, 0.06, 0.42, 0.42) - 0.02, 1);
                hit = hit.or(torus(q - v3(0.0, 0.0, 0.07), 0.38, 0.045), 0);
                let star = (r - 0.17 - 0.07 * (q.y.atan2(q.x) * 5.0 - PI / 2.0).cos())
                    .max(q.z - 0.12)
                    .max(-q.z);
                hit.or(star * 0.6, 0)
            },
        },
        Icon {
            name: "heart",
            mats: vec![Mat {
                rough: 0.12,
                glow: 0.2,
                ..Mat::matte(0xE8_20_38)
            }],
            sdf: |p| {
                let q = v3(p.x.abs(), p.y, p.z);
                let lobe = ellipsoid(q - v3(0.17, 0.0, 0.12), v3(0.23, 0.17, 0.24));
                let tip = taper(q, v3(0.12, 0.0, 0.08), v3(0.0, 0.0, -0.34), 0.20, 0.04);
                Hit::new(smin(lobe, tip, 0.08) * 0.9, 0)
            },
        },
        Icon {
            name: "star",
            mats: vec![Mat {
                rough: 0.18,
                glow: 0.35,
                ..Mat::metal(0xFF_CC_38)
            }],
            sdf: |p| Hit::new(star(p) * 0.7, 0),
        },
        Icon {
            name: "star_off",
            mats: vec![Mat {
                rough: 0.5,
                ..Mat::matte(0x3E_44_54)
            }],
            sdf: |p| Hit::new(star(p) * 0.7, 0),
        },
        Icon {
            name: "skull",
            mats: vec![
                Mat {
                    rough: 0.45,
                    ..Mat::matte(0xF0_E8_D4)
                },
                Mat::matte(0x18_12_1C),
            ],
            sdf: |p| {
                let q = v3(p.x.abs(), p.y, p.z);
                let mut hit = Hit::new(ellipsoid(p - v3(0.0, 0.0, 0.10), v3(0.36, 0.30, 0.32)), 0);
                hit = hit.blend(
                    cuboid(p - v3(0.0, 0.02, -0.24), v3(0.18, 0.18, 0.12), 0.05),
                    0,
                    0.08,
                );
                hit = hit.or(ellipsoid(q - v3(0.14, 0.24, 0.06), v3(0.10, 0.09, 0.11)), 1);
                hit = hit.or(ellipsoid(p - v3(0.0, 0.29, -0.09), v3(0.04, 0.05, 0.06)), 1);
                hit.or(
                    cuboid(q - v3(0.06, 0.20, -0.30), v3(0.012, 0.03, 0.07), 0.005),
                    1,
                )
            },
        },
        Icon {
            name: "meteor",
            mats: vec![
                Mat::matte(0x54_34_2A),
                Mat {
                    color: rgb(0xFF_8A_18),
                    rough: 0.5,
                    metal: 0.0,
                    glow: 3.6,
                },
                Mat {
                    color: rgb(0xFF_D0_40),
                    rough: 0.5,
                    metal: 0.0,
                    glow: 3.6,
                },
            ],
            sdf: |p| {
                let c = v3(-0.12, 0.0, -0.12);
                let bump = 0.025 * ((p.x * 17.0).sin() * (p.z * 15.0).sin() + (p.y * 19.0).sin());
                let mut hit = Hit::new((sphere(p - c, 0.25) + bump) * 0.7, 0);
                let crack = (p.x * 9.0 + (p.z * 11.0).sin()).sin().abs() < 0.16;
                if crack {
                    hit.m = 1;
                }
                let tails = [(0.40, 0.42, 0.17), (0.18, 0.44, 0.12), (0.44, 0.16, 0.12)];
                for (i, (x, z, r)) in tails.into_iter().enumerate() {
                    let m = if i == 0 { 1 } else { 2 };
                    hit = hit.or(
                        taper(
                            p,
                            c + v3(0.05, -0.12, 0.05),
                            v3(x, -0.12, z),
                            r + 0.09,
                            0.01,
                        ),
                        m,
                    );
                }
                hit
            },
        },
        Icon {
            name: "freeze",
            mats: vec![Mat {
                color: rgb(0x90_DC_FF),
                rough: 0.06,
                metal: 0.1,
                glow: 0.75,
            }],
            sdf: |p| {
                let q = around(front(p), 6.0);
                let m = v3(q.x, q.y.abs(), q.z);
                let mut d = capsule(q, v3(0.0, 0.0, 0.0), v3(0.42, 0.0, 0.0), 0.042);
                d = d.min(capsule(m, v3(0.24, 0.0, 0.0), v3(0.35, 0.12, 0.0), 0.034));
                d = d.min(capsule(m, v3(0.13, 0.0, 0.0), v3(0.20, 0.08, 0.0), 0.030));
                Hit::new(d, 0)
            },
        },
        Icon {
            name: "ball",
            mats: vec![Mat {
                rough: 0.3,
                ..Mat::metal(0x40_44_50)
            }],
            sdf: |p| Hit::new(sphere(p, 0.42), 0),
        },
    ]
}

fn star(p: V3) -> f32 {
    let q = front(p);
    let a = q.y.atan2(q.x) - PI / 2.0;
    let step = TAU / 5.0;
    let a = (a - step * (a / step).round()).abs();
    let r = (q.x * q.x + q.y * q.y).sqrt();
    let (x, y) = (r * a.cos(), r * a.sin());
    // Lato fra la punta (0.46) e l'incavo.
    let (bx, by) = (0.21 * (step / 2.0).cos(), 0.21 * (step / 2.0).sin());
    let (nx, ny) = (by, 0.46 - bx);
    let l = (nx * nx + ny * ny).sqrt();
    let edge = ((x - 0.46) * nx + y * ny) / l;
    (edge * 0.8 + q.z.abs() * 0.75 - 0.03).max(edge)
}

/// Materiali delle tessere 2048, dal legno al cristallo.
pub fn tile_mats(i: usize) -> Vec<Mat> {
    let m = |hex: u32, rough: f32, metal: f32, glow: f32| Mat {
        color: rgb(hex),
        rough,
        metal,
        glow,
    };
    vec![
        [
            m(0xD9_BE_92, 0.80, 0.0, 0.0),
            m(0xB9_80_4A, 0.70, 0.0, 0.0),
            m(0xE8_85_3A, 0.35, 0.0, 0.0),
            m(0xDC_55_38, 0.30, 0.0, 0.0),
            m(0xC4_28_40, 0.18, 0.0, 0.08),
            m(0xA8_30_90, 0.14, 0.05, 0.12),
            m(0x6A_3C_D0, 0.10, 0.10, 0.18),
            m(0x2C_70_E0, 0.08, 0.12, 0.22),
            m(0x18_B0_C0, 0.06, 0.15, 0.26),
            m(0x28_B8_58, 0.05, 0.15, 0.32),
            m(0xFF_BC_28, 0.16, 1.00, 0.25),
            m(0xE8_EE_FA, 0.10, 1.00, 0.30),
            m(0x2A_24_3C, 0.06, 0.60, 0.30),
        ][i],
    ]
}
