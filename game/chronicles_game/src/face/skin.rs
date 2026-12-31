//! One Catmull-Clark pass after skinning. Cache the topology across all NPCs.
use super::*;
use anatomy::POINTS;
use bevy::render::mesh::VertexAttributeValues;
use chronicles_motion::{bone, skin::refine};
use rig::world;
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
};

#[derive(Clone, Copy, Default)]
struct Sample {
    position: Vec3,
    // RGB pigment, subdivided together with a mask: up to 1 how far this is
    // on the front of the face, above it the gloss of the lips.
    color: Vec4,
    uv: Vec2,
    arm: f32,
    /// Where it is on the face at rest, seen from the front, in millimetres
    /// from between the eyes.
    plain: Vec2,
    /// See [`THIN`].
    thin: f32,
}

impl Sample {
    fn add(&mut self, v: Self, w: f32) {
        self.position += v.position * w;
        self.color += v.color * w;
        self.uv += v.uv * w;
        self.arm += v.arm * w;
        self.plain += v.plain * w;
        self.thin += v.thin * w;
    }
}

struct Edge {
    ends: [usize; 2],
    faces: [usize; 2],
}

struct Topology {
    quads: Vec<[u16; 4]>,
    edges: Vec<Edge>,
    degree: Vec<usize>,
    corner_weights: Vec<[f32; 2]>,
    border: Vec<bool>,
    indices: Vec<u32>,
    forehead: Vec<u32>,
}

// Insert the head first in both layouts. The corresponding faces and
// edges then keep their order, even where the neck ring is welded.
static HEAD: LazyLock<Topology> = LazyLock::new(|| topology(POINTS.len(), anatomy::QUADS.to_vec()));
static WHOLE: LazyLock<Topology> = LazyLock::new(|| {
    let mut quads = anatomy::QUADS.to_vec();
    quads.extend_from_slice(body::QUADS);
    topology(POINTS.len() + body::POINTS.len(), quads)
});
// The bones of each subdivided point, the same for every resident.
static CARRIED: LazyLock<Vec<body::Blend>> = LazyLock::new(|| {
    let cage: Vec<_> = body::carriers().collect();
    refine(&cage, &WHOLE.quads)
});

/// Millimetres of flesh that leave about a third of the light.
const FLESH: f32 = 6.;
/// How much light comes through the head at each point of its cage, straight
/// from the other side: about a half through the rim of an ear, a little
/// through the wings of the nose and none elsewhere. Measured on the face at
/// rest, once for all residents.
static THIN: LazyLock<Vec<f32>> = LazyLock::new(|| {
    let at: Vec<_> = POINTS
        .iter()
        .map(|p| Vec3::new(p[0].into(), p[1].into(), p[2].into()) * 0.01)
        .collect();
    let mut normals = vec![Vec3::ZERO; at.len()];
    let mut ears = Vec::new();
    for q in anatomy::QUADS {
        let q = q.map(usize::from);
        let [a, b, c, d] = q.map(|i| at[i]);
        let n = (c - a).cross(d - b);
        for i in q {
            normals[i] += n;
        }
        if (a + b + c + d).x.abs() > 4. * 58. {
            ears.extend([[a, b, c], [a, c, d]]);
        }
    }
    let through = |i: usize| {
        let (p, n) = (at[i], normals[i].normalize_or(Vec3::Z));
        let (x, y) = (p.x.abs(), p.y);
        // The nose is hollow, which its skin does not show.
        let front = ramp((p.z - 14.) / 12.);
        let wing = 0.24 * gauss((x - 13.5) / 4.5, (y + 41.) / 6.5) * front;
        let tip = 0.12 * gauss(x / 8., (y + 38.) / 7.) * front;
        if x < 62. {
            return wing.max(tip);
        }
        // Straight in, and a little to all sides, for the edges.
        let side = n.any_orthonormal_vector();
        let up = n.cross(side);
        let ways = [Vec3::ZERO, side * 0.6, side * -0.6, up * 0.6, up * -0.6];
        let sum: f32 = ways
            .into_iter()
            .map(|w| {
                let way = (w - n).normalize();
                let depth = ears
                    .iter()
                    .filter_map(|t| leaves(p + way * 0.05, way, t))
                    .fold(f32::MAX, f32::min);
                (-depth / FLESH).exp()
            })
            .sum();
        sum / ways.len() as f32
    };
    (0..at.len()).map(through).collect()
});

