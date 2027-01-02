//! What people live with: beds, tables, fires, lamps, jars and tools, in the
//! manner of each age, and the things that stand outside.
use super::{
    frame::Make,
    kit::{Kit, ease},
    mesh::{Site, hue, order},
    surface::Surface::{self, *},
};
use bevy::prelude::*;
use chronicles_build::{Facing, Fixture, FixtureKind};
use std::f32::consts::{PI, TAU};

/// The taste of an age in household things.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Taste {
    Rough,
    Turned,
    Joined,
}

struct Room<'a, 'b> {
    k: &'a mut Kit,
    taste: Taste,
    wood: Vec3,
    cloth: Vec3,
    seed: i32,
    site: &'a Site<'b>,
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const LAMP: Vec3 = Vec3::new(-0.27, 0., -0.27);
const GLOW: Vec3 = Vec3::new(1.9, 0.62, 0.16);

pub(super) fn furnish(k: &mut Kit, site: &Site) {
    // Nobody sees the furniture from across the village.
    if !k.fine {
        return;
    }
    let f = &site.f;
    let taste = match f.make {
        Make::Hut | Make::Daub => Taste::Rough,
        Make::Classic => Taste::Turned,
        _ => Taste::Joined,
    };
    let things: Vec<&Fixture> = site
        .bp
        .fixtures
        .iter()
        .filter(|x| !x.kind.is_exterior())
        .collect();
    let n = things.len();
    for (i, x) in things.into_iter().enumerate() {
        k.due(order(0.89, 0.985, i, n));
        k.sky = 0.55;
        let at = v(
            f32::from(x.cell.0) + 0.5,
            f.floor,
            f32::from(x.cell.1) + 0.5,
        );
        // A lamp stands in the corner, out of the way.
        let aside = if x.kind == FixtureKind::Lamp {
            LAMP
        } else {
            Vec3::ZERO
        };
        // Project the anchor and facing together. Rigid furniture must
        // not fold at a bend in the street.
        let mut at = at + aside;
        let mut yaw = x.facing.yaw();
        if site.bp.frontage.is_some() {
            let p = super::shape(site.bp, at.xz());
            let (sin, cos) = yaw.sin_cos();
            let axis = super::shape(site.bp, at.xz() + Vec2::new(sin, cos) * 0.5) - p;
            at = Vec3::new(p.x, at.y, p.y);
            yaw = axis.x.atan2(axis.y);
        }
        k.stand(at, yaw);
        let mut r = Room {
            k,
            taste,
            wood: hue(f.style.furniture_wood, 0.4)
                * if taste == Taste::Joined { 0.66 } else { 0.9 },
            cloth: hue(f.style.fabric_color, 0.9) * 0.62,
            seed: i32::from(x.cell.0) * 17 + i32::from(x.cell.1) * 5,
            site,
        };
        match x.kind {
            FixtureKind::Bed => r.bed(site.bp.bed_length(x) as f32 / 10.),
            FixtureKind::Table => r.table(),
            FixtureKind::Chair => r.chair(0.),
            FixtureKind::Hearth => r.hearth(),
            FixtureKind::Desk => r.desk(),
            FixtureKind::Shelf => r.shelf(),
            FixtureKind::Rug => r.rug(),
            FixtureKind::Lamp => r.lamp(),
            FixtureKind::Chest => r.chest(),
            _ => {}
        }
        k.home();
        k.glow = 0.;
    }
    k.sky = 1.;
}

/// Where the fire and the lamps of a house are, above its floor.
pub(super) fn lights(bp: &chronicles_build::Blueprint) -> Vec<(Vec3, bool)> {
    let mut out: Vec<_> = std::iter::once(&bp.fixtures)
        .chain(bp.upper.iter().map(|floor| &floor.fixtures))
        .enumerate()
        .flat_map(|(i, fixtures)| fixtures.iter().map(move |item| (i, item)))
        .filter_map(|(i, x)| {
            let fire = x.kind == FixtureKind::Hearth;
            let at = v(
                f32::from(x.cell.0) + 0.5,
                if fire { 0.62 } else { 1.35 },
                f32::from(x.cell.1) + 0.5,
            );
            let at = at + Vec3::Y * (bp.rise() * i as f32) + if fire { Vec3::ZERO } else { LAMP };
            (fire || x.kind == FixtureKind::Lamp).then_some((at, fire))
        })
        .collect();
    out.extend(super::sacred::lights(bp));
    out.sort_by_key(|l| !l.1);
    out
}

impl Room<'_, '_> {
    fn r(&self, n: i32) -> f32 {
        self.site.roll(self.seed, 900 + n)
    }

    fn board(&mut self, a: Vec3, b: Vec3, w: f32, h: f32, tone: f32) {
        self.k.beam(a, b, w, h, Vec3::Y, Timber, self.wood * tone);
    }

    /// A leg: turned, squared, or simply a branch.
    fn leg(&mut self, at: Vec3, h: f32, r: f32) {
        match self.taste {
            Taste::Rough => {
                let lean = v(at.x, 0., at.z).normalize_or_zero() * 0.05;
                self.k.rod(
                    at + lean,
                    at + Vec3::Y * h,
                    [r, r * 0.9],
                    6,
                    Pole,
                    self.wood,
                );
            }
            Taste::Turned => {
                let line = [
                    (r * 0.7, 0.),
                    (r * 1.1, h * 0.05),
                    (r * 0.6, h * 0.12),
                    (r * 1.2, h * 0.38),
                    (r * 0.55, h * 0.48),
                    (r * 1.25, h * 0.60),
                    (r * 0.6, h * 0.72),
                    (r * 1.1, h * 0.86),
                    (r * 1.1, h),
                ];
                self.k.turned(at, &line, 10, 0., Timber, self.wood);
            }
            Taste::Joined => {
                self.k.beam(
                    at,
                    at + Vec3::Y * h,
                    r * 2.,
                    r * 2.,
                    Vec3::X,
                    Timber,
                    self.wood,
                );
            }
        }
    }

    fn pot(&mut self, at: Vec3, h: f32, tint: Vec3) {
        let line = [
            (h * 0.22, 0.),
            (h * 0.36, h * 0.16),
            (h * 0.43, h * 0.44),
            (h * 0.34, h * 0.70),
            (h * 0.17, h * 0.84),
            (h * 0.17, h * 0.92),
            (h * 0.23, h),
            (h * 0.18, h * 0.985),
            (h * 0.13, h * 0.85),
        ];
        self.k.turned(at, &line, 12, 0., Clay, tint);
    }

    fn jar(&mut self, at: Vec3, h: f32) {
        self.pot(at, h, Vec3::new(1.0, 0.92, 0.82));
        // Two handles from the neck to the shoulder.
        for s in [-1., 1.] {
            let line: Vec<_> = (0..=5)
                .map(|i| {
                    let t = i as f32 / 5.;
                    let x = ease(0.17, 0.33, t) + 0.12 * (t * PI).sin();
                    (at + v(s * h * x, h * ease(0.90, 0.62, t), 0.), h * 0.03)
                })
                .collect();
            self.k.tube(&line, 5, Clay, Vec3::splat(0.95));
        }
    }

