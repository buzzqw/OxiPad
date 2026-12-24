//! Path tracer: sole d'area, cielo, un rimbalzo, riflessi. Il piano
//! `z = 0` è invisibile ma raccoglie l'ombra, che finisce nell'alfa.

use crate::mesh::Tri;
use crate::sdf::{Hit, Mat};
use crate::v3::{V3, v3};

/// Seno e coseno dell'inclinazione della camera, come nel gioco.
pub const TILT: (f32, f32) = (0.829, 0.559);
/// Vista di fronte, appena dall'alto.
pub const FRONT: (f32, f32) = (0.0, 1.0);
const SUN: V3 = v3(-0.52, 0.26, 0.81);
const FRONT_SUN: V3 = v3(-0.42, 0.72, 0.55);
const SUN_COLOR: V3 = v3(3.0, 2.65, 2.1);

pub struct Scene<'a> {
    pub tris: Vec<Tri>,
    pub sdf: Option<Box<dyn Fn(V3) -> Hit + Sync + 'a>>,
    pub mats: Vec<Mat>,
    pub sun: V3,
    nodes: Vec<Bvh>,
    order: Vec<u32>,
}

struct Bvh {
    lo: V3,
    hi: V3,
    /// Foglia: primo indice e numero; ramo: figlio sinistro e 0.
    at: u32,
    count: u32,
}

#[derive(Clone, Copy)]
struct Surface {
    p: V3,
    n: V3,
    mat: Mat,
}