/// The whole skin of a man or a woman whom nothing makes other than plain.
fn plain_cage(broad: bool) -> Vec<Sample> {
    let p = Profile {
        broad,
        iris: 0,
        style: 0,
        cloth: 0,
        seed: 0,
        origin: profile::Origin {
            lineage: 0,
            region: 0,
        },
        era: chronicles_mind::era::Era::Medieval,
        sliders: profile::neutral(),
        weight: profile::PLAIN.0,
        years: profile::PLAIN.1,
        noble: 0,
        arms: 0,
    };
    let head = POINTS.iter().map(|q| Sample {
        position: world(Vec3::new(q[0].into(), q[1].into(), q[2].into()) * 0.01),
        ..default()
    });
    let body = body::POINTS.iter().map(|row| {
        let (position, arm) = body::rest(row, p, false);
        Sample {
            position,
            arm,
            ..default()
        }
    });
    let mut cage: Vec<_> = head.chain(body).collect();
    relax_neck(&mut cage);
    cage
}

/// See [`depth`].
pub(super) fn openness(broad: bool) -> depth::Openness {
    let mut cage = plain_cage(broad);
    let at: Vec<_> = cage.iter().map(|v| v.position).collect();
    let arms: Vec<_> = cage.iter().map(|v| v.arm).collect();
    let open = depth::open(&at, &arms, &WHOLE.quads);
    for (v, open) in cage.iter_mut().zip(&open) {
        v.thin = *open;
    }
    let skin = subdivide(&cage, &WHOLE);
    depth::Openness {
        cage: open,
        skin: skin.iter().map(|v| v.thin).collect(),
    }
}

/// Where every point of the finished skin is.
#[cfg(test)]
pub(super) fn places(broad: bool) -> Vec<Vec3> {
    let all = subdivide(&plain_cage(broad), &WHOLE);
    all.iter().map(|v| v.position).collect()
}

#[cfg(test)]
pub(super) fn nearest(broad: bool, to: Vec3) -> Option<usize> {
    let all = subdivide(&plain_cage(broad), &WHOLE);
    let far = |i: &usize| all[*i].position.distance_squared(to);
    (0..all.len()).min_by(|a, b| far(a).total_cmp(&far(b)))
}

/// How far it is along `way` to where that comes out through a triangle.
fn leaves(from: Vec3, way: Vec3, [a, b, c]: &[Vec3; 3]) -> Option<f32> {
    let (ab, ac) = (b - a, c - a);
    let n = ab.cross(ac);
    let facing = n.dot(way);
    if facing <= 1e-6 {
        return None;
    }
    let t = n.dot(a - from) / facing;
    let p = from + way * t - a;
    let (u, v) = (p.cross(ac).dot(n), ab.cross(p).dot(n));
    let whole = n.length_squared();
    (t > 0.1 && u >= 0. && v >= 0. && u + v <= whole).then_some(t)
}

fn topology(n: usize, quads: Vec<[u16; 4]>) -> Topology {
    let edges_base = n + quads.len();
    let mut map = HashMap::new();
    let mut edges: Vec<Edge> = Vec::new();
    let mut degree = vec![0; n];
    let mut indices = Vec::with_capacity(24 * quads.len());
    for (face, q) in quads.iter().enumerate() {
        let mut e = [0; 4];
        for i in 0..4 {
            let a = q[i] as usize;
            let b = q[(i + 1) % 4] as usize;
            let key = [a.min(b), a.max(b)];
            let id = *map.entry(key).or_insert_with(|| {
                edges.push(Edge {
                    ends: key,
                    faces: [n + face, n + face],
                });
                edges.len() - 1
            });
            edges[id].faces[1] = n + face;
            degree[a] += 1;
            e[i] = (edges_base + id) as u32;
        }
        for i in 0..4 {
            let (a, b, c, d) = (q[i] as u32, e[i], (n + face) as u32, e[(i + 3) % 4]);
            indices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }
    let mut border = vec![false; n];
    for edge in &edges {
        if edge.faces[0] == edge.faces[1] {
            for i in edge.ends {
                border[i] = true;
            }
        }
    }
    // Only the front of the skull around the brow ridge can receive
    // eyebrow projections. Cache those faces for both mesh layouts.
    let mut forehead = Vec::new();
    for (q, triangles) in anatomy::QUADS.iter().zip(indices.chunks_exact(24)) {
        if q.iter().any(|&i| {
            let p = POINTS[i as usize];
            [0, 3, 6]
                .into_iter()
                .any(|j| (-1500..5600).contains(&p[j + 1]) && p[j + 2] > -3200)
        }) {
            forehead.extend_from_slice(triangles);
        }
    }
    // Both layouts reuse these Catmull-Clark weights across expressions.
    let corner_weights = degree
        .iter()
        .zip(&border)
        .map(|(&count, &open)| {
            let n = count as f32;
            if open {
                [0.75, 0.]
            } else {
                [1. - 2. / n, 1. / (n * n)]
            }
        })
        .collect();
    Topology {
        forehead,
        quads,
        edges,
        degree,
        corner_weights,
        border,
        indices,
    }
}

fn subdivide(cage: &[Sample], t: &Topology) -> Vec<Sample> {
    let base = cage.len();
    let edge_base = base + t.quads.len();
    let mut out = vec![Sample::default(); edge_base + t.edges.len()];
    for i in 0..base {
        out[i].add(cage[i], t.corner_weights[i][0]);
    }
    for (k, q) in t.quads.iter().enumerate() {
        let mut center = Sample::default();
        for &i in q {
            center.add(cage[i as usize], 0.25);
        }
        out[base + k] = center;
        for &i in q {
            let a = i as usize;
            if !t.border[a] {
                out[a].add(center, t.corner_weights[a][1]);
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
                out[i].add(cage[j], t.corner_weights[i][1]);
            } else if f == g {
                out[i].add(cage[j], 0.125);
            }
        }
        out[edge_base + k] = middle;
    }
    out
}

/// How far weight and years have moved each point of the cage, in
/// millimetres. This never changes with an expression and costs as much as
/// the rest of the pose, so the last few are kept.
fn soft(p: Profile) -> Option<Arc<Vec<Vec3>>> {
    type Kept = ((bool, u64, i8, u8), Arc<Vec<Vec3>>);
    static KEPT: Mutex<Vec<Kept>> = Mutex::new(Vec::new());
    let build = body::build(p);
    if build.plain() {
        return None;
    }
    let key = (p.broad, p.seed, p.weight, p.years);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, soft)) = kept.iter().find(|(k, _)| *k == key) {
        return Some(soft.clone());
    }
    let face = Face::new(p);
    let made: Arc<Vec<_>> = Arc::new(
        (0..POINTS.len())
            .map(|i| build.face(face.rest(i)))
            .collect(),
    );
    if kept.len() >= 8 {
        kept.remove(0);
    }
    kept.push((key, made.clone()));
    Some(made)
}

