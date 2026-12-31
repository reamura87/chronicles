//! What a horse looks like: the colour of its coat, its points and its white
//! marks. All of it is worked out from where a place is on the body.
use crate::{
    flesh::{Body, EYE},
    lerp,
    rig::*,
    shape::{Carried, Corner, Kind, Shape},
    smooth, wander,
};
use glam::{Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Coat {
    Black,
    White,
    /// Brown with black legs, mane and tail.
    Bay,
    /// Red brown all over, with a pale mane.
    Chestnut,
    /// White that is still dark at the knees and dappled on the croup.
    Dapple,
}

impl Coat {
    pub const ALL: [Self; 5] = [
        Self::Black,
        Self::White,
        Self::Bay,
        Self::Chestnut,
        Self::Dapple,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Black => "black",
            Self::White => "white",
            Self::Bay => "bay",
            Self::Chestnut => "chestnut",
            Self::Dapple => "dapple grey",
        }
    }

    /// The body, its darker back, its paler belly, and the points.
    const fn dyes(self) -> [Vec3; 4] {
        let v = Vec3::new;
        match self {
            Self::Black => [
                v(0.018, 0.016, 0.017),
                v(0.012, 0.011, 0.012),
                v(0.030, 0.025, 0.023),
                v(0.012, 0.011, 0.012),
            ],
            Self::White => [
                v(0.76, 0.74, 0.70),
                v(0.80, 0.78, 0.75),
                v(0.66, 0.63, 0.59),
                v(0.50, 0.48, 0.46),
            ],
            Self::Bay => [
                v(0.175, 0.062, 0.022),
                v(0.095, 0.035, 0.015),
                v(0.250, 0.110, 0.045),
                v(0.014, 0.012, 0.012),
            ],
            Self::Chestnut => [
                v(0.270, 0.092, 0.030),
                v(0.205, 0.066, 0.022),
                v(0.350, 0.150, 0.062),
                v(0.180, 0.056, 0.020),
            ],
            Self::Dapple => [
                v(0.34, 0.34, 0.35),
                v(0.25, 0.25, 0.265),
                v(0.52, 0.51, 0.50),
                v(0.055, 0.055, 0.060),
            ],
        }
    }

    /// Mane and tail at the root and at the tip.
    pub const fn mane(self) -> [Vec3; 2] {
        let v = Vec3::new;
        match self {
            Self::Black | Self::Bay => [v(0.010, 0.009, 0.010), v(0.028, 0.021, 0.018)],
            Self::White => [v(0.62, 0.59, 0.54), v(0.76, 0.73, 0.67)],
            Self::Chestnut => [v(0.300, 0.130, 0.050), v(0.520, 0.300, 0.140)],
            Self::Dapple => [v(0.12, 0.12, 0.125), v(0.50, 0.49, 0.48)],
        }
    }

    /// Which feet are white, as bits, and how far up the leg.
    const fn socks(self) -> (u8, f32) {
        match self {
            Self::Black => (0b1000, 0.20),
            Self::Bay => (0b1100, 0.30),
            Self::Chestnut => (0b1101, 0.40),
            Self::White | Self::Dapple => (0, 0.),
        }
    }

    /// A star on the forehead, and how wide the blaze below it is.
    const fn blaze(self) -> (f32, f32) {
        match self {
            Self::Black => (0.022, 0.),
            Self::Bay => (0.026, 0.009),
            Self::Chestnut => (0.034, 0.021),
            Self::White | Self::Dapple => (0., 0.),
        }
    }

    fn horn(self, k: usize) -> Vec3 {
        if self.socks().0 >> k & 1 == 1 || self == Self::White {
            Vec3::new(0.30, 0.235, 0.165)
        } else {
            Vec3::new(0.060, 0.052, 0.047)
        }
    }

    /// The colour at a place, and whether it is bare skin.
    fn at(self, p: Vec3, n: Vec3) -> (Vec3, Kind) {
        let [body, back, belly, points] = self.dyes();
        // Soft unevenness everywhere, so that no part is one flat colour.
        let blot = |s: f32, key: u64| noise(p * s, key);
        let uneven = 0.5 * blot(7., 1) + 0.5 * blot(17., 2);
        let mut c = body.lerp(back, smooth(0.5 + 1.1 * n.y + 0.4 * uneven));
        c = c.lerp(belly, 0.85 * smooth(-0.25 - 1.3 * n.y + 0.3 * uneven));
        // Where thigh and arm meet the trunk the hair is thin and pale.
        let fold = smooth(1. - ((p.y - 0.95) / 0.16).abs()) * smooth((0.12 - p.x.abs()) / 0.08);
        c = c.lerp(belly, 0.6 * fold);
        let leg = p.y < 0.98 && (p.z > 0.15 || p.z < -0.30);
        let ragged = 0.035 * blot(23., 3);
        if leg {
            let high = if p.z > 0. { 0.60 } else { 0.72 };
            let dark = smooth((high + 0.10 + ragged - p.y) / 0.20);
            c = c.lerp(points, dark);
        }
        if self == Self::Dapple {
            // Rings of dark hair round pale spots, most on croup and barrel.
            let (d, cell) = spots(p * 15.);
            let where_ = smooth((p.y - 0.88) / 0.2) * smooth((0.75 - p.z) / 0.3);
            let ring = smooth((0.62 - d) * 5.) * (0.55 + 0.45 * cell);
            c = c.lerp(Vec3::new(0.60, 0.60, 0.60), 0.62 * where_ * ring);
            // Heads go white first.
            c = c.lerp(
                Vec3::new(0.55, 0.545, 0.54),
                smooth((p.y - 1.45) / 0.4) * smooth((p.z - 0.6) / 0.5) * 0.75,
            );
        }
        // Under the mane and at the dock the short hair has its colour too.
        let mane = self.mane()[0].lerp(self.mane()[1], 0.3) * 0.7;
        if (0.26..1.0).contains(&p.z) && p.y > 1.5 {
            let crest = 1.60 + 0.72 * (p.z - 0.28) - 0.30 * (p.z - 0.28).powi(2);
            let deep = if p.x < 0. { 0.15 } else { 0.012 };
            c = c.lerp(mane, smooth((p.y - crest + deep + ragged) / 0.05));
        }
        if p.z < -0.90 && p.x.abs() < 0.04 {
            c = c.lerp(mane, smooth((1.41 - p.y) / 0.03));
        }
        let head = p.z > 0.93 && p.y > 1.36;
        // How far down the face, from the poll at 0 to the lips at 1.
        let along = ((p - Vec3::new(0., 1.90, 0.985)).dot(Vec3::new(0., -0.807, 0.591)) / 0.585)
            .clamp(-0.2, 1.1);
        let mut kind = Kind::Coat;
        if head {
            let muzzle = smooth((along - 0.77 + 0.4 * ragged) / 0.14);
            let skin = match self {
                Self::White => Vec3::new(0.235, 0.175, 0.165),
                Self::Dapple => Vec3::new(0.075, 0.070, 0.072),
                Self::Chestnut => Vec3::new(0.145, 0.062, 0.040),
                _ => Vec3::new(0.020, 0.018, 0.018),
            };
            c = c.lerp(skin, 0.86 * muzzle);
            // Star and blaze, on the front of the face.
            let (star, blaze) = self.blaze();
            let front = smooth((n.z + 0.5 * n.y - 0.35) * 3.);
            let edge = 0.007 * blot(41., 4);
            let d = Vec2::new(p.x, (along - 0.245) * 0.52).length() + edge;
            let mut white = smooth((star - d) / 0.008);
            if blaze > 0. {
                let wide = blaze * (1. + 0.35 * (along * 9.).sin()) + edge;
                let run = smooth((along - 0.24) * 14.) * smooth((0.96 - along) * 12.);
                white = white.max(smooth((wide - p.x.abs()) / 0.007) * run);
            }
            c = c.lerp(Vec3::new(0.74, 0.70, 0.65), white * front);
            let nose = Vec3::new(0.0395, 1.497, 1.323);
            let side = Vec3::new(p.x.abs(), p.y, p.z);
            let lids = side.distance(EYE.0) - EYE.1;
            if side.distance(nose) < 0.021 || along > 0.90 {
                kind = Kind::Skin;
            }
            if side.distance(nose) < 0.0125 {
                c = Vec3::new(0.10, 0.030, 0.028).lerp(c, 0.4);
            }
            // Dark lids, as if drawn with coal.
            let lid = smooth(1. - lids / 0.011);
            c = c.lerp(skin * 0.55, lid);
            if lid > 0.5 {
                kind = Kind::Skin;
            }
        }
        // The ear is dark at its edge and pale and woolly inside.
        if p.y > 1.955 {
            let inside = smooth((n.z - 0.25) * 3.);
            c = c.lerp(belly.lerp(back, 0.35) * 0.8, inside);
            c = c.lerp(points, 0.75 * smooth((p.y - 2.055) / 0.05));
        }
        // White feet.
        let (feet, high) = self.socks();
        if leg {
            let k = usize::from(p.x < 0.) + if p.z > 0. { 0 } else { 2 };
            if feet >> k & 1 == 1 {
                let edge = high + 0.02 * k as f32 + ragged;
                c = c.lerp(Vec3::new(0.72, 0.68, 0.63), smooth((edge - p.y) / 0.03));
            }
        }
        (c * (1. + 0.10 * uneven), kind)
    }

    /// The bare body in this colour, with its hooves and eyes.
    pub fn dress(self, body: &Body, sides: usize) -> Shape {
        let mut s = Shape::default();
        for p in &body.points {
            let (tint, kind) = self.at(p.at, p.normal);
            s.push(Corner {
                at: p.at,
                normal: p.normal,
                on: p.at,
                kind,
                tint,
                open: p.open,
                carried: p.carried,
            });
        }
        s.faces.extend(&body.faces);
        crate::flesh::hooves(
            &mut s,
            |k, p| {
                if p.y > 0.084 {
                    self.at(p, Vec3::Z).0
                } else {
                    self.horn(k)
                }
            },
            sides,
        );
        eyes(&mut s, sides);
        s
    }
}