    fn bowl(&mut self, at: Vec3, r: f32, s: Surface, tint: Vec3) {
        let line = [
            (r * 0.35, 0.),
            (r * 0.75, r * 0.18),
            (r, r * 0.52),
            (r * 0.93, r * 0.52),
            (r * 0.6, r * 0.20),
            (0., r * 0.12),
        ];
        self.k.turned(at, &line, 12, 0., s, tint);
    }

    fn flame(&mut self, at: Vec3, h: f32) {
        let was = (self.k.glow, self.k.sky);
        self.k.glow = 9.;
        self.k.turned(
            at,
            &[
                (h * 0.10, 0.),
                (h * 0.24, h * 0.25),
                (h * 0.15, h * 0.6),
                (0.001, h),
            ],
            6,
            0.,
            Plaster,
            GLOW,
        );
        (self.k.glow, self.k.sky) = was;
    }

    /// Something soft over something flat, hanging at the sides.
    fn spread(&mut self, low: Vec3, high: Vec3, y: f32, hang: f32, s: Surface, tint: Vec3) {
        let seed = self.r(40) * 9.;
        self.k.sheet(
            [12, 10],
            Vec2::new(high.x - low.x + 2. * hang, high.z - low.z),
            |a, b| {
                let wide = high.x - low.x;
                let run = ease(-hang, wide + hang, a);
                let x = run.clamp(0., wide);
                let over = (run - x).abs();
                let fold = 0.014 * ((b * 21. + seed).sin() + (a * 13. + b * 9.).sin());
                let side = if run < 0. { -1. } else { 1. };
                let out = if over > 0. { 0.012 + fold.abs() } else { 0. };
                v(
                    low.x + x + side * out,
                    y - over + if over > 0. { 0. } else { fold + 0.012 },
                    ease(high.z, low.z, b),
                )
            },
            s,
            |a, b| tint * (0.86 + 0.14 * ((a + b) * 9.).sin().abs()),
        );
    }

    fn pillow(&mut self, at: Vec3, half: Vec3, tint: Vec3) {
        self.k.stone(at, half, 77, Cloth, tint);
    }

    /// A bed lies with its head to the wall and `long` metres into the room.
    fn bed(&mut self, long: f32) {
        let (back, w) = (-0.44, 0.42);
        let front = back + long;
        match self.taste {
            Taste::Rough => {
                // Brushwood between two trunks, and hides over it.
                for x in [-w, w] {
                    let (a, b) = (v(x, 0.07, back), v(x, 0.065, front));
                    self.k.rod(a, b, [0.07, 0.06], 8, Pole, self.wood);
                }
                let (a, b) = (v(-w, 0.07, front), v(w, 0.07, front));
                self.k.rod(a, b, [0.055, 0.05], 7, Pole, self.wood);
                for i in 0..4 {
                    let z = ease(back + 0.05, front - 0.05, i as f32 / 3.);
                    let tilt = 0.05 * (self.r(i) - 0.5);
                    self.k.sheet(
                        [5, 3],
                        Vec2::new(0.8, long * 0.3),
                        |a, b| {
                            let h = 0.13 + 0.05 * (a * PI).sin() + 0.02 * (b * 9. + a * 7.).sin();
                            v(ease(-w, w, 1. - a), h + tilt, z + long * 0.2 * (b - 0.5))
                        },
                        Thatch,
                        |_, _| Vec3::splat(0.95),
                    );
                }
                let fur = hue(self.site.f.style.fabric_color, 0.3) * 0.75;
                self.spread(
                    v(-w, 0., back + 0.30),
                    v(w, 0., front - 0.04),
                    0.225,
                    0.13,
                    Hide,
                    fur,
                );
                self.spread(
                    v(-w + 0.05, 0., back + long * 0.55),
                    v(w + 0.02, 0., front + 0.02),
                    0.26,
                    0.16,
                    Hide,
                    fur * Vec3::new(0.62, 0.58, 0.56),
                );
                self.k.stone(
                    v(0., 0.24, back + 0.16),
                    v(0.30, 0.075, 0.13),
                    5,
                    Hide,
                    fur * 1.2,
                );
            }
            taste => {
                let h = if taste == Taste::Turned { 0.42 } else { 0.40 };
                let posts = if taste == Taste::Joined {
                    [0.92, 0.66]
                } else {
                    [0.74, 0.52]
                };
                for x in [-w, w] {
                    self.leg(v(x, 0., back + 0.03), posts[0], 0.034);
                    self.leg(v(x, 0., front - 0.03), posts[1], 0.034);
                    self.board(v(x, h - 0.05, back), v(x, h - 0.05, front), 0.045, 0.14, 1.);
                    if taste == Taste::Joined {
                        for (z, y) in [(back + 0.03, posts[0]), (front - 0.03, posts[1])] {
                            self.k.stone(
                                v(x, y + 0.03, z),
                                Vec3::splat(0.045),
                                2,
                                Timber,
                                self.wood,
                            );
                        }
                    }
                }
                for (z, y) in [(back + 0.03, posts[0]), (front - 0.03, posts[1])] {
                    let n = 5;
                    for i in 0..n {
                        let x = ease(-w + 0.08, w - 0.08, i as f32 / (n - 1) as f32);
                        self.board(
                            v(x, h - 0.1, z),
                            v(x, y - 0.06, z),
                            0.13,
                            0.022,
                            0.92 + 0.02 * i as f32,
                        );
                    }
                    self.board(v(-w, y - 0.05, z), v(w, y - 0.05, z), 0.05, 0.08, 1.1);
                    self.board(v(-w, h - 0.08, z), v(w, h - 0.08, z), 0.05, 0.12, 1.);
                }
                // A sack of straw, a sheet, and a blanket turned back.
                let linen = Vec3::new(1.10, 1.04, 0.92);
                let (a, b) = (
                    v(-w + 0.03, h - 0.04, back + 0.07),
                    v(w - 0.03, h + 0.09, front - 0.07),
                );
                self.k.block(a, b, Cloth, linen * 0.86);
                self.spread(a, b, h + 0.095, 0.03, Cloth, linen);
                let c = self.cloth;
                self.spread(
                    v(-w, 0., back + 0.07 + (long - 0.14) * 0.36),
                    v(w, 0., front - 0.06),
                    h + 0.125,
                    0.17,
                    Cloth,
                    c,
                );
                let z = back + 0.07 + (long - 0.14) * 0.36;
                self.spread(
                    v(-w, 0., z - 0.10),
                    v(w, 0., z + 0.05),
                    h + 0.14,
                    0.15,
                    Cloth,
                    linen,
                );
                self.pillow(
                    v(0., h + 0.155, back + 0.22),
                    v(0.30, 0.075, 0.14),
                    linen * 1.05,
                );
            }
        }
    }

