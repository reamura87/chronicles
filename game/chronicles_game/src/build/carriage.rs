//! Carriages: an open wagon, a covered one to travel and sleep in, and the
//! coach of a king. Each is made in the parts that move for themselves: the
//! frame on the hind axle, the front axle with its pole, the body on its
//! springs, and the wheels. They stand on the ground with the middle of the
//! front axle over the origin and look along +Z.
use super::{
    kit::{Kit, roll},
    surface::Surface::{self, *},
};
use crate::ride::drive::Axles;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub(crate) enum Carriage {
    Wagon,
    Covered,
    Royal,
}

/// Where people get to on it.
pub(crate) struct Places {
    /// Where the one who drives sits, and where the feet rest.
    pub driver: [Vec3; 2],
    pub inside: [Vec3; 2],
}

impl Carriage {
    #[cfg(test)]
    pub const ALL: [Self; 3] = [Self::Wagon, Self::Covered, Self::Royal];

    pub fn axles(self) -> Axles {
        match self {
            Self::Wagon => Axles {
                base: 1.85,
                track: 0.78,
                wheels: [0.44, 0.58],
                hitch: 2.72,
                tail: 0.62,
            },
            Self::Covered => Axles {
                base: 2.05,
                track: 0.80,
                wheels: [0.45, 0.62],
                hitch: 2.74,
                tail: 0.78,
            },
            Self::Royal => Axles {
                base: 2.95,
                track: 0.80,
                wheels: [0.50, 0.80],
                hitch: 2.86,
                tail: 0.62,
            },
        }
    }

    pub fn places(self) -> Places {
        let v = Vec3::new;
        match self {
            Self::Wagon => Places {
                driver: [v(0.24, 1.46, 0.16), v(0.24, 1.04, 0.70)],
                inside: [v(0., 1.30, -1.32), v(0., 0.97, -0.82)],
            },
            Self::Covered => Places {
                driver: [v(0.24, 1.50, 0.22), v(0.24, 1.06, 0.76)],
                inside: [v(0.02, 1.34, -1.60), v(0.02, 0.99, -1.10)],
            },
            Self::Royal => Places {
                driver: [v(0.20, 1.83, 0.10), v(0.20, 1.36, 0.62)],
                inside: [v(0.24, 1.29, -2.06), v(0.24, 0.93, -1.54)],
            },
        }
    }

    /// Frame, front axle and pole, body, front wheel, hind wheel.
    pub fn parts(self) -> [Mesh; 5] {
        let kit = || Kit::new(1., false, true);
        let (mut frame, mut gear, mut body) = (kit(), kit(), kit());
        let a = self.axles();
        let look = self.look();
        gear_of(&mut gear, &a, &look);
        frame_of(&mut frame, &a, &look);
        match self {
            Self::Wagon => wagon(&mut body),
            Self::Covered => covered(&mut body),
            Self::Royal => {
                springs(&mut frame, &a);
                coach(&mut body);
            }
        }
        let [front, hind] = [0, 1].map(|k| {
            let mut w = kit();
            wheel(&mut w, a.wheels[k], 10 + 2 * k as i32, &look);
            w.mesh()
        });
        [frame.mesh(), gear.mesh(), body.mesh(), front, hind]
    }

    fn look(self) -> Look {
        match self {
            Self::Wagon => Look {
                wood: Vec3::new(0.92, 0.84, 0.76),
                iron: Vec3::splat(0.50),
                rich: false,
            },
            Self::Covered => Look {
                wood: Vec3::new(0.95, 0.52, 0.34),
                iron: Vec3::splat(0.45),
                rich: false,
            },
            Self::Royal => Look {
                wood: RED,
                iron: Vec3::splat(0.55),
                rich: true,
            },
        }
    }
}

/// Paints a part in the material all houses share.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Workshop<'w> {
    paint: Option<Res<'w, super::surface::Materials>>,
}

impl Workshop<'_> {
    pub fn ready(&self) -> bool {
        self.paint.is_some()
    }

    pub fn paint(&self, part: &mut EntityCommands) {
        if let Some(m) = &self.paint {
            part.insert(MeshMaterial3d(m.solid.clone()));
        }
    }
}

struct Look {
    wood: Vec3,
    iron: Vec3,
    rich: bool,
}

const GOLD: Vec3 = Vec3::new(2.30, 1.50, 0.42);
const RED: Vec3 = Vec3::new(0.34, 0.030, 0.030);
const CREAM: Vec3 = Vec3::new(1.08, 1.00, 0.84);

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn board(i: i32) -> Vec3 {
    let shade = 0.78 + 0.34 * roll(0xCA27, i, 3);
    v(
        shade,
        shade * (0.93 + 0.05 * roll(0xCA27, i, 4)),
        shade * 0.86,
    )
}

fn paint(k: &mut Kit, look: &Look) -> Surface {
    let _ = k;
    if look.rich { Plaster } else { Timber }
}

/// A wheel about the X axis with its middle at the origin. It is dished: the
/// spokes lean outwards to the rim.
fn wheel(k: &mut Kit, r: f32, spokes: i32, look: &Look) {
    let s = paint(k, look);
    let wide = 0.062;
    let dish = 0.045;
    let n = spokes * 3;
    let on = |i: i32, r: f32, x: f32| {
        let a = TAU * i as f32 / n as f32;
        v(x, a.sin() * r, a.cos() * r)
    };
    for i in 0..n {
        let up = (on(i, 1., 0.) + on(i + 1, 1., 0.)).normalize();
        k.beam(
            on(i, r - 0.052, dish),
            on(i + 1, r - 0.052, dish),
            wide,
            0.074,
            up,
            s,
            look.wood,
        );
        k.beam(
            on(i, r - 0.0075, dish),
            on(i + 1, r - 0.0075, dish),
            wide + 0.006,
            0.015,
            up,
            Metal,
            look.iron,
        );
        if i % 6 == 1 {
            // The bolts that hold the tyre.
            let c = on(i, r - 0.05, dish + wide * 0.5);
            k.rod(c, c + Vec3::X * 0.008, [0.010; 2], 6, Metal, look.iron);
        }
    }
    for i in 0..spokes {
        let (a, b) = (on(i * 3, 0.07, -0.005), on(i * 3, r - 0.085, dish));
        let mid = a.lerp(b, 0.30);
        k.tube(
            &[
                (a, 0.026),
                (mid, 0.021),
                (a.lerp(b, 0.75), 0.017),
                (b, 0.022),
            ],
            7,
            s,
            look.wood,
        );
        if look.rich {
            let c = a.lerp(b, 0.52);
            k.tube(
                &[
                    (c - (b - a) * 0.03, 0.021),
                    (c, 0.027),
                    (c + (b - a) * 0.03, 0.021),
                ],
                8,
                Metal,
                GOLD,
            );
        }
    }
    // The nave lies along the axle.
    k.at = Transform::from_rotation(Quat::from_rotation_z(-FRAC_PI_2));
    let line = [
        (0.052, -0.120),
        (0.072, -0.112),
        (0.080, -0.060),
        (0.096, -0.035),
        (0.098, 0.030),
        (0.078, 0.060),
        (0.062, 0.115),
        (0.050, 0.135),
        (0.046, 0.150),
        (0.002, 0.152),
    ];
    k.turned(Vec3::ZERO, &line, 16, 0., s, look.wood);
    for (r, y, h) in [
        (0.0755, -0.108, 0.026),
        (0.0825, 0.050, 0.020),
        (0.056, 0.116, 0.022),
    ] {
        let tint = if look.rich { GOLD } else { look.iron };
        k.turned(
            Vec3::Y * y,
            &[(r - 0.006, 0.), (r, 0.002), (r, h), (r - 0.012, h + 0.002)],
            16,
            0.,
            Metal,
            tint,
        );
    }
    k.home();
    if look.rich {
        let ring: Vec<_> = (0..=n).map(|i| (on(i, r - 0.092, dish), 0.0065)).collect();
        k.tube(&ring, 5, Metal, GOLD);
    }
}