/// One number for every cube of space.
fn cell(p: Vec3) -> u64 {
    let (x, y, z) = (p.x as i64, p.y as i64, p.z as i64);
    ((x * 73_856_093) ^ (y * 19_349_663) ^ (z * 83_492_791)) as u64
}

/// Both eyeballs. The iris is deep brown, and the pupil lies across it.
fn eyes(s: &mut Shape, sides: usize) {
    for side in [1., -1.] {
        let flip = Vec3::new(side, 1., 1.);
        let mid = EYE.0 * flip;
        let out = Vec3::new(0.93 * side, 0.02, 0.36).normalize();
        let along = Vec3::new(0., -0.55, 0.835).reject_from(out).normalize();
        let up = out.cross(along) * side;
        let rows = sides / 2;
        let rings: Vec<Vec<Corner>> = (0..rows)
            .map(|i| {
                let a = 1.75 * (1. - i as f32 / rows as f32) + 0.03;
                (0..sides)
                    .map(|j| {
                        let w = std::f32::consts::TAU * j as f32 / sides as f32;
                        let (y, x) = (w * side).sin_cos();
                        let n = out * a.cos() + (along * x + up * y) * a.sin();
                        let bulge = 1. + 0.07 * smooth((0.9 - a) / 0.5);
                        Corner {
                            at: mid + n * EYE.1 * bulge,
                            normal: n,
                            // Where on the eye, for the shader's pupil.
                            on: Vec3::new(a, y * a.sin(), x * a.sin()),
                            kind: Kind::Eye,
                            tint: Vec3::new(0.050, 0.022, 0.010),
                            open: 1.,
                            carried: Carried::by(HEAD),
                        }
                    })
                    .collect()
            })
            .collect();
        s.rings(&rings, [false, true]);
    }
}