    fn table(&mut self) {
        match self.taste {
            Taste::Rough => {
                // A split trunk on stones.
                for x in [-0.28, 0.28] {
                    self.k.stone(
                        v(x, 0.13, 0.),
                        v(0.13, 0.19, 0.17),
                        3 + x as u64,
                        Stone,
                        Vec3::ONE,
                    );
                }
                self.board(v(-0.46, 0.35, 0.), v(0.46, 0.34, 0.), 0.42, 0.075, 1.1);
                let half = v(0.10, 0.035, 0.07);
                self.k
                    .stone(v(0.22, 0.405, 0.06), half, 9, Stone, Vec3::splat(1.1));
                self.bowl(v(-0.18, 0.39, 0.02), 0.09, Timber, self.wood * 0.8);
                // Bones with marrow still in them.
                for i in 0..2 {
                    let z = -0.10 + 0.06 * i as f32;
                    let (a, b) = (v(-0.05, 0.405, z), v(0.17, 0.405, z - 0.04));
                    self.k
                        .rod(a, b, [0.018, 0.015], 6, Marble, Vec3::new(1., 0.92, 0.78));
                    self.k
                        .stone(b, Vec3::splat(0.026), 4, Marble, Vec3::new(1., 0.92, 0.78));
                }
            }
            Taste::Turned => {
                // Three legs, a round top of marble with a raised rim.
                for i in 0..3 {
                    let a = TAU * i as f32 / 3. + 0.4;
                    let d = v(a.cos(), 0., a.sin());
                    let bronze = Vec3::new(0.72, 0.52, 0.30);
                    let line: Vec<_> = (0..=7)
                        .map(|j| {
                            let t = j as f32 / 7.;
                            let x = 0.26 + 0.075 * (t * TAU).sin();
                            (d * x + Vec3::Y * (0.68 * t), ease(0.026, 0.019, t))
                        })
                        .collect();
                    self.k.tube(&line, 7, Metal, bronze);
                    self.k.stone(
                        d * 0.27 + Vec3::Y * 0.02,
                        v(0.05, 0.025, 0.05),
                        1,
                        Metal,
                        bronze,
                    );
                }
                let line = [
                    (0.05, 0.66),
                    (0.38, 0.675),
                    (0.43, 0.69),
                    (0.44, 0.725),
                    (0.41, 0.73),
                    (0.40, 0.715),
                    (0., 0.715),
                ];
                self.k
                    .turned(Vec3::ZERO, &line, 28, 0., Marble, Vec3::new(1., 0.96, 0.9));
                self.jar(v(-0.12, 0.715, -0.10), 0.24);
                self.bowl(v(0.14, 0.715, 0.05), 0.11, Clay, Vec3::ONE);
                for i in 0..5 {
                    let a = TAU * i as f32 / 5.;
                    let p = v(0.14 + 0.045 * a.cos(), 0.765, 0.05 + 0.045 * a.sin());
                    let c = if i % 2 == 0 {
                        Vec3::new(0.85, 0.26, 0.14)
                    } else {
                        Vec3::new(0.55, 0.6, 0.18)
                    };
                    self.k.stone(p, Vec3::splat(0.030), i as u64, Plaster, c);
                }
            }
            Taste::Joined => {
                for x in [-0.34, 0.34] {
                    for z in [-0.22, 0.22] {
                        self.leg(v(x, 0., z), 0.70, 0.034);
                    }
                    self.board(v(x, 0.12, -0.22), v(x, 0.12, 0.22), 0.05, 0.07, 1.);
                }
                self.board(v(-0.34, 0.12, 0.), v(0.34, 0.12, 0.), 0.05, 0.07, 0.95);
                for z in [-0.21, 0.21] {
                    self.board(v(-0.34, 0.65, z), v(0.34, 0.65, z), 0.03, 0.09, 1.);
                }
                for i in 0..4 {
                    let z = -0.225 + 0.15 * i as f32;
                    self.board(
                        v(-0.47, 0.72, z),
                        v(0.47, 0.72, z),
                        0.146,
                        0.035,
                        0.95 + 0.09 * self.r(i),
                    );
                }
                self.pot(v(-0.24, 0.738, -0.06), 0.22, Vec3::new(0.72, 0.60, 0.50));
                self.bowl(v(0.10, 0.738, 0.08), 0.085, Timber, self.wood * 1.2);
                self.bowl(v(0.30, 0.738, -0.10), 0.075, Metal, Vec3::splat(0.9));
                // A loaf with a cut off it.
                self.k.stone(
                    v(-0.02, 0.785, -0.10),
                    v(0.11, 0.055, 0.075),
                    6,
                    Clay,
                    Vec3::new(1.15, 1.0, 0.72),
                );
            }
        }
    }

    fn chair(&mut self, z: f32) {
        match self.taste {
            Taste::Rough => {
                let line = [
                    (0.17, 0.),
                    (0.165, 0.10),
                    (0.16, 0.34),
                    (0.15, 0.36),
                    (0., 0.36),
                ];
                self.k
                    .turned(v(0., 0., z), &line, 11, 0.04, Pole, self.wood);
                self.spread(
                    v(-0.13, 0., z - 0.13),
                    v(0.13, 0., z + 0.13),
                    0.365,
                    0.06,
                    Hide,
                    Vec3::splat(0.85),
                );
            }
            Taste::Turned => {
                // Legs that curve outwards, and a bowed board for the back.
                for (x, zz) in [(-0.17, -0.17), (0.17, -0.17), (-0.17, 0.17), (0.17, 0.17)] {
                    let out = v(x, 0., zz).normalize();
                    let line: Vec<_> = (0..=5)
                        .map(|i| {
                            let t = i as f32 / 5.;
                            let p = v(x, 0.43 * t, z + zz) + out * 0.10 * (1. - t).powi(2);
                            (p, ease(0.017, 0.027, t))
                        })
                        .collect();
                    self.k.tube(&line, 6, Timber, self.wood);
                }
                for (a, b) in [
                    ((-1., -1.), (1., -1.)),
                    ((-1., 1.), (1., 1.)),
                    ((-1., -1.), (-1., 1.)),
                    ((1., -1.), (1., 1.)),
                ] {
                    let p = |c: (f32, f32)| v(c.0 * 0.18, 0.43, z + c.1 * 0.18);
                    self.board(p(a), p(b), 0.045, 0.05, 1.05);
                }
                self.k.block(
                    v(-0.18, 0.44, z - 0.18),
                    v(0.18, 0.475, z + 0.18),
                    Cloth,
                    self.cloth,
                );
                for x in [-0.17, 0.17] {
                    let line: Vec<_> = (0..=4)
                        .map(|i| {
                            let t = i as f32 / 4.;
                            (v(x, 0.43 + 0.45 * t, z - 0.17 - 0.10 * t * t), 0.017)
                        })
                        .collect();
                    self.k.tube(&line, 6, Timber, self.wood);
                }
                let (w, dark) = (self.wood, 1.1);
                self.k.sheet(
                    [8, 1],
                    Vec2::new(0.5, 0.13),
                    |a, b| {
                        let t = (a - 0.5) * 2.2;
                        v(
                            0.21 * t.sin() / 0.89,
                            ease(0.76, 0.90, b),
                            z - 0.34 + 0.13 * (1. - t.cos()),
                        )
                    },
                    Timber,
                    |_, _| w * dark,
                );
            }
            Taste::Joined => {
                for x in [-0.17, 0.17] {
                    self.leg(v(x, 0., z - 0.17), 0.95, 0.020);
                    self.leg(v(x, 0., z + 0.17), 0.44, 0.020);
                    self.board(v(x, 0.16, z - 0.17), v(x, 0.16, z + 0.17), 0.026, 0.035, 1.);
                }
                self.board(v(-0.20, 0.45, z), v(0.20, 0.45, z), 0.40, 0.030, 1.1);
                for y in [0.62, 0.76, 0.90] {
                    self.board(
                        v(-0.17, y, z - 0.17),
                        v(0.17, y, z - 0.17),
                        0.022,
                        0.075,
                        1.05,
                    );
                }
            }
        }
    }

