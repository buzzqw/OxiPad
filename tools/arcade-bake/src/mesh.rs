//! Modelli glTF ridotti a triangoli già in posa, nel sistema del gioco:
//! `x` a destra, `y` verso chi guarda, `z` in alto.

use crate::v3::{V3, v3};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

type M4 = [[f32; 4]; 4];

const ID: M4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// Matrici per colonne, come in glTF.
fn mul(a: &M4, b: &M4) -> M4 {
    let mut out = [[0.0; 4]; 4];
    for (c, col) in out.iter_mut().enumerate() {
        for (r, value) in col.iter_mut().enumerate() {
            *value = (0..4).map(|k| a[k][r] * b[c][k]).sum();
        }
    }
    out
}

fn apply(m: &M4, p: [f32; 3], w: f32) -> [f32; 3] {
    let f = |r: usize| m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r] * w;
    [f(0), f(1), f(2)]
}

#[derive(Clone)]
pub struct Texture {
    w: u32,
    h: u32,
    /// Lineare.
    data: Vec<V3>,
}

impl Texture {
    pub fn at(&self, uv: [f32; 2]) -> V3 {
        let x = (uv[0].rem_euclid(1.0) * self.w as f32) as u32;
        let y = (uv[1].rem_euclid(1.0) * self.h as f32) as u32;
        self.data[(y.min(self.h - 1) * self.w + x.min(self.w - 1)) as usize]
    }
}

#[derive(Clone)]
pub struct Tri {
    pub p: [V3; 3],
    pub n: [V3; 3],
    pub uv: [[f32; 2]; 3],
    pub tex: Option<Arc<Texture>>,
    pub tint: V3,
    pub glow: f32,
    pub metal: f32,
    pub rough: f32,
}

struct Node {
    parent: Option<usize>,
    children: Vec<usize>,
    t: [f32; 3],
    r: [f32; 4],
    s: [f32; 3],
    name: String,
    mesh: Option<usize>,
    skin: Option<usize>,
}

struct Prim {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    joints: Vec<[u16; 4]>,
    weights: Vec<[f32; 4]>,
    idx: Vec<u32>,
    tex: Option<Arc<Texture>>,
    tint: V3,
    glow: f32,
}

pub struct Model {
    nodes: Vec<Node>,
    order: Vec<usize>,
    meshes: Vec<Vec<Prim>>,
    /// Giunti e matrici inverse di ogni pelle.
    skins: Vec<(Vec<usize>, Vec<M4>)>,
}

struct Channel {
    node: String,
    kind: u8,
    times: Vec<f32>,
    values: Vec<[f32; 4]>,
}

pub struct Anim {
    channels: Vec<Channel>,
    pub length: f32,
}

fn trs(t: [f32; 3], r: [f32; 4], s: [f32; 3]) -> M4 {
    let [x, y, z, w] = r;
    let m = [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y + z * w),
            2.0 * (x * z - y * w),
        ],
        [
            2.0 * (x * y - z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z + x * w),
        ],
        [
            2.0 * (x * z + y * w),
            2.0 * (y * z - x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ];
    let mut out = ID;
    for c in 0..3 {
        for k in 0..3 {
            out[c][k] = m[c][k] * s[c];
        }
    }
    out[3] = [t[0], t[1], t[2], 1.0];
    out
}

