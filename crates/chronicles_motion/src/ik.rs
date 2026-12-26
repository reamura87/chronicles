//! The game's own two-link solver, in any plane.
//!
//! Stage 31.1 gave every figure an analytic solver for hip, knee and ankle
//! in the sagittal plane, and Stage 32 a contact plane under each sole. Both
//! live here now. The legs use them as they always did; the same solver also
//! takes the hands to a mouth, a belly or a knee, where the plane the elbow
//! bends in is free and is picked for a wrist that is comfortable.
use crate::{
    bone,
    math::{Spring, frame, smooth, turn, untwist},
    pose::{Arm, Joint},
    rig::Skeleton,
};
use glam::{Quat, Vec2, Vec3};
use std::f32::consts::TAU;

/// Where the middle joint and the end of two links are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Links {
    pub middle: Vec3,
    pub end: Vec3,
}

/// Bends two links of lengths `a` and `b` from `from` to `goal`, the middle
/// joint out toward `toward`. A goal out of reach is met as nearly as the
/// links allow.
pub fn solve(from: Vec3, goal: Vec3, toward: Vec3, [a, b]: [f32; 2]) -> Links {
    let delta = goal - from;
    let d = delta.length().clamp((a - b).abs() + 1e-5, a + b - 1e-5);
    let axis = delta.try_normalize().unwrap_or(Vec3::NEG_Y);
    let out = (toward - axis * toward.dot(axis))
        .try_normalize()
        .unwrap_or_else(|| axis.any_orthonormal_vector());
    let along = (a * a - b * b + d * d) / (2. * d);
    let bend = (a * a - along * along).max(0.).sqrt();
    Links {
        middle: from + axis * along + out * bend,
        end: from + axis * d,
    }
}

/// The distance between the ends of two links when the joint between them is
/// bent this far from straight.
pub fn span([a, b]: [f32; 2], bend: f32) -> f32 {
    (a * a + b * b + 2. * a * b * bend.cos()).max(0.).sqrt()
}

/// An arm is never pulled quite straight: near its full length `long` the
/// distance `d` it is asked for counts less and less. Without that an elbow
/// would snap open and shut there.
pub fn ease(d: f32, long: f32) -> f32 {
    let soft = 0.05 * long;
    let over = d - (long - soft);
    if over <= 0. {
        d
    } else {
        long - soft * (-over / soft).exp()
    }
}

/// How far from straight the joint is when the ends are `d` apart.
pub fn bent([a, b]: [f32; 2], d: f32) -> f32 {
    ((d * d - a * a - b * b) / (2. * a * b))
        .clamp(-1., 1.)
        .acos()
}

/// The ground under a shoe at `at`, pointing along `turn`: how high it is and
/// which way it faces. The slope is taken across the whole sole, not just
/// under the heel.
pub fn contact(height: &dyn Fn(f32, f32) -> f32, at: Vec2, turn: f32, size: f32) -> (f32, Vec3) {
    let (s, c) = turn.sin_cos();
    let (front, side) = (Vec2::new(s, c), Vec2::new(c, -s));
    let h = |p: Vec2| height(p.x, p.y);
    let dx = (h(at + side * 0.05 * size) - h(at - side * 0.05 * size)) / (0.10 * size);
    let dz = (h(at + front * 0.18 * size) - h(at - front * 0.08 * size)) / (0.26 * size);
    let g = side * dx + front * dz;
    // A sole does not follow anything steeper than an ankle can.
    let g = g.clamp_length_max(0.55);
    (h(at), Vec3::new(-g.x, 1., -g.y).normalize())
}

/// Where a hand should go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub wrist: Vec3,
    /// How the hand is turned from rest.
    pub hand: Quat,
    /// Where the elbow would like to be, seen from the line between shoulder
    /// and wrist, and how firmly.
    pub elbow: Vec3,
    pub firm: f32,
}

