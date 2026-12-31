//! A pose and the joints it puts in model space.
use crate::{
    bone::{self, CHEST, COUNT, HEAD, LOIN, PELVIS, RIBS},
    ik,
    math::{frame, untwist},
    rig::Skeleton,
};
use glam::{Quat, Vec3};

/// One arm. All angles are anatomical: the elbow is straight at zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arm {
    /// The upper arm's turn from hanging, seen from the chest.
    pub upper: Quat,
    pub elbow: f32,
    /// Forearm roll: positive turns the palm down or back, negative up.
    pub roll: f32,
    /// The hand against the forearm.
    pub wrist: Quat,
}

/// The fifteen joints of a hand, bent this far from straight, and how far
/// each finger is spread from the middle one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Digits {
    pub bend: [[f32; 3]; 5],
    pub spread: [f32; 5],
    /// The thumb's root: across the palm, and out from it.
    pub thumb: [f32; 2],
}

/// One leg, given by where the foot is. The knee follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    pub ankle: Vec3,
    pub foot: Quat,
    /// The way the knee points.
    pub knee: Vec3,
    /// How far the toes are bent up.
    pub toes: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    /// How far the pelvis is from its rest place.
    pub root: Vec3,
    /// Pelvis, loin, ribs, chest, neck, nape and head, each against the last.
    pub core: [Quat; bone::CORE],
    /// Shoulder girdle: up, forward.
    pub girdle: [[f32; 2]; 2],
    pub arm: [Arm; 2],
    pub digits: [Digits; 2],
    pub leg: [Leg; 2],
    /// How far the ribs are filled: 0 at the end of a breath out, 1 full.
    pub breath: f32,
}

/// Where a joint is, how it is turned and stretched.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joint {
    pub at: Vec3,
    pub turn: Quat,
    pub scale: Vec3,
}

/// Every joint in model space.
#[derive(Clone, Debug)]
pub struct Joints {
    pub all: [Joint; COUNT],
}

impl Digits {
    pub fn rest(s: &Skeleton, side: usize) -> Self {
        Self {
            bend: s.palm[side].bend,
            spread: [0.; 5],
            thumb: [0.; 2],
        }
    }

    pub fn lerp(&self, o: &Self, t: f32) -> Self {
        let f = |a: f32, b: f32| a + (b - a) * t;
        Self {
            bend: std::array::from_fn(|d| {
                std::array::from_fn(|k| f(self.bend[d][k], o.bend[d][k]))
            }),
            spread: std::array::from_fn(|d| f(self.spread[d], o.spread[d])),
            thumb: std::array::from_fn(|k| f(self.thumb[k], o.thumb[k])),
        }
    }
}

impl Pose {
    /// Standing at attention, as the mesh was made.
    pub fn rest(s: &Skeleton) -> Self {
        let leg = |side| Leg {
            ankle: s.at(side, bone::FOOT),
            foot: Quat::IDENTITY,
            knee: Vec3::Z,
            toes: 0.,
        };
        let arm = |side: usize| Arm {
            upper: Quat::IDENTITY,
            elbow: s.arm[side].bend,
            roll: 0.,
            wrist: Quat::IDENTITY,
        };
        Self {
            root: Vec3::ZERO,
            core: [Quat::IDENTITY; bone::CORE],
            girdle: [[0.; 2]; 2],
            arm: [arm(0), arm(1)],
            digits: [Digits::rest(s, 0), Digits::rest(s, 1)],
            leg: [leg(0), leg(1)],
            breath: 0.,
        }
    }
}

/// The turn of the shoulder girdle: `up` lifts the shoulder, `forward`
/// brings it round the ribs.
pub fn girdle(side: usize, [up, forward]: [f32; 2]) -> Quat {
    let s = bone::sign(side);
    Quat::from_rotation_y(-s * forward) * Quat::from_rotation_z(s * up)
}

impl Joint {
    /// Carries a rest point to where this joint puts it.
    pub fn place(&self, rest: Vec3, p: Vec3) -> Vec3 {
        self.at + self.turn * (self.scale * (p - rest))
    }
}

