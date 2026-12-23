//! Small tools for motion: easing, springs, noise and turns.
use glam::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

/// Zero before 0 and one after 1, easing in and out.
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// The path of a reaching hand: the least jerk from rest to rest.
pub fn reach(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * t * (10. + t * (6. * t - 15.))
}

/// Rises over `up` seconds from `start`, holds, and falls over `down` to `end`.
pub fn swell(t: f32, start: f32, up: f32, end: f32, down: f32) -> f32 {
    reach((t - start) / up.max(1e-3)) * (1. - reach((t - end) / down.max(1e-3)))
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// A bump of one at zero.
pub fn bell(x: f32) -> f32 {
    (-x * x).exp()
}

/// The nearest way round from `a` to `b`, in radians.
pub fn turn(a: f32, b: f32) -> f32 {
    let d = (b - a) % TAU;
    if d > PI {
        d - TAU
    } else if d < -PI {
        d + TAU
    } else {
        d
    }
}

/// The turn as an axis times its angle.
pub fn log(q: Quat) -> Vec3 {
    let q = if q.w < 0. { -q } else { q };
    let v = Vec3::new(q.x, q.y, q.z);
    let s = v.length();
    if s < 1e-7 {
        2. * v
    } else {
        v * (2. * s.atan2(q.w) / s)
    }
}

pub fn exp(v: Vec3) -> Quat {
    Quat::from_scaled_axis(v)
}

/// How fast the axis-times-angle `r` of a turn changes while what it turns
/// is turning at `w`. Only for a small turn are the two the same.
pub fn rate(r: Vec3, w: Vec3) -> Vec3 {
    let half = 0.5 * r.length();
    let k = if half < 1e-3 {
        1. / 12.
    } else {
        (1. - half / half.tan()) / (4. * half * half)
    };
    w - 0.5 * r.cross(w) + k * r.cross(r.cross(w))
}

/// Part of a turn.
pub fn part(q: Quat, amount: f32) -> Quat {
    exp(log(q) * amount)
}

/// Splits `q` into a swing and the twist about `axis` it was applied after:
/// `q = swing * twist`. Returns the swing and the twist's angle.
pub fn untwist(q: Quat, axis: Vec3) -> (Quat, f32) {
    let q = if q.w < 0. { -q } else { q };
    let along = Vec3::new(q.x, q.y, q.z).dot(axis);
    let angle = 2. * along.atan2(q.w);
    (q * Quat::from_axis_angle(axis, -angle), angle)
}

/// The rotation whose first column is `x` and whose second is as near `y` as
/// a right angle allows.
pub fn frame(x: Vec3, y: Vec3) -> Quat {
    let x = x.normalize_or(Vec3::X);
    let y = (y - x * x.dot(y))
        .try_normalize()
        .unwrap_or_else(|| x.any_orthonormal_vector());
    Quat::from_mat3(&glam::Mat3::from_cols(x, y, x.cross(y)))
}

/// A uniform draw in `[0, 1)` keyed by a seed and a part.
pub fn unit(seed: u64, key: u64) -> f32 {
    let mut x = seed ^ key.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((x ^ (x >> 31)) >> 40) as f32 / (1_u64 << 24) as f32
}

/// The same between minus one and one.
pub fn signed(seed: u64, key: u64) -> f32 {
    2. * unit(seed, key) - 1.
}

/// Smooth wandering between about minus one and one, `rate` knots a second.
pub fn wander(seed: u64, key: u64, t: f64, rate: f32) -> f32 {
    let x = t * f64::from(rate);
    let i = x.floor();
    let f = (x - i) as f32;
    let knot = |k: f64| signed(seed ^ key.rotate_left(17), (i + k) as i64 as u64);
    // A cubic through four knots, so the speed has no steps either.
    let (a, b, c, d) = (knot(-1.), knot(0.), knot(1.), knot(2.));
    let u = 1. - f;
    (u * u * u * a
        + (3. * f * f * f - 6. * f * f + 4.) * b
        + (3. * u * u * u - 6. * u * u + 4.) * c
        + f * f * f * d)
        / 6.
        * 1.55
}

/// A damped spring that follows a goal. `rate` is its frequency in hertz;
/// a `ratio` of one arrives without overshoot, less swings past.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spring<T> {
    pub x: T,
    pub v: T,
}

impl<T> Spring<T>
where
    T: Copy
        + std::ops::Add<Output = T>
        + std::ops::Sub<Output = T>
        + std::ops::Mul<f32, Output = T>,
{
    pub fn at(x: T) -> Self {
        Self { x, v: x * 0. }
    }

    pub fn follow(&mut self, goal: T, rate: f32, ratio: f32, dt: f32) -> T {
        // Implicit integration: stable at any step.
        let w = TAU * rate;
        let f = 1. + 2. * dt * ratio * w;
        let k = dt * w * w;
        let d = 1. / (f + dt * k);
        let x = (self.x * f + self.v * dt + goal * (dt * k)) * d;
        self.v = (self.v + (goal - self.x) * k) * d;
        self.x = x;
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_swing_and_its_twist_make_the_whole_turn() {
        for i in 0..200 {
            let v = Vec3::new(signed(1, i) * 1.8, signed(2, i) * 1.8, signed(3, i) * 1.8);
            let axis = Vec3::new(signed(4, i), signed(5, i), signed(6, i)).normalize();
            let q = exp(v);
            let (swing, twist) = untwist(q, axis);
            let apart = |a: Quat, b: Quat| log(a.inverse() * b).length();
            assert!(apart(swing * Quat::from_axis_angle(axis, twist), q) < 1e-4);
            assert!(untwist(swing, axis).1.abs() < 1e-4);
            assert!(apart(exp(log(q)), q) < 1e-4);
        }
    }

    #[test]
    fn a_turn_goes_on_at_the_speed_it_had() {
        for i in 0..200 {
            let v = |k: u64| Vec3::new(signed(k, i), signed(k + 1, i), signed(k + 2, i));
            let (r, w) = (v(1) * 1.7, v(4) * 6.);
            let dt = 1e-3;
            let next = exp(r + rate(r, w) * dt);
            let turned = log(next * exp(r).inverse()) / dt;
            assert!(turned.distance(w) < 0.06, "{turned} {w}");
        }
    }

    #[test]
    fn wandering_is_smooth_and_bounded() {
        let mut last = wander(7, 1, 0., 0.8);
        for i in 1..6000 {
            let x = wander(7, 1, f64::from(i) * 0.01, 0.8);
            assert!(x.abs() < 1.6 && (x - last).abs() < 0.03);
            last = x;
        }
    }

    #[test]
    fn springs_arrive_at_any_step() {
        for dt in [0.001, 0.016, 0.1, 0.5] {
            let mut s = Spring::at(Vec3::ZERO);
            for _ in 0..(6. / dt) as usize {
                s.follow(Vec3::ONE, 1.5, 0.7, dt);
            }
            assert!(s.x.distance(Vec3::ONE) < 0.01, "{dt} {}", s.x);
        }
    }
}