    /// Wood that burns, with the light it gives.
    fn fire(&mut self, at: Vec3, r: f32) {
        let ash = v(r * 1.25, 0.035, r * 1.25);
        self.k.stone(at, ash, 8, Earth, Vec3::splat(0.55));
        for i in 0..5 {
            let a = TAU * i as f32 / 5. + self.r(20 + i);
            let d = v(a.cos(), 0., a.sin());
            let p = at + d * r + Vec3::Y * 0.03;
            let q = at - d * r * 0.12 + Vec3::Y * (0.12 + 0.03 * i as f32);
            self.k.rod(p, q, [0.032, 0.026], 7, Pole, Vec3::splat(0.42));
            self.k.glow = 3.2;
            let tip = q + (q - p) * 0.12;
            self.k
                .rod(q, tip, [0.027, 0.018], 6, Pole, Vec3::new(1.7, 0.45, 0.12));
            self.k.glow = 0.;
        }
        self.k.glow = 4.;
        for i in 0..9 {
            let a = TAU * self.r(30 + i);
            let far = r * 0.62 * self.r(40 + i).sqrt();
            let p = at + v(a.cos() * far, 0.04, a.sin() * far);
            self.k.stone(
                p,
                Vec3::splat(0.026),
                i as u64,
                Stone,
                Vec3::new(1.6, 0.34, 0.09),
            );
        }
        self.k.glow = 0.;
        for (i, h) in [0.34, 0.25, 0.22, 0.17].into_iter().enumerate() {
            let a = TAU * i as f32 / 4. + 0.7;
            let far = if i == 0 { 0. } else { r * 0.34 };
            self.flame(
                at + v(a.cos() * far, 0.10, a.sin() * far),
                h * (r / 0.2).min(1.3),
            );
        }
    }

    fn hearth(&mut self) {
        let soot = Vec3::splat(0.62);
        match self.taste {
            Taste::Rough => {
                for i in 0..11 {
                    let a = TAU * i as f32 / 11.;
                    let r = 0.37 + 0.03 * self.r(i);
                    let half = v(0.10, 0.075 + 0.03 * self.r(i + 11), 0.085);
                    let tone = Vec3::splat(0.66 + 0.4 * self.r(i + 5));
                    self.k.stone(
                        v(a.cos() * r, 0.05, a.sin() * r),
                        half,
                        i as u64,
                        Stone,
                        tone,
                    );
                }
                self.fire(v(0., 0.02, 0.), 0.23);
                // A spit on two forked sticks.
                for x in [-0.42, 0.42] {
                    self.k.rod(
                        v(x, 0., 0.05),
                        v(x, 0.74, 0.),
                        [0.022, 0.018],
                        6,
                        Pole,
                        self.wood,
                    );
                    for s in [-1., 1.] {
                        self.k.rod(
                            v(x, 0.72, 0.),
                            v(x, 0.82, s * 0.055),
                            [0.016, 0.012],
                            5,
                            Pole,
                            self.wood,
                        );
                    }
                }
                self.k.rod(
                    v(-0.50, 0.76, 0.),
                    v(0.50, 0.76, 0.),
                    [0.015, 0.012],
                    6,
                    Pole,
                    self.wood,
                );
                self.k.stone(
                    v(0., 0.755, 0.),
                    v(0.15, 0.065, 0.07),
                    14,
                    Clay,
                    Vec3::new(0.85, 0.55, 0.40),
                );
            }
            Taste::Turned => {
                // A brazier of bronze on lions' feet.
                let bronze = Vec3::new(0.70, 0.50, 0.28);
                for (x, z) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
                    let line = [
                        (v(x * 0.31, 0.02, z * 0.31), 0.035),
                        (v(x * 0.27, 0.10, z * 0.27), 0.022),
                        (v(x * 0.30, 0.22, z * 0.30), 0.028),
                        (v(x * 0.29, 0.44, z * 0.29), 0.032),
                    ];
                    self.k.tube(&line, 7, Metal, bronze);
                    self.k.stone(
                        v(x * 0.29, 0.47, z * 0.29),
                        Vec3::splat(0.042),
                        3,
                        Metal,
                        bronze,
                    );
                }
                self.k.block(
                    v(-0.30, 0.24, -0.30),
                    v(0.30, 0.27, 0.30),
                    Metal,
                    bronze * 0.7,
                );
                for (a, b) in [
                    (v(-0.30, 0., -0.30), v(0.30, 0., -0.27)),
                    (v(-0.30, 0., 0.27), v(0.30, 0., 0.30)),
                    (v(-0.30, 0., -0.30), v(-0.27, 0., 0.30)),
                    (v(0.27, 0., -0.30), v(0.30, 0., 0.30)),
                ] {
                    self.k
                        .block(a + Vec3::Y * 0.27, b + Vec3::Y * 0.41, Metal, bronze);
                }
                self.fire(v(0., 0.29, 0.), 0.19);
            }
            Taste::Joined => {
                // Built against the wall, with a beam and a hood over it.
                let back = -0.47;
                self.k
                    .block(v(-0.48, 0., back), v(0.48, 0.16, 0.34), Rubble, Vec3::ONE);
                self.k.block(
                    v(-0.50, 0.16, back),
                    v(0.50, 0.19, 0.37),
                    Stone,
                    Vec3::splat(0.95),
                );
                self.k.block(
                    v(-0.48, 0.19, back),
                    v(-0.33, 1.18, 0.05),
                    Rubble,
                    Vec3::ONE,
                );
                self.k
                    .block(v(0.33, 0.19, back), v(0.48, 1.18, 0.05), Rubble, Vec3::ONE);
                self.k.block(
                    v(-0.33, 0.19, back),
                    v(0.33, 1.25, back + 0.05),
                    Brick,
                    soot,
                );
                self.board(v(-0.52, 1.24, 0.02), v(0.52, 1.24, 0.02), 0.17, 0.15, 1.);
                let top = (self.site.f.plate - self.site.f.floor).max(2.) + 0.55;
                let ring = |t: f32| {
                    let (x, z) = (ease(0.50, 0.24, t), ease(0.09, -0.16, t));
                    let y = ease(1.31, top, t);
                    [v(-x, y, back), v(x, y, back), v(x, y, z), v(-x, y, z)]
                };
                let m = 4;
                for i in 0..m {
                    let (a, b) = (ring(i as f32 / m as f32), ring((i + 1) as f32 / m as f32));
                    for j in 1..4 {
                        let e = (j + 1) % 4;
                        let q = [a[e], a[j], b[j], b[e]];
                        let long = a[j].distance(a[e]);
                        let uv = [
                            v(long, a[0].y, 0.),
                            v(0., a[0].y, 0.),
                            v(0., b[0].y, 0.),
                            v(long, b[0].y, 0.),
                        ]
                        .map(|p| Vec2::new(p.x, -p.y));
                        self.k
                            .quad(q, uv, Plaster, Vec3::splat(ease(0.70, 0.98, i as f32 / 3.)));
                    }
                }
                self.fire(v(0., 0.20, -0.20), 0.20);
                // The pot hangs from a crane on its chain.
                let iron = Vec3::splat(0.36);
                self.k.rod(
                    v(-0.31, 0.98, -0.34),
                    v(0.06, 0.98, -0.20),
                    [0.012; 2],
                    6,
                    Metal,
                    iron,
                );
                self.k.rod(
                    v(0., 0.98, -0.22),
                    v(0., 0.72, -0.22),
                    [0.006; 2],
                    5,
                    Metal,
                    iron,
                );
                let line = [
                    (0.02, 0.50),
                    (0.105, 0.53),
                    (0.125, 0.60),
                    (0.105, 0.68),
                    (0.115, 0.70),
                    (0.09, 0.685),
                    (0., 0.66),
                ];
                self.k
                    .turned(v(0., 0.02, -0.22), &line, 12, 0., Metal, iron);
                self.pot(v(0.40, 1.315, 0.02), 0.14, Vec3::splat(0.9));
                self.bowl(v(-0.36, 1.315, 0.02), 0.07, Clay, Vec3::ONE);
            }
        }
    }

