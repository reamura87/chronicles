//! Fencing with a sword in the right hand.
//!
//! Every act here is a path through a few places where the hand and the blade
//! are at a certain moment, given as somebody sees them who stands upright and
//! looks ahead. All of them begin and end in the guard, so one goes over into
//! the next without a halt, and each can break off anywhere. The hips lead,
//! the chest comes after them and the hand last, as in a real cut.
use crate::{
    act::Act,
    aim::{Aim, Pace},
    bone,
    hand::{Contact, Hold},
    marks::Marks,
    math::{lerp, reach, smooth, wander},
    pose::Digits,
};
use glam::{Quat, Vec2, Vec3};

/// Seconds at which the edge or the point is where it hurts, and at which the
/// one who does it is in the guard again. Nothing for what is no attack.
pub fn times(act: Act) -> Option<[f32; 2]> {
    match act {
        Act::Slash => Some([0.42, 0.98]),
        Act::Backslash => Some([0.40, 0.96]),
        Act::Thrust => Some([0.40, 0.95]),
        _ => None,
    }
}

/// When the blade is up to ward off, for as long as the hand keeps it there.
pub const WARDS: f32 = 0.13;
/// When the hand has the hilt at the belt, and when the sword is drawn. It
/// goes back the same way.
pub const GRIPS: f32 = 0.34;
pub const DRAWN: f32 = 0.86;

/// How a hilt lies in the fist: so much along the fingers and so much toward
/// the thumb. Well aslant, or no wrist could bring the blade in line with the
/// arm.
pub const LIES: [f32; 2] = [0.644, 0.765];

/// The hilt of a sword in its scabbard at the left hip, and which way the
/// blade goes from there.
pub const HILT: Vec3 = Vec3::new(0.175, 1.00, 0.115);
pub const HANGS: Vec3 = Vec3::new(0.10, -0.78, -0.62);

