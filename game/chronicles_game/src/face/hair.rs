//! Seeded hair in millimetres relative to the eye line. The underlayer
//! follows the skull. Each outer lock is a curved, indexed strip whose
//! cross sections can be skinned to a short guide at runtime.
use super::*;

pub(in super::super) const STEPS: usize = 20;

pub(in super::super) struct Strip {
    pub start: usize,
    pub columns: usize,
    pub free: f32,
    pub phase: f32,
}

struct Comb {
    part: f32,
    style: usize,
    forehead: f32,
    seed: u64,
    color: Vec3,
}

impl Comb {
    // Stable per-lock draws, independent of frame rate and NPC order.
    fn noise(&self, k: u64) -> f32 {
        let mut x = self.seed ^ k.wrapping_mul(0x9e3779b97f4a7c15);
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((x ^ (x >> 31)) >> 40) as f32 / 16777216.
    }

    fn dome(&self, a: f32, bend: f32, lift: f32) -> Vec3 {
        let (sn, cs) = a.sin_cos();
        let (r, h) = bend.sin_cos();
        let sweep = self.part * 56. * h.max(0.).powi(4);
        let z = if cs > 0. { 111. + self.forehead } else { 112. };
        Vec3::new(
            sweep + (85. + lift) * r * sn,
            22. + (114. + lift) * h,
            -5. + (z + lift) * r * cs,
        )
    }

    fn base(&self, m: &mut Paint) {
        // The hairline stops above the brows and curves behind the ears.
        // Keep the back short here. Independent locks form the silhouette.
        let shade = self.color * 0.54;
        grid(m, 112, 22, |u, t| {
            let a = TAU * (u - 0.5);
            let length = ramp((a.abs() - 0.40) / 0.98);
            let edge = 1.21
                + 0.49 * length
                + 0.74 * ramp((a.abs() - 1.15) / 1.05)
                + 0.038 * (a * 7.).sin()
                + 0.024 * (a * 17.).cos();
            let bend = 0.0001 + t * edge;
            let phase = a + 0.025 * (4. * a + t * 3.).sin() * t;
            let p = self.dome(
                phase,
                bend,
                3.2 + 0.68 * (31. * phase).sin() * ramp(t * 4.) - 6. * ramp((t - 0.85) / 0.15),
            );
            (p, shade * (0.86 + 0.14 * (29. * a).cos()), u, t)
        });
        if self.style == 4 {
            // Tucked coil with offset winding around the occipital bone.
            grid(m, 84, 24, |u, v| {
                let a = TAU * u + v * 2.6;
                let radius = 1. + 0.046 * (TAU * u * 12.).sin() + 0.023 * (TAU * u * 19.).cos();
                let (r, y) = (PI * (0.995 * v + 0.002)).sin_cos();
                let p = Vec3::new(59. * a.sin() * r, 53. * y, 49. * a.cos() * r) * radius
                    + Vec3::new(-6., 50., -116.);
                (p, self.color * (0.8 + 0.17 * (TAU * u * 12.).sin()), u, v)
            });
        }
    }
}