    fn desk(&mut self) {
        match self.taste {
            Taste::Rough => {
                // A place to knap flint: an anvil, cores, and flakes round it.
                self.k.stone(
                    v(0., 0.14, -0.12),
                    v(0.24, 0.20, 0.20),
                    3,
                    Stone,
                    Vec3::splat(0.95),
                );
                for i in 0..14 {
                    let a = TAU * self.r(i);
                    let far = 0.18 + 0.28 * self.r(i + 20);
                    let p = v(a.cos() * far, 0.012, a.sin() * far - 0.05);
                    let half = v(0.03 + 0.03 * self.r(i + 40), 0.010, 0.022);
                    self.k
                        .stone(p, half, i as u64, Stone, Vec3::new(0.55, 0.55, 0.62));
                }
                self.k.stone(
                    v(0.06, 0.36, -0.12),
                    v(0.07, 0.05, 0.05),
                    5,
                    Stone,
                    Vec3::splat(0.6),
                );
            }
            _ => {
                for x in [-0.38, 0.38] {
                    for z in [-0.36, 0.02] {
                        self.leg(v(x, 0., z), 0.72, 0.026);
                    }
                }
                let marble = self.taste == Taste::Turned;
                let (w, t) = (self.wood, 1.05);
                self.k.block(
                    v(-0.45, 0.72, -0.42),
                    v(0.45, 0.755, 0.08),
                    if marble { Marble } else { Timber },
                    if marble { Vec3::ONE } else { w * t },
                );
                // Papers or a book, ink, and a pen in it.
                let page = Vec3::new(1.12, 1.02, 0.80);
                if self.taste == Taste::Joined {
                    for s in [-1., 1.] {
                        self.k.sheet(
                            [5, 1],
                            Vec2::new(0.15, 0.2),
                            |a, b| {
                                let x = s * 0.155 * a;
                                let y = 0.765 + 0.030 * (a * 2.6).sin().max(0.) * (1. - a * 0.4);
                                v(x, y, ease(-0.05, -0.27, if s > 0. { b } else { 1. - b }))
                            },
                            Plaster,
                            |_, _| page,
                        );
                    }
                    self.k.block(
                        v(-0.16, 0.755, -0.275),
                        v(0.16, 0.763, -0.045),
                        Hide,
                        Vec3::splat(0.5),
                    );
                } else {
                    for i in 0..3 {
                        let y = 0.775 + if i == 2 { 0.035 } else { 0. };
                        let z = -0.32 + 0.05 * i as f32 - if i == 2 { 0.075 } else { 0. };
                        self.k
                            .rod(v(-0.36, y, z), v(-0.06, y, z), [0.021; 2], 8, Plaster, page);
                    }
                    self.k.block(
                        v(0.02, 0.755, -0.24),
                        v(0.22, 0.768, -0.09),
                        Timber,
                        w * 0.6,
                    );
                }
                let line = [(0.026, 0.), (0.032, 0.03), (0.016, 0.055), (0.02, 0.06)];
                self.k
                    .turned(v(0.30, 0.755, -0.22), &line, 9, 0., Clay, Vec3::splat(0.45));
                self.k.rod(
                    v(0.30, 0.78, -0.22),
                    v(0.36, 0.98, -0.25),
                    [0.003, 0.009],
                    5,
                    Plaster,
                    Vec3::ONE,
                );
                self.k.sheet(
                    [2, 3],
                    Vec2::new(0.03, 0.14),
                    |a, b| {
                        v(
                            0.33 + 0.03 * b + 0.022 * (a - 0.5),
                            0.88 + 0.12 * b,
                            -0.235 - 0.02 * b,
                        )
                    },
                    Plaster,
                    |_, _| Vec3::splat(1.1),
                );
                self.chair(0.28);
            }
        }
    }

