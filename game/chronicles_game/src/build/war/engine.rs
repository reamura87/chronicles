//! The trebuchet. A box full of stones falls, the long arm goes up, and the
//! sling at its end swings the stone round and lets it go. How it moves is
//! worked out once from weights and ropes, and played as fast as the throw
//! needs to be.
use super::super::{kit::Kit, surface::Surface::*};
use bevy::prelude::*;
use std::sync::OnceLock;

/// Height of the axle, the two arms, and the ropes of the box and the sling.
pub const AXLE: f32 = 4.3;
const LONG: f32 = 5.3;
const SHORT: f32 = 1.55;
const HANGS: f32 = 1.25;
const SLING: f32 = 4.3;
/// Kilograms of the box, and of the stone it is reckoned with.
const BOX: f32 = 4200.;
pub const STONE: f32 = 110.;
/// The way up a stone leaves by: 42 degrees.
pub const RISE: f32 = 0.733;
/// Seconds between two pictures of the swing, and how long all of it is.
const TICK: f32 = 1. / 120.;
const LASTS: f32 = 6.5;

/// Where everything is, seen from the side: x toward the enemy, y up.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub tip: Vec2,
    pub end: Vec2,
    pub load: Vec2,
    pub stone: Vec2,
}

impl Pose {
    fn lerp(self, o: Self, t: f32) -> Self {
        Self {
            tip: self.tip.lerp(o.tip, t),
            end: self.end.lerp(o.end, t),
            load: self.load.lerp(o.load, t),
            stone: self.stone.lerp(o.stone, t),
        }
    }
}

pub struct Swing {
    all: Vec<Pose>,
    /// When the stone goes, from where and how fast.
    pub goes: f32,
    pub from: Vec2,
    pub speed: f32,
}

impl Swing {
    fn work_out() -> Self {
        const DT: f32 = 1. / 2400.;
        let axle = Vec2::new(0., AXLE);
        let low = -((AXLE - 0.35) / LONG).asin();
        // The arm points back and down.
        let way = Vec2::new(-low.cos(), low.sin());
        let mut p = [
            axle + way * LONG,
            axle - way * SHORT,
            axle - way * SHORT - Vec2::Y * HANGS,
            Vec2::ZERO,
        ];
        p[3] = Vec2::new(p[0].x + SLING * 0.97, 0.35);
        let mut was = p;
        let weigh = [70., 260., BOX, STONE].map(|m: f32| 1. / m);
        let mut all = Vec::new();
        let mut goes = None;
        let steps = (LASTS / DT) as usize;
        let every = (TICK / DT) as usize;
        for n in 0..steps {
            if n % every == 0 {
                all.push(Pose {
                    tip: p[0],
                    end: p[1],
                    load: p[2],
                    stone: p[3],
                });
            }
            // Afterwards it swings to rest.
            let slow = if goes.is_some() { 1. - 0.9 * DT } else { 1. };
            for (p, was) in p.iter_mut().zip(&mut was) {
                let v = (*p - *was) * slow;
                *was = *p;
                *p += v - Vec2::Y * 9.81 * DT * DT;
            }
            let held = goes.is_none();
            for _ in 0..24 {
                let mut tie = |a: usize, b: usize, long: f32, rope: bool| {
                    let d = p[b] - p[a];
                    let l = d.length().max(1e-4);
                    if rope && l < long {
                        return;
                    }
                    let c = d / l * (l - long) / (weigh[a] + weigh[b]);
                    p[a] += c * weigh[a];
                    p[b] -= c * weigh[b];
                };
                tie(0, 1, LONG + SHORT, false);
                tie(1, 2, HANGS, false);
                if held {
                    tie(0, 3, SLING, true);
                }
                // The axle stays where it is.
                let (s, t) = (LONG / (LONG + SHORT), SHORT / (LONG + SHORT));
                let off = axle - (p[1] * s + p[0] * t);
                let k = weigh[1] * s * s + weigh[0] * t * t;
                p[1] += off * weigh[1] * s / k;
                p[0] += off * weigh[0] * t / k;
                if p[3].y < 0.35 {
                    p[3].y = 0.35;
                }
            }
            let v = (p[3] - was[3]) / DT;
            if held && v.length() > 9. && v.x > 0. && v.y.atan2(v.x) <= RISE {
                goes = Some((n as f32 * DT, p[3], v.length()));
            }
        }
        let (goes, from, speed) = goes.unwrap_or((1., Vec2::new(0., 8.), 25.));
        Self {
            all,
            goes,
            from,
            speed,
        }
    }

