//! Pictures of everything that can be carried. There are no picture files:
//! each thing is a small solid, given as a distance, that is lit and looked
//! at once. It runs on a thread of its own, away from the frame.
use crate::inventory;
use bevy::math::{Mat3, Quat, Vec2, Vec3};
use chronicles_mind::era::Age;
use inventory::ItemKind;
mod armour;
mod mineral;
pub use armour::Look;

/// Pixels along each side of a picture.
pub const SIDE: usize = 128;

/// What a point on the surface is made of.
#[derive(Clone, Copy)]
enum Stuff {
    Plain { color: Vec3, shine: f32 },
    Wood { at: Vec3, along: Vec3, light: f32 },
    Bark { at: Vec3, along: Vec3 },
    Stone { at: Vec3, tint: Vec3 },
    Iron { at: Vec3, bright: f32 },
    Vein { at: Vec3, copper: bool },
}

impl Stuff {
    /// Colour and shine. The grain is worked out for the one point of a ray
    /// that is seen, not for every step on the way there.
    fn look(self) -> (Vec3, f32) {
        let streaks = |at: Vec3, along: Vec3, across: f32, down: f32| {
            let far = at.dot(along);
            grain((at - along * far) * across + along * far * down)
        };
        match self {
            Self::Plain { color, shine } => (color, shine),
            Self::Wood { at, along, light } => {
                let g = streaks(at, along, 19., 2.2);
                (
                    Vec3::new(0.62, 0.40, 0.21) * light * (0.66 + 0.62 * g),
                    0.12,
                )
            }
            Self::Bark { at, along } => {
                let g = streaks(at, along, 15., 4.);
                (Vec3::new(0.40, 0.27, 0.17) * (0.45 + 1.0 * g), 0.03)
            }
            Self::Stone { at, tint } => (
                tint * (0.70 + 0.55 * grain(at * 9.)) + Vec3::splat(0.05 * noise(at * 60.)),
                0.10,
            ),
            Self::Vein { at, copper } => {
                let ore = if copper {
                    Vec3::new(0.034, 0.64, 0.41)
                } else {
                    Vec3::new(0.81, 0.221, 0.066)
                };
                let oxide = if copper {
                    Vec3::new(0.45, 0.19, 0.063)
                } else {
                    Vec3::new(0.128, 0.108, 0.102)
                };
                let g = grain(at * 5.1);
                let grit = grain(at * 29.);
                let vein = if copper {
                    at.x + at.y * 0.47
                } else {
                    at.y - at.x * 0.32
                };
                let split = (13. * vein + 5.1 * g + 0.98 * grit).sin();
                let patch = (0.34 * split + 0.55 * g + 0.38 * grit - 0.23) * 2.2;
                let tint = oxide.lerp(ore, patch.clamp(0., 1.));
                (
                    tint * (0.28 + 1.29 * grit) + Vec3::splat(0.03 * noise(at * 69.)),
                    0.08 + grit * 0.36,
                )
            }
            Self::Iron { at, bright } => {
                let g = 0.36 + 0.14 * grain(at * 14.) + 0.48 * bright;
                (Vec3::new(g * 0.95, g * 0.98, g * 1.04), 0.85)
            }
        }
    }
}

fn stuff(r: f32, g: f32, b: f32, shine: f32) -> Stuff {
    Stuff::Plain {
        color: Vec3::new(r, g, b),
        shine,
    }
}

type Hit = (f32, Stuff);

fn hash(p: Vec3) -> f32 {
    let n = p.dot(Vec3::new(127.1, 311.7, 74.7)).sin() * 43758.547;
    n - n.floor()
}

fn noise(p: Vec3) -> f32 {
    let i = p.floor();
    let f = p - i;
    let f = f * f * (Vec3::splat(3.) - 2. * f);
    let at = |x: f32, y: f32, z: f32| hash(i + Vec3::new(x, y, z));
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let plane = |z: f32| {
        mix(
            mix(at(0., 0., z), at(1., 0., z), f.x),
            mix(at(0., 1., z), at(1., 1., z), f.x),
            f.y,
        )
    };
    mix(plane(0.), plane(1.), f.z)
}

fn grain(p: Vec3) -> f32 {
    0.6 * noise(p) + 0.28 * noise(p * 2.1) + 0.12 * noise(p * 4.3)
}