/// The two ways a wrist bends, from the turn of the hand on the forearm:
/// toward the palm, and toward the thumb.
pub fn wrist_angles(s: &Skeleton, side: usize, wrist: Quat) -> [f32; 2] {
    let p = &s.palm[side];
    let w = crate::math::log(wrist);
    [w.dot(p.along.cross(p.face)), w.dot(p.along.cross(p.thumb))]
}

/// The turn of a hand on the forearm from those two angles.
pub fn wrist(s: &Skeleton, side: usize, [palm, thumb]: [f32; 2]) -> Quat {
    let p = &s.palm[side];
    crate::math::exp(p.along.cross(p.face) * palm + p.along.cross(p.thumb) * thumb)
}

/// How far each joint of an arm goes before it hurts: wrist toward the palm
/// and back, toward the thumb and the little finger; forearm palm down and
/// palm up; upper arm turned in and out; elbow.
pub const WRIST: [f32; 4] = [1.22, 1.13, 0.35, 0.61];
pub const ROLL: [f32; 2] = [1.45, 1.52];
pub const TURN: [f32; 2] = [1.45, 1.40];
pub const ELBOW: f32 = 2.52;

/// Turns the angles of an arm that puts elbow and wrist where asked.
pub fn fold(
    s: &Skeleton,
    side: usize,
    chest: Quat,
    shoulder: Vec3,
    at: Links,
    hand: Quat,
) -> Option<Arm> {
    let rest = &s.arm[side];
    let u = (at.middle - shoulder).try_normalize()?;
    let f = (at.end - at.middle).try_normalize()?;
    let hinge = u.cross(f).try_normalize()?;
    let upper = frame(hinge, u) * frame(rest.hinge, rest.upper).inverse();
    let elbow = u.angle_between(f);
    let fore = upper * Quat::from_axis_angle(rest.hinge, elbow - rest.bend);
    // hand = fore * roll * wrist: the roll is taken first.
    let (swing, twist) = untwist((fore.inverse() * hand).inverse(), rest.lower);
    Some(Arm {
        upper: chest.inverse() * upper,
        elbow,
        roll: -twist * bone::sign(side),
        wrist: swing.inverse(),
    })
}

/// How far the upper arm is turned about itself; inward is positive.
pub fn arm_turn(s: &Skeleton, side: usize, upper: Quat) -> f32 {
    untwist(upper, s.arm[side].upper).1 * bone::sign(side)
}

/// How far an upper arm turned this way goes round itself. A lifted one turns
/// further out: that is how a hand gets behind the head.
fn turn_range(s: &Skeleton, side: usize, upper: Quat) -> [f32; 2] {
    let axis = s.arm[side].upper;
    let lifted = 0.5 - 0.5 * (upper * axis).dot(axis);
    [TURN[0], TURN[1] + 0.40 * smooth(lifted * 2.)]
}

fn strain(x: f32, [plus, minus]: [f32; 2]) -> f32 {
    let r = if x > 0. { x / plus } else { -x / minus };
    let r2 = r * r;
    // Gentle in the middle of the range and steep near its end, remaining
    // strictly monotonic past the limit without overpowering trunk clearance.
    let s = 0.10 * r2 + 0.9 * r2 * r2 * r2;
    let base = s / (1. + s / 3.0);
    let over = (r - 1.0).clamp(0.0, 2.0);
    base + 0.25 * over * over
}

fn behind_back_penalty(s: &Skeleton, side: usize, upper: Quat) -> f32 {
    let u = (upper * s.arm[side].upper).normalize_or(Vec3::NEG_Y);
    if u.y >= 0.15 {
        return 0.;
    }
    let outward = bone::sign(side) * u.x;
    let back = (-0.20 - u.z).max(0.);
    let cross = (-0.10 - outward).max(0.);
    back * cross * 4.0
}

/// What it costs to have a point of the arm this deep in the trunk.
fn buried(deep: f32) -> f32 {
    deep * (1. + 30. * deep)
}