    pub fn get() -> &'static Self {
        static ONE: OnceLock<Swing> = OnceLock::new();
        ONE.get_or_init(Self::work_out)
    }

    pub fn at(&self, t: f32) -> Pose {
        let k = (t / TICK).clamp(0., (self.all.len() - 1) as f32);
        let i = k as usize;
        let j = (i + 1).min(self.all.len() - 1);
        self.all[i].lerp(self.all[j], k - i as f32)
    }

    pub fn ends(&self) -> f32 {
        LASTS
    }

    /// How fast a stone has to be to come down `far` metres away and `up`
    /// metres higher than where it leaves.
    pub fn needs(far: f32, up: f32) -> Option<f32> {
        let (s, c) = RISE.sin_cos();
        let drop = far * s / c - up;
        (drop > 0.5).then(|| (9.81 * far * far / (2. * c * c * drop)).sqrt())
    }
}

/// What stands still of it, looking toward z.
pub fn frame() -> Mesh {
    let mut k = Kit::new(1., false, true);
    let v = Vec3::new;
    let oak = |i: i32| Vec3::splat(0.72 + 0.16 * super::super::kit::roll(77, i, 1));
    for side in [-1., 1.] {
        let x = 1.05 * side;
        // A sill on the ground, and the trestle on it.
        k.beam(
            v(x, 0.16, -4.6),
            v(x, 0.16, 3.6),
            0.30,
            0.32,
            Vec3::Y,
            Timber,
            oak(1),
        );
        k.beam(
            v(x, 0.30, -2.3),
            v(x * 0.82, AXLE + 0.1, -0.05),
            0.26,
            0.26,
            Vec3::Z,
            Timber,
            oak(2),
        );
        k.beam(
            v(x, 0.30, 2.3),
            v(x * 0.82, AXLE + 0.1, 0.05),
            0.26,
            0.26,
            Vec3::Z,
            Timber,
            oak(3),
        );
        k.beam(
            v(x, 0.30, 0.),
            v(x * 0.84, AXLE - 0.1, 0.),
            0.22,
            0.22,
            Vec3::Z,
            Timber,
            oak(4),
        );
        k.beam(
            v(x * 0.95, 1.9, -1.45),
            v(x * 0.95, 1.9, 1.45),
            0.16,
            0.20,
            Vec3::Y,
            Timber,
            oak(5),
        );
        // Out to the side, so that it does not fall over.
        k.beam(
            v(x * 2.2, 0.16, 0.),
            v(x * 0.9, 2.9, 0.),
            0.18,
            0.18,
            Vec3::Z,
            Timber,
            oak(6),
        );
        k.block(
            v(x * 0.82 - 0.17, AXLE - 0.02, -0.24),
            v(x * 0.82 + 0.17, AXLE + 0.34, 0.24),
            Timber,
            oak(7),
        );
    }
    for (i, z) in [-4.3, -2.2, 0., 2.2, 3.4].into_iter().enumerate() {
        k.beam(
            v(-2.4, 0.10, z),
            v(2.4, 0.10, z),
            0.24,
            0.20,
            Vec3::Y,
            Timber,
            oak(10 + i as i32),
        );
    }
    k.rod(
        v(-1.25, AXLE, 0.),
        v(1.25, AXLE, 0.),
        [0.10, 0.10],
        10,
        Metal,
        Vec3::splat(0.55),
    );
    // The trough the stone slides along.
    for x in [-0.34, 0.34] {
        k.beam(
            v(x, 0.24, -4.4),
            v(x, 0.24, 3.2),
            0.07,
            0.22,
            Vec3::Y,
            Timber,
            oak(20),
        );
    }
    k.block(v(-0.34, 0.16, -4.4), v(0.34, 0.20, 3.2), Timber, oak(21));
    // The winch, and stones for later.
    k.rod(
        v(-1.3, 0.85, -3.6),
        v(1.3, 0.85, -3.6),
        [0.13, 0.13],
        10,
        Timber,
        oak(22),
    );
    for side in [-1., 1.] {
        for a in 0..3 {
            let t = a as f32 * std::f32::consts::PI / 3.;
            let d = v(0., t.sin(), t.cos()) * 0.55;
            let c = v(1.28 * side, 0.85, -3.6);
            k.rod(c - d, c + d, [0.03, 0.03], 6, Pole, oak(23));
        }
    }
    for i in 0..9 {
        let (r, a) = (0.34 * (i % 4) as f32, i as f32 * 2.4);
        let up = 0.30 + 0.42 * (i / 5) as f32;
        let at = v(3.4 + r * a.cos(), up, -2.6 + 1.2 * r * a.sin());
        k.stone(
            at,
            Vec3::splat(0.29),
            40 + i as u64,
            Stone,
            Vec3::splat(0.9),
        );
    }
    k.mesh()
}

