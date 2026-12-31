//! Fractured beds of the caves and small alpine plants, emitted directly into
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
            for p in points {
                let rim = smooth(0.6 + 0.53 * p.y / self.size.y);
                let rgb = self.color * shade * (0.46 + 0.54 * rim);
                m.vertex(root + p, normal, rgb);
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
                        Finish::Crag,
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