fn gear_of(k: &mut Kit, a: &Axles, look: &Look) {
    let s = paint(k, look);
    let h = a.wheels[0];
    let wide = a.track - 0.05;
    k.beam(
        v(-wide, h, 0.),
        v(wide, h, 0.),
        0.085,
        0.10,
        Vec3::Y,
        s,
        look.wood,
    );
    for x in [-1., 1.] {
        k.rod(
            v(x * wide, h, 0.),
            v(x * (a.track + 0.12), h, 0.),
            [0.032, 0.026],
            8,
            Metal,
            look.iron,
        );
        // The futchells hold the pole and carry the splinter bar.
        k.beam(
            v(x * 0.20, h + 0.09, -0.42),
            v(x * 0.11, h + 0.10, 0.98),
            0.055,
            0.07,
            Vec3::Y,
            s,
            look.wood,
        );
        k.rod(
            v(x * 0.62, h + 0.02, 0.04),
            v(x * 0.62, h + 0.10, 1.00),
            [0.012; 2],
            6,
            Metal,
            look.iron,
        );
    }
    // The ring the body turns on.
    let ring: Vec<_> = (0..=24)
        .map(|i| {
            let t = TAU * i as f32 / 24.;
            (v(t.sin() * 0.30, h + 0.155, t.cos() * 0.30), 0.018)
        })
        .collect();
    k.tube(&ring, 6, Metal, look.iron);
    let bar = 1.02;
    k.beam(
        v(-0.98, h + 0.14, bar),
        v(0.98, h + 0.14, bar),
        0.06,
        0.07,
        Vec3::Y,
        s,
        look.wood,
    );
    for x in [-1., 1.] {
        // A swingletree for each horse, on its hook.
        let c = v(x * super::super::ride::drive::PAIR, h + 0.16, bar + 0.09);
        k.rod(c - Vec3::Z * 0.10, c, [0.012; 2], 6, Metal, look.iron);
        k.tube(
            &[
                (c - Vec3::X * 0.33, 0.017),
                (c, 0.030),
                (c + Vec3::X * 0.33, 0.017),
            ],
            8,
            s,
            look.wood,
        );
        for y in [-1., 1.] {
            let e = c + Vec3::X * 0.33 * y;
            k.tube(
                &[(e - Vec3::X * 0.02, 0.021), (e + Vec3::X * 0.02, 0.021)],
                8,
                Metal,
                look.iron,
            );
        }
    }
    let tip = a.hitch + 1.05;
    let line: Vec<_> = (0..=10)
        .map(|i| {
            let t = i as f32 / 10.;
            (
                v(0., h + 0.10 + 0.42 * t * t, -0.35 + (tip + 0.35) * t),
                0.050 - 0.020 * t,
            )
        })
        .collect();
    k.tube(&line, 9, s, look.wood);
    let end = line[10].0;
    let metal = if look.rich { GOLD } else { look.iron };
    k.tube(
        &[
            (end - Vec3::Z * 0.10, 0.035),
            (end + Vec3::Z * 0.02, 0.036),
            (end + Vec3::Z * 0.05, 0.018),
        ],
        9,
        Metal,
        metal,
    );
    let hook: Vec<_> = (0..=8)
        .map(|i| {
            let t = i as f32 / 8. * PI;
            (end + v(0., 0.05 + 0.045 * t.sin(), 0.05 * t.cos()), 0.007)
        })
        .collect();
    k.tube(&hook, 6, Metal, metal);
}

fn frame_of(k: &mut Kit, a: &Axles, look: &Look) {
    let s = paint(k, look);
    let (h, z) = (a.wheels[1], -a.base);
    let wide = a.track - 0.05;
    k.beam(
        v(-wide, h, z),
        v(wide, h, z),
        0.095,
        0.11,
        Vec3::Y,
        s,
        look.wood,
    );
    for x in [-1., 1.] {
        k.rod(
            v(x * wide, h, z),
            v(x * (a.track + 0.12), h, z),
            [0.034, 0.027],
            8,
            Metal,
            look.iron,
        );
    }
    let front = a.wheels[0] + 0.20;
    if look.rich {
        // Two bent perches, so that the front wheels can pass under them.
        for x in [-0.30, 0.30] {
            let line: Vec<_> = (0..=14)
                .map(|i| {
                    let t = i as f32 / 14.;
                    let y = front + (h - 0.02 - front) * t - 0.16 * (PI * t).sin().powi(2);
                    (v(x, y, z * t), 0.040)
                })
                .collect();
            k.tube(&line, 8, s, look.wood);
            let trim: Vec<_> = line
                .iter()
                .map(|(p, _)| (*p + Vec3::Y * 0.040, 0.010))
                .collect();
            k.tube(&trim, 5, Metal, GOLD);
        }
    } else {
        k.beam(
            v(0., front - 0.02, 0.10),
            v(0., h, z - 0.10),
            0.09,
            0.09,
            Vec3::Y,
            s,
            look.wood,
        );
        for x in [-0.45, 0.45] {
            k.beam(
                v(0., front - 0.06, -0.55),
                v(x, h, z),
                0.05,
                0.05,
                Vec3::Y,
                s,
                look.wood,
            );
        }
        // Bolsters under the floor.
        for (y, z) in [(front, 0.), (h + 0.13, z)] {
            k.beam(
                v(-0.60, y + 0.06, z),
                v(0.60, y + 0.06, z),
                0.10,
                0.16,
                Vec3::Y,
                s,
                look.wood,
            );
        }
        k.rod(
            v(0.52, h - 0.10, z + 0.30),
            v(0.62, front + 0.62, z + 0.75),
            [0.013; 2],
            6,
            Metal,
            look.iron,
        );
    }
}

