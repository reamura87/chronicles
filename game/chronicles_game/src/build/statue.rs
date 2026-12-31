//! People, horses and heads of stone, each hewn after its own seed, and the
//! other things a town puts up to look at.
use super::kit::{self, Kit, ease};
use super::surface::Surface::{self, *};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// What a block of stone becomes. Its measures are those of a grown person,
/// `size` times as large, with its feet at `foot`.
pub(super) struct Sculptor {
    pub foot: Vec3,
    pub size: f32,
    pub stuff: Surface,
    pub tint: Vec3,
    pub seed: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Pose {
    /// One arm out, as if there were a crowd before them.
    Speaker,
    /// A spear in one hand and a shield at the other arm.
    Guard,
    /// A jar on the hip.
    Bearer,
    /// Both hands before the breast.
    Prayer,
    /// A sceptre in one hand and something small in the other.
    Ruler,
}

impl Pose {
    pub fn of(seed: u64) -> Self {
        let all = [
            Self::Speaker,
            Self::Guard,
            Self::Bearer,
            Self::Ruler,
            Self::Prayer,
        ];
        all[(kit::roll(seed, 1, 13) * all.len() as f32) as usize % all.len()]
    }
}

impl Sculptor {
    fn p(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.foot + v(x, y, z) * self.size
    }

    fn limb(&self, k: &mut Kit, line: &[(Vec3, f32)]) {
        let line: Vec<_> = line
            .iter()
            .map(|&(p, r)| (self.p(p.x, p.y, p.z), r * self.size))
            .collect();
        if !k.fine {
            k.tube(&line, 5, self.stuff, self.tint);
            return;
        }
        // Round through every joint instead of broken at it.
        let mut soft = Vec::with_capacity(line.len() * 3);
        for i in 0..line.len() - 1 {
            let of = |j: usize| line[j.min(line.len() - 1)];
            let (a, b, c, d) = (of(i.saturating_sub(1)), of(i), of(i + 1), of(i + 2));
            for t in [0., 1. / 3., 2. / 3.] {
                let (u, w) = (t * t, t * t * t);
                let at = (b.0 * 2.
                    + (c.0 - a.0) * t
                    + (a.0 * 2. - b.0 * 5. + c.0 * 4. - d.0) * u
                    + (b.0 * 3. - a.0 - c.0 * 3. + d.0) * w)
                    * 0.5;
                soft.push((at, ease(b.1, c.1, t)));
            }
        }
        soft.push(line[line.len() - 1]);
        k.tube(&soft, 10, self.stuff, self.tint);
    }