/// How much farther a place on the side of the head is from its middle, along
/// the skin, than it looks from the front. The shader draws whatever is fine
/// on the skin by this, see `unrolled` there.
fn round_the_side(v: Vec3) -> f32 {
    let deep = (-8. - v.z).clamp(0., 72.);
    (deep * deep / (deep + 15.)).copysign(v.x) * ramp(v.x.abs() / 40.)
}

/// A point of the neck that belongs to the body, in metres, moved with the face.
fn throat(v: Vec3, build: &body::Build) -> Vec3 {
    if build.plain() || v.y < 1.456 {
        return v;
    }
    v + build.face((v - world(Vec3::ZERO)) * 1000.) * 0.001
}

impl Face {
    /// A face is not of one colour. Over the forehead the skin lies close to
    /// the bone and is yellower, cheeks, nose and ears are full of blood, and
    /// where a beard grows it is colder. Below the cheekbones and towards the
    /// jaw it is darker, as a painter would have it.
    fn zones(&self, v: Vec3, row: i16, c: &Palette) -> Vec3 {
        let (x, y, z) = (v.x.abs(), v.y, v.z);
        let man = if self.p.broad { 1. } else { 0. };
        let own = |shift: u32| 0.6 + 0.8 * ((self.p.seed >> shift) & 63) as f32 / 63.;
        let front = ramp((z + 60.) / 40.);
        let brow = ramp((y - 14.) / 16.) * front;
        let cheek = gauss((x - 43.) / 17., (y + 30.) / 15.) * front;
        let nose = gauss(x / 13., (y + 38.) / 11.) * ramp(z / 12.);
        let ear = ramp((x - 69.) / 5.) * ramp((z + 100.) / 20.);
        let red = (0.15 * cheek * own(9) + 0.21 * nose * own(18)) * (0.7 + 0.4 * man) + 0.26 * ear;
        let hollow = gauss((x - 50.) / 14., (y + 53.) / 15.) * front;
        let under = ramp((-y - 98.) / 14.);
        let side = ramp((x - 52.) / 16.) * front;
        let mut to = Vec3::ONE;
        to *= Vec3::ONE - Vec3::new(-0.02, 0.0, 0.11) * brow;
        to *= Vec3::ONE - Vec3::new(0.04, 0.66, 0.56) * red;
        to *= Vec3::ONE - Vec3::new(0.10, 0.155, 0.15) * (hollow * (0.75 + 0.45 * man) * 0.10);
        to *= Vec3::ONE - Vec3::new(0.09, 0.14, 0.15) * (0.35 * side + under);
        // The roots of a beard under the skin, bluish on a fair one.
        let dark = beard::shadow(&self.p.beard(), v, row);
        if dark > 0. {
            let grey = 0.34 * self.p.grey();
            let hair = 0.55 + 0.45 * (1. - c.hair.max_element().min(1.));
            to *= Vec3::ONE - Vec3::new(0.30, 0.27, 0.21) * (dark * hair * (1. - grey));
        }
        to
    }