fn sack(k: &mut Kit, at: Vec3, seed: u64) {
    let c = 0.85 + 0.25 * roll(seed, 1, 1);
    let tint = v(c, c * 0.88, c * 0.66);
    let line = [
        (0.04, 0.),
        (0.17, 0.02),
        (0.215, 0.14),
        (0.205, 0.30),
        (0.150, 0.42),
        (0.052, 0.475),
        (0.045, 0.490),
        (0.085, 0.560),
        (0.03, 0.555),
    ];
    k.stand(at, TAU * roll(seed, 1, 2));
    k.turned(Vec3::ZERO, &line, 12, 0., Cloth, tint);
    k.turned(
        Vec3::Y * 0.470,
        &[(0.050, 0.), (0.058, 0.010), (0.050, 0.022)],
        10,
        0.,
        Thatch,
        Vec3::splat(0.8),
    );
    k.home();
}

fn barrel(k: &mut Kit, at: Vec3, size: f32) {
    let line = [
        (0.02, 0.),
        (0.21, 0.),
        (0.255, 0.18),
        (0.268, 0.33),
        (0.255, 0.48),
        (0.21, 0.66),
        (0.19, 0.66),
        (0.18, 0.62),
        (0.01, 0.62),
    ];
    let line = line.map(|(r, y)| (r * size, y * size));
    k.turned(at, &line, 18, 0., Timber, v(0.86, 0.72, 0.56));
    for (y, r) in [(0.05, 0.228), (0.17, 0.256), (0.46, 0.260), (0.59, 0.232)] {
        let r = r * size;
        k.turned(
            at + Vec3::Y * y * size,
            &[
                (r - 0.004, 0.),
                (r + 0.004, 0.002),
                (r + 0.004, 0.032),
                (r - 0.004, 0.034),
            ],
            18,
            0.,
            Metal,
            Vec3::splat(0.5),
        );
    }
}

/// A lantern that hangs from its ring.
fn lantern(k: &mut Kit, at: Vec3, metal: Vec3, size: f32) {
    let line = [(0.05, 0.), (0.055, 0.01), (0.055, 0.03), (0.045, 0.035)];
    let scaled = |l: &[(f32, f32)]| -> Vec<(f32, f32)> {
        l.iter().map(|(r, y)| (r * size, y * size)).collect()
    };
    k.turned(at, &scaled(&line), 6, 0., Metal, metal);
    let top = [
        (0.058, 0.150),
        (0.060, 0.160),
        (0.030, 0.200),
        (0.012, 0.212),
        (0.012, 0.230),
    ];
    k.turned(at, &scaled(&top), 6, 0., Metal, metal);
    for i in 0..6 {
        let a = TAU * i as f32 / 6.;
        let p = v(a.sin(), 0., a.cos()) * 0.048 * size;
        k.rod(
            at + p + Vec3::Y * 0.03 * size,
            at + p + Vec3::Y * 0.155 * size,
            [0.004 * size; 2],
            4,
            Metal,
            metal,
        );
    }
    k.glow = 1.6;
    k.turned(
        at + Vec3::Y * 0.035 * size,
        &scaled(&[(0.004, 0.), (0.016, 0.02), (0.014, 0.05), (0.002, 0.10)]),
        8,
        0.,
        Plaster,
        v(1.6, 0.92, 0.34),
    );
    k.glow = 0.;
}

/// The bed of a wagon: floor, seat and foot board.
fn bed(k: &mut Kit, floor: f32, from: f32, to: f32, wood: Vec3) {
    for i in 0..7 {
        let x = -0.54 + 0.18 * i as f32;
        k.beam(
            v(x, floor, from),
            v(x, floor, to),
            0.172,
            0.036,
            Vec3::Y,
            Timber,
            board(i),
        );
    }
    for i in 0..4 {
        let z = from + (to - from) * (0.06 + 0.29 * i as f32);
        k.beam(
            v(-0.66, floor - 0.05, z),
            v(0.66, floor - 0.05, z),
            0.07,
            0.065,
            Vec3::Y,
            Timber,
            wood,
        );
    }
}

fn sides(k: &mut Kit, floor: f32, from: f32, to: f32, rows: &[f32], wood: Vec3) {
    let high = rows.last().copied().unwrap_or(0.) + 0.09;
    let out = |x: f32, h: f32| x * (0.655 + 0.20 * h);
    for x in [-1., 1.] {
        let up = v(x * 0.20, 1., 0.).normalize();
        for (i, h) in rows.iter().enumerate() {
            let (a, b) = (v(out(x, *h), floor + h, from), v(out(x, *h), floor + h, to));
            k.beam(a, b, 0.026, 0.165, up, Timber, board(20 + i as i32) * wood);
        }
        for i in 0..5 {
            let z = from + (to - from) * (0.03 + 0.235 * i as f32);
            let (a, b) = (
                v(out(x, 0.) + x * 0.028, floor - 0.06, z),
                v(out(x, high) + x * 0.028, floor + high, z),
            );
            k.beam(a, b, 0.055, 0.032, Vec3::X * x, Timber, wood * 0.9);
            for h in rows {
                let c = v(out(x, *h) + x * 0.046, floor + h, z);
                k.rod(
                    c,
                    c + Vec3::X * x * 0.008,
                    [0.010; 2],
                    6,
                    Metal,
                    Vec3::splat(0.4),
                );
            }
        }
    }
    for z in [from, to] {
        for (i, h) in rows.iter().enumerate() {
            let x = 0.655 + 0.20 * h;
            k.beam(
                v(-x, floor + h, z),
                v(x, floor + h, z),
                0.026,
                0.165,
                Vec3::Y,
                Timber,
                board(30 + i as i32) * wood,
            );
        }
    }
}

fn bench(k: &mut Kit, seat: f32, z: f32, floor: f32, wood: Vec3) {
    k.beam(
        v(-0.60, seat - 0.022, z),
        v(0.60, seat - 0.022, z),
        0.36,
        0.040,
        Vec3::Y,
        Timber,
        wood,
    );
    k.beam(
        v(-0.58, seat + 0.24, z - 0.22),
        v(0.58, seat + 0.24, z - 0.22),
        0.024,
        0.13,
        v(0., 1., -0.2).normalize(),
        Timber,
        wood,
    );
    for x in [-0.52, 0.52] {
        k.beam(
            v(x, floor, z),
            v(x, seat - 0.03, z),
            0.05,
            0.30,
            Vec3::Z,
            Timber,
            wood * 0.9,
        );
        k.beam(
            v(x, seat - 0.05, z - 0.18),
            v(x, seat + 0.30, z - 0.235),
            0.045,
            0.030,
            Vec3::Z,
            Timber,
            wood * 0.9,
        );
    }
    // A folded blanket, since the way is long.
    let cloth = v(0.62, 0.16, 0.11);
    k.sheet(
        [14, 8],
        Vec2::new(1.0, 0.42),
        |s, t| {
            let (x, u) = ((s - 0.5) * 1.04, (t - 0.5) * 2.);
            let fall = (u.abs() - 0.84).max(0.) * 0.35;
            v(
                x,
                seat + 0.014 + 0.006 * (x * 17. + u * 4.).sin() - fall,
                z - u * 0.195,
            )
        },
        Cloth,
        |_, t| {
            if (t * 6.) as i32 % 3 == 1 {
                v(0.95, 0.72, 0.34)
            } else {
                cloth
            }
        },
    );
}

