//! Understory and epiphytes use the same atlas, wind weights and lifetime
//! as their host. No extra entities, collision sites or terrain queries.
use super::*;

impl Tree {
    // Short, overlapping boughs follow the actual trunk. The taper comes
    // from reach, not a stretched opaque core or diagonal crossed planes.
    pub(super) fn cypress(&self, out: &mut Cards, near: bool) {
        let count = if near { 126 } else { 62 };
        for i in 0..count {
            let k = 43000 + i * 5;
            let f = (i as f32 + self.random(k)) / count as f32;
            let t = 0.16 + 0.82 * f;
            let (s, c) = (i as f32 * 2.39996 + self.random(k + 1) * 0.94).sin_cos();
            let d = Vec3::new(c, 0., s);
            let side = d.cross(Vec3::Y);
            let reach = self.spread * (1.19 - 0.97 * f * f) * (0.68 + 0.57 * self.random(k + 2));
            let tip =
                d * reach + Vec3::Y * (0.33 + 0.38 * self.random(k + 3) + 0.19 * f) * self.spread;
            let w = (0.62 + 0.28 * self.random(k + 4)) * self.spread * (1. - 0.54 * f * f);
            let color = self.leaves * (0.47 + 0.42 * f + 0.28 * self.random(k + 1));
            out.spray(
                near,
                Pine.spray() * 4 + (i % 4) as usize,
                self.spine(t),
                tip,
                side * w,
                color,
            );
        }
    }

    fn host_point(&self, t: f32, angle: f32) -> (Vec3, Vec3) {
        let (s, c) = angle.sin_cos();
        let d = Vec3::new(c, 0., s);
        let flare = (1. - t * (self.height * 0.95).max(5.)).max(0.);
        let r = self.radius * (1. - 0.91 * t + 0.76 * flare * flare);
        (self.spine(t) + d * r * 0.91, d)
    }

    pub(super) fn epiphytes(&self, out: &mut Cards) {
        if self.height < 3.1 {
            return;
        }
        let humid = matches!(self.kind, Banyan | Palm | Willow | Fern);
        if !humid
            && (!matches!(self.kind, Oak | Birch | Maple | Sakura) || self.random(7800) > 0.52)
        {
            return;
        }
        let angle = self.random(7801) * TAU;
        let scale = (self.radius * 2.9).clamp(0.36, 1.08);
        let shade = Vec3::new(0.036, 0.134, 0.064);
        let sun = Vec3::new(0.20, 0.337, 0.051);
        // Fans of strap ferns grow from separate pockets in the bark.
        for i in 0..if humid { 4 } else { 2 } {
            let rand = |k: u64| self.random(7900 + i * 40 + k);
            let t = 0.085 + 0.107 * i as f32 + 0.065 * rand(0);
            let (root, d) = self.host_point(t, angle + 2.4 * i as f32);
            let side = d.cross(Vec3::Y);
            let size = (0.44 + 0.42 * rand(1)) * scale;
            for j in 0..7 {
                let f = j as f32 / 3. - 1.;
                let direction = (d * (1. - 0.44 * f.abs()) + side * f).normalize();
                let axis = direction * (0.54 + 0.39 * rand(3 + j))
                    + Vec3::Y * (0.65 - 1.07 * f.abs() + 0.39 * rand(10 + j));
                let color = shade.lerp(sun, 0.24 + 0.57 * rand(20 + j));
                out.card(
                    Fern.spray() * 4 + (j % 4) as usize,
                    root,
                    axis * size,
                    (direction.cross(Vec3::Y) + Vec3::Y * f * 0.24) * size * 0.22,
                    color,
                );
            }
        }

        // A twisting climber, rooted against the trunk. Individual clusters
        // switch sides and thin towards the tip.
        let mut last = self.host_point(0.05, angle).0;
        for k in 1..=19 {
            let f = k as f32 / 19.;
            let (p, d) = self.host_point(0.05 + 0.44 * f, angle + f * 5.6 + 0.26 * (f * 13.).sin());
            let side = d.cross(Vec3::Y);
            out.tendril(last, p, side, 0.014 * scale, shade);
            let sign = if k % 2 == 0 { 1. } else { -1. };
            let stem = (side * sign * 0.19 + d * 0.12 + Vec3::Y * 0.16) * scale;
            out.shoot(
                p,
                stem,
                side * scale * 0.19,
                shade.lerp(sun, self.random(8180 + k) * 0.7),
                d,
                Oak,
            );
            last = p;
        }
        if !humid || !self.open_crown() {
            return;
        }
        // Aerial roots start at actual branch nodes, including on fallen trees.
        for j in 0..3 {
            let (a, b, d) = self.fork(j);
            let joint = self.joints(j, a, b, d).0;
            let side = d.cross(Vec3::Y);
            let length = (joint.y - self.base.y) * (0.40 + 0.45 * self.random(8260 + j as u64));
            let mut last = joint;
            for k in 1..=10 {
                let t = k as f32 * 0.1;
                let p =
                    joint - Vec3::Y * length * t + side * 0.11 * (5.7 * t).sin() + d * (0.31 * t);
                out.tendril(last, p, side, 0.018 * scale, shade);
                if k % 3 != 0 {
                    let axis = (d * 0.19 - Vec3::Y * 0.39 + side * (k as f32).sin() * 0.24) * scale;
                    out.card(
                        Willow.spray() * 4 + k % 4,
                        p,
                        axis,
                        side * scale * 0.19,
                        shade.lerp(sun, t * 0.58),
                    );
                }
                last = p;
            }
        }
    }
}