    fn pigment(&self, v: Vec3, index: usize, c: &Palette, lip: Vec3, blink: f32) -> Vec3 {
        let (x, y, z) = (v.x.abs(), v.y, v.z);
        let row = POINTS[index][10];
        let mask = ramp((z + 9.) / 22.);
        let zone = self.zones(self.rest(index), row, c);
        if mask == 0. && row == 0 && POINTS[index][9] == 0 {
            return c.skin * zone;
        }
        let socket = gauss((x - 31.) / 20.5, (y - 3.) / 11.6)
            * mask
            * (1. + 0.20 * self.p.value(profile::EYE_DEPTH));
        let blush = (gauss((x - 38.) / 26., (y + 28.) / 21.)
            + 0.47 * gauss(x / 14., (y + 39.) / 11.))
            * mask;
        let nostril = gauss((x - 8.1) / 4.9, (y + 43.4 - 0.14 * (x - 8.1)) / 2.75) * mask;
        // No light finds its way out of the nose. What lies inside is told by
        // how far back it is, for the skin before it is just as high.
        let [cx, cy, cz] = [0, 1, 2].map(|k| f32::from(POINTS[index][k]) * 0.01);
        let cx = cx.abs();
        let hollow = if (6.0..12.).contains(&cx)
            && (-44.4..-41.).contains(&cy)
            && (26.0..31.2).contains(&cz)
        {
            0.05
        } else if (5.4..11.2).contains(&cx)
            && (-46.0..-41.).contains(&cy)
            && (25.6..31.2).contains(&cz)
        {
            0.26
        } else if cx < 11.5 && (-47.5..-43.).contains(&cy) && (25.0..32.5).contains(&cz) {
            0.66
        } else {
            1.
        };
        // A flush deepens the cheeks and warms the whole face a little.
        let flush = self.e.blush;
        let mut color = c.skin
            * zone
            * (Vec3::ONE
                - Vec3::new(0.200, 0.300, 0.265) * socket * 0.8
                - Vec3::new(0.020, 0.090, 0.075) * blush * (1. + 1.3 * flush)
                - Vec3::new(0., 0.05, 0.045) * flush * mask)
            * (1. - 0.16 * nostril)
            * hollow;
        let lid = POINTS[index][9] as f32 * 0.0001;
        let liner = if lid > 0. {
            (0.52 - 0.22 * blink) * ramp(lid * 2.25)
        } else {
            0.27 * ramp(-lid * 1.43)
        };
        let crease = self.fold(x, y) * mask;
        color *= Vec3::ONE - Vec3::new(0.36, 0.48, 0.48) * crease * (1. - 0.81 * blink);
        let pad = self.under_eye(x, y) * mask;
        color *= Vec3::ONE + Vec3::new(0.11, 0.08, 0.09) * 0.1 * pad.x
            - Vec3::new(0.09, 0.14, 0.12) * pad.y;
        // Brighten the bridge and soften the peach cast at the temples.
        color += c.skin * Vec3::new(0.053, 0.068, 0.082) * gauss(x / 6.1, (y + 24.) / 19.) * mask;
        if x < 15. && (-65. ..-46.).contains(&y) && (0..=3).contains(&row) {
            let relief = self.philtrum(x, y);
            color *= Vec3::ONE
                + (Vec3::splat(0.062) * relief.x - Vec3::new(0.085, 0.114, 0.10) * relief.y) * mask;
        }
        color = color.lerp(tone(0x311921), liner);
        if row != 0 {
            let k = row.unsigned_abs() as usize;
            let strength = [0., 0.06, 0.45, 0.80, 0.94, 1., 1., 1.][k];
            let shade = [1., 1., 1., 1., 0.94, 0.66, 0.23, 0.085][k];
            let corner = ramp((x - 13.) / 11.);
            color = color.lerp(
                lip * shade * (1. - 0.23 * corner) * if row > 0 { 0.80 } else { 1. },
                strength * (1. - 0.55 * corner * ramp((6. - k as f32) / 3.)),
            );
            let gloss = self.p.sliders[profile::GLOSS] as f32 / 100.;
            let band = if row < 0 {
                (0.76 * gauss((v.x - 2.) / 6., 0.) + 0.43 * gauss((v.x + 5.) / 4., 0.))
                    * [0., 0., 0.08, 0.42, 1., 0.23, 0., 0.][k]
            } else {
                0.28 * gauss((x - 4.) / 4., (k as f32 - 3.) / 0.76)
            };
            color += Vec3::new(0.17, 0.12, 0.11) * band * gloss;
        }
        // Years take the blood out of a skin, leave the eyes in shade and
        // let small veins show on the cheeks and the nose.
        let old = body::build(self.p).old.min(1.).powf(0.8);
        if old > 0. && row == 0 {
            color *= Vec3::ONE - Vec3::new(0.05, 0.075, 0.10) * old;
            color *= Vec3::ONE - Vec3::new(0.13, 0.19, 0.16) * socket.min(1.) * old;
            let own = (self.p.seed & 63) as f32;
            let patch = (v.x * 0.21 + own).sin() * (y * 0.26 + 0.7 * own).cos();
            let veins = (gauss((x - 42.) / 15., (y + 30.) / 13.)
                + 0.9 * gauss(x / 12., (y + 39.) / 9.))
                * (0.6 + 0.4 * patch)
                * mask;
            color *= Vec3::ONE - Vec3::new(0.02, 0.17, 0.13) * veins * old;
            color *= Vec3::ONE - Vec3::new(0.05, 0.07, 0.08) * patch.max(0.) * old * mask;
        }
        // Hair keeps the light off the skin next to it.
        let shaded = 0.24 * ramp((y - 28.) / 36.) + 0.17 * ramp((x - 50.) / 18.);
        color *= Vec3::ONE - Vec3::new(0.86, 1.08, 1.06) * shaded.min(0.3) * mask;
        color.max(Vec3::ZERO)
    }