fn footboard(k: &mut Kit, floor: f32, z: f32, wood: Vec3) {
    let up = v(0., 0.90, 0.42).normalize();
    for i in 0..3 {
        let t = i as f32;
        let c = v(0., floor + 0.02 + 0.055 * t, z + 0.13 * t);
        k.beam(
            c - Vec3::X * 0.60,
            c + Vec3::X * 0.60,
            0.122,
            0.028,
            up,
            Timber,
            board(50 + i) * wood,
        );
    }
    for x in [-0.5, 0.5] {
        k.beam(
            v(x, floor - 0.04, z - 0.25),
            v(x, floor + 0.13, z + 0.32),
            0.05,
            0.05,
            Vec3::Y,
            Timber,
            wood,
        );
    }
}

fn wagon(k: &mut Kit) {
    let wood = v(1., 0.93, 0.84);
    let floor = 0.92;
    bed(k, floor, 0.62, -2.42, wood);
    sides(k, floor, 0.40, -2.42, &[0.115, 0.300], wood);
    footboard(k, floor, 0.62, wood);
    bench(k, 1.46, 0.13, floor, wood);
    // Hay with a cloth thrown over it, sacks, a barrel and a cask.
    for i in 0..9 {
        let r = |n| roll(0xAA, i, n);
        k.stone(
            v(
                (r(1) - 0.5) * 0.72,
                floor + 0.12 + 0.10 * r(2),
                -0.45 - 0.30 * r(3),
            ),
            v(0.24, 0.14, 0.22),
            0xAA ^ i as u64,
            Thatch,
            v(1.1, 1.0, 0.72),
        );
    }
    // Somebody can sit on this chest.
    k.block(
        v(-0.44, floor + 0.018, -1.52),
        v(0.44, 1.255, -1.12),
        Timber,
        v(0.70, 0.55, 0.42),
    );
    for x in [-0.30, 0.30] {
        k.block(
            v(x - 0.025, floor + 0.016, -1.527),
            v(x + 0.025, 1.262, -1.113),
            Metal,
            Vec3::splat(0.42),
        );
    }
    k.sheet(
        [12, 8],
        Vec2::new(0.9, 0.42),
        |s, t| {
            v(
                (s - 0.5) * 0.90,
                1.268 + 0.010 * (s * 19.).sin() * (t * 9.).cos(),
                -1.11 - 0.42 * t,
            )
        },
        Hide,
        |_, _| v(0.95, 0.86, 0.72),
    );
    barrel(k, v(-0.34, floor + 0.018, -1.90), 0.88);
    barrel(k, v(0.28, floor + 0.018, -2.12), 0.66);
    for (i, p) in [v(0.36, 0., -1.72), v(0.02, 0., -1.80), v(-0.10, 0., -2.16)]
        .into_iter()
        .enumerate()
    {
        sack(k, p.with_y(floor + 0.018), 7 + i as u64);
    }
    lantern(k, v(0.80, 1.24, 0.30), Vec3::splat(0.6), 1.);
    k.rod(
        v(0.72, 1.20, 0.40),
        v(0.80, 1.49, 0.30),
        [0.008; 2],
        5,
        Metal,
        Vec3::splat(0.5),
    );
}