impl Joints {
    /// Carries a rest point rigidly with `b`.
    pub fn carry(&self, s: &Skeleton, b: bone::Bone, p: Vec3) -> Vec3 {
        self.all[b].place(s.bind[b], p)
    }

    /// The matrix that skins points in rest space, as translation, rotation
    /// and scale.
    pub fn skin(&self, s: &Skeleton, b: bone::Bone) -> (Vec3, Quat, Vec3) {
        let j = &self.all[b];
        (j.at - j.turn * (j.scale * s.bind[b]), j.turn, j.scale)
    }
}

/// Where the knee goes for a hip, an ankle and the way it should point.
/// Gives the turns of thigh and shin and the ankle it could really reach.
pub fn bend_leg(s: &Skeleton, hip: Vec3, ankle: Vec3, knee: Vec3) -> (Quat, Quat, Vec3) {
    let l = ik::solve(hip, ankle, knee, s.leg);
    let down = (l.end - hip).normalize_or(Vec3::NEG_Y);
    let front = (knee - down * knee.dot(down)).normalize_or(Vec3::Z);
    // The knee turns about the axis across the leg: +X at rest.
    let across = front.cross(down).normalize_or(Vec3::X);
    let turn = |to: Vec3| frame(across, -to);
    (
        turn((l.middle - hip).normalize()),
        turn((l.end - l.middle).normalize()),
        l.end,
    )
}

/// Heads are drawn a little smaller than they were sculpted: seven and a half
/// of them make a body.
const HEAD_SIZE: f32 = 0.95;

impl Pose {
    /// Joints of the trunk and head only, for what must know where the
    /// chest and face are before the arms can be placed.
    pub fn trunk(&self, s: &Skeleton) -> [Joint; bone::CORE] {
        let mut out = [Joint {
            at: s.rest[PELVIS] + self.root,
            turn: self.core[PELVIS],
            scale: s.grow[PELVIS],
        }; bone::CORE];
        for b in LOIN..=HEAD {
            let last = out[b - 1];
            out[b] = Joint {
                at: last.at + last.turn * (s.rest[b] - s.rest[b - 1]),
                turn: (last.turn * self.core[b]).normalize(),
                scale: s.grow[b],
            };
        }
        out[HEAD].scale = Vec3::splat(HEAD_SIZE * s.head);
        out
    }

    /// Where the shoulder is once the girdle has moved.
    pub fn shoulder(&self, s: &Skeleton, chest: &Joint, side: usize) -> (Vec3, Quat, Vec3) {
        let c = s.at(side, bone::CLAVICLE);
        let at = chest.at + chest.turn * (c - s.rest[CHEST]);
        let turn = chest.turn * girdle(side, self.girdle[side]);
        (at, turn, at + turn * (s.at(side, bone::ARM) - c))
    }