    #[cfg(test)]
    pub(in super::super) fn skin(&self, m: &mut Paint, c: &Palette) {
        self.skin_at(m, c, 0.);
    }

    pub(in super::super) fn skin_at(&self, m: &mut Paint, c: &Palette, blink: f32) {
        self.build_skin::<false>(m, c, blink, None);
    }

    // Aperture and rounding cannot change the brows, colour or UVs. Keep
    // those attributes in the existing mesh while the speaker articulates.
    pub(in super::super) fn speech_motion(&self, m: &mut Paint, c: &Palette, blink: f32) {
        self.build_skin::<true>(m, c, blink, None);
    }

    pub(in super::super) fn character(&self, m: &mut Paint, c: &Palette, study: bool) {
        self.build_skin::<false>(m, c, 0., Some(study));
    }

    /// All of the skin of somebody who sleeps.
    pub(in super::super) fn asleep(&self, m: &mut Paint, c: &Palette) {
        self.build_skin::<false>(m, c, 1., Some(false));
    }

    /// The neck, as wide as it is. A patch of the head takes the same shape
    /// there as the whole figure did.
    fn thicken(&self, cage: &mut [Sample]) {
        let (thick, own) = (thicker(self.p), sturdy(self.p));
        for v in cage {
            let at = &mut v.position;
            let more = thick * along_neck(at.y) + own * above_collar(at.y);
            let more = more * ramp((0.063 - at.z) / 0.024);
            at.x *= 1. + more.x;
            at.z *= 1. + more.y;
        }
    }