fn covered(k: &mut Kit) {
    let wood = v(0.88, 0.62, 0.42);
    let floor = 0.94;
    let (from, to) = (0.02, -2.72);
    bed(k, floor, 0.66, to, wood);
    sides(
        k,
        floor,
        from,
        to,
        &[0.115, 0.300, 0.485],
        v(0.42, 0.62, 0.60),
    );
    footboard(k, floor, 0.68, wood);
    bench(k, 1.50, 0.20, floor, wood);
    // Hoops of ash and the canvas over them.
    let rim = floor + 0.56;
    let arch = |t: f32, r: f32| {
        // Upright at the sides and round on top.
        let a = PI * t;
        let x = a.cos();
        v(
            x.signum() * x.abs().powf(0.72) * 0.775 * r,
            rim + 1.10 * a.sin().max(0.).powf(0.80) * r,
            0.,
        )
    };
    const HOOPS: i32 = 6;
    for i in 0..HOOPS {
        let z = from - 0.03 + (to - from + 0.06) * i as f32 / (HOOPS - 1) as f32;
        let line: Vec<_> = (0..=20)
            .map(|j| (arch(j as f32 / 20., 0.985) + Vec3::Z * z, 0.017))
            .collect();
        k.tube(&line, 6, Timber, v(0.95, 0.82, 0.62));
    }
    let stained = |s: f32, t: f32| {
        let low = (1. - 3.5 * s.min(1. - s)).max(0.);
        let c = 1.10 - 0.26 * low - 0.10 * roll(0x51, (s * 9.) as i32, (t * 14.) as i32);
        v(c, c * 0.95, c * 0.82)
    };
    let skin = |s: f32, t: f32| {
        // The canvas hangs in a little between two hoops, and flaps out a
        // little over the seat and behind.
        let bay = (PI * t * (HOOPS - 1) as f32).sin().powi(2);
        let crown = (PI * s).sin();
        let fold = 0.004 * (t * 93. + s * 7.).sin() * (1. - crown) + 0.003 * (s * 61.).sin();
        let past = |x: f32| (x / 0.06).clamp(0., 1.);
        let lip = 0.17 * crown * past(0.06 - t) - 0.10 * crown * past(t - 0.94);
        arch(s, 1.012 - 0.035 * bay + fold) + Vec3::Z * (from + (to - from) * t + lip)
    };
    k.sheet([36, 60], Vec2::new(9.5, 9.8), skin, Cloth, stained);
    // Drawn together behind, with an opening to look out of.
    k.sheet(
        [48, 8],
        Vec2::new(11., 1.7),
        |s, t| {
            let edge = skin(s, 1.);
            let hole = v(
                (PI * s).cos() * 0.25,
                rim + 0.42 + 0.32 * (PI * s).sin(),
                to + 0.05,
            );
            let pleat = 0.018 * (s * 150.).sin() * t;
            edge.lerp(hole, t) + Vec3::Z * (pleat - 0.05 * (PI * t).sin())
        },
        Cloth,
        |s, t| stained(s, 1.) * (1. - 0.16 * t),
    );
    let ring: Vec<_> = (0..=20)
        .map(|i| {
            let s = i as f32 / 20.;
            (
                v(
                    (PI * s).cos() * 0.25,
                    rim + 0.42 + 0.32 * (PI * s).sin(),
                    to + 0.045,
                ),
                0.010,
            )
        })
        .collect();
    k.tube(&ring, 6, Thatch, Vec3::splat(0.95));
    // Ropes that tie it down.
    for i in 0..HOOPS {
        let z = from - 0.02 + (to - from + 0.04) * i as f32 / (HOOPS - 1) as f32;
        for x in [-1., 1.] {
            k.rod(
                v(x * 0.790, rim + 0.10, z),
                v(x * 0.80, floor + 0.32, z + 0.06),
                [0.007; 2],
                5,
                Thatch,
                Vec3::splat(0.85),
            );
        }
    }
    // A home on wheels: a chest to sit on, a bed of furs, pots and water.
    k.block(
        v(-0.40, floor + 0.018, -1.84),
        v(0.44, 1.295, -1.40),
        Timber,
        v(0.62, 0.42, 0.28),
    );
    k.sheet(
        [12, 6],
        Vec2::new(0.86, 0.46),
        |s, t| {
            v(
                0.02 + (s - 0.5) * 0.86,
                1.308 + 0.010 * (s * 15.).cos() * (t * 7.).sin(),
                -1.39 - 0.46 * t,
            )
        },
        Cloth,
        |s, _| {
            if (s * 9.) as i32 % 2 == 0 {
                v(0.20, 0.30, 0.46)
            } else {
                v(0.80, 0.70, 0.50)
            }
        },
    );
    k.sheet(
        [16, 12],
        Vec2::new(1.1, 0.8),
        |s, t| {
            let (x, z) = ((s - 0.5) * 2., (t - 0.5) * 2.);
            let h = 0.20 * (1. - x.powi(4)).max(0.) * (1. - z.powi(4)).max(0.);
            v(
                x * 0.58,
                floor + 0.02 + h + 0.012 * (x * 13. + z * 9.).sin(),
                -2.28 - z * 0.36,
            )
        },
        Hide,
        |_, _| v(0.86, 0.72, 0.58),
    );
    barrel(k, v(-0.955, floor - 0.20, -1.00), 0.60);
    for y in [0., 0.27] {
        k.beam(
            v(-0.72, floor - 0.12 + y, -1.17),
            v(-1.10, floor - 0.12 + y, -1.17),
            0.03,
            0.03,
            Vec3::Y,
            Metal,
            Vec3::splat(0.4),
        );
        k.beam(
            v(-0.72, floor - 0.12 + y, -0.83),
            v(-1.10, floor - 0.12 + y, -0.83),
            0.03,
            0.03,
            Vec3::Y,
            Metal,
            Vec3::splat(0.4),
        );
    }
    k.beam(
        v(-0.76, floor - 0.22, -1.00),
        v(-1.13, floor - 0.22, -1.00),
        0.36,
        0.03,
        Vec3::Y,
        Timber,
        wood,
    );
    k.turned(
        v(0.905, floor - 0.02, -1.95),
        &[
            (0.02, 0.),
            (0.10, 0.01),
            (0.135, 0.09),
            (0.12, 0.17),
            (0.13, 0.18),
            (0.115, 0.175),
        ],
        14,
        0.,
        Metal,
        Vec3::splat(0.34),
    );
    k.rod(
        v(0.86, floor + 0.36, -1.95),
        v(0.905, floor + 0.16, -1.95),
        [0.006; 2],
        5,
        Metal,
        Vec3::splat(0.4),
    );
    sack(k, v(0.42, floor + 0.018, -0.42), 21);
    sack(k, v(-0.36, floor + 0.018, -0.50), 22);
    lantern(k, v(0.70, 1.62, 0.24), Vec3::splat(0.6), 1.05);
    k.rod(
        v(0.755, 1.64, 0.02),
        v(0.70, 1.88, 0.24),
        [0.008; 2],
        5,
        Metal,
        Vec3::splat(0.5),
    );
}

/// The bent iron that a coach hangs from, and its leather.
fn springs(k: &mut Kit, a: &Axles) {
    for x in [-1., 1.] {
        for (z, h, way) in [
            (-0.10, a.wheels[0] + 0.22, 1.),
            (-a.base + 0.02, a.wheels[1] + 0.05, -1.),
        ] {
            let mut line = Vec::new();
            for i in 0..=16 {
                let t = i as f32 / 16.;
                let w = -0.5 + 3.75 * t;
                let r = 0.225 - 0.030 * t;
                line.push((
                    v(
                        x * 0.52,
                        h + 0.26 - r * w.cos(),
                        z + way * (0.02 + r * w.sin()),
                    ),
                    0.024 - 0.008 * t,
                ));
            }
            k.tube(&line, 7, Metal, GOLD * 0.9);
            k.beam(
                v(x * 0.52, h - 0.04, z),
                v(x * 0.30, h - 0.06, z),
                0.07,
                0.06,
                Vec3::Y,
                Plaster,
                RED,
            );
            // The strap from its end down to the body.
            let end = line[16].0;
            let to = if way > 0. {
                v(x * 0.46, 1.045, -0.66)
            } else {
                v(x * 0.46, 1.045, -2.50)
            };
            k.beam(end, to, 0.050, 0.014, Vec3::Y, Hide, v(0.30, 0.17, 0.11));
        }
    }
    // The board for the footmen, with a rail to hold on to.
    let z = -a.base - 0.34;
    k.beam(
        v(-0.46, 0.99, z),
        v(0.46, 0.99, z),
        0.36,
        0.045,
        Vec3::Y,
        Plaster,
        RED,
    );
    for x in [-0.40, 0.40] {
        k.beam(
            v(x, a.wheels[1], -a.base),
            v(x, 0.97, z),
            0.05,
            0.06,
            Vec3::Y,
            Plaster,
            RED,
        );
    }
    k.rod(
        v(-0.47, 1.0, z - 0.185),
        v(0.47, 1.0, z - 0.185),
        [0.013; 2],
        7,
        Metal,
        GOLD,
    );
}

/// A line that rolls itself up, as carvers cut it.
fn scroll(k: &mut Kit, at: Vec3, along: Vec3, up: Vec3, size: f32) {
    let line: Vec<_> = (0..=26)
        .map(|i| {
            let t = i as f32 / 26.;
            let a = 0.4 + 9.0 * t;
            let r = size * (1. - t).powf(0.8) * 0.5;
            (
                at + along * (a.cos() * r + 0.10 * size * (1. - t)) + up * a.sin() * r,
                0.0085 * (1.25 - 0.75 * t) * (size / 0.14).sqrt(),
            )
        })
        .collect();
    k.tube(&line, 6, Metal, GOLD);
}

