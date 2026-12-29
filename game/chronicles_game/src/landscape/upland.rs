//! Fractured beds, scree and small alpine plants, emitted directly into
//! the terrain, gallery and two foliage LODs that already own the tile.
use super::*;
use crate::highlands::Patch;

pub(super) struct Slab {
    pub strike: Vec2,
    pub size: Vec3,
    pub color: Vec3,
    pub seed: f32,
}
impl Slab {
    /// A closed, flaked plate. Project each cleavage face along its major
    /// axis. Inside the gallery the shared material projects in world space.
    pub fn draw(&self, m: &mut Batch, root: Vec3, gallery: bool) {
        self.draw_capped(m, root, gallery, 0.);
    }
    fn draw_capped(&self, m: &mut Batch, root: Vec3, gallery: bool, snow: f32) {
        let seed = self.seed;
        let x = Vec3::new(self.strike.x, 0., self.strike.y);
        let z = x.cross(Vec3::Y);
        let edge = |k: usize| {
            let a = TAU * (k % 7) as f32 / 7. + 0.51 * seed;
            let ray = Vec2::from_angle(a);
            let corner = ray / ray.abs().max_element();
            let round = if gallery { 0.22 } else { 0.18 + seed * 0.62 };
            let q = corner.lerp(ray, round) * (0.92 + 0.125 * (a * 3. + seed * 16.).cos());
            let tilt = q.x * (0.37 * seed - 0.18) - q.y * 0.19;
            let r = x * (q.x * self.size.x) + z * (q.y * self.size.z);
            let y = Vec3::Y * self.size.y;
            // Fractured rock has an uneven crown. Keep the cave's cut
            // plates flat where they form steps in the gallery.
            let chip = if gallery {
                0.
            } else {
                0.16 * (a * 4. + seed * 13.).sin()
            };
            [
                r * 0.77 + y * (-1. + tilt),
                r + y * (0.25 + tilt + 0.19 * (a * 2. + seed * 7.).sin()),
                r * (0.75 + 0.09 * (a * 3. - seed).cos() - chip.abs()) + y * (0.89 + tilt + chip),
            ]
        };
        m.uv.resize(
            m.vertex_count(),
            if gallery {
                [0., 0.]
            } else {
                ground_art::NEUTRAL
            },
        );
        let mut face = |points: [Vec3; 3], shade: f32| {
            let [a, b, c] = points;
            let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
            let normal = (n * 0.85 + (a + b + c).normalize_or(n) * 0.15).normalize_or(n);
            let cap = snow * smooth((normal.y - 0.56) / 0.35);
            for p in points {
                let rim = smooth(0.6 + 0.53 * p.y / self.size.y);
                let rgb = self.color * shade * (0.46 + 0.54 * rim);
                m.vertex(root + p, normal, rgb.lerp(SNOW, cap));
                let uv = if gallery {
                    [0., 0.]
                } else {
                    let st = if n.y.abs() > 0.59 {
                        p.xz()
                    } else if n.x.abs() > n.z.abs() {
                        p.zy()
                    } else {
                        p.xy()
                    };
                    let st = st.clamp(Vec2::splat(-1.99), Vec2::splat(1.99)) + Vec2::splat(2.);
                    ground_art::uv(
                        if cap > 0.45 {
                            Finish::Snow
                        } else {
                            Finish::Crag
                        },
                        0,
                        0,
                        Vec3::new(st.x, 0., st.y),
                    )
                };
                m.uv.push(uv);
            }
        };
        let mut a = edge(0);
        for k in 1..=7 {
            let b = edge(k);
            let chip = 0.91 + 0.12 * (seed * 18. + k as f32 * 3.7).cos();
            for j in 0..2 {
                face([a[j], a[j + 1], b[j]], chip);
                face([b[j], a[j + 1], b[j + 1]], chip * 0.97);
            }
            face([a[2], Vec3::Y * self.size.y, b[2]], 1.09);
            face([a[0], b[0], -Vec3::Y * self.size.y], 0.69);
            a = b;
        }
    }
}

pub(super) fn outcrop(m: &mut Batch, g: IVec2, root: Vec3, n: Vec3, site: Patch, r: f32) {
    let noise = |i| land().hash(g.x, g.y, i);
    let dip = n.xz().normalize_or(Vec2::Y);
    // Adjacent outcrops share a bedding direction. Blocks split along the
    // joints and slump downhill at different heights.
    let bedding = planet::field(g.x - g.y, g.y, 796_003, 9998);
    let strike = Vec2::from_angle((bedding - 0.5) * 1.35).rotate(dip.perp());
    let cluster = noise(9999);
    let size = 0.10 + noise(9828) * 0.22 + smooth((0.949 - n.y) * 4.1) * (0.18 + cluster * cluster);
    let iron = planet::field(g.x, g.y, 487_295, 9829);
    let stone = Vec3::new(0.237, 0.267, 0.299).lerp(Vec3::new(0.41, 0.336, 0.23), iron);
    let tall = n.y < 0.86 && site.rock > 0.65;
    let count = if tall {
        1 + (noise(10001) * 2.99) as u64
    } else {
        1
    };
    let mut rise = 0.;
    for i in 0..count {
        let j = i as f32;
        let grain = noise(9830 + i);
        let lift = (0.15 + 0.48 * grain + 0.27 * bedding) * size;
        let offset = strike * (grain - 0.5) * size * 0.65 - dip * (rise * 0.54);
        let p = root + Vec3::new(offset.x, rise, offset.y);
        rise += lift * (0.74 + 0.29 * grain);
        Slab {
            strike: Vec2::from_angle((grain - 0.5) * 0.36).rotate(strike),
            size: Vec3::new(
                size * (0.78 + grain * 0.79),
                lift,
                size * (0.42 + 0.46 * (1. - grain)),
            ),
            color: stone * (0.78 + 0.23 * grain + 0.11 * j),
            seed: r * 0.5 + grain * 0.82,
        }
        .draw_capped(m, p, false, site.snow);
    }
}

