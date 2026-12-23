//! How people get out of each other's way.
//!
//! The world moves everybody over its grid as if they were alone. Bodies are
//! drawn a little beside that place whenever somebody stands or walks there.
use crate::math::smooth;
use glam::{Quat, Vec3};

/// The room between the middles of two who pass each other.
pub const ROOM: f32 = 0.66;
/// How far ahead they look, in seconds of their way.
const AHEAD: f32 = 0.50;
/// How far on they mean to be back on their way.
const ON: f32 = 1.40;
/// The farthest they leave their way.
const FARTHEST: f32 = 1.15;
/// The room beside somebody who lies on the ground.
pub const LIES: f32 = 0.46;

/// Takes a point toward `goal` the way somebody goes who only takes a step or
/// two: up to a stroll and down again, without a jolt at either end.
pub fn stroll(at: &mut Vec3, pace: &mut Vec3, goal: Vec3, dt: f32) {
    walks(at, pace, goal, [1.15, 2.6, 2.6], dt);
}

/// The same for somebody who finds another one in front of them.
pub fn dodge(at: &mut Vec3, pace: &mut Vec3, goal: Vec3, dt: f32) {
    walks(at, pace, goal, [1.40, 4.4, 2.6], dt);
}

/// The same for somebody who loses no time on the way to one who needs them.
pub fn press(at: &mut Vec3, pace: &mut Vec3, goal: Vec3, dt: f32) {
    walks(at, pace, goal, [1.90, 5.0, 4.6], dt);
}

/// Back to where they would have been, a little quicker than they go.
pub fn rejoin(at: &mut Vec3, pace: &mut Vec3, dt: f32) {
    walks(at, pace, Vec3::ZERO, [0.80, 2.6, 1.6], dt);
}

/// At most `top` metres a second, reached by `gains` a second and lost by
/// half of `slows`.
fn walks(at: &mut Vec3, pace: &mut Vec3, goal: Vec3, [top, gains, slows]: [f32; 3], dt: f32) {
    let to = (goal - *at).with_y(0.0);
    let far = to.length();
    let want = to.normalize_or_zero() * (slows * far).sqrt().min(top);
    *pace += (want - *pace).clamp_length_max(gains * dt);
    if far < 0.004 && pace.length() < 0.10 {
        (*at, *pace) = (goal, Vec3::ZERO);
    } else {
        *at += *pace * dt;
    }
}

/// Somebody who is at `at`, on the way to `home`, which moves on with `speed`,
/// finds others there and goes round them, a step to the left of whoever
/// comes straight at them. Tells how far from `home` they should be; nothing
/// if the way is clear.
pub fn round(
    at: Vec3,
    home: Vec3,
    speed: Vec3,
    others: impl IntoIterator<Item = Vec3>,
    room: f32,
) -> Option<Vec3> {
    let flat = |v: Vec3| v.with_y(0.0);
    let (at, home) = (flat(at), flat(home));
    let speed = flat(speed);
    let pace = speed.length();
    // Where they would be in a moment.
    let goal = home + speed * AHEAD;
    let one = |o: Vec3| {
        let to = flat(o) - at;
        let dist = to.length();
        let blocked = |q: Vec3| {
            let way = q - at;
            let far = way.length();
            if dist < 1.04 * room && dist > 1e-3 {
                // Beside them only the way further in is closed.
                return far > 0.05 && way.dot(to) > 0.25 * far * dist;
            }
            let t = (to.dot(way) / (far * far).max(1e-6)).clamp(0.0, 1.0);
            (way * t - to).length() < 0.97 * room
        };
        let out = goal - at - to;
        let inside = out.length() < room;
        if !inside && !blocked(goal) {
            return None;
        }
        let end = if pace > 0.30 {
            // On along their way until they are past the other one.
            let ahead = speed / pace;
            let far = home + ahead * ON.max(pace * AHEAD);
            let out = far - at - to;
            let beside = out - ahead * out.dot(ahead);
            let past = (room * room - beside.length_squared()).max(0.0).sqrt();
            if out.length() < room {
                at + to + beside + ahead * (1.02 * past)
            } else {
                far
            }
        } else if inside {
            // Nobody stands in another: the last place before them will do.
            let from = if out.length() > 0.12 { out } else { -to };
            at + to + from.normalize_or(Vec3::Z) * room
        } else {
            goal
        };
        let way = end - at;
        let far = way.length();
        let step = (pace.max(0.6) * AHEAD).min(far.max(0.1));
        let there = if blocked(end) && dist > 1e-3 {
            // Past them, along the edge of the room they need.
            let ahead = to / dist;
            let left = Vec3::Y.cross(ahead);
            let side = if way.dot(left) < -0.05 { -1.0 } else { 1.0 };
            let turn = if dist > room {
                (room / dist).asin()
            } else {
                core::f32::consts::FRAC_PI_2 + (1.0 - dist / room)
            };
            at + Quat::from_rotation_y(side * turn) * ahead * step
        } else {
            at + way.normalize_or_zero() * step.min(far)
        };
        Some((dist, there - goal))
    };
    others
        .into_iter()
        .filter_map(one)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, by)| by.clamp_length_max(FARTHEST))
}