fn coach(k: &mut Kit) {
    // From the front of the cabin to its back, seen from the side.
    let (zf, zb) = (-0.78, -2.42);
    let belt = 1.54;
    let eaves = 2.34;
    let z_at = |s: f32| zf + (zb - zf) * s;
    let hull = |s: f32| 0.90 + 0.30 * (2. * s - 1.).abs().powf(2.6);
    // It grows wider up to the belt, and narrower again under the roof.
    let wide = |y: f32| {
        let low = ((y - 0.90) / (belt - 0.90)).clamp(0., 1.);
        let high = ((y - belt) / (eaves - belt)).clamp(0., 1.);
        0.45 + 0.205 * (low * FRAC_PI_2).sin() - 0.055 * high
    };
    let red = |_: f32, _: f32| RED;
    for x in [-1., 1.] {
        k.sheet(
            [30, 14],
            Vec2::new(1.64, 0.7),
            |s, t| {
                let s = if x > 0. { 1. - s } else { s };
                let y = hull(s) + (belt - hull(s)) * t;
                v(x * wide(y), y, z_at(s))
            },
            Plaster,
            red,
        );
    }
    for (z, s, way) in [(zf, 0., 1.), (zb, 1., -1.)] {
        k.sheet(
            [16, 10],
            Vec2::new(1.3, 0.4),
            |u, t| {
                let y = hull(s) + (belt - hull(s)) * t;
                let x = (u - 0.5) * 2. * way;
                v(x * wide(y), y, z + way * 0.035 * (1. - x * x))
            },
            Plaster,
            red,
        );
    }
    k.sheet(
        [8, 30],
        Vec2::new(0.9, 1.64),
        |u, s| v((u - 0.5) * 2. * wide(hull(s)), hull(s), z_at(s)),
        Timber,
        |_, _| v(0.35, 0.16, 0.12),
    );
    // Above the belt: posts, panels and windows with the door between them.
    let doors = [0.335, 0.665];
    let panel = |k: &mut Kit, x: f32, a: f32, b: f32, y: [f32; 2], out: f32| {
        k.sheet(
            [4, 6],
            Vec2::new((b - a) * 1.64, y[1] - y[0]),
            |s, t| {
                let s = if x > 0. {
                    b + (a - b) * s
                } else {
                    a + (b - a) * s
                };
                let y = y[0] + (y[1] - y[0]) * t;
                v(x * (wide(y) + out), y, z_at(s))
            },
            Plaster,
            red,
        );
    };
    let (sill, lintel) = (belt + 0.07, eaves - 0.10);
    for x in [-1., 1.] {
        for y in [[belt, sill], [lintel, eaves]] {
            panel(k, x, 0., 1., y, 0.);
        }
        for (a, b) in [(0., 0.055), (0.285, 0.375), (0.625, 0.715), (0.945, 1.)] {
            panel(k, x, a, b, [sill, lintel], 0.);
        }
        // Gilded frames round the three windows.
        for (a, b) in [(0.055, 0.285), (0.375, 0.625), (0.715, 0.945)] {
            let at = |s: f32, y: f32| v(x * (wide(y) + 0.006), y, z_at(s));
            let r = 0.03;
            let mut line = Vec::new();
            for (s, y, from) in [
                (b, lintel, 0.),
                (a, lintel, 1.),
                (a, sill, 2.),
                (b, sill, 3.),
            ] {
                for i in 0..=4 {
                    let w = (from + i as f32 / 4.) * FRAC_PI_2;
                    let (cs, cy) = (
                        if s == a { a + r / 1.64 } else { b - r / 1.64 },
                        if y == sill { sill + r } else { lintel - r },
                    );
                    line.push((at(cs + w.cos() * r / 1.64, cy + w.sin() * r), 0.012));
                }
            }
            line.push(line[0]);
            k.tube(&line, 6, Metal, GOLD);
            // Velvet, drawn aside and tied.
            for way in [-1., 1.] {
                let (near, mid) = (if way < 0. { a } else { b }, (a + b) * 0.5);
                k.sheet(
                    [16, 10],
                    Vec2::new(0.2, 0.7),
                    |s, t| {
                        let tied = 1. - 0.62 * (PI * (t * 0.86 + 0.02)).sin().powi(2) - 0.25 * t;
                        let z = near + (mid - near) * 0.62 * s * tied;
                        let y = lintel + 0.02 - (lintel - sill + 0.05) * t;
                        v(x * (wide(y) - 0.030 - 0.010 * (s * 34.).sin()), y, z_at(z))
                    },
                    Cloth,
                    |_, _| v(0.52, 0.035, 0.05),
                );
            }
        }
        // The door: its seam, a handle, a step and the arms of the house.
        for s in doors {
            let line: Vec<_> = (0..=14)
                .map(|i| {
                    let y = hull(s) + 0.03 + (eaves - 0.04 - hull(s)) * i as f32 / 14.;
                    (v(x * (wide(y) + 0.004), y, z_at(s)), 0.008)
                })
                .collect();
            k.tube(&line, 5, Metal, GOLD);
        }
        let handle = v(x * (wide(1.47) + 0.022), 1.47, z_at(0.615));
        k.tube(
            &[
                (handle - Vec3::Z * 0.05, 0.008),
                (handle, 0.013),
                (handle + Vec3::Z * 0.05, 0.008),
            ],
            8,
            Metal,
            GOLD,
        );
        let c = v(x * (wide(1.24) + 0.006), 1.235, z_at(0.5));
        let flat = Quat::from_rotation_z(-x * (FRAC_PI_2 - 0.16));
        k.at = Transform::from_translation(c).with_rotation(flat);
        k.turned(
            Vec3::ZERO,
            &[
                (0.150, 0.),
                (0.156, 0.010),
                (0.146, 0.016),
                (0.138, 0.010),
                (0.001, 0.013),
            ],
            28,
            0.,
            Metal,
            GOLD,
        );
        k.turned(
            Vec3::Y * 0.004,
            &[(0.134, 0.006), (0.128, 0.014), (0.001, 0.016)],
            28,
            0.,
            Plaster,
            v(0.07, 0.10, 0.38),
        );
        k.home();
        let on = |a: f32, b: f32| c + v(x * 0.024 + x * b * 0.16, b, a);
        // A lily.
        for (way, lean) in [(0., 0.), (1., 0.055), (-1., 0.055)] {
            let line: Vec<_> = (0..=8)
                .map(|i| {
                    let t = i as f32 / 8.;
                    let r = 0.004 + 0.015 * (PI * t.powf(0.8)).sin();
                    (
                        on(
                            way * lean * (PI * t * 0.9).sin(),
                            -0.055 + 0.14 * t * (1. - 0.25 * way.abs()),
                        ),
                        r,
                    )
                })
                .collect();
            k.tube(&line, 6, Metal, GOLD);
        }
        k.rod(
            on(-0.045, -0.018),
            on(0.045, -0.018),
            [0.008; 2],
            6,
            Metal,
            GOLD,
        );
        for way in [-1., 1.] {
            for (s, y, size) in [
                (0.5 + way * 0.255, 1.30, 0.20),
                (0.5 + way * 0.36, 1.38, 0.13),
                (0.5 + way * 0.20, 1.16, 0.10),
            ] {
                let p = v(x * (wide(y) + 0.008), y, z_at(s));
                scroll(k, p, Vec3::Z * -way, v(x * 0.14, 1., 0.).normalize(), size);
            }
        }
        k.beam(
            v(x * 0.53, 0.70, z_at(0.42)),
            v(x * 0.53, 0.70, z_at(0.58)),
            0.17,
            0.022,
            Vec3::Y,
            Metal,
            GOLD,
        );
        for s in [0.43, 0.57] {
            k.rod(
                v(x * 0.50, 0.70, z_at(s)),
                v(x * 0.44, 0.93, z_at(s)),
                [0.010; 2],
                6,
                Metal,
                GOLD,
            );
        }
        // Mouldings along the whole side.
        for (f, r) in [(0_u8, 0.020), (1, 0.014), (2, 0.024)] {
            let line: Vec<_> = (0..=30)
                .map(|i| {
                    let s = i as f32 / 30.;
                    let y = match f {
                        0 => hull(s),
                        1 => belt,
                        _ => eaves,
                    };
                    (
                        v(
                            x * (wide(y) + if f == 2 { 0.02 } else { 0.004 }),
                            y,
                            z_at(s),
                        ),
                        r,
                    )
                })
                .collect();
            k.tube(&line, 7, Metal, GOLD);
        }
    }
    // Front and back above the belt.
    for (z, way) in [(zf, 1.), (zb, -1.)] {
        let bow = |x: f32| way * 0.035 * (1. - x * x);
        let face = |k: &mut Kit, a: f32, b: f32, y: [f32; 2]| {
            k.sheet(
                [6, 6],
                Vec2::new((b - a) * 0.6, y[1] - y[0]),
                |u, t| {
                    let x = (a + (b - a) * u) * way;
                    let y = y[0] + (y[1] - y[0]) * t;
                    v(x * wide(y), y, z + bow(x))
                },
                Plaster,
                red,
            );
        };
        face(k, -1., 1., [belt, sill]);
        face(k, -1., 1., [lintel, eaves]);
        face(k, -1., -0.72, [sill, lintel]);
        face(k, 0.72, 1., [sill, lintel]);
        if way < 0. {
            face(k, -0.72, 0.72, [sill, lintel]);
        }
        for y in [belt, eaves] {
            let line: Vec<_> = (0..=12)
                .map(|i| {
                    let x = (i as f32 / 6. - 1.) * 1.0;
                    (
                        v(x * (wide(y) + 0.01), y, z + bow(x) + way * 0.012),
                        if y == belt { 0.014 } else { 0.024 },
                    )
                })
                .collect();
            k.tube(&line, 7, Metal, GOLD);
        }
        for x in [-1., 1.] {
            let line: Vec<_> = (0..=12)
                .map(|i| {
                    let y = 1.18 + (eaves - 1.18) * i as f32 / 12.;
                    (v(x * (wide(y) + 0.004), y, z + way * 0.006), 0.017)
                })
                .collect();
            k.tube(&line, 7, Metal, GOLD);
        }
    }
    // The roof, a little domed, with balls at the corners and a crown.
    k.sheet(
        [20, 24],
        Vec2::new(1.4, 1.8),
        |u, s| {
            let (x, z) = ((u - 0.5) * 2., (s - 0.5) * 2.);
            let dome = (1. - x.abs().powf(3.)).max(0.) * (1. - z.abs().powf(3.5)).max(0.);
            v(
                x * 0.655,
                eaves + 0.012 + 0.15 * dome.powf(0.6),
                (zf + zb) * 0.5 - z * (zf - zb) * 0.5 * 1.045,
            )
        },
        Hide,
        |_, _| v(0.20, 0.050, 0.045),
    );
    for x in [-1., 1.] {
        for z in [zf, zb] {
            let c = v(x * 0.625, eaves + 0.015, z);
            k.turned(
                c,
                &[
                    (0.040, 0.),
                    (0.045, 0.012),
                    (0.020, 0.030),
                    (0.016, 0.050),
                    (0.040, 0.085),
                    (0.044, 0.110),
                    (0.026, 0.145),
                    (0.009, 0.165),
                    (0.006, 0.215),
                    (0.001, 0.225),
                ],
                12,
                0.,
                Metal,
                GOLD,
            );
        }
    }
    let c = v(0., eaves + 0.150, (zf + zb) * 0.5);
    k.turned(
        c,
        &[
            (0.150, 0.),
            (0.158, 0.010),
            (0.150, 0.028),
            (0.152, 0.050),
            (0.158, 0.060),
            (0.146, 0.064),
            (0.140, 0.010),
        ],
        28,
        0.,
        Metal,
        GOLD,
    );
    k.turned(
        c + Vec3::Y * 0.02,
        &[(0.135, 0.), (0.128, 0.09), (0.085, 0.15), (0.004, 0.165)],
        20,
        0.,
        Cloth,
        v(0.55, 0.03, 0.05),
    );
    for i in 0..8 {
        let a = TAU * i as f32 / 8.;
        let d = v(a.sin(), 0., a.cos());
        let line: Vec<_> = (0..=9)
            .map(|j| {
                let t = j as f32 / 9.;
                let r = 0.150 * (1. - t.powi(3)) + 0.025 * (PI * t).sin();
                (
                    c + d * r + Vec3::Y * (0.055 + 0.165 * (t * FRAC_PI_2).sin()),
                    0.0085,
                )
            })
            .collect();
        k.tube(&line, 6, Metal, GOLD);
        k.stone(
            c + d * 0.158 + Vec3::Y * 0.030,
            Vec3::splat(0.014),
            i as u64,
            Glass,
            if i % 2 == 0 {
                v(1.6, 0.1, 0.1)
            } else {
                v(0.1, 0.5, 1.8)
            },
        );
    }
    k.turned(
        c + Vec3::Y * 0.215,
        &[
            (0.004, 0.),
            (0.028, 0.014),
            (0.028, 0.040),
            (0.008, 0.056),
            (0.006, 0.105),
            (0.001, 0.108),
        ],
        12,
        0.,
        Metal,
        GOLD,
    );
    k.rod(
        c + v(-0.024, 0.298, 0.),
        c + v(0.024, 0.298, 0.),
        [0.006; 2],
        6,
        Metal,
        GOLD,
    );
    // Within: silk, buttoned velvet and a floor.
    k.sky = 0.72;
    k.block(
        v(-0.44, 0.905, zb + 0.10),
        v(0.44, 0.930, zf - 0.10),
        Cloth,
        v(0.42, 0.05, 0.06),
    );
    for (z, way) in [(zb, 1.), (zf, -1.)] {
        k.block(
            v(-0.56, 0.93, z.min(z + way * 0.52)),
            v(0.56, 1.17, z.max(z + way * 0.52)),
            Plaster,
            RED * 0.7,
        );
        for (h, along) in [(0., true), (1., false)] {
            k.sheet(
                [32, 16],
                Vec2::new(1.16, 0.56),
                |s, t| {
                    let x = (s - 0.5) * 2. * way;
                    let puff = 0.020 * ((s * 7. * PI).sin() * (t * 4. * PI).sin()).abs().sqrt();
                    let edge = (1. - (2. * t - 1.).abs().powi(6)) * (1. - x.abs().powi(12));
                    if along {
                        v(
                            x * 0.57,
                            1.18 + 0.085 * edge.max(0.).powf(0.35) + puff + h,
                            z + way * (0.54 - 0.52 * t),
                        )
                    } else {
                        v(
                            x * 0.57,
                            1.26 + 0.58 * t,
                            z + way * (0.045 + 0.075 * edge.max(0.).powf(0.35) + puff),
                        )
                    }
                },
                Cloth,
                |_, _| v(0.60, 0.045, 0.06),
            );
        }
    }
    k.sheet(
        [10, 12],
        Vec2::new(1.2, 1.6),
        |u, s| {
            v(
                (0.5 - u) * 1.20,
                eaves - 0.01 + 0.05 * (PI * s).sin(),
                zf - 0.04 + (zb - zf + 0.08) * s,
            )
        },
        Cloth,
        |_, _| CREAM,
    );
    k.sky = 1.;
    box_seat(k);
}