pub struct Rand(u64);
impl Rand {
    fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

fn lo(a: V3, b: V3) -> V3 {
    v3(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z))
}
fn hi(a: V3, b: V3) -> V3 {
    v3(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z))
}
fn cross(a: V3, b: V3) -> V3 {
    v3(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

impl<'a> Scene<'a> {
    pub fn new(
        tris: Vec<Tri>,
        sdf: Option<Box<dyn Fn(V3) -> Hit + Sync + 'a>>,
        mats: Vec<Mat>,
    ) -> Self {
        let mut scene = Self {
            order: (0..tris.len() as u32).collect(),
            tris,
            sdf,
            mats,
            sun: SUN,
            nodes: Vec::new(),
        };
        if !scene.tris.is_empty() {
            scene.split(0, scene.tris.len());
        }
        scene
    }

    /// Luce per le viste di fronte.
    pub fn front(mut self) -> Self {
        self.sun = FRONT_SUN;
        self
    }

    fn split(&mut self, from: usize, to: usize) -> usize {
        let (mut a, mut b) = (v3(1e9, 1e9, 1e9), v3(-1e9, -1e9, -1e9));
        for i in &self.order[from..to] {
            for p in self.tris[*i as usize].p {
                a = lo(a, p);
                b = hi(b, p);
            }
        }
        let id = self.nodes.len();
        self.nodes.push(Bvh {
            lo: a,
            hi: b,
            at: from as u32,
            count: (to - from) as u32,
        });
        if to - from > 4 {
            let size = b - a;
            let key = |t: &Tri| {
                let c = t.p[0] + t.p[1] + t.p[2];
                if size.x >= size.y && size.x >= size.z {
                    c.x
                } else if size.y >= size.z {
                    c.y
                } else {
                    c.z
                }
            };
            let tris = &self.tris;
            self.order[from..to]
                .sort_by(|x, y| key(&tris[*x as usize]).total_cmp(&key(&tris[*y as usize])));
            let mid = usize::midpoint(from, to);
            self.split(from, mid);
            let right = self.split(mid, to);
            self.nodes[id].at = right as u32;
            self.nodes[id].count = 0;
        }
        id
    }

    fn mesh_hit(&self, o: V3, d: V3, mut best: f32, any: bool) -> Option<(f32, u32, f32, f32)> {
        let mut found = None;
        if self.nodes.is_empty() {
            return None;
        }
        let inv = v3(1.0 / d.x, 1.0 / d.y, 1.0 / d.z);
        let mut stack = [0u32; 48];
        let mut top = 1;
        while top > 0 {
            top -= 1;
            let id = stack[top];
            let node = &self.nodes[id as usize];
            let (a, b) = ((node.lo - o) * inv, (node.hi - o) * inv);
            let near = a.x.min(b.x).max(a.y.min(b.y)).max(a.z.min(b.z));
            let far = a.x.max(b.x).min(a.y.max(b.y)).min(a.z.max(b.z));
            if near > far || far < 0.0 || near > best {
                continue;
            }
            if node.count == 0 {
                stack[top] = node.at;
                stack[top + 1] = id + 1;
                top += 2;
                continue;
            }
            for i in &self.order[node.at as usize..(node.at + node.count) as usize] {
                let t = &self.tris[*i as usize];
                let (e1, e2) = (t.p[1] - t.p[0], t.p[2] - t.p[0]);
                let h = cross(d, e2);
                let det = e1.dot(h);
                if det.abs() < 1e-12 {
                    continue;
                }
                let s = o - t.p[0];
                let u = s.dot(h) / det;
                let q = cross(s, e1);
                let v = d.dot(q) / det;
                let dist = e2.dot(q) / det;
                if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && dist > 1e-4 && dist < best {
                    best = dist;
                    found = Some((dist, *i, u, v));
                    if any {
                        return found;
                    }
                }
            }
        }
        found
    }

    fn sdf_hit(&self, o: V3, d: V3, best: f32) -> Option<(f32, u8)> {
        let f = self.sdf.as_ref()?;
        let mut t = 0.0;
        for _ in 0..160 {
            let hit = f(o + d * t);
            if hit.d < 0.0012 {
                return Some((t, hit.m));
            }
            t += hit.d * 0.85;
            if t > best.min(12.0) {
                return None;
            }
        }
        None
    }

    fn hit(&self, o: V3, d: V3) -> Option<Surface> {
        let mesh = self.mesh_hit(o, d, 1e3, false);
        let limit = mesh.map_or(1e3, |m| m.0);
        if let Some((t, m)) = self.sdf_hit(o, d, limit) {
            let p = o + d * t;
            let f = self.sdf.as_ref().expect("c'è");
            let e = 0.003;
            let k = |a: f32, b: f32, c: f32| v3(a, b, c) * f(p + v3(a, b, c) * e).d;
            let n =
                (k(1.0, -1.0, -1.0) + k(-1.0, -1.0, 1.0) + k(-1.0, 1.0, -1.0) + k(1.0, 1.0, 1.0))
                    .norm();
            return Some(Surface {
                p,
                n,
                mat: self.mats[m as usize],
            });
        }
        let (t, i, u, v) = mesh?;
        let tri = &self.tris[i as usize];
        let w = 1.0 - u - v;
        let mut n = (tri.n[0] * w + tri.n[1] * u + tri.n[2] * v).norm();
        let flat = cross(tri.p[1] - tri.p[0], tri.p[2] - tri.p[0]).norm();
        let flat = if flat.dot(d) > 0.0 { -flat } else { flat };
        if n.dot(flat) < 0.0 {
            n = -n;
        }
        let uv = [0, 1].map(|k| tri.uv[0][k] * w + tri.uv[1][k] * u + tri.uv[2][k] * v);
        let color = tri.tex.as_ref().map_or(v3(1.0, 1.0, 1.0), |t| t.at(uv)) * tri.tint;
        Some(Surface {
            p: o + d * t + flat * 0.001,
            n,
            mat: Mat {
                color,
                rough: tri.rough,
                metal: tri.metal,
                glow: tri.glow,
            },
        })
    }

    fn blocked(&self, o: V3, d: V3) -> bool {
        self.mesh_hit(o, d, 1e3, true).is_some() || self.sdf_hit(o, d, 1e3).is_some()
    }

    /// Luce diretta del sole su una superficie, con penombra.
    fn direct(&self, p: V3, n: V3, r: &mut Rand) -> f32 {
        let d = (self.sun + ball(r) * 0.06).norm();
        let lambert = n.dot(d);
        if lambert <= 0.0 || self.blocked(p + n * 0.006, d) {
            0.0
        } else {
            lambert
        }
    }

    fn radiance(&self, s: Surface, d: V3, r: &mut Rand, depth: u32) -> V3 {
        let glow = s.mat.color * s.mat.glow;
        let direct = SUN_COLOR * self.direct(s.p, s.n, r);
        let gloss = 1.0 - s.mat.rough;
        // Riflesso: raggio specchiato e sparso secondo la ruvidità.
        let fresnel = (1.0 - (-d.dot(s.n)).clamp(0.0, 1.0)).powi(5);
        let strength = s.mat.metal * 0.75 + (0.04 + 0.6 * fresnel) * gloss;
        let bounce = (s.n + ball(r)).norm();
        let o = s.p + s.n * 0.006;
        let incoming = |d: V3, r: &mut Rand, sky: fn(V3, V3) -> V3| -> V3 {
            match self.hit(o, d) {
                Some(next) if depth == 0 => self.radiance(next, d, r, 1),
                Some(next) => {
                    next.mat.color * v3(0.35, 0.38, 0.42) + next.mat.color * next.mat.glow
                }
                // Il prato (invisibile) rimanda un po' di luce.
                None if d.z < 0.0 => v3(0.24, 0.23, 0.16),
                None => sky(d, self.sun),
            }
        };
        let diffuse =
            s.mat.color * (direct + incoming(bounce, r, soft_sky)) * (1.0 - s.mat.metal * 0.85);
        let mut out = diffuse + glow;
        if strength > 0.01 {
            let mirror = d - s.n * (2.0 * d.dot(s.n));
            let m = (mirror + ball(r) * (s.mat.rough * s.mat.rough * 0.9)).norm();
            let tint = v3(1.0, 1.0, 1.0).mix(s.mat.color, s.mat.metal);
            if m.dot(s.n) > 0.0 {
                let light = incoming(m, r, sharp_sky);
                out += tint * light * strength;
            }
        }
        out
    }
}

fn ball(r: &mut Rand) -> V3 {
    let z = r.unit() * 2.0 - 1.0;
    let a = r.unit() * std::f32::consts::TAU;
    let k = (1.0 - z * z).sqrt();
    v3(k * a.cos(), k * a.sin(), z)
}

fn soft_sky(d: V3, _sun: V3) -> V3 {
    v3(0.80, 0.86, 0.95).mix(v3(0.42, 0.60, 0.95), d.z.clamp(0.0, 1.0).sqrt()) * 0.85
}

fn sharp_sky(d: V3, sun: V3) -> V3 {
    // Fascia chiara all'orizzonte e sole: danno vita ai metalli.
    soft_sky(d, sun)
        + v3(9.0, 8.0, 6.0) * d.dot(sun).max(0.0).powi(90)
        + v3(0.8, 0.8, 0.85) * (-(d.z - 0.25).powi(2) * 40.0).exp()
}

fn tonemap(c: V3) -> [f32; 3] {
    let f = |x: f32| {
        let x = x.max(0.0) * 0.72;
        ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14))
            .clamp(0.0, 1.0)
            .powf(1.0 / 2.2)
    };
    [f(c.x), f(c.y), f(c.z)]
}