/// One moment of it.
#[derive(Clone, Copy, Debug)]
struct Key {
    at: f32,
    grip: Vec3,
    /// From the hilt to the point.
    up: Vec3,
    /// The other hand.
    free: Vec3,
    /// How far the shoulders are round to the left, and forward.
    twist: f32,
    bend: f32,
    /// Down in the knees, a step forward, and the weight: 1 is on the left.
    drop: f32,
    step: f32,
    weight: f32,
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// The right foot in front, the point at the other one's throat.
const GUARD: Key = Key {
    at: 0.,
    grip: v(-0.17, 1.06, 0.34),
    up: v(0.16, 0.66, 0.73),
    free: v(0.17, 1.13, 0.20),
    twist: 0.30,
    bend: 0.08,
    drop: 0.055,
    step: 0.,
    weight: 0.05,
};

/// Over the right shoulder, and down through to the left hip.
const SLASH: [Key; 6] = [
    GUARD,
    Key {
        at: 0.24,
        grip: v(-0.30, 1.50, 0.04),
        up: v(-0.42, 0.62, -0.66),
        free: v(0.17, 1.22, 0.32),
        twist: -0.34,
        bend: -0.02,
        drop: 0.045,
        step: -0.05,
        weight: 0.42,
    },
    Key {
        at: 0.42,
        grip: v(-0.08, 1.27, 0.54),
        up: v(0.14, 0.16, 0.98),
        free: v(0.27, 1.08, 0.10),
        twist: 0.36,
        bend: 0.18,
        drop: 0.10,
        step: 0.30,
        weight: -0.40,
    },
    Key {
        at: 0.53,
        grip: v(0.15, 1.02, 0.42),
        up: v(0.80, -0.40, 0.44),
        free: v(0.33, 1.02, 0.03),
        twist: 0.62,
        bend: 0.25,
        drop: 0.12,
        step: 0.33,
        weight: -0.46,
    },
    Key {
        at: 0.66,
        grip: v(0.17, 0.98, 0.35),
        up: v(0.88, -0.20, 0.42),
        free: v(0.31, 1.04, 0.05),
        twist: 0.58,
        bend: 0.20,
        drop: 0.10,
        step: 0.24,
        weight: -0.30,
    },
    Key { at: 0.98, ..GUARD },
];

/// From over the left shoulder, back down to the right.
const BACKSLASH: [Key; 6] = [
    GUARD,
    Key {
        at: 0.22,
        grip: v(0.10, 1.40, 0.27),
        up: v(0.66, 0.60, -0.45),
        free: v(0.20, 1.10, 0.18),
        twist: 0.66,
        bend: 0.03,
        drop: 0.05,
        step: -0.03,
        weight: 0.36,
    },
    Key {
        at: 0.40,
        grip: v(-0.16, 1.26, 0.54),
        up: v(0.02, 0.10, 0.99),
        free: v(0.28, 1.06, 0.09),
        twist: 0.16,
        bend: 0.15,
        drop: 0.09,
        step: 0.28,
        weight: -0.38,
    },
    Key {
        at: 0.51,
        grip: v(-0.38, 1.10, 0.36),
        up: v(-0.78, -0.26, 0.56),
        free: v(0.32, 1.04, 0.04),
        twist: -0.16,
        bend: 0.17,
        drop: 0.10,
        step: 0.30,
        weight: -0.42,
    },
    Key {
        at: 0.64,
        grip: v(-0.39, 1.06, 0.30),
        up: v(-0.74, -0.06, 0.66),
        free: v(0.29, 1.06, 0.07),
        twist: -0.12,
        bend: 0.13,
        drop: 0.09,
        step: 0.20,
        weight: -0.24,
    },
    Key { at: 0.96, ..GUARD },
];

/// Drawn back to the hip, and all of the body behind the point.
const THRUST: [Key; 6] = [
    GUARD,
    Key {
        at: 0.22,
        grip: v(-0.27, 1.12, 0.10),
        up: v(0.12, 0.10, 0.98),
        free: v(0.12, 1.20, 0.33),
        twist: -0.30,
        bend: 0.03,
        drop: 0.08,
        step: -0.07,
        weight: 0.48,
    },
    Key {
        at: 0.40,
        grip: v(-0.07, 1.27, 0.68),
        up: v(0.03, 0.03, 0.99),
        free: v(0.30, 1.04, 0.02),
        twist: 0.58,
        bend: 0.22,
        drop: 0.15,
        step: 0.44,
        weight: -0.52,
    },
    Key {
        at: 0.49,
        grip: v(-0.07, 1.26, 0.68),
        up: v(0.03, 0.02, 0.99),
        free: v(0.31, 1.03, 0.01),
        twist: 0.60,
        bend: 0.23,
        drop: 0.15,
        step: 0.45,
        weight: -0.52,
    },
    Key {
        at: 0.66,
        grip: v(-0.17, 1.13, 0.36),
        up: v(0.10, 0.34, 0.93),
        free: v(0.23, 1.10, 0.12),
        twist: 0.36,
        bend: 0.13,
        drop: 0.09,
        step: 0.20,
        weight: -0.12,
    },
    Key { at: 0.95, ..GUARD },
];

/// The blade across, the hilt low on the left, the point up on the right.
const WARD: Key = Key {
    at: WARDS,
    grip: v(0.07, 1.17, 0.42),
    up: v(-0.46, 0.86, 0.20),
    free: v(0.22, 1.16, 0.20),
    twist: 0.38,
    bend: 0.03,
    drop: 0.085,
    step: -0.07,
    weight: 0.34,
};
const PARRY: [Key; 3] = [GUARD, WARD, Key { at: 9., ..WARD }];

/// The other blade slams into it, and is thrown off to the side.
const DEFLECT: [Key; 5] = [
    Key { at: 0., ..WARD },
    Key {
        at: 0.06,
        grip: v(0.08, 1.15, 0.33),
        up: v(-0.36, 0.90, 0.02),
        twist: 0.44,
        bend: -0.03,
        drop: 0.11,
        step: -0.12,
        weight: 0.46,
        ..WARD
    },
    Key {
        at: 0.21,
        grip: v(-0.14, 1.22, 0.46),
        up: v(-0.52, 0.66, 0.54),
        free: v(0.24, 1.10, 0.13),
        twist: 0.12,
        bend: 0.08,
        drop: 0.08,
        step: 0.02,
        weight: 0.,
    },
    Key {
        at: 0.32,
        grip: v(-0.20, 1.16, 0.40),
        up: v(-0.30, 0.70, 0.64),
        free: v(0.21, 1.12, 0.17),
        twist: 0.18,
        ..GUARD
    },
    Key { at: 0.55, ..GUARD },
];

/// The own blade comes back off another one, and takes the arm along.
const REBOUND: [Key; 5] = [
    Key {
        at: 0.,
        grip: v(-0.08, 1.27, 0.50),
        up: v(0.08, 0.30, 0.95),
        free: v(0.27, 1.08, 0.10),
        twist: 0.32,
        bend: 0.14,
        drop: 0.09,
        step: 0.12,
        weight: -0.08,
    },
    Key {
        at: 0.13,
        grip: v(-0.36, 1.42, 0.24),
        up: v(-0.62, 0.72, -0.30),
        free: v(0.32, 1.16, 0.18),
        twist: -0.16,
        bend: -0.05,
        drop: 0.06,
        step: 0.02,
        weight: 0.12,
    },
    Key {
        at: 0.34,
        grip: v(-0.41, 1.24, 0.20),
        up: v(-0.72, 0.60, 0.12),
        free: v(0.32, 1.06, 0.16),
        twist: -0.26,
        bend: -0.05,
        drop: 0.10,
        step: -0.16,
        weight: 0.36,
    },
    Key {
        at: 0.60,
        grip: v(-0.30, 1.08, 0.27),
        up: v(-0.28, 0.66, 0.66),
        free: v(0.23, 1.10, 0.18),
        twist: 0.06,
        bend: 0.08,
        drop: 0.08,
        step: -0.14,
        weight: 0.22,
    },
    Key { at: 0.88, ..GUARD },
];

/// Struck: the breath goes, the body folds over it and gives way.
const REEL: [Key; 5] = [
    GUARD,
    Key {
        at: 0.10,
        grip: v(-0.27, 1.08, 0.31),
        up: v(-0.30, 0.42, 0.84),
        free: v(0.20, 1.24, 0.24),
        twist: -0.06,
        bend: -0.10,
        drop: 0.05,
        step: -0.08,
        weight: 0.40,
    },
    Key {
        at: 0.27,
        grip: v(-0.28, 0.98, 0.28),
        up: v(-0.34, -0.02, 0.92),
        free: v(0.08, 1.06, 0.19),
        twist: 0.12,
        bend: 0.36,
        drop: 0.15,
        step: -0.26,
        weight: 0.52,
    },
    Key {
        at: 0.46,
        grip: v(-0.25, 1.00, 0.30),
        up: v(-0.18, 0.24, 0.94),
        free: v(0.09, 1.07, 0.19),
        twist: 0.18,
        bend: 0.28,
        drop: 0.13,
        step: -0.22,
        weight: 0.36,
    },
    Key { at: 0.80, ..GUARD },
];

/// Across to the hilt, out of the scabbard and over before the body.
const DRAW: [Key; 5] = [
    Key {
        at: 0.,
        grip: v(-0.20, 0.98, 0.16),
        up: v(0.20, -0.60, 0.40),
        free: v(0.21, 0.98, 0.14),
        twist: 0.10,
        bend: 0.03,
        drop: 0.01,
        step: 0.,
        weight: 0.,
    },
    Key {
        at: GRIPS,
        grip: HILT,
        up: HANGS,
        free: v(0.25, 0.95, 0.06),
        twist: 0.42,
        bend: 0.10,
        drop: 0.03,
        step: 0.,
        weight: 0.10,
    },
    Key {
        at: 0.54,
        grip: v(0.02, 1.27, 0.38),
        up: v(0.62, -0.62, -0.10),
        free: v(0.24, 1.00, 0.08),
        twist: 0.20,
        bend: 0.04,
        drop: 0.03,
        step: 0.,
        weight: 0.10,
    },
    Key {
        at: 0.69,
        grip: v(-0.16, 1.26, 0.42),
        up: v(0.72, 0.42, 0.42),
        free: v(0.20, 1.08, 0.15),
        twist: 0.16,
        bend: 0.05,
        drop: 0.04,
        step: 0.,
        weight: 0.08,
    },
    Key { at: DRAWN, ..GUARD },
];

fn path(act: Act) -> &'static [Key] {
    match act {
        Act::Slash => &SLASH,
        Act::Backslash => &BACKSLASH,
        Act::Thrust => &THRUST,
        Act::Parry => &PARRY,
        Act::Deflect => &DEFLECT,
        Act::Rebound => &REBOUND,
        Act::Reel => &REEL,
        Act::DrawSword | Act::Sheathe => &DRAW,
        _ => &[GUARD],
    }
}