fn noise(p: Vec3, key: u64) -> f32 {
    let i = p.floor();
    let f = p - i;
    let f = f * f * (3. - 2. * f);
    let at = |x: f32, y: f32, z: f32| {
        let n = cell(i + Vec3::new(x, y, z));
        crate::signed(key.wrapping_mul(0x9e37_79b9), n)
    };
    let row = |y, z| lerp(at(0., y, z), at(1., y, z), f.x);
    let side = |z| lerp(row(0., z), row(1., z), f.y);
    lerp(side(0.), side(1.), f.z)
}

/// How far the nearest of many scattered points is, and a number for it.
fn spots(p: Vec3) -> (f32, f32) {
    let i = p.floor();
    let mut best = (9_f32, 0.);
    for k in 0..27 {
        let o = Vec3::new(
            (k % 3) as f32 - 1.,
            (k / 3 % 3) as f32 - 1.,
            (k / 9) as f32 - 1.,
        );
        let c = i + o;
        let n = cell(c);
        let q = c + Vec3::new(crate::unit(5, n), crate::unit(6, n), crate::unit(7, n));
        let d = q.distance(p);
        if d < best.0 {
            best = (d, crate::unit(8, n));
        }
    }
    best
}

/// How tall one horse is against another, and how it carries itself.
#[derive(Clone, Copy, Debug)]
pub struct Build {
    pub size: f32,
    /// From calm at 0 to hot at 1.
    pub fire: f32,
}

pub fn build(seed: u64) -> Build {
    Build {
        size: 1. + 0.045 * wander(seed, 1, 0.5),
        fire: crate::unit(seed, 2),
    }
}