    fn build_skin<const MOTION: bool>(
        &self,
        m: &mut Paint,
        c: &Palette,
        blink: f32,
        body_mode: Option<bool>,
    ) {
        let build = body::build(self.p);
        // Old lips are pale.
        let lip = colour(self.p, profile::Dye::Lips).lerp(
            c.skin * Vec3::new(0.80, 0.62, 0.60),
            0.45 * build.old.min(1.),
        );
        let soft = soft(self.p);
        let open = &depth::openness(self.p.broad).cage;
        let mut cage: Vec<_> = (0..POINTS.len())
            .map(|i| {
                let v = self.rest(i);
                let off = soft.as_ref().map_or(Vec3::ZERO, |s| s[i]);
                let position = world(self.deform(v, i, blink) + off);
                if MOTION {
                    return Sample {
                        position,
                        ..default()
                    };
                }
                let back = ramp((-v.z - 40.) / 60.);
                let h = (v.y + 23.) / 22.;
                // Never past the edge of its tile, which lies behind the ears.
                let more = (0.4 * round_the_side(v).abs()).min((93. - v.x.abs()).max(0.));
                let u = 0.5 + (v.x + more.copysign(v.x)) / 190.;
                // Unwrap the skin continuously across both lips. The previous
                // UV jump at the corners dragged gloss onto the cheek.
                let row = POINTS[i][10];
                let front = 0.5 + 0.3 * h.atan();
                let wet = if row == 0 {
                    0.
                } else {
                    let band =
                        [0., 0., 0.12, 0.70, 1., 0.52, 0.04, 0.][row.unsigned_abs() as usize];
                    band * ramp((21. - v.x.abs()) / 10.)
                        * (0.18 + 0.82 * self.p.sliders[profile::GLOSS] as f32 / 100.)
                        * if row > 0 { 0.74 } else { 1. }
                };
                let ahead = ramp((v.z + 70.) / 25.);
                Sample {
                    position,
                    arm: 0.,
                    color: depth::tint(self.pigment(v, i, c, lip, blink), open[i])
                        .extend(ahead + wet),
                    uv: Vec2::new(u, blend(front, 0.83 + v.y / 1100., back)),
                    plain: Vec2::new(v.x, v.y),
                    thin: THIN[i],
                }
            })
            .collect();
        let topology = if let Some(study) = body_mode {
            cage.extend(body::POINTS.iter().map(|row| {
                let (position, arm) = body::rest(row, self.p, study);
                let position = throat(position, &build);
                Sample {
                    position,
                    arm,
                    // Below the face, for the bones the shader draws.
                    plain: Vec2::new(
                        position.x * 1000. / if self.p.broad { 1.17 } else { 1. },
                        (position.y * 1000. - 1616.).min(-200.),
                    ),
                    ..default()
                }
            }));
            relax_neck(&mut cage);
            &*WHOLE
        } else {
            &*HEAD
        };
        self.thicken(&mut cage);
        let mut points = subdivide(&cage, topology);
        let mut shade = Vec::new();
        let mut bony = Vec::new();
        // Reserve room for both brows up front. A clone would reallocate
        // and copy the entire index buffer on the first brow stroke.
        if !MOTION {
            m.indices
                .reserve(topology.indices.len() + 2 * (30 * 3 + 32 * 2) * 6);
            m.indices.extend_from_slice(&topology.indices);
        }
        let mut normals = outward(&points, topology);
        if body_mode.is_some() {
            // Bones show through the skin once it is as fine as it gets.
            shade = points
                .iter_mut()
                .zip(&normals)
                .enumerate()
                .map(|(i, (v, n))| {
                    if v.position.y > 1.47 || of_head(i) {
                        return 0.;
                    }
                    let n = n.normalize_or(Vec3::Z);
                    let (out, dark) = body::relief(v.position, n, v.arm, self.p, &build);
                    v.position += n * out;
                    dark
                })
                .collect();
            normals = outward(&points, topology);
            bony = points
                .iter()
                .zip(&normals)
                .map(|(v, n)| body::bony(v.position, n.normalize_or(Vec3::Z), v.arm, &build))
                .collect();
        }
        let capacity = points.len() + 660;
        m.xyz.reserve(capacity);
        if !MOTION {
            m.colors.reserve(capacity);
            m.uv.reserve(capacity);
        }
        m.normals.reserve(capacity);
        for (v, n) in points.iter().zip(normals) {
            m.xyz.push(v.position.to_array());
            m.normals
                .push(n.try_normalize().unwrap_or(Vec3::Z).to_array());
            if MOTION {
                continue;
            }
            m.colors.push(v.color.to_array());
            m.plain.push(v.plain.to_array());
            m.thin.push(v.thin);
            m.uv.push(
                Surface::Complexion
                    .variant(self.p.skin_type())
                    .uv(v.uv.x, v.uv.y),
            );
        }
        if let Some(study) = body_mode {
            paint_body(m, &points, [&shade, &bony], self.p, c, study);
            m.arm = points.iter().map(|v| v.arm).collect();
        }
        if !MOTION {
            // Nothing runs down a brow, where the same channel holds the tone of the hair.
            for color in &mut m.colors[points.len()..] {
                color[3] = 0.;
            }
            self.brows(m, c, &topology.forehead);
            m.plain.resize(m.xyz.len(), [0., -200.]);
        }
        self.beard::<MOTION>(m, c);
        if body_mode.is_some() {
            m.blend.resize(m.xyz.len(), body::Blend::one(bone::HEAD));
        }
    }
}

// The head is registered to the eye line, the trunk to the shoulder
// joint. Redistribute the intervening rings after both morphs are known.
fn relax_neck(cage: &mut [Sample]) {
    let mut adjacent = Vec::new();
    for edge in &WHOLE.edges {
        let [a, b] = edge.ends;
        for (i, j) in [(a, b), (b, a)] {
            let v = cage[i].position;
            if (1.45..1.541).contains(&v.y) && v.z < 0.048 && v.x.abs() < 0.072 {
                adjacent.push((i, j));
            }
        }
    }
    let mut sums = vec![Vec3::ZERO; cage.len()];
    for _ in 0..6 {
        for &(i, j) in &adjacent {
            sums[i] += cage[j].position;
        }
        for &(i, _) in &adjacent {
            if sums[i] == Vec3::ZERO {
                continue;
            }
            let v = cage[i].position;
            let weight = 0.56
                * ramp((v.y - 1.452) / 0.027)
                * ramp((1.541 - v.y) / 0.024)
                * ramp((0.048 - v.z) / 0.018);
            cage[i].position = v.lerp(sums[i] / WHOLE.degree[i] as f32, weight);
            sums[i] = Vec3::ZERO;
        }
    }
}