    fn shelf(&mut self) {
        let back = -0.34;
        match self.taste {
            Taste::Rough => {
                // A rack of poles with baskets, hides and hanging herbs.
                for x in [-0.40, 0.40] {
                    self.k.rod(
                        v(x, 0., back),
                        v(x * 0.96, 1.5, back),
                        [0.032, 0.024],
                        7,
                        Pole,
                        self.wood,
                    );
                    self.k.rod(
                        v(x, 0., back + 0.34),
                        v(x * 0.96, 0.98, back + 0.30),
                        [0.028, 0.022],
                        6,
                        Pole,
                        self.wood,
                    );
                }
                for y in [0.42, 0.92] {
                    for i in 0..5 {
                        let z = back + 0.02 + 0.075 * i as f32;
                        self.k.rod(
                            v(-0.44, y, z),
                            v(0.44, y, z),
                            [0.018, 0.016],
                            5,
                            Pole,
                            self.wood,
                        );
                    }
                }
                self.k.rod(
                    v(-0.46, 1.46, back),
                    v(0.46, 1.46, back),
                    [0.022, 0.018],
                    6,
                    Pole,
                    self.wood,
                );
                let straw = Vec3::splat(0.95);
                for (x, y, r) in [(-0.22, 0.44, 0.15), (0.16, 0.44, 0.13), (0.24, 0.94, 0.14)] {
                    let line = [
                        (r * 0.75, 0.),
                        (r, r * 0.7),
                        (r * 0.92, r * 1.25),
                        (r * 0.80, r * 1.22),
                        (0., r * 0.9),
                    ];
                    self.k
                        .turned(v(x, y, back + 0.17), &line, 11, 0., Wattle, straw);
                }
                self.pot(v(-0.24, 0.94, back + 0.16), 0.22, Vec3::splat(0.75));
                for i in 0..6 {
                    let x = -0.38 + 0.15 * i as f32;
                    let h = 0.20 + 0.10 * self.r(i);
                    let tint = if i % 2 == 0 {
                        Vec3::new(0.62, 0.82, 0.42)
                    } else {
                        Vec3::new(0.95, 0.80, 0.52)
                    };
                    self.k.rod(
                        v(x, 1.45, back),
                        v(x + 0.01, 1.45 - h, back + 0.02),
                        [0.010, 0.042],
                        6,
                        Thatch,
                        tint,
                    );
                }
            }
            _ => {
                let joined = self.taste == Taste::Joined;
                let top = 1.72;
                for x in [-0.44, 0.44] {
                    self.board(
                        v(x, 0., back + 0.14),
                        v(x, top, back + 0.14),
                        0.30,
                        0.035,
                        0.95,
                    );
                }
                self.k.block(
                    v(-0.44, 0.02, back - 0.02),
                    v(0.44, top, back),
                    Timber,
                    self.wood * 0.62,
                );
                let rows = [0.08, 0.52, 0.92, 1.30, top];
                for (i, y) in rows.into_iter().enumerate() {
                    self.board(
                        v(-0.46, y, back + 0.14),
                        v(0.46, y, back + 0.14),
                        if i == 4 { 0.36 } else { 0.30 },
                        0.034,
                        1.05,
                    );
                }
                for (row, y) in rows.into_iter().take(4).enumerate() {
                    let y = y + 0.017;
                    let row = row as i32;
                    if joined && row >= 2 {
                        // Books of many heights and hides.
                        let mut x = -0.40;
                        let mut i = 0;
                        while x < 0.34 {
                            let w = 0.028 + 0.034 * self.r(row * 40 + i);
                            let h = 0.20 + 0.09 * self.r(row * 40 + i + 100);
                            let dye = [
                                Vec3::new(0.62, 0.24, 0.16),
                                Vec3::new(0.38, 0.44, 0.30),
                                Vec3::new(0.80, 0.60, 0.38),
                                Vec3::new(0.34, 0.36, 0.50),
                            ][(self.r(row * 40 + i + 200) * 3.99) as usize];
                            if self.r(row * 40 + i + 300) > 0.12 {
                                self.k.block(
                                    v(x, y, back + 0.04),
                                    v(x + w - 0.003, y + h, back + 0.23),
                                    Hide,
                                    dye,
                                );
                            }
                            x += w;
                            i += 1;
                        }
                    } else {
                        for i in 0..4 {
                            let x = -0.31 + 0.205 * i as f32;
                            let h = 0.20 + 0.10 * self.r(row * 9 + i);
                            let tone =
                                Vec3::new(1., 0.94, 0.86) * (0.62 + 0.5 * self.r(row * 9 + i + 50));
                            let at = v(x, y, back + 0.15);
                            match (row * 9 + i) % 4 {
                                0 if !joined => self.jar(at, h * 1.2),
                                1 => {
                                    self.bowl(at, 0.085, Clay, tone);
                                    self.bowl(at + Vec3::Y * 0.022, 0.08, Clay, tone * 0.9);
                                }
                                _ => self.pot(at, h, tone),
                            }
                        }
                    }
                }
            }
        }
    }

    fn rug(&mut self) {
        let seed = self.r(1) * 7.;
        let (s, tint) = match self.taste {
            Taste::Rough => (Hide, Vec3::splat(0.95)),
            _ => (Cloth, self.cloth),
        };
        let skin = self.taste == Taste::Rough;
        let edge = |a: f32| {
            // A hide keeps the shape of its beast.
            if skin {
                0.78 + 0.13 * (a * 4. + 0.8).cos() + 0.05 * (a * 7. + seed).sin()
            } else {
                1.
            }
        };
        self.k.sheet(
            [14, 14],
            Vec2::new(1.5, 1.05),
            |a, b| {
                let (x, z) = (1. - a * 2., b * 2. - 1.);
                let r = edge(z.atan2(x));
                let lump = 0.005 * ((x * 5. + seed).sin() + (z * 6.).sin());
                v(x * r * 0.74, 0.017 + lump, z * r * 0.52)
            },
            s,
            |a, b| {
                let (x, z) = ((a * 2. - 1.).abs(), (b * 2. - 1.).abs());
                if skin {
                    tint * (0.75 + 0.3 * x.max(z))
                } else if x > 0.9 || z > 0.86 {
                    tint * 0.45
                } else if x > 0.72 || z > 0.66 {
                    Vec3::new(1.05, 0.92, 0.70)
                } else {
                    tint
                }
            },
        );
        if !skin {
            for side in [-1., 1.] {
                for i in 0..22 {
                    let z = ease(-0.51, 0.51, i as f32 / 21.);
                    let a = v(side * 0.735, 0.014, z);
                    self.k.rod(
                        a,
                        a + v(side * 0.06, -0.008, 0.008),
                        [0.006, 0.003],
                        4,
                        Cloth,
                        Vec3::new(1.1, 1., 0.8),
                    );
                }
            }
        }
    }

    fn lamp(&mut self) {
        match self.taste {
            Taste::Rough => {
                // Fat in a hollow stone, with a wick of moss.
                self.k.stone(
                    v(0., 0.13, 0.),
                    v(0.15, 0.19, 0.14),
                    6,
                    Stone,
                    Vec3::splat(0.95),
                );
                self.bowl(v(0., 0.30, 0.), 0.10, Stone, Vec3::splat(0.7));
                self.flame(v(0.03, 0.335, 0.), 0.12);
            }
            Taste::Turned => {
                let bronze = Vec3::new(0.76, 0.55, 0.31);
                for i in 0..3 {
                    let a = TAU * i as f32 / 3.;
                    let d = v(a.cos(), 0., a.sin());
                    let line = [
                        (d * 0.17 + Vec3::Y * 0.01, 0.018),
                        (d * 0.09 + Vec3::Y * 0.07, 0.013),
                        (v(0., 0.14, 0.), 0.016),
                    ];
                    self.k.tube(&line, 6, Metal, bronze);
                }
                let line = [
                    (0.020, 0.12),
                    (0.026, 0.16),
                    (0.015, 0.20),
                    (0.014, 1.10),
                    (0.030, 1.13),
                    (0.018, 1.16),
                    (0.085, 1.21),
                    (0.09, 1.22),
                    (0., 1.22),
                ];
                self.k.turned(Vec3::ZERO, &line, 12, 0.06, Metal, bronze);
                let line = [
                    (0.03, 1.22),
                    (0.062, 1.24),
                    (0.056, 1.27),
                    (0.02, 1.28),
                    (0., 1.28),
                ];
                self.k.turned(Vec3::ZERO, &line, 12, 0., Clay, Vec3::ONE);
                self.k.rod(
                    v(0.04, 1.25, 0.),
                    v(0.115, 1.265, 0.),
                    [0.020, 0.014],
                    7,
                    Clay,
                    Vec3::ONE,
                );
                self.flame(v(0.112, 1.27, 0.), 0.085);
            }
            Taste::Joined => {
                let iron = Vec3::splat(0.40);
                for i in 0..3 {
                    let a = TAU * i as f32 / 3. + 0.3;
                    let d = v(a.cos(), 0., a.sin());
                    self.k
                        .rod(d * 0.19, v(0., 0.22, 0.), [0.012, 0.012], 5, Metal, iron);
                }
                self.k.rod(
                    v(0., 0.20, 0.),
                    v(0., 1.24, 0.),
                    [0.012, 0.010],
                    7,
                    Metal,
                    iron,
                );
                let ring: Vec<_> = (0..=14)
                    .map(|i| {
                        let a = TAU * i as f32 / 14.;
                        (v(a.cos() * 0.15, 1.18, a.sin() * 0.15), 0.008)
                    })
                    .collect();
                self.k.tube(&ring, 5, Metal, iron);
                for i in 0..4 {
                    let a = TAU * i as f32 / 4.;
                    let p = v(a.cos() * 0.15, 1.18, a.sin() * 0.15);
                    if i < 2 {
                        let q = v(-p.x, 1.18, -p.z);
                        self.k.rod(p, q, [0.007; 2], 5, Metal, iron);
                    }
                    let tall = 0.09 + 0.05 * self.r(i);
                    let line = [
                        (0.028, 0.),
                        (0.03, 0.01),
                        (0.013, 0.012),
                        (0.013, tall),
                        (0., tall + 0.004),
                    ];
                    self.k
                        .turned(p, &line, 8, 0., Plaster, Vec3::new(1.15, 1.05, 0.80));
                    self.flame(p + Vec3::Y * (tall + 0.004), 0.055);
                }
            }
        }
    }

