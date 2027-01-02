//! The joiner's bench: every piece of a house is put into one mesh here.
//! A piece knows when in the work it is due, so a house that is half built
//! simply lacks the pieces that come later.
mod bend;
use super::surface::Surface;
use bevy::prelude::*;
use bevy::render::{
    mesh::{Indices, PrimitiveTopology},
    render_asset::RenderAssetUsages,
};
use std::f32::consts::TAU;

pub(super) struct Kit {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    skin: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
    /// How far the work is, and when what comes next is due.
    now: f32,
    due: f32,
    /// Collect what is still missing instead of what stands.
    rest: bool,
    /// Close by, or seen from across the village.
    pub fine: bool,
    /// How much of the sky a piece sees: 1 outside.
    pub sky: f32,
    /// How much it shines by itself.
    pub glow: f32,
    /// Nothing but the outside, for houses at the end of the street.
    pub bare: bool,
    /// Storeys are drawn on the ground and lifted: how far, and how much
    /// wider about a middle.
    pub up: (f32, Vec3, Vec3),
    /// Where the piece at hand stands.
    pub at: Transform,
    count: u32,
}

/// A number from 0 to 1 that is always the same for the same three.
pub(super) fn roll(seed: u64, a: i32, b: i32) -> f32 {
    chronicles_build::mix(seed, i64::from(a), i64::from(b), 71)
}

