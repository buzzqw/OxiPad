//! Luce del terreno, accordata con quella degli sprite.

use crate::v3::{V3, v3};

const SUN: V3 = v3(-0.52, 0.26, 0.81);
/// Direzione dello sguardo nella vista inclinata.
const EYE: V3 = v3(0.0, -0.559, -0.829);

pub fn ground_light(color: V3, n: V3, shadow: f32, ao: f32, gloss: f32) -> V3 {
    let sun = v3(3.0, 2.65, 2.1) * (n.dot(SUN).max(0.0) * shadow);
    let sky = v3(0.42, 0.55, 0.78) * (0.55 + 0.45 * n.z) * ao;
    let mut out = color * (sun + sky);
    if gloss > 0.0 {
        let half = (SUN - EYE).norm();
        let spec = n.dot(half).max(0.0).powf(20.0 + 160.0 * gloss);
        let fresnel = 0.12 + 0.5 * (1.0 + EYE.dot(n)).clamp(0.0, 1.0).powi(3);
        out += (v3(2.2, 2.0, 1.7) * spec * shadow + v3(0.5, 0.66, 0.9) * fresnel * ao) * gloss;
    }
    out
}

/// Curva cinematografica e sRGB.
pub fn encode(c: V3) -> [u8; 3] {
    let f = |x: f32| {
        let x = x.max(0.0) * 0.66;
        let y = ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0);
        (y.powf(1.0 / 2.2) * 255.0) as u8
    };
    [f(c.x), f(c.y), f(c.z)]
}