impl Key {
    const N: usize = 14;

    fn values(&self) -> [f32; Self::N] {
        let (g, u, f) = (self.grip, self.up, self.free);
        [
            g.x,
            g.y,
            g.z,
            u.x,
            u.y,
            u.z,
            f.x,
            f.y,
            f.z,
            self.twist,
            self.bend,
            self.drop,
            self.step,
            self.weight,
        ]
    }

    fn from(at: f32, x: [f32; Self::N]) -> Self {
        Self {
            at,
            grip: v(x[0], x[1], x[2]),
            up: v(x[3], x[4], x[5]).normalize_or(Vec3::Y),
            free: v(x[6], x[7], x[8]),
            twist: x[9],
            bend: x[10],
            drop: x[11],
            step: x[12],
            weight: x[13],
        }
    }
}

/// How fast a value goes at key `k`: where it turns round it stands still,
/// and it never shoots past a key.
fn slope(keys: &[Key], k: usize, i: usize) -> f32 {
    if k == 0 || k + 1 >= keys.len() {
        return 0.;
    }
    let y = |k: usize| keys[k].values()[i];
    let (before, after) = (keys[k].at - keys[k - 1].at, keys[k + 1].at - keys[k].at);
    let (a, b) = ((y(k) - y(k - 1)) / before, (y(k + 1) - y(k)) / after);
    if a * b <= 0. {
        return 0.;
    }
    let (p, q) = (2. * after + before, after + 2. * before);
    (p + q) / (p / a + q / b)
}