    /// Somebody standing on one leg and resting the other, in a gown whose
    /// folds fall from the hip.
    pub fn person(&self, k: &mut Kit, pose: Pose) {
        let roll = |a: i32| kit::roll(self.seed, a, 17);
        let side = if roll(1) < 0.5 { 1. } else { -1. };
        let long = pose != Pose::Guard;
        let (n, rows) = (40, 26);
        let hem = if long { 0.02 } else { 0.62 };
        let folds = 9. + (roll(2) * 5.).floor();
        // From the hem to the neck: how wide, how deep, and how far to the
        // side it leans.
        let line = [
            (0.00, 0.205, 0.180),
            (0.30, 0.180, 0.160),
            (0.55, 0.180, 0.150),
            (0.66, 0.172, 0.128),
            (0.76, 0.140, 0.105),
            (0.90, 0.172, 0.125),
            (0.96, 0.196, 0.108),
            (0.985, 0.120, 0.085),
            (1.00, 0.036, 0.036),
        ];
        let at = |t: f32| {
            let i = line.iter().rposition(|l| l.0 <= t).unwrap_or(0);
            let (a, b) = (line[i], line[(i + 1).min(line.len() - 1)]);
            let f = if b.0 > a.0 {
                (t - a.0) / (b.0 - a.0)
            } else {
                0.
            };
            let f = f * f * (3. - 2. * f);
            (ease(a.1, b.1, f), ease(a.2, b.2, f))
        };
        let top = 1.50;
        let body = |a: f32, b: f32| {
            let y = hem + (top - hem) * b;
            let t = y / top;
            let (w, d) = at(t);
            let u = a * TAU;
            let (s, c) = u.sin_cos();
            let sway = 0.030 * side * (t * PI).sin();
            let knee = 0.040 * (-((y - 0.48) / 0.16).powi(2)).exp();
            let knee = knee * (c.max(0.) * (1. + s * side)).powi(2) * 0.5;
            // The deeper towards the hem, and a sweep of cloth over the hip.
            let down = (1. - t / 0.66).max(0.).powf(0.55);
            let fold = 0.020 * down * (u * folds + 1.4 * (u * 3. + t * 5.).sin()).sin();
            let drape = (y * 46. + 5. * s * side + 2. * (u * 2.).sin()).sin();
            let drape = 0.007 * drape * (-((t - 0.76) / 0.17).powi(2)).exp();
            let out = fold + drape + knee;
            self.p(s * (w + out) + sway, y, c * (d + out))
        };
        let shade = |a: f32, b: f32| {
            let u = a * TAU;
            let t = (hem + (top - hem) * b) / top;
            let down = (1. - t / 0.66).max(0.).powf(0.55);
            let fold = (u * folds + 1.4 * (u * 3. + t * 5.).sin()).sin();
            self.tint * (0.90 + 0.12 * fold * down)
        };
        let around = Vec2::new(1.2, 1.5) * self.size;
        k.sheet([n, rows], around, body, self.stuff, shade);
        if !long {
            for s in [-1., 1.] {
                let ahead = if s == side { 0.07 } else { -0.02 };
                self.limb(
                    k,
                    &[
                        (v(0.085 * s, 0.70, 0.), 0.082),
                        (v(0.090 * s, 0.47, 0.03 + ahead * 0.6), 0.056),
                        (v(0.092 * s, 0.32, ahead * 0.5), 0.058),
                        (v(0.095 * s, 0.06, ahead * 0.4), 0.036),
                    ],
                );
            }
        }
        for s in [-1., 1.] {
            let ahead = if s == side { 0.07 } else { 0. };
            self.limb(
                k,
                &[
                    (v(0.095 * s, 0.045, -0.05 + ahead), 0.040),
                    (v(0.100 * s, 0.040, 0.08 + ahead), 0.045),
                    (v(0.105 * s, 0.028, 0.19 + ahead), 0.026),
                ],
            );
        }
        let hip = 0.012 * side;
        self.limb(
            k,
            &[
                (v(hip, 1.42, -0.01), 0.074),
                (v(hip * 0.7, 1.485, -0.004), 0.057),
                (v(0., 1.55, 0.006), 0.049),
                (v(0., 1.64, 0.012), 0.052),
            ],
        );
        self.head(k, v(0., 1.70, 0.02), side * 0.35, long);
        // What the hands do. The arm at rest, and the one that shows.
        let arm = |k: &mut Kit, s: f32, elbow: Vec3, hand: Vec3| {
            // Out of the breast, and on into a hand with its thumb.
            let on = (hand - elbow).normalize_or(Vec3::NEG_Y);
            self.limb(
                k,
                &[
                    (v(0.095 * s, 1.405, 0.), 0.055),
                    (v(0.160 * s, 1.400, 0.), 0.063),
                    (v(0.205 * s, 1.33, 0.), 0.055),
                    (elbow, 0.043),
                    (elbow.lerp(hand, 0.35), 0.043),
                    (hand, 0.027),
                    (hand + on * 0.045, 0.036),
                    (hand + on * 0.085, 0.032),
                    (hand + on * 0.120, 0.014),
                ],
            );
            let aside = on.cross(Vec3::X * s).normalize_or(Vec3::Y);
            self.limb(
                k,
                &[
                    (hand + on * 0.015, 0.016),
                    (hand + on * 0.045 + aside * 0.040, 0.014),
                    (hand + on * 0.080 + aside * 0.048, 0.010),
                ],
            );
        };
        let s = side;
        let hang = (v(0.255 * -s, 1.13, -0.03), v(0.235 * -s, 0.90, 0.07));
        let bronze = v(0.62, 0.66, 0.52);
        match pose {
            Pose::Speaker => {
                arm(k, -s, v(0.24 * -s, 1.16, 0.04), v(0.06 * -s, 1.13, 0.19));
                arm(k, s, v(0.33 * s, 1.27, 0.14), v(0.40 * s, 1.45, 0.34));
                // A scroll in the hand at rest.
                let c = self.p(0.03 * -s, 1.13, 0.215);
                let u = v(0.05, 0.10, 0.) * self.size;
                k.rod(
                    c - u,
                    c + u,
                    [0.022 * self.size; 2],
                    8,
                    self.stuff,
                    self.tint,
                );
            }
            Pose::Guard => {
                arm(k, s, v(0.33 * s, 1.22, 0.05), v(0.36 * s, 1.33, 0.26));
                arm(k, -s, v(0.27 * -s, 1.14, 0.02), v(0.24 * -s, 1.05, 0.22));
                let x = 0.37 * s;
                k.rod(
                    self.p(x, 0.02, 0.28),
                    self.p(x, 2.12, 0.28),
                    [0.016 * self.size, 0.013 * self.size],
                    7,
                    Metal,
                    bronze,
                );
                k.turned(
                    self.p(x, 2.10, 0.28),
                    &[
                        (0.012 * self.size, 0.),
                        (0.040 * self.size, 0.06 * self.size),
                        (0.002, 0.24 * self.size),
                    ],
                    6,
                    0.,
                    Metal,
                    bronze,
                );
                // A round shield, seen from outside.
                let c = v(0.30 * -s, 1.00, 0.27);
                let face = v(0.42 * -s, 0.05, 1.).normalize();
                let a = Vec3::Y.cross(face).normalize();
                let b = face.cross(a);
                k.sheet(
                    [22, 6],
                    Vec2::new(1.6, 0.4) * self.size,
                    |u, r| {
                        let (q, w) = (u * TAU).sin_cos();
                        let rim = if r > 0.85 { 0.018 } else { 0. };
                        let bulge = 0.085 * (1. - r * r) + rim;
                        let p = c + (a * q + b * w) * 0.33 * r + face * bulge;
                        self.p(p.x, p.y, p.z)
                    },
                    self.stuff,
                    |_, r| self.tint * if (0.70..0.80).contains(&r) { 0.8 } else { 1. },
                );
                self.crest(k);
            }
            Pose::Bearer => {
                arm(k, -s, hang.0, hang.1);
                arm(k, s, v(0.34 * s, 1.18, 0.02), v(0.31 * s, 1.00, 0.20));
                let line = [
                    (0.030, 0.),
                    (0.095, 0.07),
                    (0.120, 0.17),
                    (0.085, 0.27),
                    (0.040, 0.32),
                    (0.062, 0.37),
                    (0.030, 0.36),
                ];
                let line = line.map(|(r, y)| (r * self.size, y * self.size));
                let at = self.p(0.27 * s, 0.86, 0.10);
                k.turned(at, &line, 14, 0., self.stuff, self.tint);
            }
            Pose::Prayer => {
                for s in [-1., 1.] {
                    arm(k, s, v(0.235 * s, 1.14, 0.07), v(0.022 * s, 1.24, 0.21));
                }
            }
            Pose::Ruler => {
                arm(k, s, v(0.30 * s, 1.17, 0.06), v(0.31 * s, 1.14, 0.29));
                arm(k, -s, v(0.26 * -s, 1.15, 0.05), v(0.17 * -s, 1.10, 0.27));
                let x = 0.31 * s;
                k.rod(
                    self.p(x, 0.03, 0.33),
                    self.p(x, 1.62, 0.33),
                    [0.017 * self.size; 2],
                    7,
                    Metal,
                    v(1.10, 0.80, 0.38),
                );
                for (at, r) in [(v(x, 1.65, 0.33), 0.042), (v(0.16 * -s, 1.17, 0.31), 0.048)] {
                    let at = self.p(at.x, at.y, at.z);
                    let r = Vec3::splat(r * self.size);
                    k.stone(at, r, 3, Metal, v(1.10, 0.80, 0.38));
                }
            }
        }
    }

