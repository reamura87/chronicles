//! Eye and mouth inserts. Their coordinates and pivots are shared with the skin.
use super::*;
use anatomy::{CORNEA, LID};
use rig::world;

fn depth_at(m: &Paint, points: &mut [Vec3]) {
    // Front-facing projection onto the skinned forehead. Use the projected
    // strip as the anchor for both the brow body and its fine tapered ends.
    for ids in m.indices.chunks_exact(3) {
        let [a, b, c] = [ids[0], ids[1], ids[2]].map(|i| Vec3::from(m.xyz[i as usize]));
        let lo = a.min(b).min(c);
        let hi = a.max(b).max(c);
        if hi.z < 0.055 || hi.y < 1.62 || lo.y > 1.658 {
            continue;
        }
        let (u, v) = (b - a, c - a);
        let det = u.xy().perp_dot(v.xy());
        if det.abs() < 1e-12 {
            continue;
        }
        for p in points.iter_mut() {
            if p.x < lo.x || p.x > hi.x || p.y < lo.y || p.y > hi.y {
                continue;
            }
            let d = p.xy() - a.xy();
            let x = d.perp_dot(v.xy()) / det;
            let y = u.xy().perp_dot(d) / det;
            if x >= 0. && y >= 0. && x + y <= 1. {
                p.z = p.z.max(a.z + x * u.z + y * v.z);
            }
        }
    }
}

fn cornea(radius: f32) -> f32 {
    let r = (radius * 0.5).min(8.);
    let i = (r as usize).min(7);
    blend(CORNEA[i] as f32, CORNEA[i + 1] as f32, r - i as f32) * 0.01
}

impl Face {
    pub(super) fn brows(&self, m: &mut Paint, c: &Palette) {
        for side in [-1., 1.] {
            const COUNT: usize = 34;
            let mut anchors = Vec::with_capacity(COUNT * 2 + 2);
            for k in 0..=COUNT {
                let t = k as f32 / COUNT as f32;
                let x = self.spacing - 19. + 42. * t;
                let y = 14.8 + 5.6 * (PI * t * 0.81).sin() - 3.9 * t.powi(4)
                    + self.p.value(2) * 3.
                    + self.p.value(12) * (t - 0.5) * 6.5
                    + self.e.brow * 5.8
                    + side * self.e.skew * 3.1
                    + self.e.inner * 6.4 * (1. - t).powi(2);
                let w = (if self.p.broad { 3.5 } else { 2.08 })
                    * ramp((t + 0.04) * 8.)
                    * (1. - t.powf(1.6));
                for h in [-w, w] {
                    anchors.push(world(Vec3::new(side * x, y + h, 0.)));
                }
            }
            depth_at(m, &mut anchors);
            let start = m.xyz.len() as u32;
            patch(m, Surface::Hair, COUNT, 4, |u, v| {
                let k = (u * COUNT as f32).round() as usize * 2;
                let mut point = anchors[k].lerp(anchors[k + 1], v);
                point.z += 0.00062 + 0.00045 * (v * PI).sin();
                let color = c.hair * 0.42 + tone(0x281719);
                (
                    point,
                    color.lerp(
                        c.skin,
                        0.14 + 0.37 * (2. * v - 1.).powi(4) + 0.25 * (1. - ramp(u * 9.)),
                    ),
                )
            });
            m.indices.extend(start..m.xyz.len() as u32);
        }
    }

    /// Same boundary stencil as the skin's Catmull-Clark pass, with
    /// corresponding upper and lower samples all the way to both corners.
    pub(super) fn rim(&self, side: f32, blink: f32) -> [[Vec3; 29]; 2] {
        let raw = LID.map(|id| {
            let i = id as usize;
            let mut v = self.rest(i);
            v.x *= side;
            self.deform(v, i, blink)
        });
        [false, true].map(|lower| {
            std::array::from_fn(|k| {
                let i = if lower { (56 - k) % 56 } else { k };
                let j = i / 2;
                let mid = raw[j];
                let next = raw[(j + 1) % 28];
                if i % 2 == 1 {
                    (mid + next) * 0.5
                } else {
                    mid * 0.75 + (next + raw[(j + 27) % 28]) * 0.125
                }
            })
        })
    }

