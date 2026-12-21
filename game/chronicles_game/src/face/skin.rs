//! One Catmull-Clark pass after skinning. Cache the topology across all NPCs.
use super::*;
use anatomy::{POINTS, QUADS};
use rig::world;
use std::{collections::HashMap, sync::LazyLock};

#[derive(Clone, Copy, Default)]
struct Sample {
    position: Vec3,
    color: Vec3,
    uv: Vec2,
}

impl Sample {
    fn add(&mut self, v: Self, w: f32) {
        self.position += v.position * w;
        self.color += v.color * w;
        self.uv += v.uv * w;
    }
}

struct Edge {
    ends: [usize; 2],
    faces: [usize; 2],
}

struct Topology {
    edges: Vec<Edge>,
    degree: Vec<usize>,
    border: Vec<bool>,
    indices: Vec<u32>,
}

const N: usize = POINTS.len();
const EDGES: usize = N + QUADS.len();

static TOPOLOGY: LazyLock<Topology> = LazyLock::new(|| {
    let mut map = HashMap::new();
    let mut edges: Vec<Edge> = Vec::new();
    let mut degree = vec![0; N];
    let mut indices = Vec::with_capacity(24 * QUADS.len());
    for (face, q) in QUADS.iter().enumerate() {
        let mut e = [0; 4];
        for i in 0..4 {
            let a = q[i] as usize;
            let b = q[(i + 1) % 4] as usize;
            let key = [a.min(b), a.max(b)];
            let id = *map.entry(key).or_insert_with(|| {
                edges.push(Edge {
                    ends: key,
                    faces: [N + face, N + face],
                });
                edges.len() - 1
            });
            edges[id].faces[1] = N + face;
            degree[a] += 1;
            e[i] = (EDGES + id) as u32;
        }
        for i in 0..4 {
            let (a, b, c, d) = (q[i] as u32, e[i], (N + face) as u32, e[(i + 3) % 4]);
            indices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }
    let mut border = vec![false; N];
    for edge in &edges {
        if edge.faces[0] == edge.faces[1] {
            for i in edge.ends {
                border[i] = true;
            }
        }
    }
    Topology {
        edges,
        degree,
        border,
        indices,
    }
});

fn subdivide(cage: &[Sample]) -> Vec<Sample> {
    let t = &*TOPOLOGY;
    let mut out = vec![Sample::default(); EDGES + t.edges.len()];
    for i in 0..N {
        let n = t.degree[i] as f32;
        out[i].add(cage[i], if t.border[i] { 0.75 } else { 1. - 2. / n });
    }
    for (k, q) in QUADS.iter().enumerate() {
        let mut center = Sample::default();
        for &i in q {
            center.add(cage[i as usize], 0.25);
        }
        out[N + k] = center;
        for &i in q {
            let a = i as usize;
            if !t.border[a] {
                out[a].add(center, 1. / (t.degree[a] as f32).powi(2));
            }
        }
    }
    for (k, edge) in t.edges.iter().enumerate() {
        let [a, b] = edge.ends;
        let [f, g] = edge.faces;
        let mut middle = Sample::default();
        if f != g {
            middle.add(out[f], 0.25);
            middle.add(out[g], 0.25);
        }
        for (i, j) in [(a, b), (b, a)] {
            middle.add(cage[i], if f == g { 0.5 } else { 0.25 });
            if !t.border[i] {
                out[i].add(cage[j], 1. / (t.degree[i] as f32).powi(2));
            } else if f == g {
                out[i].add(cage[j], 0.125);
            }
        }
        out[EDGES + k] = middle;
    }
    out
}

impl Face {
    fn pigment(&self, v: Vec3, index: usize, c: &Palette) -> Vec3 {
        let (x, y, z) = (v.x.abs(), v.y, v.z);
        let row = POINTS[index][10];
        let mask = ramp((z + 9.) / 22.);
        let socket = gauss((x - 31.) / 19., (y - 2.) / 10.) * mask;
        let blush = (gauss((x - 42.) / 21., (y + 25.) / 15.)
            + 0.65 * gauss(x / 14., (y + 39.) / 11.))
            * mask;
        let nostril = gauss((x - 9.) / 4., (y + 44.) / 3.) * mask;
        // A flush deepens the cheeks and warms the whole face a little.
        let flush = self.e.blush;
        let mut color = c.skin
            * (Vec3::ONE
                - Vec3::new(0.34, 0.58, 0.57) * socket
                - Vec3::new(0.01, 0.22, 0.16) * blush * (1. + 1.3 * flush)
                - Vec3::new(0., 0.05, 0.045) * flush * mask)
            * (1. - 0.65 * nostril);
        let lid = POINTS[index][9] as f32 * 0.0001;
        let liner = if lid > 0. {
            0.88 * ramp(lid * 2.8)
        } else {
            0.65 * ramp(-lid * 1.6)
        };
        let crease = gauss((x - 31.) / 16., (y - 8.) / 1.85) * mask;
        color *= 1. - 0.34 * crease;
        color = color.lerp(tone(0x311921), liner);
        if row != 0 {
            let k = row.unsigned_abs() as usize;
            let lip = c.skin * Vec3::new(0.81, 0.42, 0.48) + tone(0x451223);
            let strength = [0., 0.06, 0.38, 0.78, 1., 1., 1., 1.][k];
            let shade = [1., 1., 1., 1., 0.93, 0.65, 0.19, 0.075][k];
            color = color.lerp(lip * shade * if row > 0 { 0.77 } else { 1. }, strength);
        }
        color.max(Vec3::ZERO)
    }

    pub(in super::super) fn skin(&self, m: &mut Paint, c: &Palette) {
        self.skin_at(m, c, 0.);
    }

    pub(in super::super) fn skin_at(&self, m: &mut Paint, c: &Palette, blink: f32) {
        let cage: Vec<_> = (0..N)
            .map(|i| {
                let v = self.rest(i);
                let back = ramp((-v.z - 40.) / 60.);
                let h = (v.y + 23.) / 22.;
                let u = 0.5 + v.x / 190.;
                let front = 0.5 + 0.3 * h.atan();
                Sample {
                    position: self.deform(v, i, blink),
                    color: self.pigment(v, i, c),
                    uv: Vec2::new(u, blend(front, 0.83 + v.y / 1100., back)),
                }
            })
            .collect();
        let points = subdivide(&cage);
        m.indices = TOPOLOGY.indices.clone();
        let mut normals = vec![Vec3::ZERO; points.len()];
        for tri in m.indices.chunks_exact(3) {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| i as usize);
            let n = (points[b].position - points[a].position)
                .cross(points[c].position - points[a].position);
            for i in [a, b, c] {
                normals[i] += n;
            }
        }
        for (v, n) in points.iter().zip(normals) {
            m.xyz.push(world(v.position).to_array());
            m.normals
                .push(n.try_normalize().unwrap_or(Vec3::Z).to_array());
            m.colors.push(v.color.extend(1.).to_array());
            m.uv.push(Surface::Complexion.uv(v.uv.x, v.uv.y));
        }
        self.brows(m, c);
    }
}