/// One area normal per subdivided quad. The arbitrary diagonal must not
/// contribute twice to the shading on a curved cheek.
fn outward(points: &[Sample], topology: &Topology) -> Vec<Vec3> {
    let mut normals = vec![Vec3::ZERO; points.len()];
    for quad in topology.indices.chunks_exact(6) {
        let [a, b, c, d] = [quad[0], quad[1], quad[2], quad[5]].map(|i| i as usize);
        let n = (points[c].position - points[a].position)
            .cross(points[d].position - points[b].position);
        for i in [a, b, c, d] {
            normals[i] += n;
        }
    }
    normals
}

/// Whether a point of the whole skin is one of the head's own.
fn of_head(i: usize) -> bool {
    let faces = POINTS.len() + body::POINTS.len();
    let edges = faces + HEAD.quads.len() + body::QUADS.len();
    i < POINTS.len()
        || (faces..faces + HEAD.quads.len()).contains(&i)
        || (edges..edges + HEAD.edges.len()).contains(&i)
}

fn paint_body(
    m: &mut Paint,
    points: &[Sample],
    [shade, bony]: [&[f32]; 2],
    p: Profile,
    c: &Palette,
    study: bool,
) {
    // Weld before subdivision and normal accumulation. Only split UVs
    // where a triangle crosses an atlas boundary. Both copies receive
    // identical normals and joint weights throughout the gait cycle.
    let mut strips = vec![None; points.len()];
    let mut split = HashMap::new();
    let head_indices = HEAD.indices.len();
    for &i in &m.indices[..head_indices] {
        strips[i as usize] = Some(Surface::Complexion);
    }
    m.blend.clone_from(&CARRIED);
    let open = &depth::openness(p.broad).skin;
    for tri in m.indices[head_indices..].chunks_exact_mut(3) {
        let [a, b, d] = [tri[0], tri[1], tri[2]].map(|i| points[i as usize]);
        let center = (a.position + b.position + d.position) / 3.;
        let s = if center.y > 1.474 {
            Surface::Complexion
        } else {
            body::surface(center, (a.arm + b.arm + d.arm) / 3., p, study)
        };
        for j in tri {
            let i = *j as usize;
            let k = match strips[i] {
                Some(old) if old == s => continue,
                Some(_) => *split.entry((i, s as usize)).or_insert_with(|| {
                    m.xyz.push(m.xyz[i]);
                    m.normals.push(m.normals[i]);
                    m.blend.push(m.blend[i]);
                    m.uv.push([0.; 2]);
                    m.colors.push([0.; 4]);
                    m.plain.push(m.plain[i]);
                    m.xyz.len() - 1
                }),
                None => {
                    strips[i] = Some(s);
                    i
                }
            };
            let v = points[i];
            let (tint, uv) = if s == Surface::Complexion {
                (
                    c.skin,
                    s.variant(p.skin_type()).uv(0.5 + v.position.x, 0.04),
                )
            } else {
                {
                    let (tint, uv) = body::pigment(v.position, v.arm, p, c, s);
                    (tint * (1. - shade[i]), uv)
                }
            };
            m.colors[k] = depth::tint(tint, open[i])
                .extend(1. + 0.5 * bony[i])
                .to_array();
            m.uv[k] = uv;
            *j = k as u32;
        }
    }
    // Samples adjacent to the seam also include body contributions.
    // Correct the interpolated pigment and UV without touching the jaw.
    for (i, v) in points.iter().enumerate() {
        if strips[i] == Some(Surface::Complexion) && v.position.y < 1.54 && v.position.z < 0.048 {
            m.colors[i] = c.skin.extend(v.color.w).to_array();
            m.uv[i] = Surface::Complexion
                .variant(p.skin_type())
                .uv(0.5 + v.position.x, 0.04);
        }
    }
}

/// How much more there is of a neck, sideways and in depth, than was drawn.
fn thicker(p: Profile) -> Vec2 {
    body::build(p).neck() + Vec2::splat(0.142 * p.value(profile::NECK_WIDTH) - 1.)
}

/// Drawn, a neck is a stalk. It is nearly as wide as the jaw it carries, but
/// only above the collar, where no cloth lies on it.
fn sturdy(p: Profile) -> Vec2 {
    if p.broad {
        Vec2::new(0.34, 0.12)
    } else {
        Vec2::new(0.22, 0.07)
    }
}

/// How much of that there is at each height.
fn above_collar(y: f32) -> f32 {
    ramp((y - 1.472) / 0.040) * ramp((1.542 - y) / 0.037)
}

/// How much of what is `thicker` there is at each height.
fn along_neck(y: f32) -> f32 {
    ramp((y - 1.411) / 0.079) * ramp((1.542 - y) / 0.037)
}