/// The seat of the coachman under its cloth.
fn box_seat(k: &mut Kit) {
    for x in [-1., 1.] {
        let line: Vec<_> = (0..=12)
            .map(|i| {
                let t = i as f32 / 12.;
                (
                    v(
                        x * 0.44,
                        0.74 + 0.80 * t,
                        0.30 * (t * PI).sin() - 0.10 + 0.22 * t,
                    ),
                    0.030,
                )
            })
            .collect();
        k.tube(&line, 8, Metal, GOLD);
        lantern(k, v(x * 0.72, 1.40, -0.36), GOLD, 1.75);
        k.rod(
            v(x * 0.52, 1.44, -0.34),
            v(x * 0.70, 1.41, -0.36),
            [0.014; 2],
            6,
            Metal,
            GOLD,
        );
    }
    k.beam(
        v(-0.50, 1.55, 0.04),
        v(0.50, 1.55, 0.04),
        0.48,
        0.05,
        Vec3::Y,
        Plaster,
        RED,
    );
    // Cloth hangs in folds all round, with a fringe of gold.
    let round = |s: f32, t: f32, out: f32| {
        let a = TAU * s;
        let square = |c: f32| c.signum() * c.abs().powf(0.35);
        let fold = 1. + (0.018 + 0.030 * t) * (s * 24. * TAU).sin() * t;
        v(
            square(a.sin()) * (0.52 + out) * fold,
            1.74 - 0.52 * t,
            0.06 + square(a.cos()) * (0.26 + out + 0.05 * t) * fold,
        )
    };
    k.sheet(
        [144, 8],
        Vec2::new(3.2, 0.52),
        |s, t| round(s, t, 0.),
        Cloth,
        |_, t| {
            if (0.80..0.90).contains(&t) {
                v(1.7, 1.15, 0.35)
            } else {
                v(0.50, 0.035, 0.05)
            }
        },
    );
    k.sheet(
        [144, 1],
        Vec2::new(3.2, 0.06),
        |s, t| round(s, 1. + 0.12 * t, 0.004),
        Thatch,
        |_, _| v(1.9, 1.30, 0.40),
    );
    k.sheet(
        [20, 12],
        Vec2::new(1.1, 0.55),
        |s, t| {
            let (x, z) = ((s - 0.5) * 2., (t - 0.5) * 2.);
            let h =
                (1. - x.abs().powi(8)).max(0.).powf(0.4) * (1. - z.abs().powi(6)).max(0.).powf(0.4);
            v(x * 0.525, 1.735 + 0.085 * h, 0.06 - z * 0.285)
        },
        Cloth,
        |_, _| v(0.55, 0.04, 0.055),
    );
    for i in 0..5 {
        let t = i as f32;
        let c = v(0., 1.315 + 0.020 * t + 0.010 * t * t, 0.44 + 0.105 * t);
        let up = v(0., 1., -0.15 - 0.17 * t).normalize();
        k.beam(
            c - Vec3::X * 0.50,
            c + Vec3::X * 0.50,
            0.104,
            0.026,
            up,
            Plaster,
            RED,
        );
    }
    for x in [-1., 1.] {
        let line: Vec<_> = (0..=8)
            .map(|i| {
                let t = i as f32 / 8. * 4.6;
                (
                    v(
                        x * 0.505,
                        1.325 + 0.020 * t + 0.010 * t * t,
                        0.40 + 0.105 * t,
                    ),
                    0.014,
                )
            })
            .collect();
        k.tube(&line, 6, Metal, GOLD);
        k.rod(
            v(x * 0.44, 1.34, 0.50),
            v(x * 0.40, 1.00, 0.02),
            [0.018; 2],
            7,
            Metal,
            GOLD,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_carriage_has_all_its_parts_and_room_to_turn() {
        for c in Carriage::ALL {
            let a = c.axles();
            for (k, m) in c.parts().iter().enumerate() {
                let at = m.attribute(Mesh::ATTRIBUTE_POSITION);
                let at = at.unwrap().as_float3().unwrap();
                let bad = at
                    .iter()
                    .find(|p| p.iter().any(|x| !x.is_finite() || x.abs() > 6.));
                assert!(
                    bad.is_none() && at.len() > 100,
                    "{c:?} {k}: {bad:?} of {}",
                    at.len()
                );
                assert!(at.len() < 60_000, "{c:?} {k}: {}", at.len());
                // A face wound the wrong way round is lit from behind.
                let up = m.attribute(Mesh::ATTRIBUTE_NORMAL);
                let up = up.unwrap().as_float3().unwrap();
                let all: Vec<usize> = m
                    .indices()
                    .map_or_else(|| (0..at.len()).collect(), |i| i.iter().collect());
                let (mut out, mut sum) = (0., 0.);
                for f in all.chunks_exact(3) {
                    let [a, b, d] = [0, 1, 2].map(|j| Vec3::from(at[f[j]]));
                    let n = (b - a).cross(d - a);
                    sum += n.length();
                    if n.dot(f.iter().map(|&j| Vec3::from(up[j])).sum()) > 0. {
                        out += n.length();
                    }
                }
                assert!(out > 0.95 * sum, "{c:?} {k}: {out} of {sum} face outwards");
            }
            let p = c.places();
            for [seat, feet] in [p.driver, p.inside] {
                assert!((0.28..0.60).contains(&(seat.y - feet.y)) && feet.z > seat.z);
            }
            assert!(a.hitch > a.wheels[0] + 2.);
        }
    }
}