fn capsule(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> f32 {
    let (pa, ba) = (p - a, b - a);
    let h = (pa.dot(ba) / ba.length_squared()).clamp(0., 1.);
    (pa - ba * h).length() - (ra + (rb - ra) * h)
}

fn cuboid(p: Vec3, half: Vec3, round: f32) -> f32 {
    let q = p.abs() - half + Vec3::splat(round);
    q.max(Vec3::ZERO).length() + q.max_element().min(0.) - round
}

fn egg(p: Vec3, r: Vec3) -> f32 {
    let k = (p / r).length();
    let g = (p / (r * r)).length().max(1e-4);
    k * (k - 1.) / g
}

fn torus(p: Vec3, big: f32, small: f32) -> f32 {
    Vec2::new(Vec2::new(p.x, p.z).length() - big, p.y).length() - small
}

/// A round stick along x with flat ends.
fn log(p: Vec3, half: f32, r: f32) -> f32 {
    let q = Vec2::new(Vec2::new(p.y, p.z).length() - r, p.x.abs() - half);
    q.max(Vec2::ZERO).length() + q.max_element().min(0.) - 0.008
}

fn near(a: Hit, b: Hit) -> Hit {
    if b.0 < a.0 { b } else { a }
}

fn wood(at: Vec3, along: Vec3, light: f32) -> Stuff {
    Stuff::Wood { at, along, light }
}

fn bark(at: Vec3, along: Vec3) -> Stuff {
    Stuff::Bark { at, along }
}

fn stone(at: Vec3, tint: Vec3) -> Stuff {
    Stuff::Stone { at, tint }
}

/// Flat sides cut off a round thing, as blows leave them.
fn faceted(p: Vec3, d: f32, seed: f32, far: f32, sides: usize) -> f32 {
    (0..sides).fold(d, |d, k| {
        let k = k as f32;
        let a = 2.39996 * k + seed;
        let y = 1. - 2. * (k + 0.5) / sides as f32;
        let r = (1. - y * y).sqrt();
        let n = Vec3::new(a.cos() * r, y, a.sin() * r);
        d.max(p.dot(n) - far * (0.86 + 0.16 * hash(Vec3::new(k, seed, 3.))))
    })
}

fn flint(p: Vec3) -> Hit {
    // A wedge: thick at the back, thin along the lip.
    let lip = ((p.x + 0.42) / 0.9).clamp(0., 1.);
    let d = egg(p, Vec3::new(0.46, 0.35, 0.17 * (1.15 - 0.75 * lip)));
    let d = faceted(p * Vec3::new(1., 1.2, 2.2), d * 1.0, 1.7, 0.40, 15).max(d);
    let scar = 0.016 * (p.x * 21. + 5. * noise(p * 6.)).sin() * (0.4 + lip);
    (
        (d + scar) * 0.55,
        stone(p + Vec3::splat(scar * 8.), Vec3::new(0.31, 0.345, 0.38)),
    )
}

/// Twine wound about the y axis.
fn lashing(p: Vec3, half: f32, r: f32) -> Hit {
    let turn = 0.056;
    let a = p.z.atan2(p.x) / std::f32::consts::TAU;
    let y = p.y + a * turn;
    let y = y - (y / turn).round() * turn;
    let d = Vec2::new(Vec2::new(p.x, p.z).length() - r, y).length() - 0.031;
    let twist = 0.5 + 0.5 * (a * 90. + p.y * 60.).sin();
    (
        (d.max(p.y.abs() - half)) * 0.7,
        stuff(
            0.66 * (0.7 + 0.3 * twist),
            0.50 * (0.7 + 0.3 * twist),
            0.27,
            0.05,
        ),
    )
}

fn haft(p: Vec3) -> Hit {
    let bend = 0.05 * (p.y * 2.2).cos();
    let q = p - Vec3::X * bend;
    let flare = 0.058 + 0.018 * (((-p.y - 0.62) * 5.).clamp(0., 1.));
    (
        capsule(
            q,
            Vec3::new(0., -0.86, 0.),
            Vec3::new(0., 0.76, 0.),
            flare,
            0.052,
        ) * 0.95,
        wood(q, Vec3::Y, 0.92),
    )
}

fn iron(at: Vec3, bright: f32) -> Stuff {
    Stuff::Iron { at, bright }
}

fn axe(p: Vec3, stoned: bool) -> Hit {
    let head = p - Vec3::new(0.10, 0.52, 0.);
    if stoned {
        let (d, s) = flint((head - Vec3::X * 0.05) / 0.86);
        let bound = lashing(p - Vec3::new(0.03, 0.51, 0.), 0.17, 0.115);
        return near(near(haft(p), (d * 0.86, s)), bound);
    }
    // The cheeks widen towards the edge, with a beard below.
    let u = (head.x / 0.46).clamp(0., 1.);
    let tall = 0.115 + 0.17 * u * u;
    let thick = 0.075 * (1. - u) + 0.006;
    let q = Vec3::new(head.x - 0.19, head.y + 0.06 * u * u, head.z);
    let d = cuboid(q, Vec3::new(0.27, tall, thick), 0.006).max(head.x - 0.455 + 0.55 * q.y * q.y);
    let socket = cuboid(head + Vec3::X * 0.07, Vec3::new(0.11, 0.125, 0.092), 0.03);
    near(
        haft(p),
        (
            d.min(socket) * 0.62,
            iron(p, ((u - 0.72) * 6.).clamp(0., 1.)),
        ),
    )
}

fn pick(p: Vec3, stoned: bool) -> Hit {
    let head = p - Vec3::new(0.03, 0.60, 0.);
    let u = (head.x / 0.66).abs().min(1.);
    let arc = head.y + 0.46 * head.x * head.x;
    let r = (if stoned { 0.105 } else { 0.085 }) * (1. - u * u).max(0.).sqrt() + 0.004;
    let mut d = (Vec2::new(arc, head.z * 1.15).length() - r).max(head.x.abs() - 0.66) * 0.55;
    let mut made = iron(p, ((u - 0.70) * 3.).clamp(0., 1.));
    if stoned {
        d += 0.010 * (head.x * 34. + 4. * noise(p * 8.)).sin() * 0.5;
        made = stone(p, Vec3::new(0.40, 0.41, 0.42));
    }
    let all = near(haft(p), (d, made));
    if stoned {
        near(all, lashing(p - Vec3::new(0.03, 0.56, 0.), 0.13, 0.115))
    } else {
        near(
            all,
            (
                cuboid(head, Vec3::new(0.095, 0.095, 0.095), 0.03),
                iron(p, 0.),
            ),
        )
    }
}

/// Aslant as a whole: the grip below, the point above.
fn sword(p: Vec3, age: Age) -> Hit {
    let y = p.y + 0.52;
    let t = (y / 1.36).clamp(0., 1.);
    let grip = |r: f32| capsule(p, Vec3::Y * -0.84, Vec3::Y * -0.56, r, r);
    let leather = |p: Vec3| wood(p, Vec3::X, 0.42);
    if age == Age::Stone {
        // Flakes of flint set into both edges of a paddle.
        let q = Vec3::new(p.x, y - 0.66, p.z);
        let d = cuboid(q, Vec3::new(0.095, 0.66, 0.034), 0.03);
        let k = ((y - 0.08) / 0.17).round().clamp(0., 6.);
        let tooth = Vec3::new(p.x.abs() - 0.115, y - 0.08 - 0.17 * k, p.z);
        let bite = cuboid(tooth, Vec3::new(0.065, 0.075, 0.018), 0.012)
            .max(tooth.x + 0.5 * tooth.y.abs() - 0.062);
        let all = near((d, wood(p, Vec3::Y, 0.85)), (grip(0.045), leather(p)));
        return near(all, (bite * 0.7, stone(p, Vec3::new(0.24, 0.25, 0.28))));
    }
    let (wide, thick) = if age == Age::Classical {
        // Narrow above the hilt and broad before the point.
        let swell = 0.095 + 0.028 * (std::f32::consts::TAU * (t - 0.30)).sin();
        (swell * (1. - ((t - 0.70) / 0.30).max(0.).powi(2)), 0.026)
    } else {
        ((0.105 - 0.045 * t) * (1. - ((t - 0.86) / 0.14).max(0.).powi(2)), 0.024)
    };
    // Two faces that meet in an edge on either side.
    let flat = (p.x.abs() / wide.max(0.004) + p.z.abs() / thick - 1.) * thick;
    let blade = flat.max((y - 0.68).abs() - 0.68) * 0.6;
    let edge = (p.x.abs() / wide.max(0.004)).clamp(0., 1.);
    let mut all = near((blade, iron(p, 0.45 + 0.55 * edge)), (grip(0.040), leather(p)));
    let cross = if age == Age::Classical { 0.15 } else { 0.27 };
    let guard = cuboid(p + Vec3::Y * 0.53, Vec3::new(cross, 0.030, 0.042), 0.02);
    let knob = egg(p + Vec3::Y * 0.89, Vec3::new(0.075, 0.062, 0.050));
    all = near(all, (guard, iron(p, 0.2)));
    near(all, (knob, iron(p, 0.2)))
}

fn round_wood(p: Vec3, half: f32, r: f32) -> Hit {
    let radius = Vec2::new(p.y, p.z).length();
    let rough = 0.020 * grain(Vec3::new(p.x * 3., p.y * 13., p.z * 13.));
    let d = log(p, half, r + rough) * 0.8;
    // Growth rings on the cut end, inside a rim of bark.
    let s = if p.x.abs() > half - 0.006 && radius < r - 0.018 {
        let wobble = 0.02 * noise(Vec3::new(p.y * 7., p.z * 7., 1.));
        let ring = 0.5 + 0.5 * ((radius + wobble) * 165.).sin();
        let c = Vec3::new(0.80, 0.60, 0.36) * (0.72 + 0.28 * ring);
        Stuff::Plain {
            color: c,
            shine: 0.05,
        }
    } else {
        bark(p, Vec3::X)
    };
    (d, s)
}

fn strand(p: Vec3, k: usize, count: usize) -> Hit {
    let u = k as f32 / count as f32;
    let a = 2.39996 * k as f32;
    let r = 0.13 * u.sqrt();
    let mid = Vec3::new(r * a.cos(), 0., r * a.sin());
    let up = Vec3::new(
        mid.x * 3.0 + 0.05 * (a * 3.).sin(),
        0.88 - 0.16 * u,
        mid.z * 2.6,
    );
    let low = Vec3::new(mid.x * 2.1, -0.80 + 0.14 * u, mid.z * 2.1);
    let d = capsule(p, mid, up, 0.026, 0.009).min(capsule(p, mid, low, 0.026, 0.016));
    let g = 0.75 + 0.35 * hash(Vec3::splat(k as f32));
    let dry = ((p.y + 0.2) * 0.8).clamp(0., 1.);
    (d, stuff((0.45 + 0.27 * dry) * g, 0.52 * g, 0.20 * g, 0.06))
}

fn berry(p: Vec3, at: Vec3, r: f32) -> Hit {
    let q = p - at;
    let dent = 0.03 * (-(q - Vec3::Y * r).length_squared() * 260.).exp();
    let ripe = 0.75 + 0.35 * noise(q * 5.);
    (
        q.length() - r + dent,
        stuff(0.74 * ripe, 0.10 * ripe, 0.07 * ripe, 0.62),
    )
}

fn plant(p: Vec3, crop: chronicles_core::farm::Crop) -> Hit {
    use chronicles_core::farm::Crop::*;
    let mut all = (9., stuff(0., 0., 0., 0.));
    match crop {
        Grain => {
            let gold = stuff(0.86, 0.60, 0.20, 0.12);
            for lean in [-0.34_f32, 0., 0.34] {
                let foot = Vec3::new(lean * 0.25, -0.72, 0.);
                let neck = Vec3::new(lean, 0.12, 0.04 * lean);
                all = near(all, (capsule(p, foot, neck, 0.022, 0.018), stuff(0.72, 0.56, 0.24, 0.05)));
                let up = (neck - foot).normalize();
                for k in 0..5 {
                    for side in [-1., 1.] {
                        let at = neck + up * (0.04 + 0.11 * k as f32) + Vec3::X * side * 0.055;
                        all = near(all, (egg(p - at, Vec3::new(0.05, 0.085, 0.05)), gold));
                    }
                }
                let tip = neck + up * 0.62;
                all = near(all, (egg(p - tip, Vec3::new(0.04, 0.10, 0.04)), gold));
            }
        }
        Cabbage => {
            let r = (p - Vec3::new(0., -0.05, 0.)).length();
            let turn = p.z.atan2(p.x);
            let folds = 0.022 * (turn * 5. + p.y * 6.).sin() + 0.012 * noise(p * 9.);
            all = (
                (r - 0.44 + folds) * 0.7,
                stuff(0.46 + 2. * folds, 0.70 + 2. * folds, 0.30, 0.10),
            );
            for k in 0..6 {
                let turn = Quat::from_rotation_y(k as f32 * 1.047) * Quat::from_rotation_z(-0.35);
                let at = turn * Vec3::new(0.46, -0.26, 0.);
                let q = turn.inverse() * (p - at);
                let d = egg(q, Vec3::new(0.30, 0.07, 0.25));
                all = near(all, (d * 0.8, stuff(0.30, 0.54, 0.20, 0.08)));
            }
        }
        Flax => {
            for (x, high) in [(-0.36_f32, 0.42), (-0.1, 0.62), (0.16, 0.5), (0.4, 0.34)] {
                let top = Vec3::new(x, high, 0.1 * x);
                let foot = Vec3::new(x * 0.2, -0.75, 0.);
                all = near(all, (capsule(p, foot, top, 0.02, 0.014), stuff(0.44, 0.62, 0.26, 0.05)));
                for k in 0..5 {
                    let a = k as f32 * 1.257;
                    let at = top + Vec3::new(a.cos(), 0.35, a.sin()) * 0.10;
                    let petal = egg(p - at, Vec3::new(0.085, 0.045, 0.085));
                    all = near(all, (petal, stuff(0.30, 0.44, 0.86, 0.10)));
                }
                all = near(all, ((p - top - Vec3::Y * 0.05).length() - 0.035, stuff(0.92, 0.80, 0.36, 0.1)));
            }
        }
        Beans => {
            for (k, x) in [-0.30_f32, 0.04, 0.36].into_iter().enumerate() {
                let bend = |t: f32| Vec3::new(x + 0.14 * (t * 3.1).sin(), 0.5 - 1.0 * t, 0.06 * k as f32);
                let green = stuff(0.36, 0.62, 0.20, 0.16);
                for s in 0..5 {
                    let (a, b) = (s as f32 / 5., (s + 1) as f32 / 5.);
                    let mid = bend((a + b) / 2.);
                    all = near(all, (capsule(p, bend(a), bend(b), 0.075, 0.075), green));
                    all = near(all, ((p - mid).length() - 0.105, green));
                }
            }
            all = near(all, leaf(p, Vec3::new(0., 0.60, 0.), Quat::from_rotation_x(0.6)));
        }
    }
    all
}

fn leaf(p: Vec3, at: Vec3, turn: Quat) -> Hit {
    let q = turn.inverse() * (p - at);
    let q = q - Vec3::Y * (0.30 * q.x * q.x - 0.10 * q.z.abs());
    let wide = 0.15 * (1. - (q.x / 0.32).powi(2)).max(0.).sqrt();
    let d = (q.z.abs() - wide)
        .max(q.x.abs() - 0.32)
        .max(q.y.abs() - 0.012);
    let vein = 1. - 0.35 * (-(q.z * 55.).powi(2)).exp();
    let ribs = 0.92 + 0.08 * ((q.x + q.z.abs() * 0.8) * 60.).sin();
    (
        d * 0.7,
        stuff(0.25 * vein * ribs, 0.46 * vein * ribs, 0.11, 0.15),
    )
}

fn cowrie(p: Vec3) -> Hit {
    let d = egg(p, Vec3::new(0.34, 0.20, 0.24));
    // A toothed slit along the top.
    let slit = 0.055 - p.z.abs() - 0.02 * (p.x * 75.).sin().abs();
    let cut = if p.y > 0. { slit.max(-0.02) } else { -0.02 };
    let spots = (noise(p * 13.) * 2.4 - 1.2).clamp(0., 1.);
    let c = Vec3::new(0.93, 0.86, 0.73).lerp(Vec3::new(0.62, 0.38, 0.20), spots * 0.55);
    let c = if cut > 0. { c * 0.35 } else { c };
    (
        (d + cut.max(0.) * 0.7) * 0.8,
        Stuff::Plain {
            color: c,
            shine: 0.55,
        },
    )
}

fn coin(p: Vec3, seed: f32) -> Hit {
    let r = Vec2::new(p.x, p.z).length();
    let worn = 0.012 * noise(Vec3::new(p.x * 4., seed, p.z * 4.));
    let q = Vec2::new(r - 0.34 - worn, p.y.abs() - 0.035);
    let d = q.max(Vec2::ZERO).length() + q.max_element().min(0.) - 0.010;
    // A raised rim, and a head in profile, more or less.
    let rim = (-((r - 0.30) * 45.).powi(2)).exp();
    let face = Vec2::new(p.x - 0.01, p.z * 0.82 + 0.03);
    let bust = (0.155 - face.length() + 0.03 * (face.y.atan2(face.x) * 3.).sin()).clamp(0., 0.03);
    let up = 0.012 * rim + 0.6 * bust;
    let g = 0.62 + 0.25 * noise(p * 9. + Vec3::splat(seed)) + 0.3 * rim;
    ((d - up) * 0.7, stuff(0.80 * g, 0.79 * g, 0.74 * g, 0.9))
}

fn bowl(p: Vec3, age: Age) -> Hit {
    let q = p + Vec3::Y * 0.08;
    let r = q.length();
    let shell = ((r - 0.60).abs() - 0.035).max(q.y - 0.10).max(-q.y - 0.44);
    let foot = (Vec2::new(q.x, q.z).length() - 0.30).max((q.y + 0.46).abs() - 0.05);
    let clay = match age {
        Age::Stone => wood(q, Vec3::X, 0.80),
        Age::Classical => {
            let band = (-((q.y + 0.02) * 26.).powi(2)).exp();
            let key = (q.z.atan2(q.x) * 18.).sin().signum() * band;
            let c = Vec3::new(0.74, 0.36, 0.18) * (1. - 0.75 * key.max(0.));
            Stuff::Plain {
                color: c * (0.85 + 0.25 * grain(q * 8.)),
                shine: 0.30,
            }
        }
        Age::Medieval => {
            let c = Vec3::new(0.46, 0.40, 0.28) * (0.75 + 0.45 * grain(q * 9.));
            Stuff::Plain {
                color: c,
                shine: 0.45,
            }
        }
    };
    let broth = (r - 0.58).max(q.y - 0.015 - 0.012 * noise(q * 14.));
    let mut all = near(
        (shell.min(foot) * 0.8, clay),
        (broth, stuff(0.52, 0.28, 0.10, 0.50)),
    );
    for k in 0..9 {
        let a = 2.39996 * k as f32;
        let far = 0.15 * (k as f32).sqrt();
        let at = Vec3::new(far * a.cos(), 0.03, far * a.sin());
        let made = match k % 3 {
            0 => stuff(0.46, 0.22, 0.12, 0.25),
            1 => stuff(0.86, 0.50, 0.14, 0.20),
            _ => stuff(0.36, 0.50, 0.16, 0.20),
        };
        let lump = egg(p + Vec3::Y * 0.06 - at, Vec3::new(0.10, 0.07, 0.08));
        all = near(all, (lump + 0.01 * noise(p * 20.), made));
    }
    if age != Age::Stone {
        // Bread on the rim.
        let q = Quat::from_rotation_z(0.5) * (p - Vec3::new(0.42, 0.22, 0.20));
        let cut = 0.02 * (q.x * 24.).sin().max(0.);
        let g = 0.7 + 0.5 * grain(q * 8.) + 5. * cut;
        all = near(
            all,
            (
                egg(q, Vec3::new(0.34, 0.15, 0.17)) + cut,
                stuff(0.72 * g, 0.44 * g, 0.19 * g, 0.12),
            ),
        );
    }
    all
}

fn beam(p: Vec3, a: Vec3, b: Vec3, thick: f32) -> Hit {
    let (mid, along) = (a.midpoint(b), (b - a).normalize());
    let q = Quat::from_rotation_arc(Vec3::X, along).inverse() * (p - mid);
    let half = Vec3::new(a.distance(b) * 0.5, thick, thick);
    (cuboid(q, half, 0.012), wood(q + a * 3., Vec3::X, 0.95))
}

fn coil(p: Vec3) -> Hit {
    let mut all = (9., stuff(0., 0., 0., 0.));
    let rope = |d: f32, along: f32, around: f32| {
        // Two yarns laid round each other.
        let lay = (along * 1. + around * 2.).sin();
        let g = 0.74 + 0.26 * lay;
        (
            (d - 0.012 * lay) * 0.75,
            stuff(0.70 * g, 0.55 * g, 0.31 * g, 0.05),
        )
    };
    for k in 0..5 {
        let t = k as f32;
        let q = p - Vec3::new(
            0.03 * (t * 2.1).sin(),
            -0.23 + 0.115 * t,
            0.03 * (t * 1.3).cos(),
        );
        let big = 0.52 - 0.025 * (t - 1.).abs();
        let d = torus(q, big, 0.066);
        let a = q.z.atan2(q.x);
        let round = q.y.atan2(Vec2::new(q.x, q.z).length() - big);
        all = near(all, rope(d, a * 24., round));
    }
    let (a, b, c) = (
        Vec3::new(0.40, 0.26, 0.34),
        Vec3::new(0.62, -0.02, 0.52),
        Vec3::new(0.86, -0.34, 0.40),
    );
    let d = capsule(p, a, b, 0.062, 0.062).min(capsule(p, b, c, 0.062, 0.058));
    let round = (p.y * 3. + p.z).atan2(p.x);
    near(all, rope(d, (p.x + p.z - p.y) * 32., round))
}

fn scene(item: ItemKind, age: Age, p: Vec3) -> Hit {
    let stoned = age == Age::Stone;
    match item {
        ItemKind::Axe => axe(p, stoned),
        ItemKind::Pick => pick(p, stoned),
        ItemKind::Sword => sword(p, age),
        ItemKind::Gear(look) => armour::scene(look, age, p),
        ItemKind::Handle => {
            let (d, s) = haft(p);
            (d, s)
        }
        ItemKind::Head => {
            let (d, s) = flint(p / 1.35);
            (d * 1.35, s)
        }
        ItemKind::Ore(ore) => mineral::specimen(ore, p),
        ItemKind::Stone => {
            let cobble = |at: Vec3, r: Vec3, seed: f32, tint: Vec3| {
                let q = p - at;
                let d = egg(q, r);
                let d = faceted(q, d, seed, r.max_element() * 0.86, 13).max(d);
                (
                    (d + 0.022 * (grain(q * 7. + Vec3::splat(seed)) - 0.5)) * 0.8,
                    stone(q + Vec3::splat(seed), tint),
                )
            };
            near(
                cobble(
                    Vec3::new(-0.16, 0.06, -0.06),
                    Vec3::new(0.52, 0.42, 0.44),
                    0.4,
                    Vec3::new(0.60, 0.59, 0.56),
                ),
                cobble(
                    Vec3::new(0.40, -0.20, 0.34),
                    Vec3::new(0.32, 0.23, 0.28),
                    2.9,
                    Vec3::new(0.52, 0.48, 0.44),
                ),
            )
        }
        ItemKind::Wood => [(-0.24, -0.25), (0.24, -0.25), (0., 0.17)]
            .into_iter()
            .enumerate()
            .map(|(k, (z, y))| {
                let shift = 0.05 * (k as f32 * 2.3).sin();
                round_wood(p - Vec3::new(shift, y, z), 0.78, 0.215)
            })
            .reduce(near)
            .expect("three logs"),
        ItemKind::Plank => (0..3)
            .map(|k| {
                let t = k as f32 - 1.;
                let q = Quat::from_rotation_y(0.13 * t) * (p - Vec3::Y * 0.17 * t);
                let d = cuboid(q, Vec3::new(0.86, 0.062, 0.27), 0.010);
                (d, wood(q + Vec3::splat(t * 2.), Vec3::X, 1.12 - 0.07 * t))
            })
            .reduce(near)
            .expect("three planks"),
        ItemKind::WallFrame => {
            let c = |x: f32, y: f32| Vec3::new(x, y, 0.);
            [
                (c(-0.62, -0.66), c(-0.62, 0.66), 0.078),
                (c(0.62, -0.66), c(0.62, 0.66), 0.078),
                (c(-0.76, 0.60), c(0.76, 0.60), 0.074),
                (c(-0.62, -0.52), c(0.62, -0.52), 0.062),
                (c(0., -0.52), c(0., 0.60), 0.055),
                (c(-0.56, -0.44), c(-0.06, 0.48), 0.045),
                (c(0.56, -0.44), c(0.06, 0.48), 0.045),
            ]
            .into_iter()
            .map(|(a, b, t)| beam(p, a, b, t))
            .reduce(near)
            .expect("some beams")
        }
        ItemKind::Meal => bowl(p, age),
        ItemKind::Coin if stoned => [
            (Vec3::new(-0.26, -0.10, -0.12), 0.5),
            (Vec3::new(0.30, -0.08, -0.20), 2.3),
            (Vec3::new(0.06, 0.02, 0.36), 1.2),
        ]
        .into_iter()
        .map(|(at, turn)| cowrie(Quat::from_rotation_y(turn) * (p - at)))
        .reduce(near)
        .expect("three shells"),
        ItemKind::Coin => {
            let pile = (0..4)
                .map(|k| {
                    let t = k as f32;
                    let off = Vec3::new(0.04 * (t * 2.7).sin(), -0.32 + 0.098 * t, 0.03 * t.cos());
                    coin(p - off - Vec3::new(-0.20, 0., -0.12), t)
                })
                .reduce(near)
                .expect("a pile");
            let leans = Quat::from_rotation_x(-0.95) * (p - Vec3::new(0.34, -0.12, 0.36));
            near(pile, coin(leans, 7.))
        }
        ItemKind::Branch => {
            let limb = |a: Vec3, b: Vec3, ra: f32, rb: f32| {
                let along = (b - a).normalize();
                let rough = 0.018 * grain(p * 12.);
                (capsule(p, a, b, ra, rb) - rough, bark(p, along))
            };
            let fork = Vec3::new(0.02, 0.05, 0.);
            let mut all = limb(Vec3::new(-0.10, -0.90, 0.), fork, 0.105, 0.088);
            all = near(all, limb(fork, Vec3::new(-0.42, 0.80, 0.06), 0.082, 0.048));
            all = near(all, limb(fork, Vec3::new(0.50, 0.74, -0.05), 0.080, 0.045));
            all = near(
                all,
                limb(
                    Vec3::new(-0.06, -0.40, 0.),
                    Vec3::new(0.30, -0.14, 0.1),
                    0.04,
                    0.022,
                ),
            );
            all = near(
                all,
                leaf(
                    p,
                    Vec3::new(0.50, -0.02, 0.12),
                    Quat::from_rotation_z(0.6) * Quat::from_rotation_x(0.9),
                ),
            );
            // Pale wood where it broke off.
            if p.y < -0.90 {
                all.1 = wood(p, Vec3::Y, 1.25);
            }
            all
        }
        ItemKind::Fibre => {
            let mut all = (0..22)
                .map(|k| strand(p, k, 22))
                .reduce(near)
                .expect("some strands");
            let tie = torus(p + Vec3::Y * 0.02, 0.165, 0.04);
            all = near(all, (tie, stuff(0.70, 0.55, 0.30, 0.05)));
            all
        }
        ItemKind::Bandage => {
            // A roll of cloth with the end hanging out of it.
            let r = Vec2::new(p.y, p.z).length();
            let turn = p.y.atan2(p.z) / std::f32::consts::TAU;
            let weave = 0.90 + 0.10 * (p.x * 95.).sin() * ((turn * 260.).sin());
            let wound = 0.5 + 0.5 * ((r * 17. - turn) * std::f32::consts::TAU).sin();
            let side = p.x.abs() > 0.265;
            let light = if side { 0.62 + 0.38 * wound } else { weave };
            let linen = |k: f32| stuff(0.86 * k, 0.80 * k, 0.67 * k, 0.04);
            let roll = log(p, 0.27, 0.42 + 0.012 * (turn * 6.).sin()) * 0.85;
            let q = p - Vec3::new(0., -0.40, 0.38);
            let q = q - Vec3::Y * 0.05 * (q.z * 7.).sin();
            let end = cuboid(q, Vec3::new(0.262, 0.018, 0.40), 0.012) * 0.8;
            near((roll, linen(light)), (end, linen(0.94 * weave)))
        }
        ItemKind::Clay => {
            // A lump pressed by hand, and two that came off it.
            let lump = |at: Vec3, r: Vec3, k: f32| {
                let q = p - at;
                let thumb =
                    0.05 * (-(q - r * Vec3::new(0.3, 0.7, 0.5)).length_squared() * 30.).exp();
                let d = egg(q, r) - 0.05 * grain(q * 3.2 + k) + thumb + 0.03;
                let wet = 0.80 + 0.34 * noise(q * 4. + k);
                (d, stuff(0.60 * wet, 0.33 * wet, 0.21 * wet, 0.28))
            };
            let all = lump(Vec3::new(-0.06, 0.06, 0.), Vec3::new(0.66, 0.46, 0.54), 1.);
            let all = near(
                all,
                lump(
                    Vec3::new(0.52, -0.34, 0.34),
                    Vec3::new(0.27, 0.20, 0.24),
                    5.,
                ),
            );
            near(
                all,
                lump(
                    Vec3::new(-0.52, -0.38, 0.42),
                    Vec3::new(0.20, 0.15, 0.18),
                    9.,
                ),
            )
        }
        ItemKind::Seed(crop) => plant(p, crop),
        ItemKind::Cord => coil(p),
        ItemKind::Fruit => {
            let top = Vec3::new(0.02, 0.62, 0.);
            let spots = [
                (Vec3::new(-0.34, -0.22, 0.06), 0.29),
                (Vec3::new(0.34, -0.16, -0.06), 0.27),
                (Vec3::new(0.03, -0.38, 0.32), 0.28),
            ];
            let mut all = (9., stuff(0., 0., 0., 0.));
            for (at, r) in spots {
                all = near(all, berry(p, at, r));
                let stem = capsule(p, at + Vec3::Y * r * 0.9, top, 0.020, 0.026);
                all = near(all, (stem, stuff(0.34, 0.30, 0.12, 0.05)));
            }
            for (at, turn, tip) in [
                (Vec3::new(-0.24, 0.58, 0.04), 0.25, 0.7),
                (Vec3::new(0.30, 0.60, 0.), -0.3, 0.6),
            ] {
                all = near(
                    all,
                    leaf(
                        p,
                        at,
                        Quat::from_rotation_z(turn) * Quat::from_rotation_x(tip),
                    ),
                );
            }
            all
        }
    }
}

/// How it is turned towards whoever looks, and how much is in the picture.
fn view(item: ItemKind) -> (Quat, f32) {
    let q = |x: f32, y: f32, z: f32| {
        Quat::from_rotation_x(x) * Quat::from_rotation_y(y) * Quat::from_rotation_z(z)
    };
    match item {
        ItemKind::Axe | ItemKind::Handle => (q(0.10, -0.42, -0.62), 0.80),
        ItemKind::Pick => (q(0.12, -0.35, -0.55), 0.84),
        ItemKind::Sword => (q(0.10, -0.40, -0.72), 0.88),
        ItemKind::Gear(look) => armour::view(look),
        ItemKind::Plank => (q(0.55, 0.55, 0.), 0.94),
        ItemKind::Wood => (q(0.42, 0.72, 0.), 0.92),
        ItemKind::WallFrame => (q(0.16, 0.50, 0.), 0.92),
        ItemKind::Meal => (q(0.62, 0., 0.), 0.82),
        ItemKind::Coin => (q(0.72, 0.25, 0.), 0.76),
        ItemKind::Cord => (q(0.62, 0.1, 0.), 0.93),
        ItemKind::Head => (q(0.15, 0.40, 0.42), 0.78),
        ItemKind::Stone | ItemKind::Ore(_) => (q(0.38, 0.2, 0.), 0.82),
        ItemKind::Clay => (q(0.36, 0.25, 0.), 0.88),
        ItemKind::Branch => (q(0., -0.25, -0.30), 0.93),
        ItemKind::Fibre => (q(0.10, 0., -0.38), 0.86),
        ItemKind::Fruit => (q(0.22, 0., 0.), 0.88),
        ItemKind::Seed(_) => (q(0.24, 0.3, 0.), 0.92),
        ItemKind::Bandage => (q(0.45, 0.62, 0.), 0.88),
    }
}

/// Where to start looking within `wide` of a line of sight, if there is
/// anything there at all.
fn first(item: ItemKind, age: Age, turn: Mat3, x: f32, y: f32, wide: f32) -> Option<f32> {
    let back = turn.transpose();
    let mut z = 1.7;
    for _ in 0..90 {
        let d = scene(item, age, back * Vec3::new(x, y, z)).0 - wide;
        if d < 0.004 {
            return Some(z + wide);
        }
        z -= d;
        if z < -1.7 {
            return None;
        }
    }
    Some(z + wide)
}

fn ray(item: ItemKind, age: Age, turn: Mat3, x: f32, y: f32, from: f32) -> Option<Vec3> {
    let back = turn.transpose();
    let at = |z: f32| back * Vec3::new(x, y, z);
    let mut z = from;
    for _ in 0..90 {
        let (d, made) = scene(item, age, at(z));
        if d < 0.0022 {
            let p = at(z);
            let (color, shine) = made.look();
            let e = 0.0035;
            let f = |v: Vec3| scene(item, age, p + v).0;
            let n = Vec3::new(
                f(Vec3::X * e) - f(-Vec3::X * e),
                f(Vec3::Y * e) - f(-Vec3::Y * e),
                f(Vec3::Z * e) - f(-Vec3::Z * e),
            )
            .normalize_or(Vec3::Y);
            // Whatever is close by keeps the light of the sky away.
            let shut = [0.05, 0.12, 0.24]
                .into_iter()
                .map(|h| ((h - f(n * h)) / h).clamp(0., 1.))
                .sum::<f32>()
                / 3.;
            let n = turn * n;
            let sun = Vec3::new(-0.50, 0.68, 0.54).normalize();
            let lit = n.dot(sun).max(0.);
            let sky = 0.5 + 0.5 * n.y;
            let half = (sun + Vec3::Z).normalize();
            let gloss = n.dot(half).max(0.).powf(10. + 60. * shine) * shine;
            let rim = (1. - n.z.max(0.)).powi(3);
            let light = Vec3::new(1.12, 1.04, 0.90) * lit
                + Vec3::new(0.36, 0.42, 0.50) * sky * (1. - 0.75 * shut)
                + Vec3::new(0.15, 0.11, 0.08);
            let c = color * light * (1. - 0.30 * shut)
                + Vec3::splat(0.75 * gloss)
                + Vec3::new(0.20, 0.23, 0.27) * rim * sky * 0.6;
            return Some(c);
        }
        z -= d.max(0.003);
        if z < -1.7 {
            break;
        }
    }
    None
}

/// The picture of a thing as it looks in an age: colour and coverage, with a
/// dark line about it so that it stands out from any ground.
pub fn paint(item: ItemKind, age: Age) -> Vec<u8> {
    let (turn, span) = view(item);
    let turn = Mat3::from_quat(turn);
    const FINE: usize = 2;
    let wide = SIDE * FINE;
    let mut rays = vec![None; wide * wide];
    let to = |v: f32| ((v + 0.5) / wide as f32 * 2. - 1.) * span * 1.06;
    // Most of a picture is empty, so it is looked over block by block first.
    const BLOCK: usize = 8;
    let corner = BLOCK as f32 / wide as f32 * span * 1.06 * std::f32::consts::SQRT_2;
    for y0 in (0..wide).step_by(BLOCK) {
        for x0 in (0..wide).step_by(BLOCK) {
            let mid = |v: usize| to(v as f32 + (BLOCK - 1) as f32 * 0.5);
            let Some(from) = first(item, age, turn, mid(x0), -mid(y0), corner) else {
                continue;
            };
            for y in y0..y0 + BLOCK {
                for x in x0..x0 + BLOCK {
                    rays[y * wide + x] = ray(item, age, turn, to(x as f32), -to(y as f32), from);
                }
            }
        }
    }
    let mut out = vec![0_u8; SIDE * SIDE * 4];
    let covered = |x: i32, y: i32| {
        let inside = |v: i32| (0..wide as i32).contains(&v);
        inside(x) && inside(y) && rays[y as usize * wide + x as usize].is_some()
    };
    for y in 0..SIDE {
        for x in 0..SIDE {
            let (mut c, mut n) = (Vec3::ZERO, 0.);
            for k in 0..FINE * FINE {
                let at = (y * FINE + k / FINE) * wide + x * FINE + k % FINE;
                if let Some(v) = rays[at] {
                    c += v;
                    n += 1.;
                }
            }
            let a = n / (FINE * FINE) as f32;
            let line = (0..12)
                .filter(|k| {
                    let r = *k as f32 * std::f32::consts::TAU / 12.;
                    covered(
                        (x * FINE) as i32 + (r.cos() * 3.4) as i32,
                        (y * FINE) as i32 + (r.sin() * 3.4) as i32,
                    )
                })
                .count() as f32
                / 12.;
            let line = (line * 2.2).min(0.85) * (1. - a);
            let c = if n > 0. { c / n } else { Vec3::ZERO };
            let whole = a + line;
            if whole <= 0. {
                continue;
            }
            let dark = Vec3::new(0.05, 0.035, 0.025);
            let c = (c * a + dark * line) / whole;
            let o = (y * SIDE + x) * 4;
            for (k, v) in c.to_array().into_iter().enumerate() {
                // Softly up to white, and as the screen wants it.
                let v = v / (1. + 0.28 * v) * 1.16;
                out[o + k] = (v.clamp(0., 1.).powf(1. / 1.9) * 255.) as u8;
            }
            out[o + 3] = (whole.min(1.) * 255.) as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mineral_icons_have_different_silhouettes_at_hud_size() {
        let mut masks: Vec<Vec<bool>> = Vec::new();
        for item in ItemKind::EVERY {
            if !matches!(item, ItemKind::Ore(_)) {
                continue;
            }
            let icon = paint(item, Age::Stone);
            let mask: Vec<_> = (0..32 * 32)
                .map(|i| {
                    let (x, y) = ((i % 32) * 4 + 2, (i / 32) * 4 + 2);
                    icon[(x + y * SIDE) * 4 + 3] > 128
                })
                .collect();
            assert!(
                masks
                    .iter()
                    .all(|m| m.iter().zip(&mask).filter(|(a, b)| a != b).count() > 32),
                "{item:?}"
            );
            masks.push(mask);
        }
        assert_eq!(masks.len(), 6);
    }

    #[test]
    fn everything_carried_has_a_picture_of_its_own() {
        let began = std::time::Instant::now();
        let mut seen: Vec<Vec<u8>> = Vec::new();
        for age in Age::ALL {
            for item in ItemKind::EVERY {
                let art = paint(item, age);
                let solid = art.chunks(4).filter(|p| p[3] > 200).count();
                let share = solid as f32 / (SIDE * SIDE) as f32;
                assert!((0.06..0.85).contains(&share), "{item:?} {age:?}: {share}");
                // Nothing is cut off by the edge of the picture.
                let edge = (0..SIDE).any(|k| {
                    [k, (SIDE - 1) * SIDE + k, k * SIDE, k * SIDE + SIDE - 1]
                        .into_iter()
                        .any(|p| art[p * 4 + 3] > 200)
                });
                assert!(!edge, "{item:?} {age:?} runs out of the picture");
                if age == Age::Stone {
                    assert!(
                        seen.iter().all(|s| *s != art),
                        "{item:?} looks like another"
                    );
                    seen.push(art.clone());
                }
                if let Ok(dir) = std::env::var("CHRONICLES_ITEM_SHEET") {
                    std::fs::write(format!("{dir}/{}-{item:?}.rgba", age as u8), art).unwrap();
                }
            }
        }
        println!(
            "{:.0} ms for all pictures",
            began.elapsed().as_secs_f32() * 1e3
        );
    }
}