    /// A head with a brow, a nose and hair in locks. `turn` is where it
    /// looks.
    pub fn head(&self, k: &mut Kit, at: Vec3, turn: f32, bearded: bool) {
        let roll = |a: i32| kit::roll(self.seed, a, 19);
        let beard = bearded && roll(1) < 0.55;
        let (ts, tc) = turn.sin_cos();
        let shape = |a: f32, b: f32| {
            let (u, h) = (a * TAU, (b - 0.5) * PI);
            let (s, c) = u.sin_cos();
            let (up, round) = h.sin_cos();
            let front = c.max(0.) * round;
            let mid = (-(s * round / 0.20).powi(2)).exp() * front;
            // The brow, the nose under it, the hollow of the eyes, the chin.
            let bump = |y: f32, w: f32| (-((up - y) / w).powi(2)).exp();
            let nose = 0.026 * mid * bump(-0.12, 0.17);
            let brow = 0.007 * front * bump(0.20, 0.09);
            let eyes = 0.010 * front * bump(0.06, 0.09) * (s * round * 7.).abs().min(1.);
            let lips = 0.007 * mid * bump(-0.46, 0.06);
            let chin = if beard { 0.030 } else { 0.012 };
            let chin = chin * front * bump(-0.72, 0.20);
            let lock = (u * 13. + 3. * (up * 9.).sin()).sin() * (up * 17. + 2. * s).sin();
            let hair = (up + 0.42 - 0.75 * c * round).clamp(0., 1.);
            let hair = hair * (0.016 + 0.006 * lock);
            let out = nose + brow - eyes + lips + chin + hair;
            let p = v(
                s * round * (0.082 + out),
                up * (0.122 + hair * 0.7),
                c * round * (0.100 + out),
            );
            let p = v(p.x * tc + p.z * ts, p.y, p.z * tc - p.x * ts);
            self.p(at.x + p.x, at.y + p.y, at.z + p.z)
        };
        let shade = |a: f32, b: f32| {
            let (u, h) = (a * TAU, (b - 0.5) * PI);
            let (up, round) = h.sin_cos();
            let eye = (-((up - 0.05) / 0.07).powi(2)).exp() * u.cos().max(0.) * round;
            let lock = (u * 13. + 3. * (up * 9.).sin()).sin();
            let hair = f32::from(up + 0.42 - 0.75 * u.cos() * round > 0.25);
            self.tint * (1. - 0.22 * eye - 0.10 * hair * (1. - lock).min(1.))
        };
        let size = Vec2::new(0.6, 0.4) * self.size;
        k.sheet([28, 22], size, shape, self.stuff, shade);
    }