pub fn load(path: &Path) -> Model {
    let (doc, buffers, images) =
        gltf::import(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let textures: Vec<Arc<Texture>> = images
        .iter()
        .map(|img| {
            let step = match img.format {
                gltf::image::Format::R8G8B8 => 3,
                gltf::image::Format::R8G8B8A8 => 4,
                other => panic!("formato {other:?}"),
            };
            let f = |b: u8| (f32::from(b) / 255.0).powf(2.2);
            Arc::new(Texture {
                w: img.width,
                h: img.height,
                data: img
                    .pixels
                    .chunks(step)
                    .map(|p| v3(f(p[0]), f(p[1]), f(p[2])))
                    .collect(),
            })
        })
        .collect();
    let mut nodes: Vec<Node> = doc
        .nodes()
        .map(|n| {
            let (t, r, s) = n.transform().decomposed();
            Node {
                parent: None,
                children: n.children().map(|c| c.index()).collect(),
                t,
                r,
                s,
                name: n.name().unwrap_or("").to_string(),
                mesh: n.mesh().map(|m| m.index()),
                skin: n.skin().map(|s| s.index()),
            }
        })
        .collect();
    for i in 0..nodes.len() {
        for c in nodes[i].children.clone() {
            nodes[c].parent = Some(i);
        }
    }
    let mut order: Vec<usize> = (0..nodes.len())
        .filter(|i| nodes[*i].parent.is_none())
        .collect();
    let mut at = 0;
    while at < order.len() {
        order.extend(nodes[order[at]].children.clone());
        at += 1;
    }
    let meshes = doc
        .meshes()
        .map(|mesh| {
            mesh.primitives()
                .map(|p| {
                    let r = p.reader(|b| Some(&buffers[b.index()]));
                    let pos: Vec<_> = r.read_positions().expect("posizioni").collect();
                    let mat = p.material();
                    let pbr = mat.pbr_metallic_roughness();
                    let c = pbr.base_color_factor();
                    let name = mat.name().unwrap_or("").to_lowercase();
                    let e = mat.emissive_factor();
                    let glows = name.contains("glow") || e.iter().any(|v| *v > 0.1);
                    Prim {
                        nor: r.read_normals().expect("normali").collect(),
                        uv: r
                            .read_tex_coords(0)
                            .map_or_else(|| vec![[0.0; 2]; pos.len()], |t| t.into_f32().collect()),
                        joints: r
                            .read_joints(0)
                            .map_or_else(Vec::new, |j| j.into_u16().collect()),
                        weights: r
                            .read_weights(0)
                            .map_or_else(Vec::new, |w| w.into_f32().collect()),
                        idx: r.read_indices().map_or_else(
                            || (0..pos.len() as u32).collect(),
                            |i| i.into_u32().collect(),
                        ),
                        tex: pbr
                            .base_color_texture()
                            .map(|t| textures[t.texture().source().index()].clone()),
                        tint: v3(c[0], c[1], c[2]),
                        glow: if glows { 3.0 } else { 0.0 },
                        pos,
                    }
                })
                .collect()
        })
        .collect();
    let skins = doc
        .skins()
        .map(|s| {
            let r = s.reader(|b| Some(&buffers[b.index()]));
            (
                s.joints().map(|j| j.index()).collect(),
                r.read_inverse_bind_matrices().expect("pelle").collect(),
            )
        })
        .collect();
    Model {
        nodes,
        order,
        meshes,
        skins,
    }
}

pub fn animation(path: &Path, name: &str) -> Anim {
    use gltf::animation::util::ReadOutputs as Out;
    let (doc, buffers, _) = gltf::import(path).expect("animazioni");
    let anim = doc
        .animations()
        .find(|a| a.name() == Some(name))
        .unwrap_or_else(|| panic!("animazione {name}"));
    let mut length = 0.0f32;
    let channels = anim
        .channels()
        .map(|c| {
            let r = c.reader(|b| Some(&buffers[b.index()]));
            let times: Vec<f32> = r.read_inputs().expect("tempi").collect();
            length = length.max(times.last().copied().unwrap_or(0.0));
            let (kind, values) = match r.read_outputs().expect("valori") {
                Out::Translations(v) => (0, v.map(|v| [v[0], v[1], v[2], 0.0]).collect()),
                Out::Rotations(v) => (1, v.into_f32().collect()),
                Out::Scales(v) => (2, v.map(|v| [v[0], v[1], v[2], 0.0]).collect()),
                Out::MorphTargetWeights(_) => (3, Vec::new()),
            };
            Channel {
                node: c.target().node().name().unwrap_or("").to_string(),
                kind,
                times,
                values,
            }
        })
        .collect();
    Anim { channels, length }
}

impl Channel {
    fn at(&self, t: f32) -> [f32; 4] {
        let i = self.times.partition_point(|x| *x <= t);
        if i == 0 {
            return self.values[0];
        }
        if i >= self.times.len() {
            return self.values[self.times.len() - 1];
        }
        let k = (t - self.times[i - 1]) / (self.times[i] - self.times[i - 1]).max(1e-6);
        let (a, mut b) = (self.values[i - 1], self.values[i]);
        if self.kind == 1 && a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>() < 0.0 {
            b = b.map(|v| -v);
        }
        let mut out = [0.0; 4];
        for j in 0..4 {
            out[j] = a[j] + (b[j] - a[j]) * k;
        }
        if self.kind == 1 {
            let l = out.iter().map(|v| v * v).sum::<f32>().sqrt();
            out = out.map(|v| v / l);
        }
        out
    }
}

/// Come entra un oggetto nella scena.
#[derive(Clone, Copy)]
pub struct Place {
    pub at: V3,
    pub scale: f32,
    /// Rotazione attorno alla verticale, in radianti.
    pub turn: f32,
    pub tint: V3,
    pub metal: f32,
    pub rough: f32,
}

impl Default for Place {
    fn default() -> Self {
        Self {
            at: V3::default(),
            scale: 1.0,
            turn: 0.0,
            tint: v3(1.0, 1.0, 1.0),
            metal: 0.0,
            rough: 0.7,
        }
    }
}

impl Model {
    /// Matrici globali dei nodi, con la posa di `anim` al tempo `t`.
    fn globals(&self, pose: Option<(&Anim, f32)>) -> Vec<M4> {
        let mut local: Vec<([f32; 3], [f32; 4], [f32; 3])> =
            self.nodes.iter().map(|n| (n.t, n.r, n.s)).collect();
        if let Some((anim, t)) = pose {
            let names: HashMap<&str, usize> = self
                .nodes
                .iter()
                .enumerate()
                .map(|(i, n)| (n.name.as_str(), i))
                .collect();
            for c in anim.channels.iter().filter(|c| !c.values.is_empty()) {
                let Some(&i) = names.get(c.node.as_str()) else {
                    continue;
                };
                let v = c.at(t);
                match c.kind {
                    0 => local[i].0 = [v[0], v[1], v[2]],
                    1 => local[i].1 = v,
                    2 => local[i].2 = [v[0], v[1], v[2]],
                    _ => {}
                }
            }
        }
        let mut global = vec![ID; self.nodes.len()];
        for &i in &self.order {
            let m = trs(local[i].0, local[i].1, local[i].2);
            global[i] = self.nodes[i].parent.map_or(m, |p| mul(&global[p], &m));
        }
        global
    }

    /// Triangoli in posa. `skip` esclude nodi per nome; `hold` aggancia
    /// altri modelli ai nodi indicati (armi in mano).
    pub fn bake(
        &self,
        place: Place,
        pose: Option<(&Anim, f32)>,
        skip: &[&str],
        hold: &[(&str, &Model)],
    ) -> Vec<Tri> {
        let global = self.globals(pose);
        let mut out = Vec::new();
        for (i, node) in self.nodes.iter().enumerate() {
            if skip.iter().any(|s| node.name.contains(s)) {
                continue;
            }
            for (_, model) in hold.iter().filter(|(slot, _)| *slot == node.name) {
                let inner = model.globals(None);
                for (j, n) in model.nodes.iter().enumerate() {
                    if let Some(mesh) = n.mesh {
                        emit(
                            &model.meshes[mesh],
                            &mul(&global[i], &inner[j]),
                            None,
                            &place,
                            &mut out,
                        );
                    }
                }
            }
            let Some(mesh) = node.mesh else { continue };
            let skin: Option<Vec<M4>> = node.skin.map(|s| {
                let (joints, inverse) = &self.skins[s];
                joints
                    .iter()
                    .zip(inverse)
                    .map(|(j, m)| mul(&global[*j], m))
                    .collect()
            });
            emit(
                &self.meshes[mesh],
                &global[i],
                skin.as_deref(),
                &place,
                &mut out,
            );
        }
        out
    }

    pub fn names(&self) -> Vec<&str> {
        self.nodes.iter().map(|n| n.name.as_str()).collect()
    }
}

fn emit(prims: &[Prim], matrix: &M4, skin: Option<&[M4]>, place: &Place, out: &mut Vec<Tri>) {
    let (sin, cos) = place.turn.sin_cos();
    for prim in prims {
        let moved: Vec<(V3, V3)> = (0..prim.pos.len())
            .map(|i| {
                let m = match skin {
                    Some(bones) if !prim.joints.is_empty() => {
                        let mut m = [[0.0; 4]; 4];
                        for k in 0..4 {
                            let (j, w) = (prim.joints[i][k] as usize, prim.weights[i][k]);
                            if w > 0.0 {
                                for c in 0..4 {
                                    for r in 0..4 {
                                        m[c][r] += bones[j][c][r] * w;
                                    }
                                }
                            }
                        }
                        m
                    }
                    _ => *matrix,
                };
                let p = apply(&m, prim.pos[i], 1.0);
                let n = apply(&m, prim.nor[i], 0.0);
                (
                    v3(p[0], p[2], p[1]).rot_z(sin, cos) * place.scale + place.at,
                    v3(n[0], n[2], n[1]).rot_z(sin, cos).norm(),
                )
            })
            .collect();
        for t in prim.idx.chunks(3) {
            let i = [t[0] as usize, t[1] as usize, t[2] as usize];
            out.push(Tri {
                p: i.map(|i| moved[i].0),
                n: i.map(|i| moved[i].1),
                uv: i.map(|i| prim.uv[i]),
                tex: prim.tex.clone(),
                tint: prim.tint * place.tint,
                glow: prim.glow,
                metal: place.metal,
                rough: place.rough,
            });
        }
    }
}