    /// All joints.
    pub fn joints(&self, s: &Skeleton) -> Joints {
        let trunk = self.trunk(s);
        let mut all = [trunk[0]; COUNT];
        all[..bone::CORE].copy_from_slice(&trunk);
        // A breath fills the ribs forward and sideways and the belly forward.
        let full = self.breath;
        // It is seen from across a room, under whatever else they do.
        all[LOIN].scale *= Vec3::new(1. + 0.016 * full, 1., 1. + 0.075 * full);
        all[RIBS].scale *= Vec3::new(1. + 0.040 * full, 1., 1. + 0.085 * full);
        all[CHEST].scale *= Vec3::new(1. + 0.026 * full, 1., 1. + 0.080 * full);
        for side in 0..2 {
            let put = |all: &mut [Joint; COUNT], k: usize, at: Vec3, turn: Quat| {
                all[bone::of(side, k)] = Joint {
                    at,
                    turn: turn.normalize(),
                    scale: s.grow[bone::of(side, k)],
                };
            };
            self.arm_joints(s, side, &trunk[CHEST], &mut all, put);
            // The leg.
            let hip =
                trunk[PELVIS].at + trunk[PELVIS].turn * (s.at(side, bone::THIGH) - s.rest[PELVIS]);
            let leg = &self.leg[side];
            let (thigh, shin, ankle) = bend_leg(s, hip, leg.ankle, leg.knee);
            let knee = hip + thigh * (s.at(side, bone::SHIN) - s.at(side, bone::THIGH));
            let over = trunk[PELVIS].turn.inverse() * thigh;
            let (_, raw_twist) = untwist(over, Vec3::Y);
            let align = (over * Vec3::NEG_Y).dot(Vec3::NEG_Y);
            let safe = crate::math::smooth((align + 0.85) / 0.45);
            let twist = (raw_twist * safe).clamp(-1.35, 1.35);
            let high = thigh * Quat::from_rotation_y(-twist * 0.55);
            put(
                &mut all,
                bone::HIP,
                hip,
                trunk[PELVIS].turn.slerp(high, 0.5),
            );
            put(&mut all, bone::THIGH, hip, high);
            put(&mut all, bone::THIGH_LOW, hip, thigh);
            put(&mut all, bone::KNEE, knee, thigh.slerp(shin, 0.5));
            put(&mut all, bone::SHIN, knee, shin);
            put(&mut all, bone::FOOT, ankle, leg.foot);
            let ball = ankle + leg.foot * (s.at(side, bone::TOE) - s.at(side, bone::FOOT));
            put(
                &mut all,
                bone::TOE,
                ball,
                leg.foot * Quat::from_rotation_x(-leg.toes),
            );
        }
        Joints { all }
    }

    pub(crate) fn arm_joints<T: ?Sized>(
        &self,
        s: &Skeleton,
        side: usize,
        chest: &Joint,
        all: &mut T,
        put: impl Fn(&mut T, usize, Vec3, Quat),
    ) {
        let (arm, rest) = (&self.arm[side], &s.arm[side]);
        let (collar, girdle, shoulder) = self.shoulder(s, chest, side);
        put(all, bone::CLAVICLE, collar, girdle);
        let upper = chest.turn * arm.upper;
        let rel = girdle.inverse() * upper;
        let (_, raw_twist) = untwist(rel, rest.upper);
        let align = (rel * rest.upper).dot(rest.upper);
        let safe = crate::math::smooth((align + 0.98) / 0.08);
        let unload = (raw_twist * 0.68 * safe).clamp(-0.82, 0.82);
        let high = upper * Quat::from_axis_angle(rest.upper, -unload);
        put(all, bone::DELTOID, shoulder, girdle.slerp(high, 0.5));
        put(all, bone::ARM, shoulder, high);
        put(all, bone::ARM_LOW, shoulder, upper);
        let elbow = shoulder + upper * (s.at(side, bone::ELBOW) - s.at(side, bone::ARM));
        let fore = upper * Quat::from_axis_angle(rest.hinge, arm.elbow - rest.bend);
        put(all, bone::ELBOW, elbow, upper.slerp(fore, 0.5));
        let safe_roll = arm.roll.clamp(-1.42, 1.42);
        let roll = |part: f32| {
            fore * Quat::from_axis_angle(rest.lower, bone::sign(side) * safe_roll * part)
        };
        put(all, bone::FOREARM, elbow, roll(0.24));
        put(all, bone::FOREARM_LOW, elbow, roll(0.64));
        let wrist = elbow + fore * (s.at(side, bone::HAND) - s.at(side, bone::ELBOW));
        let (clean_wrist, _) = untwist(arm.wrist, rest.lower);
        let hand = roll(1.) * clean_wrist;
        put(all, bone::HAND, wrist, hand);
        for d in 0..5 {
            let (mut at, mut turn, mut from) = (wrist, hand, s.at(side, bone::HAND));
            for k in 0..3 {
                let (rest, bend) = self.digits[side].joint(s, side, d, k);
                at += turn * (rest - from);
                from = rest;
                turn = (turn * bend).normalize();
                put(all, bone::FINGERS + 3 * d + k, at, turn);
            }
        }
    }
}