/// The way an elbow stands out of the line between shoulder and wrist, and
/// how fast it swings round that line. A straight arm has one too.
#[derive(Clone, Copy, Debug)]
pub struct Swing {
    pub out: Vec3,
    pub speed: f32,
}

/// Bends an arm so its hand meets `r`. The elbow may swing round the line
/// from shoulder to wrist; it settles where the wrist, the forearm and the
/// shoulder are most at ease, near where it was asked to be, and out of the
/// body. If the elbow `was` somewhere a moment `dt` ago it gets there in its
/// own time. `inside` says how deep a point is in the trunk.
#[allow(clippy::too_many_arguments)] // all that an arm has to heed
pub fn arm(
    s: &Skeleton,
    side: usize,
    chest: &Joint,
    shoulder: Vec3,
    r: &Reach,
    was: Option<Swing>,
    dt: f32,
    inside: &dyn Fn(Vec3) -> f32,
) -> (Arm, Swing) {
    let rest = &s.arm[side];
    let axis = (r.wrist - shoulder).normalize_or(Vec3::NEG_Y);
    let far = r.wrist.distance(shoulder);
    let wrist = shoulder + axis * ease(far, rest.lengths[0] + rest.lengths[1]);
    let first = (r.elbow - axis * r.elbow.dot(axis))
        .try_normalize()
        .unwrap_or_else(|| axis.any_orthonormal_vector());
    let second = axis.cross(first);
    let try_at = |a: f32| {
        let toward = first * a.cos() + second * a.sin();
        let links = solve(shoulder, wrist, toward, rest.lengths);
        fold(s, side, chest.turn, shoulder, links, r.hand).map(|arm| (arm, links))
    };
    let was = was.and_then(|h| {
        let d = (h.out - axis * h.out.dot(axis)).try_normalize()?;
        Some((d.dot(second).atan2(d.dot(first)), h.speed))
    });
    let eval = |a: f32| -> Option<(f32, Arm)> {
        let (arm, links) = try_at(a)?;
        let [palm, thumb] = wrist_angles(s, side, arm.wrist);
        let fore = links.middle.lerp(links.end, 0.45);
        let c = r.firm * (1. - a.cos())
            + was.map_or(0., |(w, _)| 0.35 * (1. - (a - w).cos()))
            + strain(palm, [WRIST[0], WRIST[1]])
            + strain(thumb, [WRIST[2], WRIST[3]])
            + strain(arm.roll, ROLL)
            + 0.8 * strain(arm_turn(s, side, arm.upper), turn_range(s, side, arm.upper))
            + 6.0 * behind_back_penalty(s, side, arm.upper)
            + 22. * buried(inside(links.middle))
            + 18. * buried(inside(fore))
            + 14. * buried(inside(shoulder.lerp(links.middle, 0.62)));
        Some((c, arm))
    };
    const N: usize = 24;
    let mut sum = Vec2::ZERO;
    let mut costs = [f32::MAX; N];
    let mut least = f32::MAX;
    let mut best_angle = 0.;
    for (i, c) in costs.iter_mut().enumerate() {
        let a = i as f32 / N as f32 * TAU;
        let Some((cost, _)) = eval(a) else {
            continue;
        };
        *c = cost;
        if cost < least {
            least = cost;
            best_angle = a;
        }
    }
    for (i, c) in costs.iter().enumerate() {
        let a = i as f32 / N as f32 * TAU;
        sum += Vec2::from_angle(a) * (-(c - least) * 16.).exp();
    }
    let mut angle = if sum.length_squared() < 1e-6 {
        best_angle
    } else {
        sum.y.atan2(sum.x)
    };
    let mut speed = 0.;
    if let Some((w, v)) = was {
        let mut swing = Spring { x: 0., v };
        angle = w + swing.follow(turn(w, angle), 1.7, 1., dt);
        speed = swing.v;
    }
    let mut arm = try_at(angle)
        .or_else(|| try_at(angle + 0.01))
        .map_or_else(|| Arm::hanging(s, side), |(a, _)| a);
    arm.limit(s, side);
    let out = first * angle.cos() + second * angle.sin();
    (arm, Swing { out, speed })
}