    fn chest(&mut self) {
        let back = -0.42;
        match self.taste {
            Taste::Rough => {
                let line = [
                    (0.20, 0.),
                    (0.27, 0.16),
                    (0.28, 0.32),
                    (0.24, 0.44),
                    (0.22, 0.43),
                    (0.24, 0.32),
                    (0., 0.30),
                ];
                self.k
                    .turned(v(-0.14, 0., back + 0.30), &line, 14, 0., Wattle, Vec3::ONE);
                self.k.stone(
                    v(-0.14, 0.37, back + 0.30),
                    v(0.21, 0.075, 0.20),
                    2,
                    Hide,
                    Vec3::splat(0.8),
                );
                self.pot(v(0.26, 0., back + 0.24), 0.36, Vec3::splat(0.72));
                self.pot(v(0.22, 0., back + 0.55), 0.22, Vec3::splat(0.88));
            }
            _ => {
                let (x, z0, z1) = (0.43, back, back + 0.48);
                for y in 0..3 {
                    let v0 = 0.05 + 0.13 * y as f32;
                    self.k.block(
                        v(-x, v0, z0),
                        v(x, v0 + 0.126, z1),
                        Timber,
                        self.wood * (0.92 + 0.08 * self.r(y)),
                    );
                }
                for (sx, z) in [(-1., z0), (1., z0), (-1., z1), (1., z1)] {
                    self.board(v(sx * x, 0., z), v(sx * x, 0.45, z), 0.06, 0.06, 1.1);
                }
                // A lid that is a slice of a barrel.
                let (w, mid) = (self.wood, (z0 + z1) * 0.5);
                let lid = |a: f32, r: f32| {
                    let t = PI * a;
                    v(0., 0.44 + t.sin() * 0.15 * r, mid + t.cos() * 0.255 * r)
                };
                self.k.sheet(
                    [1, 8],
                    Vec2::new(0.9, 0.7),
                    |a, b| lid(b, 1.) + v(ease(-x - 0.015, x + 0.015, a), 0., 0.),
                    Timber,
                    |_, _| w,
                );
                for s in [-1., 1.] {
                    for j in 0..6 {
                        let (a, b) = (lid(j as f32 / 6., 1.), lid((j + 1) as f32 / 6., 1.));
                        let c = v(s * (x + 0.012), 0., 0.);
                        let m = v(0., 0.44, mid);
                        self.k.quad(
                            [m + c, a + c, b + c, b + c],
                            [Vec2::ZERO, a.zy(), b.zy(), b.zy()],
                            Timber,
                            w * 0.9,
                        );
                    }
                }
                let metal = if self.taste == Taste::Turned {
                    Vec3::new(0.76, 0.55, 0.31)
                } else {
                    Vec3::splat(0.42)
                };
                for sx in [-0.26, 0.26] {
                    let band: Vec<_> = (0..=8)
                        .map(|j| lid(j as f32 / 8., 1.02) + v(sx, 0., 0.))
                        .collect();
                    for p in band.windows(2) {
                        self.k.beam(p[0], p[1], 0.05, 0.007, Vec3::Y, Metal, metal);
                    }
                    self.k.beam(
                        v(sx, 0.05, z1 + 0.004),
                        v(sx, 0.44, z1 + 0.004),
                        0.05,
                        0.007,
                        Vec3::Z,
                        Metal,
                        metal,
                    );
                }
                self.k.block(
                    v(-0.05, 0.33, z1),
                    v(0.05, 0.47, z1 + 0.016),
                    Metal,
                    metal * 1.1,
                );
            }
        }
    }
}