    /// A helmet with a comb of horsehair.
    fn crest(&self, k: &mut Kit) {
        let c = v(0., 1.74, 0.01);
        k.sheet(
            [16, 3],
            Vec2::new(0.5, 0.1) * self.size,
            |a, b| {
                let u = (a - 0.12) * PI * 1.15;
                let r = 0.125 + 0.085 * b;
                self.p(c.x + 0.012, c.y + r * u.sin(), c.z + r * u.cos())
            },
            self.stuff,
            |a, _| self.tint * (0.85 + 0.15 * (a * 60.).sin()),
        );
        k.sheet(
            [16, 3],
            Vec2::new(0.5, 0.1) * self.size,
            |a, b| {
                let u = (0.88 - a) * PI * 1.15;
                let r = 0.125 + 0.085 * b;
                self.p(c.x - 0.012, c.y + r * u.sin(), c.z + r * u.cos())
            },
            self.stuff,
            |a, _| self.tint * (0.85 + 0.15 * (a * 60.).sin()),
        );
    }

    /// A horse at a walk, one foreleg lifted.
    pub fn horse(&self, k: &mut Kit) {
        self.limb(
            k,
            &[
                (v(0., 1.16, -0.86), 0.10),
                (v(0., 1.20, -0.72), 0.24),
                (v(0., 1.14, -0.30), 0.285),
                (v(0., 1.12, 0.10), 0.290),
                (v(0., 1.20, 0.46), 0.265),
                (v(0., 1.36, 0.70), 0.185),
                (v(0., 1.66, 0.88), 0.125),
                (v(0., 1.86, 0.96), 0.100),
            ],
        );
        self.limb(
            k,
            &[
                (v(0., 1.92, 0.93), 0.095),
                (v(0., 1.86, 1.08), 0.105),
                (v(0., 1.70, 1.26), 0.066),
                (v(0., 1.60, 1.37), 0.052),
            ],
        );
        for s in [-1., 1.] {
            self.limb(
                k,
                &[
                    (v(0.045 * s, 1.96, 0.95), 0.028),
                    (v(0.055 * s, 2.07, 0.96), 0.006),
                ],
            );
            let lift = if s > 0. { 1. } else { 0. };
            self.limb(
                k,
                &[
                    (v(0.13 * s, 1.08, 0.50), 0.125),
                    (v(0.14 * s, 0.74, 0.54 + 0.16 * lift), 0.066),
                    (v(0.14 * s, 0.38 + 0.20 * lift, 0.54 + 0.02 * lift), 0.040),
                    (v(0.14 * s, 0.12 + 0.22 * lift, 0.54 - 0.06 * lift), 0.042),
                    (v(0.14 * s, 0.01 + 0.24 * lift, 0.58 - 0.06 * lift), 0.064),
                ],
            );
            let back = -0.10 * s;
            self.limb(
                k,
                &[
                    (v(0.13 * s, 1.10, -0.66), 0.175),
                    (v(0.14 * s, 0.80, -0.62 + back), 0.090),
                    (v(0.14 * s, 0.52, -0.84 + back), 0.052),
                    (v(0.14 * s, 0.14, -0.78 + back), 0.042),
                    (v(0.14 * s, 0.01, -0.73 + back), 0.064),
                ],
            );
        }
        // The mane lies to one side, the tail falls in a curve.
        for i in 0..9 {
            let t = i as f32 / 8.;
            let at = v(0., 1.55, 0.66).lerp(v(0., 1.98, 0.92), t);
            self.limb(
                k,
                &[
                    (at + v(0., 0.02, 0.), 0.035),
                    (at + v(0.09, -0.05, -0.02), 0.030),
                    (at + v(0.12, -0.20, 0.01), 0.008),
                ],
            );
        }
        self.limb(
            k,
            &[
                (v(0., 1.28, -0.90), 0.045),
                (v(0., 1.24, -1.04), 0.062),
                (v(0.02, 0.92, -1.12), 0.075),
                (v(0.03, 0.55, -1.08), 0.020),
            ],
        );
    }