impl Cards {
    fn tendril(&mut self, a: Vec3, b: Vec3, side: Vec3, r: f32, c: Vec3) {
        let first = self.batch.begin_patch();
        let w = side * r;
        for p in [a - w, a + w, b + w, b - w] {
            self.batch.vertex(p, Vec3::Y, c);
            self.uv.push(foliage::twig_uv());
        }
        self.batch.finish_leaf(first);
    }

    pub(super) fn spray(
        &mut self,
        near: bool,
        tile: usize,
        root: Vec3,
        axis: Vec3,
        half: Vec3,
        tint: Vec3,
    ) {
        if !near || self.lean {
            self.card(tile, root, axis, half, tint);
            return;
        }
        let first = self.batch.begin_patch();
        let arch = Vec3::Y * axis.length() * 0.19;
        let side = half.normalize_or_zero();
        for f in [0., 0.5, 1.] {
            let tangent = axis + arch * (4. - 8. * f);
            let normal = tangent.cross(half).normalize_or_zero();
            let up = if normal.y < 0. { -normal } else { normal };
            let p = root + axis * f + arch * (4. * f * (1. - f));
            self.basis(half, tangent, up, 2);
            for edge in [-1., 1.] {
                let n = (up + Vec3::Y * 0.68 + side * edge * 0.39).normalize_or(Vec3::Y);
                self.batch.vertex(
                    p + half * edge * (0.75 + 0.25 * f),
                    n,
                    tint * (0.57 + 0.65 * f),
                );
                self.uv.push(foliage::uv(tile, 0.5 + 0.5 * edge, f));
            }
        }
        self.batch.finish_spray(first);
    }

    pub(super) fn thicket(
        &mut self,
        base: Vec3,
        size: f32,
        green: Vec3,
        flower: Vec3,
        near: bool,
        rand: impl Fn(u64) -> f32,
    ) {
        let phase = rand(4125) * TAU;
        let lean = Vec3::new(phase.cos(), 0., phase.sin()) * size * 0.21;
        let kind = if rand(4127) < 0.36 { Birch } else { Banyan };
        // Stems spread out from a shadowed base, then bow under their leaves.
        for k in 0..if near { 16 } else { 8 } {
            let key = 13200 + k * 16;
            let (s, c) = (k as f32 * 2.4 + phase + 0.63 * rand(key)).sin_cos();
            let d = Vec3::new(c, 0., s);
            let side = d.cross(Vec3::Y);
            let h = rand(key + 1);
            let reach = (0.36 + 0.48 * rand(key + 2)) * (1. - 0.52 * h);
            let tip = base + lean + (d * reach + Vec3::Y * (0.27 + 0.79 * h)) * size;
            let mid = base.lerp(tip, 0.46)
                + (Vec3::Y * 0.25 + side * (rand(key + 3) - 0.5) * 0.21) * size;
            let tint = green
                * (0.49 + 0.56 * h + 0.24 * rand(key + 4))
                * Vec3::new(0.71, 0.91, 1.14).lerp(Vec3::new(1.23, 1.08, 0.79), h);
            let w = size * (0.19 + 0.18 * rand(key + 5));
            let tile = kind.spray() * 4 + k as usize % 4;
            self.spray(
                near,
                tile,
                base,
                mid - base,
                (side + Vec3::Y * 0.19) * w,
                tint * 0.68,
            );
            self.spray(
                near,
                tile ^ 2,
                base.lerp(mid, 0.76),
                tip - base.lerp(mid, 0.76) + d * w,
                (side + Vec3::Y * (h - 0.5)) * w,
                tint,
            );
            if near {
                let n =
                    (Vec3::Y + d * (0.37 + 0.77 * rand(key + 7)) + side * (rand(key + 8) - 0.5))
                        .normalize();
                self.shoot(mid, (tip - mid) * 0.75, side * w, tint, n, kind);
                let col = if rand(key + 6) > 0.96 {
                    flower
                } else {
                    tint * 1.14
                };
                self.shoot(
                    tip,
                    (d * 0.18 + Vec3::Y * (h - 0.4) * 0.39) * size,
                    (side + Vec3::Y * (rand(key + 9) - 0.5)) * w * 0.61,
                    col,
                    n,
                    kind,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lush_hosts_keep_attached_plants_finite_and_local() {
        let prop = terrain::Prop {
            x: 88,
            z: 37,
            size: 1.2,
            tint: 0.36,
            rock: false,
        };
        let mut t = Tree::grow(prop, Vec3::ZERO, Banyan);
        t.height = 10.;
        let mut out = Cards::default();
        t.epiphytes(&mut out);
        assert!(out.uv.len() > 200 && out.uv.len() < 1000);
        let mesh = out.mesh();
        assert!(
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap()
                .iter()
                .all(|p| Vec3::from(*p).is_finite() && p[1] > -0.2 && p[1] < 10.)
        );
        let mut dry = Cards::default();
        Tree::grow(prop, Vec3::ZERO, Cactus).epiphytes(&mut dry);
        assert!(dry.uv.is_empty());
    }
}
