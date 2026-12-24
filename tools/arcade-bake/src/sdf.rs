//! Campi di distanza (SDF) per i modelli che i pacchetti non hanno:
//! melme, viverne, cannoni, cristalli, gemme.

use crate::v3::{V3, rgb, v3};

/// Materiale: colore, ruvidità, metallo e luce propria.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat {
    pub color: V3,
    pub rough: f32,
    pub metal: f32,
    pub glow: f32,
}

impl Mat {
    pub fn matte(hex: u32) -> Self {
        Self {
            color: rgb(hex),
            rough: 0.85,
            metal: 0.0,
            glow: 0.0,
        }
    }
    pub fn shiny(hex: u32) -> Self {
        Self {
            rough: 0.25,
            ..Self::matte(hex)
        }
    }
    pub fn metal(hex: u32) -> Self {
        Self {
            rough: 0.3,
            metal: 1.0,
            ..Self::matte(hex)
        }
    }
    pub fn glow(hex: u32, glow: f32) -> Self {
        Self {
            glow,
            ..Self::matte(hex)
        }
    }
}

/// Distanza e indice del materiale.
#[derive(Debug, Clone, Copy)]
pub struct Hit {
    pub d: f32,
    pub m: u8,
}

pub const FAR: Hit = Hit { d: 1e3, m: 0 };

impl Hit {
    pub fn new(d: f32, m: u8) -> Self {
        Self { d, m }
    }
    /// Unione netta.
    pub fn or(self, d: f32, m: u8) -> Self {
        if d < self.d { Self { d, m } } else { self }
    }
    /// Unione raccordata, che tiene il materiale più vicino.
    pub fn blend(self, d: f32, m: u8, k: f32) -> Self {
        Self {
            d: smin(self.d, d, k),
            m: if d < self.d { m } else { self.m },
        }
    }
    pub fn cut(self, d: f32) -> Self {
        Self {
            d: self.d.max(-d),
            m: self.m,
        }
    }
}

pub fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

pub fn sphere(p: V3, r: f32) -> f32 {
    p.len() - r
}
pub fn ellipsoid(p: V3, r: V3) -> f32 {
    let k0 = v3(p.x / r.x, p.y / r.y, p.z / r.z).len();
    let k1 = v3(p.x / (r.x * r.x), p.y / (r.y * r.y), p.z / (r.z * r.z)).len();
    if k1 < 1e-6 {
        return -r.x.min(r.y).min(r.z);
    }
    k0 * (k0 - 1.0) / k1
}
/// Scatola di semilati `b` con spigoli arrotondati `r`.
pub fn cuboid(p: V3, b: V3, r: f32) -> f32 {
    let q = v3(
        p.x.abs() - b.x + r,
        p.y.abs() - b.y + r,
        p.z.abs() - b.z + r,
    );
    v3(q.x.max(0.0), q.y.max(0.0), q.z.max(0.0)).len() + q.x.max(q.y).max(q.z).min(0.0) - r
}
pub fn capsule(p: V3, a: V3, b: V3, r: f32) -> f32 {
    let (pa, ba) = (p - a, b - a);
    let h = (pa.dot(ba) / ba.dot(ba).max(1e-9)).clamp(0.0, 1.0);
    (pa - ba * h).len() - r
}
/// Segmento con raggio diverso ai due capi.
pub fn taper(p: V3, a: V3, b: V3, ra: f32, rb: f32) -> f32 {
    let (pa, ba) = (p - a, b - a);
    let h = (pa.dot(ba) / ba.dot(ba).max(1e-9)).clamp(0.0, 1.0);
    ((pa - ba * h).len() - (ra + (rb - ra) * h)) * 0.9
}
/// Tronco di cono verticale da `z0` (raggio `r0`) a `z1` (raggio `r1`).
pub fn cone(p: V3, z0: f32, z1: f32, r0: f32, r1: f32) -> f32 {
    let q = (p.x * p.x + p.y * p.y).sqrt();
    let t = ((p.z - z0) / (z1 - z0)).clamp(0.0, 1.0);
    let slope = (r0 - r1) / (z1 - z0);
    let side = (q - (r0 + (r1 - r0) * t)) / (1.0 + slope * slope).sqrt();
    let cap = (z0 - p.z).max(p.z - z1);
    if side > 0.0 && cap > 0.0 {
        (side * side + cap * cap).sqrt()
    } else {
        side.max(cap)
    }
}
pub fn torus(p: V3, r: f32, t: f32) -> f32 {
    let q = (p.x * p.x + p.y * p.y).sqrt() - r;
    (q * q + p.z * p.z).sqrt() - t
}

/// Piega `p` in uno di `n` settori attorno all'asse verticale: ripete un
/// dettaglio (merli, colonne) senza costo.
pub fn repeat_around(p: V3, n: f32) -> V3 {
    let step = std::f32::consts::TAU / n;
    let a = p.y.atan2(p.x);
    let a = a - step * (a / step).round();
    let r = (p.x * p.x + p.y * p.y).sqrt();
    v3(r * a.cos(), r * a.sin(), p.z)
}