/// Eases `x` against a limit instead of stopping it dead.
pub fn soften(x: f32, most: f32) -> f32 {
    let knee = most * 0.86;
    if x.abs() <= knee {
        x
    } else {
        let over = (x.abs() - knee) / (most - knee);
        x.signum() * (knee + (most - knee) * over / (1. + over))
    }
}

fn between(x: f32, plus: f32, minus: f32) -> f32 {
    soften(x, if x > 0. { plus } else { minus })
}

impl Arm {
    pub fn hanging(s: &Skeleton, side: usize) -> Self {
        Self {
            upper: Quat::IDENTITY,
            elbow: s.arm[side].bend,
            roll: 0.,
            wrist: Quat::IDENTITY,
        }
    }

    /// An upper arm turns about itself only so fast, and `turning` gets only
    /// so much faster at a time. Where it is suddenly held the other way round
    /// it gets there through the middle of its range, not past the end of it.
    pub fn after(&mut self, was: &Self, turning: &mut f32, s: &Skeleton, side: usize, dt: f32) {
        const MOST: f32 = 16.;
        const QUICKENS: f32 = 260.;
        let axis = s.arm[side].upper;
        let (from, to) = (was.upper * axis, self.upper * axis);
        let kept = Quat::from_rotation_arc(from, to) * was.upper;
        let mut by = untwist(self.upper * kept.inverse(), to).1;
        let more = QUICKENS * dt;
        let as_it_is = by / dt;
        if as_it_is.abs() <= MOST && (as_it_is - *turning).abs() <= more {
            *turning = as_it_is;
            return;
        }
        if by.abs() > MOST * dt && to.dot(axis) > -0.80 {
            by = (arm_turn(s, side, self.upper) - arm_turn(s, side, was.upper)) * bone::sign(side);
        }
        // As fast as it can still stop there.
        let fast = (2. * QUICKENS * by.abs())
            .sqrt()
            .min(MOST)
            .min(by.abs() / dt);
        *turning += (fast * by.signum() - *turning).clamp(-more, more);
        let step = Quat::from_axis_angle(to, *turning * dt);
        self.upper = (step * kept).normalize();
    }