fn grid(m: &mut Paint, nx: usize, ny: usize, sample: impl Fn(f32, f32) -> (Vec3, Vec3, f32, f32)) {
    let start = m.xyz.len();
    let width = nx + 1;
    for j in 0..=ny {
        for i in 0..=nx {
            let (p, color, u, v) = sample(i as f32 / nx as f32, j as f32 / ny as f32);
            m.xyz.push((Vec3::Y * 1.616 + p * 0.001).to_array());
            m.colors.push(color.extend(1.).to_array());
            m.uv.push(Surface::Hair.uv(u, v));
        }
    }
    for j in 0..=ny {
        for i in 0..=nx {
            let at = |x: usize, y: usize| Vec3::from(m.xyz[start + x + y * width]);
            let tangent = at((i + 1).min(nx), j) - at(i.saturating_sub(1), j);
            let down = at(i, (j + 1).min(ny)) - at(i, j.saturating_sub(1));
            let n = down.cross(tangent).try_normalize().unwrap_or(Vec3::Y);
            m.normals.push(n.to_array());
            if i == nx || j == ny {
                continue;
            }
            let a = (start + j * width + i) as u32;
            let b = a + width as u32;
            m.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
}

#[derive(Clone, Copy)]
struct Lock {
    start: f32,
    end: f32,
    tip: f32,
    lift: f32,
    width: f32,
    turn: f32,
    phase: f32,
    fringe: bool,
}

impl Lock {
    fn point(self, comb: &Comb, t: f32) -> (Vec3, Vec3) {
        if comb.style == 4 && !self.fringe && self.end.abs() > 1.18 {
            // Comb the sides backwards into the coil along the scalp.
            let wrap = ramp((t - 0.30) / 0.70);
            let angle = blend(self.start, self.end.signum() * (PI - 0.08), wrap)
                + 0.058 * (t * TAU + self.phase).sin();
            let bend = t * 1.32 + (PI * t).sin() * (1.12 - 0.37 * (self.end.abs() - 1.18));
            let lift = ramp(t * 4.) * (self.lift + 1.65 * (self.phase + 7. * t).sin());
            let out = Vec3::new(
                angle.sin() * bend.sin(),
                bend.cos(),
                angle.cos() * bend.sin(),
            );
            return (comb.dome(angle, bend, lift), out);
        }
        // Arc length parametrization of the crown followed by a hanging
        // section. The same tangent continues across the temple.
        let arc = ((self.tip - 22.) / (114. + self.lift)).clamp(0., 1.).acos();
        let hang = (22. - self.tip).max(0.);
        let bend = (arc + hang / 118.) * t;
        let drop = (bend - arc).max(0.) * 118.;
        let drape = drop / hang.max(1.);
        let flow = if self.fringe {
            ramp((t - 0.12) / 0.88)
        } else {
            ramp(t * 1.6)
        };
        let a = blend(self.start, self.end, flow)
            + self.turn * (PI * t).sin()
            + 0.046 * (t * TAU + self.phase).sin();
        let mut lift = blend(
            1.,
            self.lift + 1.7 * (t * 8. + self.phase).cos(),
            ramp(bend * 1.02),
        );
        let mut angle = a;
        if hang > 0. {
            // Layered ends turn inwards, with a different kick on each tip.
            let tuck = if self.fringe { 3. } else { 10. };
            lift += 4. * (PI * drape).sin() - tuck * ramp((drape - 0.55) / 0.45)
                + self.phase.sin() * 9. * drape * drape * drape;
            angle += 0.096 * (drop * 0.031 + self.phase).sin() * drape;
            if !self.fringe && self.end.abs() > 1.23 {
                // Short layers follow the jaw. Long hair falls behind
                // the shoulders instead of cutting through the torso.
                let back = ramp((drop - 58.) / 159.);
                angle = blend(
                    angle,
                    angle.signum() * (2.51 + (a.abs() - 1.85) * 0.49),
                    back,
                );
                lift += 33. * ramp((drop - 146.) / 103.);
            }
        }
        let mut p = comb.dome(angle, bend.min(arc), lift);
        p.y -= drop;
        if !self.fringe && self.end.abs() <= 1.23 && matches!(comb.style, 2 | 3) {
            let chest = ramp((drop - 74.) / 173.);
            let wave = (drop * 0.033 + self.phase).sin();
            p.x += a.signum() * (4.7 * wave + 6.5) * chest;
            p.z = blend(p.z, 142. + 11. * wave, chest);
        }
        let radial = Vec3::new(angle.sin(), 0., angle.cos());
        let up = bend.min(arc).cos();
        let out = radial * bend.min(arc).sin() + Vec3::Y * up;
        (p, out)
    }

    fn draw(self, m: &mut Paint, comb: &Comb, id: u64, fine: bool) {
        let random = |k| comb.noise(id * 37 + k);
        let nx = if fine {
            1
        } else if self.width < 7. {
            3
        } else {
            6
        };
        let start = m.xyz.len();
        let shade = 0.66 + 0.61 * random(1);
        let u_width = if fine {
            0.015
        } else {
            (self.width * 0.015).min(0.42)
        };
        let u0 = (1. - u_width) * random(2);
        let mut rows = Vec::with_capacity(STEPS + 1);
        for j in 0..=STEPS {
            let t = j as f32 / STEPS as f32;
            let (point, normal) = self.point(comb, t);
            let next = self.point(comb, (t + 0.015).min(1.)).0;
            let prev = self.point(comb, (t - 0.015).max(0.)).0;
            let side = normal.cross(next - prev).try_normalize().unwrap_or(Vec3::X);
            let twist = (0.09 + 0.34 * t) * (self.phase + 4.9 * t).sin();
            let across = side * twist.cos() + normal * twist.sin();
            let outer = normal * twist.cos() - side * twist.sin();
            rows.push((point, across, outer));
        }
        let sheen = 0.38 + 0.045 * self.phase.cos();
        grid(m, nx, STEPS, |u, t| {
            let (point, across, outer) = rows[(t * STEPS as f32).round() as usize];
            let s = u * 2. - 1.;
            let taper = if fine {
                (1. - t * t).sqrt()
            } else {
                (1. - t.powf(if self.fringe { 2.4 } else { 3.1 })).powf(0.80)
            };
            let width = self.width * (0.015 + 0.985 * ramp(t * 5.4)) * (0.01 + 0.99 * taper);
            let ridge = if fine {
                0.
            } else {
                width * 0.189 * (1. - s * s)
            };
            let tip = ramp((t - 0.71) / 0.29);
            let stray = if fine {
                (PI * t).sin() * 2.7 + (t * 11. + self.phase).sin() * 2.3 * t
            } else {
                0.
            };
            let p = point + across * (width * s + stray) + outer * (ridge + stray * 0.6);
            let gloss =
                gauss((t - sheen - 0.04 * s) / 0.115, 0.) + 0.42 * gauss((t - 0.76) / 0.068, 0.);
            let depth = (0.57 + 0.54 * ramp(t * 3.6)) * (1. - 0.24 * tip);
            let pigment = comb.color * shade * depth * (1. - 0.21 * s * s + 0.18 * gloss)
                + tone(0x41312a) * gloss * (0.50 + 0.58 * random(3));
            (p, pigment, u0 + u * u_width, t)
        });
        let free = if self.fringe {
            0.48
        } else if comb.style == 4 {
            0.
        } else {
            0.68
        };
        m.guides.push(Strip {
            start,
            columns: nx + 1,
            free,
            phase: self.phase,
        });
    }
}

pub(in super::super) fn groom(m: &mut Paint, p: Profile, c: &Palette, locks: bool) {
    let style = p.style as usize;
    let comb = Comb {
        style,
        seed: p.seed,
        part: [0.32, -0.16, 0.31, -0.35, 0.21][style],
        forehead: p.value(4) * 6.,
        color: c.hair * 0.83 + tone(0x100904),
    };
    if !locks {
        comb.base(m);
        return;
    }
    let mut id = 0u64;
    let mut group = |lock: Lock| {
        id += 1;
        lock.draw(m, &comb, id, false);
        let key = id * 313;
        // Fine satellite fibres share the parting but separate and cross
        // near the tips. A handful grow clear of the silhouette.
        for i in 0..3 {
            let r = |k| comb.noise(key + i * 23 + k);
            let fine = i > 0;
            let parting = (r(0) - 0.5) * lock.width / 52.;
            let child = Lock {
                start: lock.start + parting * 0.49,
                end: lock.end + parting,
                tip: lock.tip + (r(1) - 0.5) * if lock.fringe { 22. } else { 43. },
                lift: lock.lift + if fine { 2. + r(2) * 5. } else { 1.9 },
                width: if fine {
                    0.25 + 0.33 * r(3)
                } else {
                    lock.width * (0.18 + r(3) * 0.26)
                },
                turn: lock.turn + 0.13 * (r(4) - 0.5),
                phase: lock.phase + 1.8 * (r(5) - 0.5),
                ..lock
            };
            id += 1;
            child.draw(m, &comb, id, fine);
        }
    };
    for side in [-1., 1.] {
        for i in 0..24 {
            let k = 10000 + (side > 0.) as u64 * 800 + i * 13;
            let r = |j| comb.noise(k + j);
            let f = (i as f32 + 0.41 * r(0)) / 24.;
            let a = 0.81 + (PI - 0.78) * f;
            let front = ramp((1.22 - a) / 0.41);
            let length = [86., 134., 198., 323., 69.][style];
            let drop = length * (1. - 0.15 * r(2)) + (r(1) - 0.5) * 34.;
            let tuck = if style == 4 {
                ramp((a - 0.84) / 0.54)
            } else {
                0.
            };
            let cropped = if style == 0 {
                gauss((a - 1.6) / 0.43, 0.)
            } else {
                0.
            };
            let layer = if style == 3 && i % 3 == 0 { 61. } else { 0. };
            group(Lock {
                start: side * (a - 0.16 + 0.14 * r(3)),
                end: side * (a + 0.046 * (r(4) - 0.5) + 0.11 * tuck + 0.20 * cropped),
                tip: 22. - drop
                    + front * if style == 2 { drop * 0.49 } else { 20. }
                    + tuck * 26.
                    + cropped * 36.
                    + layer,
                lift: 6. + 7. * r(5) - 4. * tuck - 5. * cropped,
                width: 11.2 + 6.2 * r(6),
                turn: side * (0.19 * (r(7) - 0.5) - 0.09),
                phase: TAU * r(8),
                fringe: false,
            });
        }
        let border = comb.part * 0.98;
        let count = if side * comb.part > 0. { 7 } else { 13 };
        for i in 0..count {
            let k = 30000 + (side > 0.) as u64 * 900 + i * 15;
            let r = |j| comb.noise(k + j);
            let f = (i as f32 + 0.6 * r(1)) / count as f32;
            let angle = blend(border, side * 1.13, f);
            let temple = ramp((angle.abs() - 0.46) / 0.48);
            let falling = ramp((f - 0.12) / 0.64);
            let swept = if style == 0 || style == 4 {
                0.22
            } else {
                0.087
            };
            let brow = 30. - falling * 19. + (r(2) - 0.5) * 22. - 12. * gauss(angle / 0.175, 0.);
            let tip = blend(
                brow.max(9. - 12. * gauss(angle / 0.15, 0.)),
                -54. - 46. * r(3),
                temple,
            );
            group(Lock {
                start: angle * 0.80 - side * (swept + 0.14 * r(0)),
                end: angle + side * (0.035 + swept * (1. - f)),
                tip,
                lift: 7. + 8. * r(4) + 5. * (1. - f),
                width: 7. + 5.5 * r(5),
                turn: -side * (0.12 + 0.12 * r(6)),
                phase: TAU * r(7),
                fringe: true,
            });
        }
        // Bridge the part into the sides with shallow overlapping arcs.
        for i in 0..4 {
            let k = 27000 + (side > 0.) as u64 * 100 + 13 * i;
            let r = |j| comb.noise(k + j);
            group(Lock {
                start: side * (0.39 + 0.13 * i as f32),
                end: side * (0.93 + 0.086 * i as f32),
                tip: -32. - 61. * r(0),
                lift: 10. + r(1) * 4.,
                width: 11. + 2. * r(2),
                turn: side * (0.06 * r(3) - 0.09),
                phase: TAU * r(4),
                fringe: true,
            });
        }
        // Broken fringe and two fine tendrils at the temple. These start
        // further back than the part and curl separately near the cheek.
        for i in 0..4 {
            let k = 40000 + (side > 0.) as u64 * 300 + i * 10;
            let r = |j| comb.noise(k + j);
            let temple = i >= 2;
            group(Lock {
                start: 0.5 * side * r(0),
                end: side
                    * if temple {
                        0.81 + 0.12 * r(1)
                    } else {
                        0.095 + 0.18 * r(1)
                    },
                tip: if temple {
                    -43. - 51. * r(2)
                } else {
                    11. + 15. * r(2)
                },
                lift: 15. + 4. * r(3),
                width: 1.6 + 1.7 * r(4),
                turn: -side * (0.095 + r(5) * 0.14),
                phase: TAU * r(6),
                fringe: true,
            });
        }
    }
}