/// Small angular fragments in the same batch as the ground. Each group
/// costs at most twelve triangles, with no separate objects or colliders.
pub(super) fn gravel(m: &mut Batch, g: IVec2, root: Vec3, n: Vec3, cover: f32) {
    let hash = |salt| land().hash(g.x, g.y, salt);
    let slope = n.any_orthonormal_vector();
    for j in 0..if cover > 0.48 { 3 } else { 1 } {
        let grain = hash(10011 + j);
        let x = Quat::from_axis_angle(n, grain * TAU) * slope;
        let z = x.cross(n);
        let r = (0.065 + 0.161 * hash(10014 + j)) / (1. + j as f32 * 0.39);
        let center = root + x * (j as f32 * 0.133) - n * (r * 0.09);
        let tip = center + (n * (0.49 + grain * 0.32) + x * 0.17) * r;
        let base = [
            center + x * r,
            center + z * r * 0.54,
            center - x * r * 0.89,
            center - z * r * 0.73,
        ];
        let color = Vec3::new(0.24, 0.265, 0.29).lerp(Vec3::new(0.55, 0.42, 0.28), hash(10017 + j));
        for k in 0..4 {
            let a = base[k];
            let b = base[(k + 1) % 4];
            let face = (tip - a).cross(b - a).normalize_or(n);
            for p in [a, tip, b] {
                m.vertex(p, face, color * if p == tip { 1.1 } else { 0.61 });
                let st = p - center + Vec3::splat(1. + grain);
                m.uv.push(ground_art::uv(Finish::Crag, 0, 0, st));
            }
        }
    }
}

/// A broken stone edge and small, occasional cairns on the downhill
/// shoulder. Low flat stones keep the centre of the path passable.
pub(super) fn tread(m: &mut Batch, g: IVec2, root: Vec3, n: Vec3, cover: f32) {
    let rand = |j: u64| land().hash(g.x, g.y, 9990 + j);
    let shoulder = cover < 0.46;
    if rand(0) > if shoulder { 0.38 } else { 0.09 } {
        return;
    }
    let cairn = shoulder && rand(1) < 0.06;
    let mut y = -0.01;
    for i in 0..if cairn { 4 } else { 1 } {
        let grain = rand(i + 2);
        let size = if cairn {
            0.32 - 0.057 * i as f32
        } else if shoulder {
            0.11 + 0.17 * grain
        } else {
            0.17 + 0.12 * grain
        };
        let lift = size
            * if cairn {
                0.43
            } else if shoulder {
                0.26
            } else {
                0.11
            };
        Slab {
            strike: Vec2::from_angle(grain - 0.5).rotate(n.xz().normalize_or(Vec2::Y).perp()),
            size: Vec3::new(size, lift, size * 0.72),
            color: Vec3::new(0.43, 0.38, 0.30) * (0.75 + 0.4 * grain),
            seed: grain,
        }
        .draw(m, root + Vec3::Y * (y + lift * 0.7), false);
        y += lift * 1.47;
    }
}

pub(super) fn herbs(m: &mut Batch, p: Vec3, h: Patch, t: f32, detail: f32) {
    let start = m.vertex_count();
    let green = Vec3::new(0.39, 0.33, 0.114).lerp(Vec3::new(0.136, 0.322, 0.074), h.grass);
    let height = (0.13 + 0.24 * h.grass) * (0.78 + 0.47 * detail);
    let heath = t > 0.68;
    let leaf = if heath {
        Vec3::new(0.105, 0.216, 0.065)
    } else {
        green
    };
    detail::rosette(
        m,
        p,
        height,
        if heath { 0.037 } else { 0.016 },
        leaf,
        t,
        if heath { 8 } else { 9 },
    );
    if h.grass > 0.44 && detail > 0.8 && !m.thin {
        let petals = if t > 0.59 {
            Vec3::new(0.61, 0.35, 0.78)
        } else {
            Vec3::new(0.97, 0.84, 0.46)
        };
        flower_head(m, p, green, petals, detail);
    }
    m.wind(start, p, height.max(0.34));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plates_are_closed_finite_and_consistently_wound() {
        for seed in [0., 0.17, 0.5, 0.97] {
            for gallery in [true, false] {
                let mut m = Batch::default();
                Slab {
                    strike: Vec2::from_angle(seed),
                    size: Vec3::new(1.3, 0.52, 0.91),
                    color: Vec3::ONE,
                    seed,
                }
                .draw(&mut m, Vec3::ZERO, gallery);
                assert_eq!(m.vertex_count(), 126);
                assert_eq!(m.uv.len(), m.vertex_count());
                for t in m.positions.chunks_exact(3) {
                    let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(t[i]));
                    assert!((b - a).cross(c - a).dot(a + b + c) > 0.);
                }
                assert!(m.normals.iter().all(|&n| Vec3::from(n).is_normalized()));
            }
        }
    }
}