/// Things out of doors, and the chimney, which goes with the roof.
pub(super) fn outside(k: &mut Kit, top: &mut Kit, site: &Site) {
    let f = &site.f;
    let things: Vec<&Fixture> = site
        .bp
        .fixtures
        .iter()
        .filter(|x| x.kind.is_exterior())
        .collect();
    let n = things.len();
    let wood = hue(f.style.furniture_wood, 0.4) * 0.8;
    for (i, x) in things.into_iter().enumerate() {
        k.due(order(0.92, 0.99, i, n));
        let on = site.cell(x.cell.0.into(), x.cell.1.into()).is_some();
        let y = if on { f.floor } else { 0. };
        let at = v(f32::from(x.cell.0) + 0.5, y, f32::from(x.cell.1) + 0.5);
        k.stand(at, x.facing.yaw());
        if x.kind == FixtureKind::Lantern {
            // Beside the way in, not before it.
            let beside = k.at.transform_point(v(-0.40, 0., -0.30));
            k.stand(beside, x.facing.yaw());
        }
        let seed = i as i32 * 31;
        match x.kind {
            FixtureKind::Bench => {
                if f.make == Make::Classic {
                    for sx in [-0.34, 0.34] {
                        k.block(
                            v(sx - 0.06, 0., -0.16),
                            v(sx + 0.06, 0.38, 0.16),
                            Marble,
                            Vec3::splat(0.96),
                        );
                        k.block(
                            v(sx - 0.08, 0., -0.19),
                            v(sx + 0.08, 0.06, 0.19),
                            Marble,
                            Vec3::ONE,
                        );
                    }
                    k.block(
                        v(-0.48, 0.38, -0.21),
                        v(0.48, 0.45, 0.21),
                        Marble,
                        Vec3::ONE,
                    );
                } else {
                    for sx in [-0.34, 0.34] {
                        for z in [-0.12, 0.12] {
                            k.rod(
                                v(sx * 1.08, -0.05, z * 1.35),
                                v(sx, 0.40, z),
                                [0.028, 0.026],
                                6,
                                Pole,
                                wood,
                            );
                        }
                    }
                    k.beam(
                        v(-0.48, 0.42, 0.),
                        v(0.48, 0.42, 0.),
                        0.32,
                        0.06,
                        Vec3::Y,
                        Timber,
                        wood,
                    );
                }
            }
            FixtureKind::Planter => {
                let clay = Vec3::ONE;
                let line = [
                    (0.15, -0.03),
                    (0.17, 0.05),
                    (0.25, 0.30),
                    (0.28, 0.36),
                    (0.285, 0.40),
                    (0.24, 0.40),
                    (0.22, 0.34),
                    (0., 0.34),
                ];
                if f.make == Make::Hut || f.make == Make::Daub {
                    let line = [
                        (0.24, -0.02),
                        (0.29, 0.18),
                        (0.28, 0.30),
                        (0.25, 0.28),
                        (0., 0.26),
                    ];
                    k.turned(Vec3::ZERO, &line, 14, 0., Wattle, Vec3::ONE);
                } else {
                    k.turned(Vec3::ZERO, &line, 20, 0., Clay, clay);
                }
                k.stone(
                    v(0., 0.32, 0.),
                    v(0.23, 0.04, 0.23),
                    3,
                    Earth,
                    Vec3::splat(0.6),
                );
                for j in 0..26 {
                    let r = |m: i32| site.roll(seed + j, 950 + m);
                    let a = TAU * r(1);
                    let d = v(a.cos(), 0., a.sin());
                    let far = 0.10 + 0.24 * r(2);
                    let h = 0.24 + 0.26 * r(3);
                    let root = d * 0.10 * r(4) + Vec3::Y * 0.33;
                    let side = d.cross(Vec3::Y) * (0.020 + 0.018 * r(5));
                    let green = Vec3::new(0.30, 0.52, 0.16) * (0.65 + 0.7 * r(6));
                    k.sheet(
                        [1, 4],
                        Vec2::new(0.05, 0.4),
                        |a, b| {
                            let w = (b * PI * 0.92 + 0.12).sin();
                            root + d * far * b * b
                                + Vec3::Y * h * (b - 0.35 * b * b * b)
                                + side * (a * 2. - 1.) * w
                        },
                        Plaster,
                        |_, b| green * (0.6 + 0.5 * b),
                    );
                    if j % 5 == 0 {
                        let p = root + d * far + Vec3::Y * (h * 0.70);
                        let c = [
                            Vec3::new(1.1, 0.35, 0.25),
                            Vec3::new(1.15, 0.85, 0.25),
                            Vec3::new(0.85, 0.5, 0.95),
                        ][(r(7) * 2.99) as usize];
                        k.stone(p, v(0.04, 0.022, 0.04), j as u64, Plaster, c);
                    }
                }
            }
            FixtureKind::Lantern => {
                let iron = Vec3::splat(0.42);
                k.rod(
                    v(0., -0.4, 0.),
                    v(0., 1.72, 0.),
                    [0.045, 0.035],
                    7,
                    Pole,
                    wood,
                );
                if f.make == Make::Hut || f.make == Make::Daub {
                    // A torch of pitch.
                    k.rod(
                        v(0., 1.60, 0.),
                        v(0., 1.86, 0.),
                        [0.05, 0.075],
                        8,
                        Thatch,
                        Vec3::splat(0.4),
                    );
                    k.glow = 9.;
                    let line = [(0.05, 1.84), (0.085, 1.92), (0.05, 2.04), (0.002, 2.16)];
                    k.turned(Vec3::ZERO, &line, 7, 0., Plaster, GLOW);
                    k.glow = 0.;
                } else {
                    k.rod(
                        v(0., 1.66, 0.),
                        v(0., 1.70, 0.30),
                        [0.012; 2],
                        6,
                        Metal,
                        iron,
                    );
                    let c = v(0., 1.40, 0.29);
                    for (sx, sz) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
                        let p = c + v(sx * 0.07, 0., sz * 0.07);
                        k.rod(p, p + Vec3::Y * 0.20, [0.006; 2], 4, Metal, iron);
                    }
                    k.block(
                        c - v(0.085, 0.015, 0.085),
                        c + v(0.085, 0., 0.085),
                        Metal,
                        iron,
                    );
                    let cap = [(0.12, 0.20), (0.02, 0.29), (0.01, 0.31)];
                    k.turned(c, &cap, 4, 0., Metal, iron);
                    k.glow = 7.;
                    let line = [(0.012, 0.03), (0.022, 0.06), (0.002, 0.12)];
                    k.turned(c, &line, 6, 0., Plaster, GLOW);
                    k.glow = 0.;
                }
            }
            FixtureKind::Chimney => {
                k.home();
                chimney(top, site, x);
            }
            _ => {}
        }
        k.home();
        k.glow = 0.;
    }
}

fn chimney(k: &mut Kit, site: &Site, x: &Fixture) {
    let f = &site.f;
    let mut at = v(f32::from(x.cell.0) + 0.5, 0., f32::from(x.cell.1) + 0.5);
    // Right behind the fire it carries the smoke of.
    if let Some(h) = site
        .bp
        .fixtures
        .iter()
        .find(|h| h.kind == FixtureKind::Hearth)
    {
        let back = match h.facing {
            Facing::North => v(0., 0., 1.),
            Facing::South => v(0., 0., -1.),
            Facing::East => v(-1., 0., 0.),
            Facing::West => v(1., 0., 0.),
        };
        at = v(f32::from(h.cell.0) + 0.5, 0., f32::from(h.cell.1) + 0.5) + back * 0.30;
    }
    // A chimney over a low wing ends at its own roof, even if a taller
    // part of the house stands next to it.
    let was = k.up.0;
    let cell = (at.x.floor() as i8, at.z.floor() as i8);
    let cover = site
        .bp
        .upper
        .iter()
        .take_while(|up| up.cells.contains_key(&cell))
        .count();
    let setback = cover < site.bp.upper.len();
    if setback {
        k.up.0 = site.bp.rise() * cover as f32;
    }
    let high = if setback {
        f.plate + chronicles_build::storeys::BETWEEN
    } else if f.joined && !f.flat {
        f.plate + f.lift + f.deep(at.x, at.z) * f.pitch.tan()
    } else {
        f.wings
            .iter()
            .map(|w| f.ridge(w)[0].y)
            .fold(f.plate, f32::max)
            .max(f.plate + 0.5)
    };
    let top = high + 0.62;
    let low = if f.ceiling { f.plate } else { f.plate + 0.45 };
    let (s, tint) = match f.make {
        Make::Brick | Make::Modern => (Brick, Vec3::ONE),
        _ => (Rubble, Vec3::ONE),
    };
    let steps = 5;
    k.sky = 1.;
    for i in 0..steps {
        k.due(order(0.80, 0.87, i, steps));
        let (a, b) = (
            ease(low, top, i as f32 / steps as f32),
            ease(low, top, (i + 1) as f32 / steps as f32),
        );
        k.block(at + v(-0.27, a, -0.27), at + v(0.27, b, 0.27), s, tint);
    }
    k.due(0.875);
    k.block(
        at + v(-0.33, top, -0.33),
        at + v(0.33, top + 0.08, 0.33),
        Stone,
        Vec3::splat(1.05),
    );
    for sx in [-0.12, 0.12] {
        let line = [
            (0.095, 0.),
            (0.085, 0.05),
            (0.075, 0.26),
            (0.095, 0.28),
            (0.095, 0.31),
            (0.06, 0.31),
            (0.055, 0.1),
        ];
        k.turned(
            at + v(sx, top + 0.08, 0.),
            &line,
            12,
            0.,
            Clay,
            Vec3::splat(0.9),
        );
    }
    k.up.0 = was;
}