/// The arm, its axle at zero, its long end toward y.
pub fn arm() -> Mesh {
    let mut k = Kit::new(1., false, true);
    let v = Vec3::new;
    let oak = Vec3::splat(0.80);
    k.beam(
        v(0., -SHORT - 0.15, 0.),
        v(0., 1.4, 0.),
        0.36,
        0.40,
        Vec3::Z,
        Timber,
        oak,
    );
    k.beam(
        v(0., 1.2, 0.),
        v(0., LONG, 0.),
        0.22,
        0.25,
        Vec3::Z,
        Timber,
        oak,
    );
    for (i, y) in [-1.1, -0.5, 0.55, 1.15, 1.35, 2.4, 3.6]
        .into_iter()
        .enumerate()
    {
        let r = if i < 5 { 0.29 } else { 0.18 };
        k.rod(
            v(0., y - 0.06, 0.),
            v(0., y + 0.06, 0.),
            [r, r],
            8,
            Cloth,
            v(0.70, 0.58, 0.42),
        );
    }
    k.rod(
        v(0., LONG - 0.1, 0.),
        v(0., LONG + 0.22, 0.05),
        [0.035, 0.02],
        6,
        Metal,
        Vec3::splat(0.5),
    );
    k.mesh()
}

/// The box, hanging from zero.
pub fn load() -> Mesh {
    let mut k = Kit::new(1., false, true);
    let v = Vec3::new;
    let oak = Vec3::splat(0.66);
    for x in [-0.42, 0.42] {
        k.rod(
            v(x * 0.4, 0., 0.),
            v(x, -0.75, 0.),
            [0.05, 0.05],
            6,
            Metal,
            Vec3::splat(0.5),
        );
    }
    let (a, b) = (v(-0.62, -2.05, -0.72), v(0.62, -0.72, 0.72));
    for i in 0..5 {
        let y = a.y + (b.y - a.y) * (i as f32 + 0.5) / 5.;
        for z in [a.z, b.z] {
            k.beam(v(a.x, y, z), v(b.x, y, z), 0.09, 0.25, Vec3::Y, Timber, oak);
        }
        for x in [a.x, b.x] {
            k.beam(v(x, y, a.z), v(x, y, b.z), 0.09, 0.25, Vec3::Y, Timber, oak);
        }
    }
    k.block(v(a.x, a.y, a.z), v(b.x, a.y + 0.08, b.z), Timber, oak);
    for i in 0..14 {
        let r = |c| super::super::kit::roll(5, i, c) - 0.5;
        let at = v(1.0 * r(1), b.y - 0.10 + 0.1 * r(3), 1.15 * r(2));
        k.stone(at, Vec3::splat(0.20), i as u64, Rubble, Vec3::splat(0.95));
    }
    k.mesh()
}

/// A rope one metre long, up from zero.
pub fn rope() -> Mesh {
    let mut k = Kit::new(1., false, false);
    k.rod(
        Vec3::ZERO,
        Vec3::Y,
        [0.022, 0.022],
        5,
        Cloth,
        Vec3::new(0.72, 0.60, 0.42),
    );
    k.mesh()
}

/// What is thrown: a stone hewn round, or a pot wrapped in burning rags.
pub fn stone(burns: bool) -> Mesh {
    let mut k = Kit::new(1., false, true);
    if burns {
        k.glow = 0.9;
        k.stone(
            Vec3::ZERO,
            Vec3::splat(0.33),
            8,
            Cloth,
            Vec3::new(1.3, 0.55, 0.2),
        );
    } else {
        k.stone(Vec3::ZERO, Vec3::splat(0.36), 8, Stone, Vec3::splat(0.92));
    }
    k.mesh()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_falls_and_the_stone_goes_over_the_top() {
        let s = Swing::get();
        println!("goes at {} from {} with {}", s.goes, s.from, s.speed);
        assert!((0.4..3.).contains(&s.goes));
        assert!((18. ..60.).contains(&s.speed), "{}", s.speed);
        assert!(s.from.y > AXLE);
        let (a, z) = (s.at(0.), s.at(s.ends()));
        assert!(a.tip.y < 1. && z.tip.y > AXLE, "the arm ends up: {z:?}");
        assert!(a.load.y > z.load.y + 1.);
        // Wood does not stretch.
        for k in 0..60 {
            let p = s.at(k as f32 * 0.1);
            assert!((p.tip.distance(p.end) - LONG - SHORT).abs() < 0.05);
        }
    }

    #[test]
    fn what_is_aimed_at_is_hit() {
        for (far, up) in [(35., -6.), (60., -4.), (95., 3.)] {
            let v = Swing::needs(far, up).unwrap();
            let t = far / (v * RISE.cos());
            let y = v * RISE.sin() * t - 0.5 * 9.81 * t * t;
            assert!((y - up).abs() < 0.01 * far);
        }
    }
}