    /// Whoever rides it.
    pub fn rider(&self, k: &mut Kit) {
        let up = 0.98;
        self.limb(
            k,
            &[
                (v(0., 0.42 + up, -0.05), 0.150),
                (v(0., 0.62 + up, -0.05), 0.125),
                (v(0., 0.86 + up, -0.03), 0.165),
                (v(0., 0.99 + up, -0.03), 0.150),
                (v(0., 1.05 + up, -0.02), 0.060),
                (v(0., 1.14 + up, 0.), 0.052),
            ],
        );
        self.head(k, v(0., 1.27 + up, 0.03), 0.25, true);
        for s in [-1., 1.] {
            self.limb(
                k,
                &[
                    (v(0.10 * s, 0.46 + up, 0.), 0.105),
                    (v(0.29 * s, 0.32 + up, 0.24), 0.078),
                    (v(0.33 * s, 0.02 + up, 0.16), 0.058),
                    (v(0.33 * s, -0.20 + up, 0.12), 0.040),
                    (v(0.34 * s, -0.25 + up, 0.27), 0.030),
                ],
            );
        }
        self.limb(
            k,
            &[
                (v(0.16, 0.96 + up, -0.02), 0.062),
                (v(0.34, 0.92 + up, 0.16), 0.045),
                (v(0.40, 1.08 + up, 0.42), 0.030),
            ],
        );
        self.limb(
            k,
            &[
                (v(-0.16, 0.96 + up, -0.02), 0.062),
                (v(-0.25, 0.72 + up, 0.06), 0.045),
                (v(-0.08, 0.60 + up, 0.30), 0.030),
            ],
        );
        // A cloak over the back of the horse.
        k.sheet(
            [14, 10],
            Vec2::new(0.8, 1.0) * self.size,
            |a, b| {
                let u = (a - 0.5) * 2.;
                let wide = 0.17 + 0.24 * b;
                let fold = 0.025 * b * (u * 11.).sin();
                self.p(
                    u * wide,
                    1.02 + up - 0.72 * b.powf(1.2) - 0.10 * u * u * b,
                    -0.13 - 0.52 * b.powf(0.8) + 0.12 * u * u + fold,
                )
            },
            self.stuff,
            |a, b| self.tint * (0.92 + 0.10 * b * ((a - 0.5) * 22.).sin()),
        );
    }
}

/// Steps and a block under a statue. Gives the height of its top.
fn plinth(k: &mut Kit, half: [f32; 2], high: f32, tint: Vec3) -> f32 {
    let [a, b] = half;
    let slab = |k: &mut Kit, g: f32, y0: f32, y1: f32, s: Surface| {
        k.block(v(-a - g, y0, -b - g), v(a + g, y1, b + g), s, tint);
    };
    slab(k, 0.16, -0.3, 0.16, Marble);
    slab(k, 0.08, 0.16, 0.26, Marble);
    slab(k, 0., 0.26, high - 0.12, Ashlar);
    slab(k, 0.05, high - 0.12, high - 0.05, Marble);
    slab(k, 0.09, high - 0.05, high, Marble);
    // A plate with a name on it.
    k.block(
        v(-a * 0.62, high * 0.46, b),
        v(a * 0.62, high * 0.72, b + 0.018),
        Metal,
        v(0.86, 0.66, 0.36),
    );
    high
}

fn stone_of(seed: u64) -> (Surface, Vec3) {
    // White, a warm stone, or bronze gone green.
    let r = kit::roll(seed, 3, 21);
    if r < 0.55 {
        (Marble, v(1.02, 0.98, 0.92))
    } else if r < 0.80 {
        (Marble, v(0.94, 0.86, 0.74))
    } else {
        (Marble, v(0.30, 0.42, 0.34))
    }
}

pub(super) fn statue(k: &mut Kit, seed: u64) {
    let (stuff, tint) = stone_of(seed);
    let top = plinth(k, [0.42, 0.42], 1.05, v(1., 0.97, 0.91));
    let s = Sculptor {
        foot: Vec3::Y * top,
        size: 1.12,
        stuff,
        tint,
        seed,
    };
    s.person(k, Pose::of(seed));
}

pub(super) fn rider(k: &mut Kit, seed: u64) {
    let top = plinth(k, [0.52, 1.18], 1.35, v(1., 0.97, 0.91));
    let s = Sculptor {
        foot: Vec3::Y * top,
        size: 1.05,
        // Bronze gone green; the grain of hammered metal would be too coarse.
        stuff: Marble,
        tint: v(0.30, 0.42, 0.34),
        seed,
    };
    s.horse(k);
    s.rider(k);
}

pub(super) fn bust(k: &mut Kit, seed: u64) {
    let white = v(1.02, 0.98, 0.92);
    let line = [
        (0.24, -0.2),
        (0.24, 0.10),
        (0.17, 0.16),
        (0.15, 0.98),
        (0.21, 1.06),
        (0.21, 1.12),
        (0.02, 1.12),
    ];
    k.turned(Vec3::ZERO, &line, 16, 0.02, Marble, white);
    let s = Sculptor {
        foot: v(0., -0.27, 0.),
        size: 1.12,
        stuff: Marble,
        tint: white,
        seed,
    };
    s.limb(
        k,
        &[
            (v(0., 1.24, 0.), 0.060),
            (v(0., 1.30, 0.), 0.110),
            (v(0., 1.40, -0.01), 0.165),
            (v(0., 1.47, 0.), 0.120),
            (v(0., 1.51, 0.), 0.055),
            (v(0., 1.60, 0.01), 0.050),
        ],
    );
    s.head(
        k,
        v(0., 1.72, 0.03),
        0.3 * (kit::roll(seed, 5, 5) - 0.5),
        true,
    );
}

pub(super) fn obelisk(k: &mut Kit, seed: u64) {
    let rose = v(1.02, 0.84, 0.74);
    let top = plinth(k, [0.44, 0.44], 0.80, v(1., 0.97, 0.91));
    let h = 4.6 + 1.6 * kit::roll(seed, 1, 31);
    let (a, b) = (0.33, 0.22);
    let at = |w: f32, y: f32| {
        [(-1., 1.), (1., 1.), (1., -1.), (-1., -1.)].map(|(x, z)| v(x * w, top + y, z * w))
    };
    let (low, high) = (at(a, 0.), at(b, h));
    let tip = v(0., top + h + 0.42, 0.);
    for i in 0..4 {
        let j = (i + 1) % 4;
        let uv = [
            Vec2::ZERO,
            Vec2::new(0.6, 0.),
            Vec2::new(0.5, h),
            Vec2::new(0.1, h),
        ];
        k.quad([low[i], low[j], high[j], high[i]], uv, Marble, rose);
        let gold = v(1.14, 0.86, 0.42);
        k.quad([high[i], high[j], tip, tip], uv, Metal, gold);
        // Rows of signs, cut into it.
        let out = (low[i] + low[j]).with_y(0.).normalize();
        let side = Vec3::Y.cross(out);
        for r in 0..11 {
            let y = 0.4 + r as f32 * (h - 0.8) / 11.;
            let w = ease(a, b, y / h);
            let c = out * (w + 0.004) + Vec3::Y * (top + y);
            let x = (kit::roll(seed, r * 4 + i as i32, 33) - 0.5) * w * 0.7;
            let (p, q) = (
                0.03 + 0.05 * kit::roll(seed, r, 34),
                0.03 + 0.09 * kit::roll(seed, r, 35),
            );
            k.beam(
                c + side * (x - p),
                c + side * (x + p),
                0.012,
                q,
                Vec3::Y,
                Marble,
                rose * 0.62,
            );
        }
    }
}

/// A cross on three round steps, as it stands on a market.
pub(super) fn cross(k: &mut Kit, seed: u64) {
    let grey = Vec3::splat(0.94 + 0.08 * kit::roll(seed, 1, 41));
    let steps = [
        (1.10, -0.3),
        (1.10, 0.18),
        (0.80, 0.18),
        (0.80, 0.36),
        (0.52, 0.36),
        (0.52, 0.54),
        (0.02, 0.54),
    ];
    k.turned(Vec3::ZERO, &steps, 8, 0., Ashlar, grey);
    let shaft = [
        (0.22, 0.54),
        (0.22, 0.86),
        (0.13, 0.98),
        (0.10, 2.70),
        (0.17, 2.82),
        (0.17, 2.92),
        (0.02, 2.92),
    ];
    k.turned(Vec3::ZERO, &shaft, 8, 0., Ashlar, grey);
    let c = v(0., 3.42, 0.);
    for (a, b) in [
        (v(0., 2.90, 0.), v(0., 3.92, 0.)),
        (v(-0.40, 3.42, 0.), v(0.40, 3.42, 0.)),
    ] {
        k.beam(a, b, 0.15, 0.13, Vec3::Z, Ashlar, grey);
    }
    // The ring that holds its arms.
    let ring: Vec<_> = (0..=20)
        .map(|i| {
            let a = i as f32 / 20. * TAU;
            (c + v(a.sin(), a.cos(), 0.) * 0.27, 0.042)
        })
        .collect();
    k.tube(&ring, 6, Ashlar, grey);
}

/// A post with a little house on it and somebody holy in that.
pub(super) fn shrine(k: &mut Kit, seed: u64, classic: bool) {
    let (s, tint) = if classic {
        (Marble, v(1., 0.97, 0.91))
    } else {
        (Ashlar, Vec3::splat(0.95))
    };
    k.block(v(-0.42, -0.3, -0.32), v(0.42, 0.95, 0.32), s, tint);
    k.block(v(-0.48, 0.95, -0.38), v(0.48, 1.05, 0.38), s, tint);
    k.block(
        v(-0.42, 1.05, -0.32),
        v(0.42, 1.95, -0.24),
        Plaster,
        tint * 0.8,
    );
    for x in [-0.36, 0.36] {
        let line = [(0.055, 0.), (0.045, 0.10), (0.042, 0.82), (0.065, 0.90)];
        k.turned(v(x, 1.05, 0.25), &line, 10, 0.01, s, tint);
        k.block(
            v(x - 0.05, 1.05, -0.25),
            v(x + 0.05, 1.95, -0.10),
            s,
            tint * 0.95,
        );
    }
    let roof = if classic { Clay } else { Timber };
    let red = if classic {
        v(1., 0.86, 0.76)
    } else {
        Vec3::splat(0.55)
    };
    for x in [-1., 1.] {
        k.beam(
            v(x * 0.28, 2.10, -0.40),
            v(x * 0.28, 2.10, 0.42),
            0.66,
            0.05,
            v(x * 0.55, 1., 0.).normalize(),
            roof,
            red,
        );
    }
    let it = Sculptor {
        foot: v(0., 1.05, 0.),
        size: 0.46,
        stuff: Marble,
        tint: v(1.02, 0.98, 0.92),
        seed,
    };
    let pose = if classic {
        Pose::of(seed)
    } else {
        Pose::Prayer
    };
    it.person(k, pose);
    // Two lights before it.
    for x in [-0.27, 0.27] {
        k.rod(
            v(x, 1.05, 0.22),
            v(x, 1.15, 0.22),
            [0.016; 2],
            6,
            Plaster,
            v(1.1, 1.0, 0.8),
        );
        k.glow = 0.8;
        k.stone(
            v(x, 1.175, 0.22),
            v(0.008, 0.02, 0.008),
            1,
            Plaster,
            v(1.4, 1., 0.5),
        );
        k.glow = 0.;
    }
}

/// A trunk with a face over the other, each cut by another hand.
pub(super) fn totem(k: &mut Kit, seed: u64) {
    let roll = |a: i32, b: i32| kit::roll(seed, a, b);
    let h = 2.1 + 0.8 * roll(1, 51);
    let faces = 3;
    let shape = |a: f32, b: f32| {
        let u = a * TAU;
        let (s, c) = u.sin_cos();
        let y = b * h;
        let i = ((b * faces as f32) as i32).min(faces - 1);
        let t = b * faces as f32 - i as f32;
        let front = c.max(0.).powi(2);
        let bump = |x: f32, y: f32, w: f32| {
            (-((s.abs() - x) / w).powi(2) - ((t - y) / (w * 0.7)).powi(2)).exp() * front
        };
        let eyes = bump(0.42, 0.66, 0.20);
        let brow = bump(0.40, 0.80, 0.26);
        let beak = (-(s / 0.24).powi(2) - ((t - 0.48) / 0.15).powi(2)).exp() * front;
        let mouth = (-(s / 0.50).powi(2) - ((t - 0.24) / 0.07).powi(2)).exp() * front;
        let groove = (-((t - 0.02) / 0.05).powi(2)).exp();
        let long = 0.05 + 0.09 * roll(i, 52);
        let r = 0.19 - 0.03 * b + 0.035 * brow - 0.030 * eyes + long * beak
            - 0.045 * mouth
            - 0.030 * groove;
        v(s * r, y - 0.05, c * r)
    };
    let paint = |a: f32, b: f32| {
        let s = (a * TAU).sin();
        let front = (a * TAU).cos().max(0.);
        let i = ((b * faces as f32) as i32).min(faces - 1);
        let t = b * faces as f32 - i as f32;
        let ochre = [v(1.0, 0.50, 0.34), v(0.40, 0.38, 0.38), v(1.1, 0.98, 0.78)];
        let c = ochre[(roll(i, 53) * 3.) as usize % 3];
        let eye = (s.abs() - 0.42).abs() < 0.16 && (t - 0.66).abs() < 0.10;
        let mouth = s.abs() < 0.45 && (t - 0.24).abs() < 0.06;
        let base = v(0.72, 0.56, 0.42) * (0.9 + 0.1 * (b * 90. + a * 12.).sin());
        if front > 0.2 && (eye || mouth) {
            v(0.16, 0.12, 0.10)
        } else if front > 0.2 && (0.72..0.90).contains(&t) || t < 0.07 {
            base.lerp(c, 0.75)
        } else {
            base
        }
    };
    k.sheet([36, 48], Vec2::new(1.2, h), shape, Timber, paint);
    k.turned(
        v(0., h - 0.05, 0.),
        &[(0.16, -0.02), (0.10, 0.05), (0.01, 0.07)],
        12,
        0.,
        Timber,
        v(0.72, 0.56, 0.42),
    );
    for x in [-1., 1.] {
        let line = [
            (v(0.10 * x, h - 0.10, 0.), 0.045),
            (v(0.30 * x, h + 0.02, 0.), 0.036),
            (v(0.40 * x, h + 0.26, 0.03), 0.010),
        ];
        k.tube(&line, 6, Marble, v(1.1, 1.02, 0.86));
    }
    for i in 0..5 {
        let a = i as f32 * TAU / 5. + roll(i, 54);
        k.stone(
            v(a.sin() * 0.27, 0.02, a.cos() * 0.27),
            v(0.12, 0.10, 0.11),
            seed + i as u64,
            Stone,
            Vec3::splat(0.85),
        );
    }
}

pub(super) fn altar(k: &mut Kit, _: u64) {
    let white = v(1., 0.96, 0.89);
    k.block(v(-1.05, -0.3, -0.75), v(1.05, 0.16, 0.75), Marble, white);
    k.block(v(-0.80, 0.16, -0.50), v(0.80, 0.92, 0.50), Ashlar, white);
    k.block(v(-0.90, 0.92, -0.60), v(0.90, 1.04, 0.60), Marble, white);
    for x in [-0.86, 0.86] {
        let c = v(x, 1.10, 0.);
        k.rod(
            c - Vec3::Z * 0.58,
            c + Vec3::Z * 0.58,
            [0.085; 2],
            10,
            Marble,
            white,
        );
    }
    // A garland between two heads of bulls would be long to cut: three
    // swags do.
    for i in 0..3 {
        let x = -0.52 + 0.52 * i as f32;
        let line: Vec<_> = (0..=6)
            .map(|j| {
                let t = j as f32 / 6. - 0.5;
                (
                    v(x + t * 0.46, 0.58 + 0.72 * t * t, 0.515),
                    0.036 - 0.05 * t * t,
                )
            })
            .collect();
        k.tube(&line, 6, Marble, white * 0.92);
    }
    k.stone(
        v(0., 1.05, 0.),
        v(0.42, 0.05, 0.28),
        2,
        Earth,
        Vec3::splat(0.2),
    );
}

pub(super) fn bench(k: &mut Kit, seed: u64, classic: bool) {
    let (s, tint) = if classic {
        (Marble, v(1., 0.97, 0.91))
    } else {
        (Timber, Vec3::splat(0.62 + 0.2 * kit::roll(seed, 1, 61)))
    };
    for x in [-0.62, 0.62] {
        k.block(
            v(x - 0.09, -0.2, -0.17),
            v(x + 0.09, 0.40, 0.17),
            s,
            tint * 0.95,
        );
    }
    k.block(v(-0.88, 0.40, -0.22), v(0.88, 0.48, 0.22), s, tint);
}

pub(super) fn sundial(k: &mut Kit, _: u64) {
    let white = v(1., 0.96, 0.89);
    let line = [
        (0.36, -0.2),
        (0.36, 0.12),
        (0.18, 0.22),
        (0.13, 0.80),
        (0.24, 0.92),
        (0.36, 0.96),
        (0.36, 1.02),
        (0.02, 1.02),
    ];
    k.turned(Vec3::ZERO, &line, 18, 0., Marble, white);
    for i in 0..9 {
        let a = (i as f32 / 8. - 0.5) * PI;
        let d = v(a.sin(), 0., a.cos());
        let y = Vec3::Y * 1.022;
        k.beam(
            d * 0.20 + y,
            d * 0.32 + y,
            0.012,
            0.006,
            Vec3::Y,
            Metal,
            Vec3::splat(0.4),
        );
    }
    k.tube(
        &[(v(0., 1.02, -0.16), 0.014), (v(0., 1.26, 0.10), 0.006)],
        5,
        Metal,
        v(1., 0.76, 0.40),
    );
}

/// Boxes with slats, baskets of fruit and full sacks.
pub(super) fn crates(k: &mut Kit, seed: u64) {
    let roll = |a: i32, b: i32| kit::roll(seed, a, b);
    for (i, (x, y, z)) in [(-0.50, 0., 0.05), (0.12, 0., -0.08), (-0.28, 0.46, 0.)]
        .into_iter()
        .enumerate()
    {
        crate_box(k, v(x, y, z), 0.23, 0.62 + 0.3 * roll(i as i32, 71));
    }
    sack(k, v(0.62, 0., 0.10), 1., seed);
    sack(k, v(0.50, 0., -0.30), 0.85, seed + 1);
}

/// A box of slats with `half` to each side.
pub(super) fn crate_box(k: &mut Kit, foot: Vec3, half: f32, tone: f32) {
    let wood = v(0.86, 0.70, 0.52) * tone;
    let (h, t) = (half * 1.9, 0.022);
    for i in 0..4 {
        let y = h * (0.125 + 0.25 * i as f32);
        let tint = wood * (0.9 + 0.05 * i as f32);
        for s in [-1., 1.] {
            let (a, b) = (v(-half, y, s * half), v(half, y, s * half));
            k.beam(foot + a, foot + b, t, h * 0.225, Vec3::Y, Timber, tint);
            let (a, b) = (v(s * half, y, -half), v(s * half, y, half));
            k.beam(foot + a, foot + b, t, h * 0.225, Vec3::Y, Timber, tint);
        }
    }
    for (x, z) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
        let c = foot + v(x, 0., z) * (half * 0.95);
        k.beam(
            c,
            c + Vec3::Y * h,
            0.045,
            0.045,
            Vec3::X,
            Timber,
            wood * 0.85,
        );
    }
    let top = foot + Vec3::Y * (h - 0.03);
    k.beam(
        top - Vec3::X * half,
        top + Vec3::X * half,
        half * 1.96,
        0.02,
        Vec3::Y,
        Timber,
        wood * 0.95,
    );
}

/// A full sack, tied at its mouth.
pub(super) fn sack(k: &mut Kit, foot: Vec3, size: f32, seed: u64) {
    let line = [
        (0.10, 0.),
        (0.20, 0.03),
        (0.235, 0.16),
        (0.21, 0.36),
        (0.13, 0.50),
        (0.045, 0.56),
        (0.055, 0.60),
        (0.10, 0.66),
        (0.02, 0.63),
    ];
    let line = line.map(|(r, y)| (r * size, y * size));
    let tone = 0.85 + 0.25 * kit::roll(seed, 4, 81);
    k.turned(foot, &line, 12, 0.012, Cloth, v(0.92, 0.80, 0.60) * tone);
}