/// Expression updates use only the small head cage. Scatter the three
/// ranges back into the welded mesh, leaving the nape and outfit alone.
pub(in super::super) fn update_head(target: &mut Mesh, m: Paint, p: Profile) {
    // The nape ends at 49 mm, and on a thick neck as much farther forward.
    let (neck, deep) = (p.neck(), (thicker(p) + sturdy(p)).y * ramp(0.014 / 0.024));
    let count = POINTS.len();
    let edge = count + HEAD.quads.len();
    let brows = edge + HEAD.edges.len();
    let tail = target.count_vertices() - (m.xyz.len() - brows);
    let mut changes = Vec::with_capacity(m.xyz.len());
    for (i, &[_, h, z]) in m.xyz.iter().enumerate() {
        if h < 1.544 + neck && z < 0.049 * (1. + deep * along_neck(h - neck)) {
            continue;
        }
        let j = if i < count {
            i
        } else if i < edge {
            i + body::POINTS.len()
        } else if i < brows {
            i + body::POINTS.len() + body::QUADS.len()
        } else {
            tail + i - brows
        };
        changes.push((i, j));
    }
    for (key, src) in [
        (Mesh::ATTRIBUTE_POSITION, &m.xyz),
        (Mesh::ATTRIBUTE_NORMAL, &m.normals),
    ] {
        if let Some(VertexAttributeValues::Float32x3(dst)) = target.attribute_mut(key) {
            for &(i, j) in &changes {
                dst[j] = src[i];
            }
        }
    }
    if !m.uv.is_empty()
        && let Some(VertexAttributeValues::Float32x2(dst)) =
            target.attribute_mut(Mesh::ATTRIBUTE_UV_0)
    {
        for &(i, j) in &changes {
            dst[j] = m.uv[i];
        }
    }
    if !m.colors.is_empty()
        && let Some(VertexAttributeValues::Float32x4(dst)) =
            target.attribute_mut(Mesh::ATTRIBUTE_COLOR)
    {
        for &(i, j) in &changes {
            dst[j] = m.colors[i];
        }
    }
    if let Some(VertexAttributeValues::Float32x4(dst)) =
        target.attribute_mut(Mesh::ATTRIBUTE_TANGENT)
    {
        for (i, j) in changes {
            // How thin the flesh is there stays as it was.
            let thin = dst[j][3];
            dst[j] = Paint::indexed_tangent(m.normals[i]);
            dst[j][3] = thin;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_open_neck_or_body_edges_after_welding() {
        let mut seam = std::collections::BTreeSet::new();
        for &i in body::QUADS.iter().flatten() {
            if (i as usize) < POINTS.len() {
                seam.insert(i);
            }
            assert!(!WHOLE.border[i as usize], "open edge at vertex {i}");
        }
        assert_eq!(seam.len(), 46);
        assert!(seam.into_iter().all(|i| HEAD.border[i as usize]));
    }

    #[test]
    fn light_comes_through_ears_and_a_little_through_the_nose() {
        assert!(THIN.iter().all(|t| (0. ..0.95).contains(t)));
        let most = |inside: &dyn Fn(f32, f32, f32) -> bool| {
            let all = POINTS.iter().zip(THIN.iter());
            all.filter(|(p, _)| inside(p[0] as f32 * 0.01, p[1] as f32 * 0.01, p[2] as f32 * 0.01))
                .map(|(_, &t)| t)
                .fold(0., f32::max)
        };
        // Both ears, the nose, and neither a cheek nor the back of the head.
        assert!(most(&|x, _, _| x > 68.) > 0.4);
        assert!(most(&|x, _, _| x < -68.) > 0.4);
        assert!((0.1..0.3).contains(&most(&|x, y, z| x.abs() < 20. && y < -30. && z > 20.)));
        assert!(most(&|x, y, z| (30. ..58.).contains(&x.abs()) && y > -60. && z > 0.) < 0.02);
        assert!(most(&|x, _, _| x.abs() < 55.) < 0.5);
        assert!(most(&|x, _, z| x.abs() < 60. && z < -60.) < 0.02);
    }

    #[test]
    fn expression_updates_preserve_the_neck_and_body() {
        let p = profile::generate(preview_engine(true).world(), profile::SEED)[&direct::actor(1)];
        let original = Part::Face.geometry(p);
        let before = original.xyz.clone();
        let mut mesh = original.finish();
        let mut head = Paint::default();
        Face::new(p).skin_at(&mut head, &Palette::new(p), 1.);
        shape(&mut head, p);
        update_head(&mut mesh, head, p);
        let Some(VertexAttributeValues::Float32x3(after)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!()
        };
        assert_eq!(before.len(), after.len());
        let mut changed = 0;
        for (a, b) in before.iter().zip(after) {
            if a[1] < 1.49 {
                assert_eq!(a, b);
            }
            if Vec3::from(*a).distance(Vec3::from(*b)) > 0.0001 {
                changed += 1;
            }
        }
        assert!(changed > 30);
    }
}
