//! Which bones carry each point of the skin.
use crate::bone::{self, Bone};
use glam::Vec3;
use std::collections::HashMap;

/// Up to four bones and the share of each. The shares add up to one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blend {
    pub bones: [u16; 4],
    pub shares: [f32; 4],
}

impl Default for Blend {
    fn default() -> Self {
        Self::one(bone::PELVIS)
    }
}

impl Blend {
    pub const fn one(b: Bone) -> Self {
        Self {
            bones: [b as u16, 0, 0, 0],
            shares: [1., 0., 0., 0.],
        }
    }

    /// From `a` to `b` as `t` goes from 0 to 1.
    pub fn pair(a: Bone, b: Bone, t: f32) -> Self {
        let t = t.clamp(0., 1.);
        Self {
            bones: [a as u16, b as u16, 0, 0],
            shares: [1. - t, t, 0., 0.],
        }
    }

    pub fn packed(row: [u8; 8]) -> Self {
        Self {
            bones: std::array::from_fn(|k| u16::from(row[k])),
            shares: std::array::from_fn(|k| f32::from(row[4 + k]) / 255.),
        }
    }

    /// The bone that carries most of it.
    pub fn main(&self) -> Bone {
        let k = (0..4)
            .max_by(|&a, &b| self.shares[a].total_cmp(&self.shares[b]))
            .unwrap_or(0);
        usize::from(self.bones[k])
    }
}

/// A sum of blends that is cut back to four at the end.
#[derive(Clone, Default)]
struct Sum(Vec<(u16, f32)>);

impl Sum {
    fn add(&mut self, b: &Blend, w: f32) {
        for (bone, share) in b.bones.iter().zip(b.shares) {
            if share > 0. {
                self.put(*bone, share * w);
            }
        }
    }

    fn put(&mut self, bone: u16, w: f32) {
        match self.0.iter_mut().find(|e| e.0 == bone) {
            Some(e) => e.1 += w,
            None => self.0.push((bone, w)),
        }
    }

    fn join(&mut self, o: &Sum, w: f32) {
        for &(b, s) in &o.0 {
            self.put(b, s * w);
        }
    }

    fn finish(mut self) -> Blend {
        self.0
            .sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        self.0.truncate(4);
        let total: f32 = self.0.iter().map(|e| e.1).sum();
        let mut out = Blend {
            bones: [0; 4],
            shares: [0.; 4],
        };
        for (k, (b, s)) in self.0.into_iter().enumerate() {
            out.bones[k] = b;
            out.shares[k] = s / total;
        }
        out
    }
}

/// The blends of a cage after one Catmull-Clark pass: its points, then one
/// for each quad, then one for each edge in the order the quads name them.
pub fn refine(points: &[Blend], quads: &[[u16; 4]]) -> Vec<Blend> {
    let n = points.len();
    let mut edges: Vec<([usize; 2], [usize; 2])> = Vec::new();
    let mut seen = HashMap::new();
    let mut degree = vec![0_u32; n];
    for (face, q) in quads.iter().enumerate() {
        for i in 0..4 {
            let (a, b) = (usize::from(q[i]), usize::from(q[(i + 1) % 4]));
            let key = [a.min(b), a.max(b)];
            let id = *seen.entry(key).or_insert_with(|| {
                edges.push((key, [face, face]));
                edges.len() - 1
            });
            edges[id].1[1] = face;
            degree[a] += 1;
        }
    }
    let mut border = vec![false; n];
    for (ends, faces) in &edges {
        if faces[0] == faces[1] {
            for &i in ends {
                border[i] = true;
            }
        }
    }
    let middles: Vec<Sum> = quads
        .iter()
        .map(|q| {
            let mut s = Sum::default();
            for &i in q {
                s.add(&points[usize::from(i)], 0.25);
            }
            s
        })
        .collect();
    let mut out: Vec<Sum> = (0..n)
        .map(|i| {
            let mut s = Sum::default();
            let keep = if border[i] {
                0.75
            } else {
                1. - 2. / degree[i].max(1) as f32
            };
            s.add(&points[i], keep);
            s
        })
        .collect();
    for (q, m) in quads.iter().zip(&middles) {
        for &i in q {
            let a = usize::from(i);
            if !border[a] {
                out[a].join(m, 1. / (degree[a] as f32).powi(2));
            }
        }
    }
    let mut spans = Vec::with_capacity(edges.len());
    for &([a, b], [f, g]) in &edges {
        let mut s = Sum::default();
        if f != g {
            s.join(&middles[f], 0.25);
            s.join(&middles[g], 0.25);
        }
        for (i, j) in [(a, b), (b, a)] {
            s.add(&points[i], if f == g { 0.5 } else { 0.25 });
            if !border[i] {
                out[i].add(&points[j], 1. / (degree[i] as f32).powi(2));
            } else if f == g {
                out[i].add(&points[j], 0.125);
            }
        }
        spans.push(s);
    }
    out.into_iter()
        .chain(middles)
        .chain(spans)
        .map(Sum::finish)
        .collect()
}

/// What carries something worn at `p`: the skin within `reach` of it, the
/// nearest most.
pub fn under(skin: impl Iterator<Item = (Vec3, Blend)>, p: Vec3, reach: f32) -> Blend {
    let mut sum = Sum::default();
    // Further away than this it carries less than a thousandth.
    let far = 6.9 * reach * reach;
    for (at, blend) in skin {
        let off = at.distance_squared(p);
        if off < far {
            sum.add(&blend, (-off / (reach * reach)).exp());
        }
    }
    if sum.0.is_empty() {
        Blend::default()
    } else {
        sum.finish()
    }
}

/// The blend of a boot. `ball` is how far forward the sole bends.
pub fn boot(p: Vec3, ball: f32) -> Blend {
    let side = usize::from(p.x > 0.);
    let part = |k| bone::of(side, k);
    let shaft = crate::math::smooth((p.y + 0.10 * p.z.clamp(-0.06, 0.06) - 0.082) / 0.078);
    if shaft > 0. {
        return Blend::pair(part(bone::FOOT), part(bone::SHIN), shaft);
    }
    let toe = crate::math::smooth((p.z - ball + 0.020) / 0.040);
    Blend::pair(part(bone::FOOT), part(bone::TOE), toe)
}