fn at(keys: &[Key], t: f32) -> Key {
    let last = keys.len() - 1;
    if last == 0 || t >= keys[last].at {
        return keys[last];
    }
    let k = keys.iter().rposition(|k| k.at <= t).unwrap_or(0);
    let long = keys[k + 1].at - keys[k].at;
    let u = ((t - keys[k].at) / long).clamp(0., 1.);
    let (a, b) = (keys[k].values(), keys[k + 1].values());
    let (u2, u3) = (u * u, u * u * u);
    let x = std::array::from_fn(|i| {
        let (m, n) = (long * slope(keys, k, i), long * slope(keys, k + 1, i));
        (2. * u3 - 3. * u2 + 1.) * a[i]
            + (u3 - 2. * u2 + u) * m
            + (3. * u2 - 2. * u3) * b[i]
            + (u3 - u2) * n
    });
    Key::from(t, x)
}

/// The way the edge looks with the blade `up`: ahead and down by itself, and
/// into the cut while there is one.
fn edge(act: Act, t: f32, up: Vec3) -> Vec3 {
    let plain = v(0., -0.72, 0.70).reject_from(up).normalize_or(Vec3::Z);
    let turns = |a: &Key, b: &Key| a.up.cross(b.up).normalize_or_zero();
    let (axis, much) = match act {
        Act::Slash | Act::Backslash => {
            let keys = path(act);
            let back = smooth((t - keys[4].at) / (keys[5].at - keys[4].at));
            (
                // By way of where it hits: nearly half a turn can go either way.
                turns(&keys[1], &keys[2]) + turns(&keys[2], &keys[3]),
                smooth(t / keys[1].at) * (1. - back),
            )
        }
        _ => return plain,
    };
    let cuts = axis.cross(up).normalize_or(plain);
    // Round the blade, so that it never lies flat on the way.
    let angle = plain.cross(cuts).dot(up).atan2(plain.dot(cuts));
    Quat::from_axis_angle(up, angle * much) * plain
}