pub(super) fn ease(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

impl Kit {
    pub fn new(now: f32, rest: bool, fine: bool) -> Self {
        Self {
            pos: Vec::new(),
            nor: Vec::new(),
            uv: Vec::new(),
            skin: Vec::new(),
            col: Vec::new(),
            idx: Vec::new(),
            now,
            due: 0.,
            rest,
            fine,
            sky: 1.,
            glow: 0.,
            bare: false,
            up: (0., Vec3::ZERO, Vec3::ONE),
            at: Transform::IDENTITY,
            count: 0,
        }
    }

    /// What follows is put in place when the work is this far.
    pub fn due(&mut self, t: f32) -> bool {
        self.due = t;
        self.shown()
    }

    fn shown(&self) -> bool {
        (self.now >= 1. || self.now > self.due) != self.rest
    }

    pub fn stand(&mut self, at: Vec3, yaw: f32) {
        self.at = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw));
    }

    pub fn home(&mut self) {
        self.at = Transform::IDENTITY;
    }

    /// Every piece is cut from another place of the picture.
    fn cut(&mut self) -> Vec2 {
        self.count = self.count.wrapping_add(1);
        let k = self.count as f32;
        Vec2::new((k * 0.754_878).fract(), (k * 0.569_84).fract()) * 7.
    }

    fn vertex(&mut self, p: Vec3, n: Vec3, uv: Vec2, s: Surface, tint: Vec3) -> u32 {
        let p = self.at.transform_point(p);
        let p = self.up.1 + (p - self.up.1) * self.up.2 + Vec3::Y * self.up.0;
        let n = self.at.rotation * n;
        self.pos.push(p.into());
        self.nor.push(n.normalize_or(Vec3::Y).into());
        self.uv.push((uv / s.span()).into());
        self.skin.push([s as u8 as f32, self.glow]);
        self.col.push([tint.x, tint.y, tint.z, self.sky]);
        self.pos.len() as u32 - 1
    }

    fn quad_of(&mut self, v: [u32; 4]) {
        self.idx.extend([v[0], v[1], v[2], v[0], v[2], v[3]]);
    }

    /// A flat shape with rounded light: place, normal, picture and colour of
    /// every corner, anticlockwise as seen.
    pub fn fan(&mut self, p: &[(Vec3, Vec3, Vec2, Vec3)], s: Surface) {
        if p.len() < 3 || !self.shown() {
            return;
        }
        let first = self.pos.len() as u32;
        for (at, n, uv, tint) in p {
            self.vertex(*at, *n, *uv, s, *tint);
        }
        for i in 1..p.len() as u32 - 1 {
            self.idx.extend([first, first + i, first + i + 1]);
        }
    }

    /// Four corners in turn, anticlockwise as seen, with their places on the
    /// surface in metres.
    pub fn quad(&mut self, p: [Vec3; 4], uv: [Vec2; 4], s: Surface, tint: Vec3) {
        if !self.shown() {
            return;
        }
        let n = (p[2] - p[0]).cross(p[3] - p[1]);
        let v = [0, 1, 2, 3].map(|k| self.vertex(p[k], n, uv[k], s, tint));
        self.quad_of(v);
    }

    /// A flat patch from `o`, `w` along `a` and `h` along `b`. Its picture
    /// goes on from its neighbour's, so walls have no seams.
    #[allow(clippy::too_many_arguments)]
    pub fn patch(
        &mut self,
        o: Vec3,
        a: Vec3,
        b: Vec3,
        w: [f32; 2],
        h: [f32; 2],
        n: Vec3,
        s: Surface,
        tint: Vec3,
    ) {
        if !self.shown() || w[1] - w[0] < 1e-3 || h[1] - h[0] < 1e-3 {
            return;
        }
        let from = o.dot(a);
        let rise = o.dot(b);
        let mut c = [(w[0], h[0]), (w[1], h[0]), (w[1], h[1]), (w[0], h[1])];
        if a.cross(b).dot(n) < 0. {
            c.reverse();
        }
        let v = c.map(|(x, y)| {
            self.vertex(
                o + a * x + b * y,
                n,
                Vec2::new(from + x, -rise - y),
                s,
                tint,
            )
        });
        self.quad_of(v);
    }

    /// A squared piece from `a` to `b`, `w` wide and `h` high, its grain along.
    #[allow(clippy::too_many_arguments)]
    pub fn beam(&mut self, a: Vec3, b: Vec3, w: f32, h: f32, up: Vec3, s: Surface, tint: Vec3) {
        if !self.shown() {
            return;
        }
        let along = b - a;
        let long = along.length();
        if long < 1e-3 || w < 1e-3 || h < 1e-3 {
            return;
        }
        let z = along / long;
        let x = up.cross(z).normalize_or(z.any_orthonormal_vector());
        let y = z.cross(x);
        let cut = self.cut();
        let (x, y) = (x * w * 0.5, y * h * 0.5);
        let corners = [x + y, y - x, -x - y, x - y];
        let mut round = cut.y;
        for k in 0..4 {
            let (p, q) = (corners[k], corners[(k + 1) % 4]);
            let wide = if k % 2 == 0 { w } else { h };
            let n = p + q;
            let v = [
                (a + p, 0., 0.),
                (a + q, 0., wide),
                (b + q, long, wide),
                (b + p, long, 0.),
            ]
            .map(|(at, u, v)| self.vertex(at, n, Vec2::new(cut.x + u, round + v), s, tint));
            self.quad_of(v);
            round += wide;
        }
        for (at, n) in [(a, -z), (b, z)] {
            let v = corners.map(|c| {
                let uv = Vec2::new(c.dot(x) / w.max(1e-3), c.dot(y) / h.max(1e-3));
                self.vertex(at + c, n, cut + uv * 0.2, s, tint * 0.86)
            });
            self.quad_of(if n == z { v } else { [v[3], v[2], v[1], v[0]] });
        }
    }

    /// An upright block, its picture going on over its neighbours.
    pub fn block(&mut self, low: Vec3, high: Vec3, s: Surface, tint: Vec3) {
        let d = high - low;
        for (n, a, b, o) in [
            (Vec3::X, Vec3::Z, Vec3::Y, Vec3::new(high.x, low.y, low.z)),
            (Vec3::NEG_X, Vec3::Z, Vec3::Y, low),
            (Vec3::Z, Vec3::X, Vec3::Y, Vec3::new(low.x, low.y, high.z)),
            (Vec3::NEG_Z, Vec3::X, Vec3::Y, low),
            (Vec3::Y, Vec3::X, Vec3::Z, Vec3::new(low.x, high.y, low.z)),
            (Vec3::NEG_Y, Vec3::X, Vec3::Z, low),
        ] {
            self.patch(o, a, b, [0., d.dot(a)], [0., d.dot(b)], n, s, tint);
        }
    }

    /// A round piece through some points, as thick as each says.
    pub fn tube(&mut self, path: &[(Vec3, f32)], sides: usize, s: Surface, tint: Vec3) {
        if !self.shown() || path.len() < 2 {
            return;
        }
        let sides = if self.fine { sides } else { sides.min(4) };
        let cut = self.cut();
        let mut side = (path[1].0 - path[0].0).any_orthonormal_vector();
        let mut run = 0.;
        let first = self.pos.len() as u32;
        for (k, &(p, r)) in path.iter().enumerate() {
            let before = path[k.saturating_sub(1)].0;
            let after = path[(k + 1).min(path.len() - 1)].0;
            let z = (after - before).normalize_or(Vec3::Y);
            side = (side - z * side.dot(z)).normalize_or(z.any_orthonormal_vector());
            let other = z.cross(side);
            run += p.distance(before);
            for j in 0..=sides {
                let a = TAU * j as f32 / sides as f32;
                let n = side * a.cos() + other * a.sin();
                let uv = cut + Vec2::new(run, a * r.max(0.01));
                self.vertex(p + n * r, n, uv, s, tint);
            }
        }
        let ring = sides as u32 + 1;
        for k in 0..path.len() as u32 - 1 {
            for j in 0..sides as u32 {
                let a = first + k * ring + j;
                self.quad_of([a, a + 1, a + ring + 1, a + ring]);
            }
        }
        for (k, flip) in [(0, true), (path.len() - 1, false)] {
            let (p, r) = path[k];
            if r < 0.012 {
                continue;
            }
            let other = path[if flip { 1 } else { k - 1 }].0;
            let n = (p - other).normalize_or(Vec3::Y);
            let mid = self.vertex(p, n, cut, s, tint * 1.12);
            let start = first + k as u32 * ring;
            let rim: Vec<u32> = (0..sides as u32)
                .map(|j| {
                    let q = Vec3::from(self.pos[(start + j) as usize]);
                    let d = Vec2::from_angle(TAU * j as f32 / sides as f32) * r;
                    self.pos.push(q.into());
                    self.nor.push((self.at.rotation * n).into());
                    self.uv.push(((cut + d) / s.span()).into());
                    self.skin.push([s as u8 as f32, self.glow]);
                    self.col
                        .push([tint.x * 1.12, tint.y * 1.12, tint.z * 1.12, self.sky]);
                    self.pos.len() as u32 - 1
                })
                .collect();
            for j in 0..sides {
                let (a, b) = (rim[j], rim[(j + 1) % sides]);
                self.idx
                    .extend(if flip { [mid, b, a] } else { [mid, a, b] });
            }
        }
    }

    pub fn rod(&mut self, a: Vec3, b: Vec3, r: [f32; 2], sides: usize, s: Surface, tint: Vec3) {
        self.tube(&[(a, r[0]), (b, r[1])], sides, s, tint);
    }

    /// Turned on a wheel or a lathe: `(radius, height)` from below. `flutes`
    /// is how deep the hollows of a column are.
    pub fn turned(
        &mut self,
        at: Vec3,
        line: &[(f32, f32)],
        sides: usize,
        flutes: f32,
        s: Surface,
        tint: Vec3,
    ) {
        if !self.shown() {
            return;
        }
        let sides = if self.fine { sides } else { (sides / 2).max(5) };
        let flutes = if self.fine { flutes } else { 0. };
        let cut = self.cut();
        for w in line.windows(2) {
            let ((r0, y0), (r1, y1)) = (w[0], w[1]);
            let slope = Vec2::new(y1 - y0, r0 - r1).normalize_or(Vec2::X);
            let first = self.pos.len() as u32;
            for j in 0..=sides {
                let a = TAU * j as f32 / sides as f32;
                let (sin, cos) = a.sin_cos();
                let deep = if j % 2 == 1 { 1. - flutes } else { 1. };
                let n = Vec3::new(cos * slope.x, slope.y, sin * slope.x);
                for (r, y) in [(r0, y0), (r1, y1)] {
                    let p = at + Vec3::new(cos * r * deep, y, sin * r * deep);
                    let uv =
                        cut + Vec2::new(a * r0.max(r1), y - (r1 - r0).abs() * f32::from(r == r1));
                    let shade = if flutes > 0. && j % 2 == 1 { 0.80 } else { 1. };
                    self.vertex(p, n, uv, s, tint * shade);
                }
            }
            for j in 0..sides as u32 {
                let a = first + 2 * j;
                self.quad_of([a, a + 1, a + 3, a + 2]);
            }
        }
    }

    /// A stone as it was found.
    pub fn stone(&mut self, at: Vec3, half: Vec3, seed: u64, s: Surface, tint: Vec3) {
        if !self.shown() {
            return;
        }
        let cut = self.cut();
        let (rows, sides) = if self.fine { (4, 7) } else { (2, 5) };
        let turn = Quat::from_rotation_y(TAU * roll(seed, 1, 2));
        let first = self.pos.len() as u32;
        for i in 0..=rows {
            let v = std::f32::consts::PI * i as f32 / rows as f32;
            for j in 0..=sides {
                let a = TAU * j as f32 / sides as f32;
                let d = Vec3::new(v.sin() * a.cos(), v.cos(), v.sin() * a.sin());
                let pole = i == 0 || i == rows;
                let bump = if pole {
                    0.92
                } else {
                    0.80 + 0.34 * roll(seed, i, j % sides)
                };
                let p = turn * (d * half * bump);
                let uv = cut + Vec2::new(p.x + p.y * 0.6, p.z - p.y * 0.6);
                self.vertex(at + p, turn * (d / half), uv, s, tint);
            }
        }
        let ring = sides as u32 + 1;
        for i in 0..rows as u32 {
            for j in 0..sides as u32 {
                let a = first + i * ring + j;
                self.quad_of([a, a + 1, a + ring + 1, a + ring]);
            }
        }
    }

    /// Something bent: a hide, a cloth, a course of thatch. `f` gives where
    /// each place of it is, `tint` its colour; the grain goes with `v`.
    pub fn sheet(
        &mut self,
        n: [usize; 2],
        size: Vec2,
        f: impl Fn(f32, f32) -> Vec3,
        s: Surface,
        tint: impl Fn(f32, f32) -> Vec3,
    ) {
        if !self.shown() {
            return;
        }
        let cut = self.cut();
        let first = self.pos.len() as u32;
        let d = 0.02;
        for j in 0..=n[1] {
            for i in 0..=n[0] {
                let (u, v) = (i as f32 / n[0] as f32, j as f32 / n[1] as f32);
                let du = f(u + d, v) - f(u - d, v);
                let dv = f(u, v + d) - f(u, v - d);
                let uv = cut + Vec2::new(v * size.y, u * size.x);
                self.vertex(f(u, v), du.cross(dv), uv, s, tint(u, v));
            }
        }
        let ring = n[0] as u32 + 1;
        for j in 0..n[1] as u32 {
            for i in 0..n[0] as u32 {
                let a = first + j * ring + i;
                self.quad_of([a, a + 1, a + ring + 1, a + ring]);
            }
        }
    }

    pub fn mesh(mut self) -> Mesh {
        // Bevy takes no mesh without a vertex.
        if self.idx.is_empty() {
            (self.now, self.rest, self.at) = (1., false, Transform::IDENTITY);
            let p = Vec3::new(0.5, -0.6, 0.5);
            self.block(p, p + 0.01, Surface::Earth, Vec3::ONE);
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.skin)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
        .with_inserted_indices(Indices::U32(self.idx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How much of a closed thing its faces enclose: positive if they all
    /// look outwards.
    fn holds(k: &Kit) -> f32 {
        k.idx
            .chunks_exact(3)
            .map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(k.pos[i as usize]));
                a.dot(b.cross(c)) / 6.
            })
            .sum()
    }

    #[track_caller]
    fn agrees(k: &Kit) {
        for t in k.idx.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(k.pos[i as usize]));
            let n = (b - a).cross(c - a);
            if n.length() < 1e-7 {
                continue;
            }
            let lit: Vec3 = t.iter().map(|&i| Vec3::from(k.nor[i as usize])).sum();
            assert!(n.dot(lit) > 0., "a face looks away from its own light");
        }
    }

    #[test]
    fn pieces_are_closed_and_face_outwards() {
        let mut k = Kit::new(1., false, true);
        k.block(Vec3::ZERO, Vec3::new(1., 2., 3.), Surface::Stone, Vec3::ONE);
        agrees(&k);
        assert!((holds(&k) - 6.).abs() < 1e-3, "{}", holds(&k));
        let mut k = Kit::new(1., false, true);
        k.beam(
            Vec3::new(1., 0., 0.),
            Vec3::new(3., 1., 1.),
            0.2,
            0.3,
            Vec3::Y,
            Surface::Timber,
            Vec3::ONE,
        );
        agrees(&k);
        assert!(
            (holds(&k) - 0.06 * 6_f32.sqrt()).abs() < 1e-3,
            "{}",
            holds(&k)
        );
        let mut k = Kit::new(1., false, true);
        k.rod(
            Vec3::ZERO,
            Vec3::Y,
            [0.5, 0.5],
            24,
            Surface::Pole,
            Vec3::ONE,
        );
        agrees(&k);
        assert!((holds(&k) - 0.785).abs() < 0.03, "{}", holds(&k));
        let mut k = Kit::new(1., false, true);
        let line = [(0., 0.), (0.5, 0.), (0.5, 1.), (0., 1.)];
        k.turned(Vec3::ZERO, &line, 24, 0., Surface::Marble, Vec3::ONE);
        agrees(&k);
        assert!((holds(&k) - 0.785).abs() < 0.03, "{}", holds(&k));
        let mut k = Kit::new(1., false, true);
        k.stone(Vec3::Y, Vec3::splat(0.5), 3, Surface::Stone, Vec3::ONE);
        assert!(holds(&k) > 0.2, "{}", holds(&k));
    }

    #[test]
    fn what_stands_and_what_is_wanted_make_the_whole() {
        let count = |now, rest| {
            let mut k = Kit::new(now, rest, true);
            for i in 0..10 {
                k.due(i as f32 / 10.);
                k.block(Vec3::ZERO, Vec3::ONE, Surface::Stone, Vec3::ONE);
            }
            k.pos.len()
        };
        let whole = count(1., false);
        assert_eq!(count(1., true), 0);
        assert_eq!(count(0., false), 0);
        for now in [0., 0.25, 0.7] {
            assert_eq!(count(now, false) + count(now, true), whole);
        }
    }
}