#[derive(Clone, Copy)]
pub struct View {
    pub w: u32,
    pub h: u32,
    /// Pixel per unità.
    pub scale: f32,
    /// Pixel in cui cade l'origine.
    pub anchor: (f32, f32),
    pub tilt: (f32, f32),
    pub ground: bool,
    pub samples: u32,
}

pub struct Image {
    pub w: u32,
    pub h: u32,
    pub data: Vec<u8>,
}

pub fn render(scene: &Scene, view: View) -> Image {
    let (s, c) = view.tilt;
    let up = v3(0.0, -s, c);
    let dir = v3(0.0, -c, -s);
    let grid = (view.samples as f32).sqrt().ceil() as u32;
    let mut data = Vec::with_capacity((view.w * view.h * 4) as usize);
    let mut r = Rand(0x1234_5678_9ABC_DEF1);
    for y in 0..view.h {
        for x in 0..view.w {
            // Media in premoltiplicato, già in sRGB: bordi puliti.
            let mut sum = [0.0f32; 4];
            for k in 0..grid * grid {
                let jx = ((k % grid) as f32 + r.unit()) / grid as f32;
                let jy = ((k / grid) as f32 + r.unit()) / grid as f32;
                let sx = (x as f32 + jx - view.anchor.0) / view.scale;
                let su = (view.anchor.1 - y as f32 - jy) / view.scale;
                let o = v3(sx, 0.0, 0.0) + up * su - dir * 6.0;
                if let Some(hit) = scene.hit(o, dir) {
                    let l = scene.radiance(hit, dir, &mut r, 0);
                    // Le lucciole del campionamento restano contenute.
                    let l = v3(l.x.min(6.0), l.y.min(6.0), l.z.min(6.0));
                    for (a, b) in sum.iter_mut().zip(tonemap(l)) {
                        *a += b;
                    }
                    sum[3] += 1.0;
                } else if view.ground && s > 0.05 {
                    let p = o + dir * (o.z / s);
                    let n = v3(0.0, 0.0, 1.0);
                    let sun = scene.direct(p, n, &mut r) / SUN.z;
                    let sky = !scene.blocked(p + n * 0.006, (n + ball(&mut r)).norm());
                    let light = 0.68 * sun.min(1.0) + 0.32 * f32::from(u8::from(sky));
                    let a = (1.0 - light) * 0.72;
                    sum[0] += 0.03 * a;
                    sum[1] += 0.04 * a;
                    sum[2] += 0.09 * a;
                    sum[3] += a;
                }
            }
            let n = (grid * grid) as f32;
            let a = sum[3] / n;
            let k = if a > 0.004 { 255.0 / (a * n) } else { 0.0 };
            data.extend([
                (sum[0] * k).min(255.0) as u8,
                (sum[1] * k).min(255.0) as u8,
                (sum[2] * k).min(255.0) as u8,
                (if k > 0.0 { a * 255.0 } else { 0.0 }).round() as u8,
            ]);
        }
    }
    Image {
        w: view.w,
        h: view.h,
        data,
    }
}
