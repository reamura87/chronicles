//! How somebody comes round to face another way.
//!
//! A body has weight: it gathers way into a turn, and it slows down before it
//! gets there. Nobody is ever simply set to another heading. What is still to
//! come of a turn is known the whole time, so that the head and the shoulders
//! can go ahead of the hips (see [`crate::person::Ask::bound`]).
use crate::math::turn;

/// How somebody turns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Manner {
    /// How keenly they close what is left, a second.
    pub rate: f32,
    /// The fastest they go round, radians a second.
    pub most: f32,
    /// How fast that speed itself comes and goes, radians a second squared.
    pub gathers: f32,
}

impl Manner {
    /// Led by keys: there at once, and still not from one frame to the next.
    pub const LED: Self = Self {
        rate: 11.,
        most: 8.,
        gathers: 90.,
    };
    /// Somebody who walks and has a corner to go round.
    pub const AFOOT: Self = Self {
        rate: 7.5,
        most: 5.5,
        gathers: 34.,
    };
    /// Somebody who stands and turns to something.
    pub const STANDING: Self = Self {
        rate: 5.,
        most: 3.6,
        gathers: 13.,
    };

    /// The same for a body that has to be careful: 0 not at all, 1 very.
    pub fn slower(self, by: f32) -> Self {
        let k = 1. - 0.45 * by.clamp(0., 1.);
        Self {
            rate: self.rate * k,
            most: self.most * k,
            gathers: self.gathers * k,
        }
    }
}

/// A turn on its way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swivel {
    /// Radians a second, to the left.
    pub speed: f32,
    /// They face it nearly enough, and let their feet be.
    rests: bool,
}

/// What the eyes and the shoulders see to by themselves before anybody moves
/// their feet for it, and how near they come once they do.
const LETS: f32 = 0.38;
const NEAR: f32 = 0.05;

impl Swivel {
    /// The heading after `dt` of somebody who faces `from` and is to face
    /// `to`.
    pub fn step(&mut self, from: f32, to: f32, how: Manner, dt: f32) -> f32 {
        if dt <= 0. {
            return from;
        }
        let by = turn(from, to);
        // As fast as they can still stop there.
        let fast = (how.rate * by.abs())
            .min((1.6 * how.gathers * by.abs()).sqrt())
            .min(how.most);
        let more = how.gathers * dt;
        let want = fast * by.signum();
        // It is easier to stop than to set off.
        let less = if want * self.speed < 0. || want.abs() < self.speed.abs() {
            2. * more
        } else {
            more
        };
        self.speed += (want - self.speed).clamp(-less, less);
        let went = self.speed * dt;
        if went * by > 0. && went.abs() >= by.abs() {
            self.speed = by / dt;
            return from + by;
        }
        from + went
    }

    /// The same for somebody who stands: a little to the side is seen to with
    /// the head and the shoulders alone.
    pub fn stands(&mut self, from: f32, to: f32, how: Manner, dt: f32) -> f32 {
        let off = turn(from, to).abs();
        self.rests = off < if self.rests { LETS } else { NEAR };
        self.step(from, if self.rests { from } else { to }, how, dt)
    }

    /// No turn is asked for: what is left of one runs out.
    pub fn idles(&mut self, from: f32, how: Manner, dt: f32) -> f32 {
        let less = 2. * how.gathers * dt;
        self.speed -= self.speed.clamp(-less, less);
        from + self.speed * dt
    }

    /// The feet did not let them come further than `to`.
    pub fn held(&mut self, from: f32, to: f32, dt: f32) {
        if dt > 0. {
            let real = turn(from, to) / dt;
            if real.abs() < self.speed.abs() || real * self.speed < 0. {
                self.speed = real.clamp(-self.speed.abs(), self.speed.abs());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1. / 60.;

    #[test]
    fn a_turn_gathers_way_and_ends_where_it_was_bound_for() {
        for how in [Manner::LED, Manner::AFOOT, Manner::STANDING] {
            for goal in [0.5, -1.2, 2.2, -3.0] {
                let (mut s, mut at, mut was, mut over) = (Swivel::default(), 0., 0., 0_f32);
                for i in 0..240 {
                    let next = s.step(at, goal, how, DT);
                    let v = (next - at) / DT;
                    let push = (v - was).abs() / DT;
                    assert!(
                        push < 2.1 * how.gathers || turn(at, goal).abs() < 0.03,
                        "{how:?} {goal}: {push} rad/s2 in frame {i}"
                    );
                    assert!(v.abs() <= how.most + 1e-3);
                    over = over.max(-turn(next, goal) * f32::signum(goal));
                    (at, was) = (next, v);
                }
                assert!(turn(at, goal).abs() < 0.01, "{how:?} {goal}: ends at {at}");
                assert!(over < 0.05, "{how:?} {goal}: {over} too far");
            }
        }
    }

    #[test]
    fn the_same_turn_takes_as_long_at_any_frame_rate() {
        let long = |dt: f32| {
            let (mut s, mut at, mut t) = (Swivel::default(), 0., 0.);
            while turn(at, 2.).abs() > 0.1 {
                at = s.step(at, 2., Manner::STANDING, dt);
                t += dt;
            }
            t
        };
        assert!((long(1. / 120.) - long(1. / 30.)).abs() < 0.08);
    }

    #[test]
    fn a_little_to_the_side_does_not_move_the_feet() {
        let (mut s, how) = (Swivel::default(), Manner::STANDING);
        let mut at = 0.;
        for _ in 0..5 {
            at = s.stands(at, 0., how, DT);
        }
        for _ in 0..60 {
            at = s.stands(at, 0.3, how, DT);
        }
        assert_eq!(at, 0.);
        for _ in 0..180 {
            at = s.stands(at, 0.9, how, DT);
        }
        assert!((at - 0.9).abs() < 0.06, "{at}");
    }
}