    pub(in super::super) fn eyes(&self, m: &mut Paint, c: &Palette, blink: f32) {
        for side in [-1., 1.] {
            let [top, bottom] = self.rim(side, blink);
            let eye = self.eyes[usize::from(side > 0.)];
            let radius = self.size * 6.54;
            let at = |row: &[Vec3; 29], u: f32| {
                let k = (u * 28.).min(28.);
                let i = (k as usize).min(27);
                row[i].lerp(row[i + 1], k - i as f32)
            };
            if blink < 1. {
                let begin = m.xyz.len();
                patch(m, Surface::Eye, 28, 10, |u, v| {
                    let a = at(&bottom, u);
                    let b = at(&top, u);
                    let mut p = a.lerp(b, v);
                    let h = (p - eye.pivot).xy() / self.size;
                    let edge = (a - eye.pivot)
                        .xy()
                        .length()
                        .max((b - eye.pivot).xy().length())
                        / self.size;
                    p.z += (4. * v * (1. - v))
                        * (1. - blink)
                        * (0.58 + (cornea(edge) - cornea(h.length())).max(0.) * 0.46);
                    let ao = 0.67 - 0.38 * v.powi(3) - 0.22 * (u * 2. - 1.).powi(4);
                    let tint = Vec3::ONE.lerp(Vec3::new(0.83, 0.31, 0.27), 1. - ramp(u * 7.));
                    (world(p), tint * ao)
                });
                // Project through the inverse eye rotation. Only the visible
                // corneal cap is tessellated, so the globe cannot pierce a lid.
                for i in begin..m.xyz.len() {
                    let local = (Vec3::from(m.xyz[i]) - world(eye.pivot)) * 1000.;
                    let uv = ((eye.rotation.inverse() * local).xy() - Vec2::Y * 0.65) / radius;
                    let xy =
                        uv.clamp(Vec2::splat(-1.94), Vec2::splat(1.94)) * 31. + Vec2::splat(63.5);
                    m.uv[i] = Surface::Eye.uv(
                        (128. * self.p.iris as f32 + xy.x) / 511.,
                        (xy.y - 1.) / 125.,
                    );
                    let n = Vec3::new(local.x * 0.55, local.y * 0.7, local.z).normalize_or_zero();
                    m.normals[i] = n.to_array();
                }
                if side < 0. {
                    // The mirrored patch must still present its front face
                    // to Bevy's double-sided PBR shader.
                    for tri in (begin..m.xyz.len()).step_by(3) {
                        m.xyz.swap(tri, tri + 1);
                        m.normals.swap(tri, tri + 1);
                        m.colors.swap(tri, tri + 1);
                        m.uv.swap(tri, tri + 1);
                    }
                }
            }
            let ink = c.hair * 0.05 + tone(0x221219);
            for (upper, row) in [(true, &top), (false, &bottom)] {
                let sign = if upper { 1. } else { -1. };
                patch(m, Surface::Skin, 28, 3, |u, v| {
                    let p = at(row, u);
                    let w = if upper { 1.95 } else { 0.65 };
                    let width =
                        w * ramp(u * 6.) * (0.55 + u) * (1. - 0.55 * ramp((u - 0.92) * 12.));
                    let offset = Vec3::new(
                        side * u.powi(5) * v * 2.6,
                        sign * width * (v - 0.28),
                        0.54 + 1.55 * v,
                    );
                    (
                        world(p + offset),
                        ink.lerp(c.skin, if upper { 0.04 * v } else { 0.12 + 0.42 * v }),
                    )
                });
                for k in 0..if upper { 24 } else { 14 } {
                    let u = 0.17 + 0.81 * k as f32 / if upper { 24. } else { 14. };
                    let root = at(row, u) + Vec3::Z * 0.85;
                    let len = (if upper { 4.2 } else { 2.3 })
                        * (0.39 + u)
                        * (0.72 + 0.28 * (k as f32 * 4.1).cos());
                    patch(m, Surface::Skin, 1, 3, |s, t| {
                        let curl = if upper {
                            1.22 * t - 0.38 - blink * 0.46
                        } else {
                            -0.61
                        };
                        let offset =
                            Vec3::new(side * (u - 0.31) * 1.21, curl, 0.87 - 0.26 * t) * len * t;
                        (
                            world(root + offset + Vec3::X * (s - 0.5) * (1. - t) * 0.72),
                            ink,
                        )
                    });
                }
            }
        }
    }

    pub(in super::super) fn lips(&self, m: &mut Paint, _: &Palette) {
        // Dark oral vault behind both rings, upper incisors anchored to
        // the skull and the lower arch and tongue parented to the mandible.
        let vault = tone(0x290e18);
        patch(m, Surface::Skin, 24, 6, |u, v| {
            let x = 2. * u - 1.;
            let a = Vec3::new(x * 25., -55., 13. - x * x * 9.);
            let b = self.jaw.apply(Vec3::new(x * 25., -73., 13. - x * x * 9.));
            (world(a.lerp(b, v)), vault * (0.6 + 0.4 * v))
        });
        for lower in [false, true] {
            for k in -4..4 {
                patch(m, Surface::Skin, 5, 4, |u, v| {
                    let x = (k as f32 + u) * 5.3;
                    let y = if lower { -71. + v * 4. } else { -65.4 + v * 6. };
                    let bevel = (u * 2. - 1.).powi(4);
                    let mut p = Vec3::new(
                        x,
                        y + if lower { -0.46 } else { 0.46 } * bevel,
                        19.7 - 0.023 * x * x - 0.43 * bevel - 0.35 * (2. * v - 1.).powi(2),
                    );
                    if lower {
                        p = self.jaw.apply(p - Vec3::Z * 1.7);
                    }
                    let light = if lower {
                        0.27 * v + 0.07
                    } else {
                        0.56 - 0.32 * v
                    };
                    (
                        world(p),
                        tone(0xffe9d5) * light * (1. - 0.35 * bevel) * (1. - x.abs() / 32.),
                    )
                });
            }
        }
        patch(m, Surface::Skin, 20, 8, |u, v| {
            let x = u * 2. - 1.;
            let p = Vec3::new(
                15. * x,
                -65. + 3.9 * (1. - x * x) - v * 6.,
                18. - 5. * x * x - 3. * (v - 0.5).powi(2),
            );
            (world(self.jaw.apply(p)), tone(0xac4459) * (0.7 - 0.3 * v))
        });
    }
}