/// Sees to it that somebody is in the middle of `act` at `t` seconds.
pub(crate) fn pose(act: Act, t: f32, seed: u64, clock: f64, m: &Marks, a: &mut Aim) -> Pace {
    let t = if act == Act::Sheathe {
        (DRAWN - t).max(0.)
    } else {
        t
    };
    let keys = path(act);
    let now = at(keys, t);
    // The hips are there first, the shoulders after them.
    let early = |by: f32| at(keys, t + by);
    let busy = times(act).is_some_and(|[_, ends]| t < ends) || act == Act::Deflect;
    let chest = if busy { early(0.035) } else { now };
    // So much weight takes its time: what the hips do is spread over a while.
    let lead = if busy { 0.07 } else { 0. };
    let mut hips = [0.; Key::N];
    for k in 0..7 {
        let one = at(keys, (t + lead + (k as f32 - 3.) * 0.03).max(0.)).values();
        for (sum, x) in hips.iter_mut().zip(one) {
            *sum += x / 7.;
        }
    }
    let hips = Key::from(t, hips);

    // Nobody who waits for a blow stands like a post.
    let live = |k: u64, rate: f32| 0.5 * wander(seed, 700 + k, clock, rate);
    let calm = if act == Act::Guard { 1. } else { 0.25 };
    let bob = calm * 0.010 * live(1, 0.9);

    let (twist, bend) = (
        [0.34 * hips.twist, 0.30 * chest.twist, 0.36 * chest.twist],
        [0.25 * hips.bend, 0.40 * chest.bend, 0.35 * chest.bend],
    );
    a.pelvis += v(bend[0], twist[0], 0.);
    a.waist += v(bend[1], twist[1], 0.);
    a.chest += v(bend[2], twist[2], 0.);
    // The eyes never leave the other one.
    a.head += v(-0.45 * now.bend, -0.80 * now.twist, 0.);
    a.look = 0.95;
    a.shift.y -= hips.drop + bob;
    a.knees = 0.05 + 0.8 * hips.drop;
    a.weight = hips.weight + calm * 0.16 * live(2, 0.5);
    a.toward += 0.12;
    let drawing = matches!(act, Act::DrawSword | Act::Sheathe);
    let set = if drawing { smooth(t / DRAWN) } else { 1. };
    let feet = [Vec2::new(-0.115, 0.17), Vec2::new(0.145, -0.19)];
    for (k, foot) in feet.into_iter().enumerate() {
        a.feet[k] = a.feet[k].lerp(foot, set);
    }
    // The front foot goes with the blow and the back one stays.
    a.feet[0].y += 0.62 * hips.step.max(0.);
    a.turns = [lerp(a.turns[0], -0.04, set), lerp(a.turns[1], 0.62, set)];
    a.travel = Vec2::new(0., 0.62 * hips.step);
    let tight = (now.grip.z - 0.34).max(0.);
    a.shrug(0.02 + 0.03 * now.drop, 0.03 + 0.10 * tight);

    // What is written down is seen from outside: the shoulders have turned.
    let round =
        Quat::from_rotation_y(twist.iter().sum()) * Quat::from_rotation_x(bend.iter().sum::<f32>());
    let (back, about) = (round.inverse(), v(0., 1.22, 0.));
    let inward = |p: Vec3| about + back * (p - about);
    let tip = calm * v(live(3, 0.7), live(4, 0.9), 0.) * 0.09;
    let up = (now.up + tip).normalize();
    let face = edge(act, t, up);
    let grip = now.grip + calm * 0.012 * v(live(5, 0.8), live(6, 0.6), live(7, 0.7));
    let on = |p: Vec3| p + Vec3::Z * m.ahead(0.07, p.y).min((0.52 - p.z).max(0.));
    let grip = inward(on(grip));
    let (up, face) = (back * up, back * face);
    let [sin, cos] = LIES;
    let (along, thumb) = (face * cos + up * sin, up * cos - face * sin);
    let palm = thumb.cross(along);
    let high = smooth((now.grip.y - 1.15) / 0.35);
    a.hands[0] = Hold::On(Contact::free(grip, along, palm).elbow(
        -lerp(0.52, 0.86, high),
        -0.72,
        lerp(-0.12, 0.10, high),
        0.7,
    ));
    let free = inward(on(now.free));
    a.hands[1] = Hold::On(
        Contact::free(
            free,
            back * v(-0.42, 0.58, 0.70).normalize(),
            back * v(-0.80, -0.42, -0.14).normalize(),
        )
        .elbow(0.62, -0.78, -0.10, 0.6),
    );
    a.first = 0;
    let shut = if drawing { reach(t / GRIPS) } else { 1. };
    a.digits[0] = if shut > 0.5 {
        Digits::fist()
    } else {
        Digits::cup()
    };
    a.digits[1] = Digits::cup();
    debug_assert_eq!(bone::sign(0), -1.);
    // Hit or thrown back nobody has time; into the guard they settle.
    let takes: f32 = match act {
        Act::Reel => 0.17,
        Act::Rebound | Act::Deflect => 0.10,
        Act::Parry => 0.12,
        Act::Guard => 0.34,
        Act::DrawSword | Act::Sheathe => 0.30,
        _ => 0.20,
    };
    Pace {
        head: [0., (1.2 * takes).max(0.15)],
        trunk: [0., takes.max(0.15)],
        // A cut out of a long ward takes the whole body round.
        hips: [
            0.,
            match act {
                Act::Slash | Act::Backslash => 0.42,
                Act::Thrust => 0.39,
                _ => (1.15 * takes).max(0.36),
            },
        ],
        hands: [[0., takes]; 2],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Act; 9] = [
        Act::Slash,
        Act::Backslash,
        Act::Thrust,
        Act::Parry,
        Act::Deflect,
        Act::Rebound,
        Act::Reel,
        Act::DrawSword,
        Act::Guard,
    ];

    #[test]
    fn a_path_has_no_corner_and_ends_in_the_guard() {
        for act in ALL {
            let keys = path(act);
            let mut last = at(keys, 0.).grip;
            let mut speed = Vec3::ZERO;
            for i in 1..=2400 {
                let t = i as f32 / 2000.;
                let now = at(keys, t).grip;
                let v = (now - last) * 2000.;
                assert!(v.length() < 6.5, "{act:?} at {t}: {v}");
                assert!((v - speed).length() < 0.35, "{act:?} at {t}: a jerk");
                (last, speed) = (now, v);
            }
            if act != Act::Parry {
                assert!(last.distance(GUARD.grip) < 1e-4, "{act:?}");
            }
        }
    }

    #[test]
    fn the_edge_leads_the_cut() {
        for act in [Act::Slash, Act::Backslash] {
            let [hit, _] = times(act).unwrap();
            let point = |t: f32| {
                let k = at(path(act), t);
                k.grip + k.up * 0.7
            };
            let way = (point(hit + 0.02) - point(hit - 0.02)).normalize();
            let k = at(path(act), hit);
            let leads = edge(act, hit, k.up).dot(way);
            assert!(leads > 0.7, "{act:?}: {leads}");
        }
    }
}