/// Somebody lies on the ground from one of `them` to the other, and somebody
/// else goes by with `speed`, whose place is at `home`. Tells how far from it
/// they should be, round whichever end is nearer and has room (`open`);
/// nothing if the way is clear. One sees that from afar, and leaves the way
/// for it in good time.
pub fn skirt(
    home: Vec3,
    speed: Vec3,
    them: [Vec3; 2],
    room: f32,
    open: &dyn Fn(Vec3) -> bool,
) -> Option<Vec3> {
    let flat = |v: Vec3| v.with_y(0.0);
    let [a, b] = them.map(|p| flat(p - home));
    let speed = flat(speed);
    let pace = speed.length();
    if pace < 0.30 {
        // Nobody stands on them.
        let long = b - a;
        let t = (-a.dot(long) / long.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let near = a + long * t;
        let far = near.length();
        if far >= room {
            return None;
        }
        let out = if far > 0.05 {
            near / -far
        } else {
            Vec3::Y.cross(long).normalize_or(Vec3::X)
        };
        let sides = [near + out * room, near - out * room];
        return sides.into_iter().find(|by| open(home + *by));
    }
    let ahead = speed / pace;
    let left = Vec3::Y.cross(ahead);
    // How far on they lie, and how far to the left of the way.
    let [a, b] = [a, b].map(|p| (p.dot(ahead), p.dot(left)));
    let (low, high) = (a.1.min(b.1), a.1.max(b.1));
    if low > room || high < -room {
        return None;
    }
    let round = |side: f32| {
        // Only what lies on that side of the way has to be got round.
        let edge = -side * room;
        let cut = |p: (f32, f32), q: (f32, f32)| {
            if side * (p.1 - edge) >= 0.0 || (q.1 - p.1).abs() < 1e-4 {
                p.0
            } else {
                p.0 + (q.0 - p.0) * ((edge - p.1) / (q.1 - p.1)).clamp(0.0, 1.0)
            }
        };
        let (p, q) = (cut(a, b), cut(b, a));
        let by = if side > 0.0 { high + room } else { low - room };
        (by, p.min(q) - room, p.max(q) + room)
    };
    // Beside them there has to be room. The nearer way is the better one, if
    // there is as much before and behind them too.
    let free = |&(by, from, to): &(f32, f32, f32)| {
        let at = |on: f32| u8::from(open(home + ahead * on + left * by));
        at(0.5 * (from + to)) * (1 + at(from) + at(to))
    };
    let ways = [round(1.0), round(-1.0)].map(|way| (free(&way), way));
    let better = |a: &&(u8, (f32, f32, f32)), b: &&(u8, (f32, f32, f32))| {
        let near = b.1.0.abs().total_cmp(&a.1.0.abs());
        a.0.cmp(&b.0).then(near)
    };
    let &(_, (by, from, to)) = ways.iter().filter(|w| w.0 > 0).max_by(better)?;
    // Sideways nobody goes faster than they can.
    let slope = 1.5 * by.abs() * (pace / 1.1).max(1.0);
    let now = 0.22 * pace;
    let off = (from - now).max(now - to).max(0.0);
    (off < slope).then(|| left * by * smooth(1.0 - off / slope))
}

#[cfg(test)]
mod tests {
    use super::*;

    use core::f32::consts::PI;

    const DT: f32 = 1.0 / 60.0;

    /// Somebody whose place in the world goes along `way` at `speed`.
    struct Walker {
        home: Vec3,
        speed: Vec3,
        aside: Vec3,
        pace: Vec3,
    }

    impl Walker {
        fn new(home: Vec3, speed: Vec3) -> Self {
            Self {
                home,
                speed,
                aside: Vec3::ZERO,
                pace: Vec3::ZERO,
            }
        }

        fn at(&self) -> Vec3 {
            self.home + self.aside
        }

        fn step(&mut self, others: &[Vec3]) {
            self.home += self.speed * DT;
            let by = round(
                self.at(),
                self.home,
                self.speed,
                others.iter().copied(),
                ROOM,
            );
            match by {
                Some(by) => dodge(&mut self.aside, &mut self.pace, by, DT),
                None => rejoin(&mut self.aside, &mut self.pace, DT),
            }
        }
    }

    /// The nearest two come to each other, and the fastest one goes.
    fn meet(a: &mut Walker, b: &mut Walker, seconds: f32) -> (f32, f32) {
        let (mut near, mut fast) = (f32::MAX, 0.0_f32);
        for _ in 0..(seconds / DT) as usize {
            let (x, y) = (a.at(), b.at());
            for (w, o) in [(&mut *a, y), (&mut *b, x)] {
                if w.speed != Vec3::ZERO || w.aside != Vec3::ZERO {
                    w.step(&[o]);
                }
                fast = fast.max((w.speed + w.pace).length());
            }
            near = near.min((a.at() - b.at()).length());
        }
        (near, fast)
    }

    #[test]
    fn somebody_behind_a_corner_is_walked_round_too() {
        let ways = [
            (0.8, 0.8),
            (1.2, 0.8),
            (1.2, 1.0),
            (1.2, 0.7),
            (2.0, 1.1),
            (3.2, 1.6),
        ];
        for (speed, after) in ways {
            for beside in [-0.1, 0.0, 0.1] {
                let there = Vec3::new(-after, 0.0, beside);
                let mut a = Walker::new(Vec3::new(0.0, 0.0, -2.0), Vec3::Z * speed);
                let (mut near, mut fast) = (f32::MAX, 0.0_f32);
                for _ in 0..(6.0 / DT) as usize {
                    if a.home.z >= 0.0 {
                        a.speed = Vec3::NEG_X * speed;
                    }
                    a.step(&[there]);
                    fast = fast.max((a.speed + a.pace).length());
                    near = near.min((a.at() - there).length());
                }
                assert!(near > 0.48, "{speed} {after} {beside}: {near}");
                assert!(fast < speed + 0.8, "{speed} {after} {beside}: {fast} m/s");
            }
        }
    }

    #[test]
    fn somebody_in_the_way_is_walked_round() {
        for speed in [0.8, 1.2, 2.0, 2.8, 3.2] {
            for beside in [-0.4, -0.1, 0.0, 0.03, 0.3, 0.55] {
                let mut a = Walker::new(Vec3::new(beside, 0.0, -4.0), Vec3::Z * speed);
                let mut b = Walker::new(Vec3::ZERO, Vec3::ZERO);
                let (near, fast) = meet(&mut a, &mut b, 9.0 / speed + 1.0);
                assert!(near > 0.50, "{speed} m/s, {beside}: {near} m apart");
                assert!(fast < speed + 0.6, "{speed} m/s, {beside}: {fast} m/s");
                assert_eq!(b.at(), Vec3::ZERO, "whoever stands is left in peace");
                assert!(a.aside.length() < 0.01, "they never came back: {}", a.aside);
            }
        }
    }

    #[test]
    fn two_who_come_toward_each_other_both_go_left() {
        for beside in [-0.1, 0.0, 0.2] {
            let mut a = Walker::new(Vec3::new(beside, 0.0, -3.0), Vec3::Z * 1.2);
            let mut b = Walker::new(Vec3::Z * 3.0, Vec3::NEG_Z * 1.2);
            let mut most = [0.0_f32; 2];
            let mut near = f32::MAX;
            for _ in 0..360 {
                let (x, y) = (a.at(), b.at());
                a.step(&[y]);
                b.step(&[x]);
                most[0] = most[0].max(a.aside.x);
                most[1] = most[1].max(-b.aside.x);
                near = near.min((a.at() - b.at()).length());
            }
            assert!(near > 0.44, "{beside}: {near}");
            assert!(most[0].max(most[1]) < 0.75, "{beside}: {most:?}");
            assert!(a.aside.length() < 0.01 && b.aside.length() < 0.01);
        }
    }

    #[test]
    fn nobody_stops_inside_somebody_else() {
        let mut a = Walker::new(Vec3::new(0.05, 0.0, -3.0), Vec3::Z * 1.2);
        let mut b = Walker::new(Vec3::ZERO, Vec3::ZERO);
        let (near, _) = meet(&mut a, &mut b, 2.5);
        // Its place in the world is where the other one stands.
        a.speed = Vec3::ZERO;
        a.home = Vec3::new(0.05, 0.0, 0.0);
        let (still, _) = meet(&mut a, &mut b, 4.0);
        assert!(near.min(still) > 0.44, "{near} {still}");
        let rests = a.at();
        meet(&mut a, &mut b, 1.0);
        assert!((a.at() - rests).length() < 0.02, "they keep shuffling");
        assert!((0.5..0.7).contains(&rests.length()), "{rests}");
    }

    /// How near `p` is to somebody who lies from `a` to `b`.
    fn beside(p: Vec3, [a, b]: [Vec3; 2]) -> f32 {
        let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        (p - a - (b - a) * t).length()
    }

    #[test]
    fn nobody_walks_over_somebody_who_lies_there() {
        let mut worst = [f32::MAX, 0.0, 0.0];
        for speed in [0.6, 1.2, 2.0, 3.2] {
            for turn in 0..12 {
                for shift in [-0.9, -0.5, -0.1, 0.0, 0.3, 0.75] {
                    let along = Quat::from_rotation_y(turn as f32 * PI / 12.0) * Vec3::Z;
                    let middle = Vec3::X * shift;
                    let them = [middle - along * 0.8, middle + along * 0.8];
                    let mut a = Walker::new(Vec3::Z * -9.0, Vec3::Z * speed);
                    let (mut near, mut fast, mut most) = (f32::MAX, 0.0_f32, 0.0_f32);
                    for _ in 0..(18.0 / speed / DT) as usize {
                        a.home += a.speed * DT;
                        match skirt(a.home, a.speed, them, LIES, &|_| true) {
                            Some(by) => dodge(&mut a.aside, &mut a.pace, by, DT),
                            None => rejoin(&mut a.aside, &mut a.pace, DT),
                        }
                        near = near.min(beside(a.at(), them));
                        fast = fast.max(a.pace.length());
                        most = most.max(a.aside.length());
                    }
                    let what = format!("{speed} m/s, turned {turn}, {shift} m beside");
                    assert!(near > 0.36, "{what}: {near} m from them");
                    assert!(fast < 1.41, "{what}: {fast} m/s sideways");
                    assert!(a.aside.length() < 0.01, "{what}: {} m off", a.aside);
                    worst = [worst[0].min(near), worst[1].max(fast), worst[2].max(most)];
                }
            }
        }
        println!("{worst:?}");
        assert!(worst[2] < 1.36, "{} m out of the way", worst[2]);
    }

    #[test]
    fn whoever_stops_does_not_stand_on_them() {
        let them = [Vec3::new(-0.8, 0.0, 0.1), Vec3::new(0.8, 0.0, 0.0)];
        for x in [-1.0, -0.3, 0.0, 0.6] {
            let mut a = Walker::new(Vec3::X * x, Vec3::ZERO);
            for _ in 0..150 {
                match skirt(a.home, a.speed, them, LIES, &|_| true) {
                    Some(by) => dodge(&mut a.aside, &mut a.pace, by, DT),
                    None => rejoin(&mut a.aside, &mut a.pace, DT),
                }
            }
            let near = beside(a.at(), them);
            assert!(near > 0.44 && a.pace == Vec3::ZERO, "{x}: {near}");
        }
        // Where a wall is on one side, the other one has to do.
        let wall = |p: Vec3| p.x < 0.2;
        let way = [Vec3::new(-0.6, 0.0, 2.0), Vec3::new(0.4, 0.0, 2.0)];
        let by = |z: f32| skirt(Vec3::Z * z, Vec3::Z, way, LIES, &wall).unwrap();
        assert!(by(2.0).x < -1.0, "{}", by(2.0));
        assert!(skirt(Vec3::Z * -4.0, Vec3::Z, way, LIES, &wall).is_none());
        assert!(skirt(Vec3::X * 1.2, Vec3::Z, way, LIES, &wall).is_none());
        // So it has where something stands right before them on that side.
        let bed = |p: Vec3| !(p.x > 0.3 && (0.4..1.8).contains(&p.z));
        let by = skirt(Vec3::Z * 2.0, Vec3::Z, way, LIES, &bed).unwrap();
        assert!(by.x < -1.0, "{by}");
        // With something there on both sides they squeeze past it.
        let beds = |p: Vec3| !(p.x.abs() > 0.3 && (0.4..1.8).contains(&p.z));
        let by = skirt(Vec3::Z * 2.0, Vec3::Z, way, LIES, &beds).unwrap();
        assert!((0.80..0.90).contains(&by.x), "{by}");
    }

    #[test]
    fn a_free_way_is_kept() {
        let at = Vec3::new(3.0, 0.0, 1.0);
        for o in [
            Vec3::new(3.0, 0.0, -1.0),
            Vec3::new(4.0, 0.0, 1.5),
            Vec3::ZERO,
        ] {
            assert_eq!(round(at, at, Vec3::Z * 1.2, [o], ROOM), None, "{o}");
        }
    }
}