    /// Keeps every joint inside the range a person has with smooth easing.
    pub fn limit(&mut self, s: &Skeleton, side: usize) {
        self.elbow = self.elbow.clamp(0.02, ELBOW);
        self.roll = between(self.roll, ROLL[0] * 1.1, ROLL[1] * 1.1);
        let [palm, thumb] = wrist_angles(s, side, self.wrist);
        self.wrist = wrist(
            s,
            side,
            [
                between(palm, WRIST[0] * 1.12, WRIST[1] * 1.12),
                between(thumb, WRIST[2] * 1.15, WRIST[3] * 1.15),
            ],
        );
        // Smoothly fade humerus twist clamp as the arm approaches straight overhead
        // so there is no discontinuity or sudden skip near the antipode.
        let axis = s.arm[side].upper;
        let dot = (self.upper * axis).dot(axis);
        let w = smooth((dot + 0.90) / 0.12);
        if w <= 1e-4 {
            return;
        }
        let turn = arm_turn(s, side, self.upper);
        let range = turn_range(s, side, self.upper);
        let kept = between(turn, range[0] * 1.15, range[1] * 1.15);
        if (turn - kept).abs() > 1e-5 {
            self.upper = (self.upper
                * Quat::from_axis_angle(axis, (kept - turn) * w * bone::sign(side)))
            .normalize();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{math::signed, pose::Pose};

    /// What the leg solver of Stage 31.1 gave, line for line.
    fn first_solver(hip: Vec3, target: Vec3, femur: f32, calf: f32) -> (Vec3, Vec3) {
        let delta = target - hip;
        let d = delta
            .length()
            .clamp((femur - calf).abs() + 0.00001, femur + calf - 0.00001);
        let axis = delta.try_normalize().unwrap_or(Vec3::NEG_Y);
        let forward = Vec3::new(0., axis.z, -axis.y);
        let reach = (femur * femur - calf * calf + d * d) / (2. * d);
        let bend = (femur * femur - reach * reach).max(0.).sqrt();
        (hip + axis * reach + forward * bend, hip + axis * d)
    }

    #[test]
    fn in_the_sagittal_plane_it_is_the_solver_the_game_had() {
        for i in 0..200 {
            let hip = Vec3::new(0., 0.9 + 0.03 * signed(1, i), 0.);
            let foot = Vec3::new(0., 0.3 * signed(2, i).abs(), 0.5 * signed(3, i));
            let (knee, ankle) = first_solver(hip, foot, 0.43, 0.36);
            let new = solve(hip, foot, Vec3::Z, [0.43, 0.36]);
            assert!(new.middle.distance(knee) < 1e-4 && new.end.distance(ankle) < 1e-4);
        }
    }

    #[test]
    fn unreachable_and_coincident_goals_are_finite() {
        for goal in [Vec3::ZERO, Vec3::Y * -20., Vec3::Z * 1e-9] {
            let l = solve(Vec3::ZERO, goal, Vec3::Z, [0.43, 0.395]);
            assert!(l.middle.is_finite() && l.end.is_finite());
            assert!(l.end.length() <= 0.825 && (l.middle.length() - 0.43).abs() < 1e-4);
        }
    }

    #[test]
    fn a_sole_meets_the_slope_at_both_ends() {
        let slope = |x: f32, z: f32| x * 0.17 + z * 0.29;
        for turn in [0., 0.6, -2.] {
            let (h, n) = contact(&slope, Vec2::new(0.4, 0.2), turn, 1.);
            assert!((h - slope(0.4, 0.2)).abs() < 1e-5);
            // The plane under the shoe is the slope itself.
            assert!(n.distance(Vec3::new(-0.17, 1., -0.29).normalize()) < 1e-3);
        }
    }

    #[test]
    fn hands_arrive_where_they_are_sent() {
        for broad in [true, false] {
            let s = Skeleton::plain(broad);
            for side in 0..2 {
                let mut p = Pose::rest(&s);
                let sx = bone::sign(side);
                for i in 0..60 {
                    let chest = p.trunk(&s)[bone::CHEST];
                    let (_, _, shoulder) = p.shoulder(&s, &chest, side);
                    // Somewhere in front of the body, the palm any way that
                    // the wrist can follow.
                    let wrist = Vec3::new(
                        sx * (0.12 + 0.16 * signed(1, i)),
                        1.25 + 0.25 * signed(2, i),
                        0.32 + 0.08 * signed(3, i),
                    );
                    if wrist.distance(shoulder) > 0.98 * span(s.arm[side].lengths, 0.) {
                        continue;
                    }
                    let r = Reach {
                        wrist,
                        hand: Quat::from_rotation_x(-1.4 + 0.3 * signed(4, i)),
                        elbow: Vec3::new(sx * 0.6, -0.8, -0.2),
                        firm: 0.5,
                    };
                    p.arm[side] = arm(&s, side, &chest, shoulder, &r, None, 0., &|_| 0.).0;
                    let j = p.joints(&s);
                    let got = j.all[bone::of(side, bone::HAND)];
                    assert!(got.at.distance(wrist) < 1e-3, "{} {wrist}", got.at);
                    let [palm, thumb] = wrist_angles(&s, side, p.arm[side].wrist);
                    assert!((-1.3..1.4).contains(&palm) && (-0.75..0.45).contains(&thumb));
                    // Elbows only bend one way.
                    assert!((0.02..=ELBOW).contains(&p.arm[side].elbow));
                }
            }
        }
    }
}
